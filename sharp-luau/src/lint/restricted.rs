//! What Roblox only lets Studio, plugins and its own scripts do. In a game such a line stops with an error.

use std::rc::Rc;

use super::Linter;
use crate::ast::*;
use crate::diag::Span;

/// What people try to change from a script of a game. Left out is what mostly scripts that build a map change, such as
/// `CollisionFidelity`. The API dump says that only Studio, plugins and Open Cloud may.
const CLOSED: [(&str, &[&str]); 5] = [
    ("Lighting", &["Technology", "LightingStyle", "PrioritizeLightingQuality"]),
    (
        "Workspace",
        &[
            "FallenPartsDestroyHeight",
            "FilteringEnabled",
            "InterpolationThrottling",
            "ModelStreamingBehavior",
            "PhysicsSteppingMethod",
            "PlayerCharacterDestroyBehavior",
            "RejectCharacterDeletions",
            "SignalBehavior",
            "StreamOutBehavior",
            "StreamingEnabled",
            "StreamingIntegrityMode",
            "StreamingMinRadius",
            "StreamingTargetRadius",
            "TouchesUseCollisionGroups",
        ],
    ),
    ("Terrain", &["Decoration", "GrassLength"]),
    ("HttpService", &["HttpEnabled"]),
    ("TextChatService", &["ChatVersion", "CreateDefaultCommands", "CreateDefaultTextChannels"]),
];

impl Linter<'_> {
    /// Reports a property that no script of a game may change.
    pub(super) fn may_not_change(&mut self, ty: &str, name: &str, span: Span) -> bool {
        let is_closed = |(class, names): &&(&str, &[&str])| names.contains(&name) && self.api.inherits(ty, class);
        let Some((class, _)) = CLOSED.iter().find(is_closed) else { return false };
        if self.is_for_studio() || self.is_caught(span) {
            return false;
        }
        let message = format!(
            "Scripts of a game aren't allowed to change '{name}' of {class}, so this line stops; \
             set it in Studio's Properties window"
        );
        self.error("ReadOnlyMember", span, message);
        true
    }

    /// A plugin, something that is run in Studio while building, or a script that starts Roblox's own server.
    fn is_for_studio(&self) -> bool {
        *self.for_studio.get_or_init(|| {
            let text = String::from_utf8_lossy(self.source).to_lowercase();
            let words = [
                "plugin",
                "command bar",
                "commandbar",
                "edit mode",
                "edit-mode",
                "editor",
                "studio_mcp",
                "@lune/",
                "scriptsdisabled",
                "setasseturl",
                "robloxreplicatedstorage",
            ];
            words.iter().any(|word| text.contains(word))
        })
    }

    /// Does `pcall` get the function that has this place? Then the script goes on after an error.
    pub(super) fn is_caught(&self, span: Span) -> bool {
        let caught = self.caught.get_or_init(|| {
            let (mut spans, mut names) = (Vec::new(), Vec::new());
            self.ast.main.body.each_expr(&mut |expr| {
                let ExprKind::Call(call) = &expr.kind else { return };
                let is_pcall = |name: &Rc<str>| matches!(&**name, "pcall" | "xpcall" | "ypcall");
                if !matches!(&call.func.kind, ExprKind::Global(name) if is_pcall(name)) {
                    return;
                }
                match call.args.first().map(|arg| &arg.kind) {
                    Some(ExprKind::Function(func)) => spans.push(func.span),
                    Some(ExprKind::Local(id)) => names.push(*id),
                    _ => {}
                }
            });
            self.ast.main.body.each_stat(&mut |stat| match &stat.kind {
                StatKind::LocalFunction { var, func } if names.contains(var) => spans.push(func.span),
                _ => {}
            });
            spans
        });
        caught.iter().any(|func| func.start <= span.start && span.end <= func.end)
    }
}
