//! What only the other side can do: a script on the server has no `LocalPlayer`, and can't call `FireServer`.

use super::checker::{Checking, Problem};
use super::facts::At;
use super::links::{is_needed_part, is_of_roblox};
use super::parse::{Name, Parsed};
use super::side::Side;

/// What only works on one side, and never as a part of something else in Roblox.
const OF_CLIENT: [&str; 6] =
    ["BindToRenderStep", "FireServer", "InvokeServer", "OnClientEvent", "OnClientInvoke", "RenderStepped"];
const OF_SERVER: [&str; 5] = ["FireClient", "FireAllClients", "InvokeClient", "OnServerEvent", "OnServerInvoke"];

/// Somebody who asks where the script runs knows about both sides.
const ASKS: [&str; 6] = ["IsClient", "IsServer", "IsStudio", "IsEdit", "IsRunMode", "plugin"];

/// Is the value in front of this place an object of Roblox, going by where it comes from? "game.ReplicatedStorage.Buy",
/// "remotes:WaitForChild("Buy")" and `Instance.new("RemoteEvent")`, but not what a module gives.
fn is_object(p: &Parsed, part: At) -> bool {
    let (mut first, mut last) = (p.path_start(part), part - 2);
    let mut seen: Vec<Name> = Vec::new();
    loop {
        let words = || (first..=last).filter(|at| p.is_name(*at));
        if words().any(|at| p.code(at) == "require") {
            return false;
        }
        let is_getter = |at: At| {
            matches!(p.code(at), "WaitForChild" | "FindFirstChild" | "FindFirstChildOfClass" | "FindFirstChildWhichIsA")
                && p.code(at - 1) == ":"
                && p.end_of(at + 1) == last
        };
        let is_new = p.code(first) == "Instance" && p.code(first + 1) == "." && p.code(first + 2) == "new";
        if words().any(is_getter) || is_new {
            return true;
        }
        // "ReplicatedStorage.Remotes.Buy" without a call
        if words().any(|at| p.code(at + 1) == "(" && p.code(at) != "GetService") {
            return false;
        }
        let name = p.name(first);
        if matches!(p.code(first), "game" | "script" | "workspace") && name.variable == 0 {
            return true;
        }
        if seen.contains(&name) || p.is_param(name) {
            return false;
        }
        seen.push(name);
        let Some(value) = p.assigned.get(name) else { return false };
        (first, last) = (value.first, value.last);
    }
}

/// The service that this part is taken out of: "game.Players", `game:GetService("Players")`, or a variable with that.
fn service_of<'a>(p: &Parsed<'a>, part: At) -> Option<&'a str> {
    let named = |first: At, last: At| {
        let is_game = p.code(first) == "game" && p.name(first).variable == 0;
        match last - first {
            2 if is_game && p.code(first + 1) == "." => Some(p.code(last)),
            _ if is_game && p.code(first + 2) == "GetService" && p.end_of(first + 3) == last => p.text(first + 4),
            _ => None,
        }
    };
    let (first, last) = (p.path_start(part), part - 2);
    if first == last && p.is_name(first) && p.name(first).variable > 0 {
        let value = p.assigned.get(p.name(first)).filter(|_| !p.is_param(p.name(first)))?;
        return named(value.first, value.last);
    }
    named(first, last)
}

/// What the server keeps for itself: on a player's device these are empty, or refuse to do anything.
fn is_kept_from_players(p: &Parsed, at: At) -> bool {
    let word = p.code(at);
    if p.code(at - 1) == "." {
        let is_storage = |service: &str| matches!(service, "ServerStorage" | "ServerScriptService");
        return !is_of_roblox(word) && p.code(at + 1) != "=" && service_of(p, at).is_some_and(is_storage);
    }
    p.code(at + 1) == "("
        && match word {
            "GetDataStore" | "GetOrderedDataStore" | "GetGlobalDataStore" => {
                service_of(p, at) == Some("DataStoreService")
            }
            "GetAsync" | "PostAsync" | "RequestAsync" => service_of(p, at) == Some("HttpService"),
            _ => false,
        }
}

