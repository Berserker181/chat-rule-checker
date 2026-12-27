//! Lines that only work on the server, or only on a player's device. For somebody who wants to move a script there.

use super::change::Hit;
use super::{Does, Sure, Use};
use crate::ast::*;
use crate::diag::{LineMap, Span};
use crate::game::side::Side;
use crate::parser::parse;

/// The name, and what happens with it on the other side.
type Only = (&'static str, &'static str);

const NO_MESSAGE: &str = "Only the server hears this. On a player's device it stops the script with an error.";
const NO_SEND: &str = "Only the server can send this.";
const NO_DATA: &str = "Only the server can use this service.";
const EMPTY: &str = "A player's device can't see what is in there.";

const SERVER: [Only; 16] = [
    ("OnServerEvent", NO_MESSAGE),
    ("OnServerInvoke", NO_MESSAGE),
    ("FireClient", NO_SEND),
    ("FireAllClients", NO_SEND),
    ("InvokeClient", NO_SEND),
    ("ProcessReceipt", "Only the server gets purchases."),
    ("GetDataStore", NO_DATA),
    ("GetOrderedDataStore", NO_DATA),
    ("GetGlobalDataStore", NO_DATA),
    ("DataStoreService", NO_DATA),
    ("MessagingService", NO_DATA),
    ("MemoryStoreService", NO_DATA),
    ("ServerStorage", EMPTY),
    ("ServerScriptService", EMPTY),
    ("RequestAsync", "Only the server can send web requests."),
    ("LoadCharacter", "Only the server can do this."),
];

const NO_PLAYER: &str = "There is no such player on the server, so this is nil there.";
const NO_INPUT: &str = "The server has no keyboard, screen or mouse, so nothing happens there.";
const NO_FRAME: &str = "The server draws no pictures, so this fails there.";
const NOT_FROM_SERVER: &str = "Only a player's device can use this.";

const CLIENT: [Only; 14] = [
    ("LocalPlayer", NO_PLAYER),
    ("OnClientEvent", NOT_FROM_SERVER),
    ("OnClientInvoke", NOT_FROM_SERVER),
    ("FireServer", NOT_FROM_SERVER),
    ("InvokeServer", NOT_FROM_SERVER),
    ("RenderStepped", NO_FRAME),
    ("PreRender", NO_FRAME),
    ("BindToRenderStep", NO_FRAME),
    ("UserInputService", NO_INPUT),
    ("ContextActionService", NO_INPUT),
    ("GuiService", NO_INPUT),
    ("CurrentCamera", "The server has a camera of its own, and not the one of a player."),
    ("GetMouse", NOT_FROM_SERVER),
    ("PlayerGui", "What a script on the server changes there can be missing or late."),
];

/// The lines that only work on the other side. Nothing if Luau can't read the script.
pub fn only_elsewhere(script: usize, source: &str, side: Side) -> Option<Vec<Hit>> {
    let list: &[Only] = match side {
        Side::Client => &SERVER,
        Side::Server => &CLIENT,
        Side::Unknown => &[],
    };
    let parsed = parse(source.as_bytes());
    if !parsed.errors.is_empty() {
        return None;
    }
    let lines = LineMap::new(source.as_bytes());
    let mut hits: Vec<Hit> = Vec::new();
    // "if RunService:IsServer() then": the script knows where it runs.
    let mut asks = false;
    let mut see = |name: &str, at: Span| {
        asks |= matches!(name, "IsServer" | "IsClient");
        let Some((_, says)) = list.iter().find(|(only, _)| *only == name) else { return };
        let line = lines.line(at.start);
        if hits.iter().any(|hit| hit.place.line == line) {
            return;
        }
        let place = Use {
            script,
            at,
            line,
            does: Does::Reads,
            sure: Sure::Exact,
            why: None,
            name_at: None,
            given: None,
            member: Some(name.into()),
            is_careful: false,
            is_built: false,
        };
        hits.push(Hit { place, fails: true, says: (*says).into() });
    };
    parsed.ast.main.body.each_expr(&mut |expr| match &expr.kind {
        ExprKind::Field(_, name, span) => see(name, *span),
        ExprKind::Call(call) => {
            if let Some((name, span)) = &call.method {
                see(name, *span);
                if let ("GetService", Some(ExprKind::Str(text))) = (&**name, call.args.first().map(|arg| &arg.kind)) {
                    see(std::str::from_utf8(text).unwrap_or_default(), call.args[0].span);
                }
            }
        }
        _ => {}
    });
    if asks {
        for hit in &mut hits {
            (hit.fails, hit.place.is_careful) = (false, true);
            hit.says += " But the script asks where it runs, so this may be left out.";
        }
    }
    hits.sort_by_key(|hit| hit.place.at.start);
    Some(hits)
}
