//! Where a script runs: on the server, or on each player's device.
//!
//! This only needs the kind of script and its settings, not its text. What is assumed here was measured in the real
//! Studio: see "Which scripts run where" in docs/testing.md.

/// The computer that a script runs on.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub enum Side {
    /// Nobody said what kind of script it is, or it can be both, as most modules can.
    #[default]
    Unknown,
    Server,
    Client,
}

/// When a script runs, as far as its settings say.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Runs {
    pub side: Side,
    /// Its switch is off, so it does nothing until something turns it on.
    pub is_off: bool,
    /// Roblox is known to start it by itself, so it isn't a module.
    pub is_started: bool,
    /// It starts right where it is, so nothing brings it to another side first.
    pub is_in_place: bool,
    /// Some of the game can't be read, such as a model in an ".rbxm" file, and there can be scripts in it.
    pub has_unseen: bool,
    /// Nobody said that these scripts are the whole game. What none of them has can still be there.
    pub is_part: bool,
}

/// Modules in these places never reach a player, so only the server can use them.
const ONLY_SERVER: [&str; 2] = ["ServerScriptService", "ServerStorage"];
/// Roblox gives everything in here to each player.
const STARTS_ON_CLIENT: [&str; 4] = ["StarterPlayer", "StarterGui", "StarterPack", "ReplicatedFirst"];

impl Runs {
    /// The same for a script at this place. Something can switch "ServerScriptService.Shop.Client" to the players, or bring
    /// it there.
    #[must_use]
    pub fn at(self, path: &str) -> Self {
        let is_for_players = || path.to_ascii_lowercase().contains("client");
        Self { is_in_place: self.is_in_place && (self.side == Side::Client || !is_for_players()), ..self }
    }

    /// `class` is what Studio calls the script. `context` is its `RunContext`, and `service` the outermost place that
    /// it is in, such as "Workspace". A name that nobody knows gives no answer instead of a wrong one.
    #[must_use]
    pub fn new(class: &str, context: Option<&str>, enabled: Option<bool>, service: Option<&str>) -> Self {
        let side = match (class, context.unwrap_or("Legacy")) {
            // A LocalScript has no other choice, whatever its RunContext says.
            ("LocalScript", _) | ("Script", "Client") => Side::Client,
            // In a place where it doesn't run, such as ReplicatedStorage, it waits for something that copies it to
            // where it does. Then it still runs on the server.
            ("Script", "Legacy" | "Server") => Side::Server,
            ("ModuleScript", _) if service.is_some_and(|name| ONLY_SERVER.contains(&name)) => Side::Server,
            _ => Side::Unknown,
        };
        let is_module = class == "ModuleScript";
        Self {
            side,
            is_off: !is_module && enabled == Some(false),
            is_started: !is_module && side != Side::Unknown,
            is_in_place: service.is_some_and(|service| match side {
                Side::Server => !is_module && service == "ServerScriptService",
                Side::Client => STARTS_ON_CLIENT.contains(&service),
                Side::Unknown => false,
            }),
            has_unseen: false,
            is_part: false,
        }
    }
}