impl Checking<'_, '_> {
    pub(super) fn check_wrong_side(&mut self) {
        let p = self.p;
        let is_server = match self.file.side {
            Side::Server if self.file.is_in_place => true,
            Side::Client if self.file.is_in_place => false,
            _ => return,
        };
        if ASKS.iter().any(|word| p.mentions.contains(word)) {
            return;
        }
        let words = if is_server { &OF_CLIENT[..] } else { &OF_SERVER[..] };
        for at in (3..=p.size()).filter(|at| p.is_part(*at) && p.is_name(*at)) {
            let word = p.code(at);
            let is_tried = || {
                (0..p.functions.len()).any(|func| p.functions[func].holds(at) && p.runs_in_place(func))
                    || p.is_for_pcall(p.path_start(at))
            };
            let why = if words.contains(&word) {
                let is_call = p.code(at + 1) == "(";
                let is_method = ["Fire", "Invoke", "Bind"].iter().any(|start| word.starts_with(start));
                if is_method != is_call || is_call && p.code(at - 1) != ":" || !is_object(p, at) || is_tried() {
                    continue;
                }
                let (here, there) =
                    if is_server { ("server", "a player's device") } else { ("a player's device", "the server") };
                format!("\"{word}\" only works on {there}, but this script runs on {}{here}, so this line stops it with an error.", if is_server { "the " } else { "" })
            } else if is_server && word == "LocalPlayer" && is_needed_player(p, at) && !is_tried() {
                "The server has no LocalPlayer, so this line stops the script with an error.".to_owned()
            } else if !is_server && is_kept_from_players(p, at) && !is_tried() {
                let service = service_of(p, at).unwrap_or_default();
                format!("Only the server can use \"{word}\" of {service}, but this script runs on a player's device, so this line stops it with an error.")
            } else {
                continue;
            };
            self.report(Problem { why: Some(why), ..Problem::new("failing-line", p.line(at)) });
        }
        if is_server {
            self.check_named_player();
        }
    }

    /// "local player = game.Players.LocalPlayer" and then "player.Name", on the server.
    fn check_named_player(&mut self) {
        let p = self.p;
        let is_player =
            |at: &At| p.code(*at) == "LocalPlayer" && p.is_part(*at) && service_of(p, *at) == Some("Players");
        for player in (3..=p.size()).filter(is_player) {
            let equals = p.path_start(player) - 1;
            let name = p.name(equals - 1);
            let is_named = p.code(equals) == "=" && p.code(equals - 2) == "local" && name.variable > 0;
            // "local player = LocalPlayer or other", or it gets another value later.
            let is_same = p.assigned.get(name).is_some_and(|value| value.last == player);
            let is_it = |at: &At| p.name(*at) == name && !p.is_part(*at) && *at > player;
            if !is_named || !is_same || (1..=p.size()).any(|at| is_it(&at) && p.code(at + 1) == "=") {
                continue;
            }
            // Whoever asks for it first knows that it can be missing.
            let first = (1..=p.size()).find(is_it).filter(|at| matches!(p.code(at + 1), "." | ":"));
            let is_tried =
                |at: At| (0..p.functions.len()).any(|func| p.functions[func].holds(at) && p.runs_in_place(func));
            if let Some(at) = first.filter(|at| !is_tried(*at)) {
                self.report_player(at);
            }
        }
    }

    fn report_player(&mut self, at: At) {
        let why = "The server has no LocalPlayer, so this line stops the script with an error.";
        self.report(Problem { why: Some(why.into()), ..Problem::new("failing-line", self.p.line(at)) });
    }
}

/// Does the script need the "LocalPlayer" at this place, right here? "game.Players.LocalPlayer.Name"
fn is_needed_player(p: &Parsed, at: At) -> bool {
    let is_asked =
        |at: At| p.code(at) == "LocalPlayer" && matches!(p.code(at + 1), "and" | "or" | "then" | "==" | "~=" | ")");
    service_of(p, at) == Some("Players") && is_needed_part(p, at) && !(1..=p.size()).any(is_asked)
}
