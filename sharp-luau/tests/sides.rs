//! What only works on the server or only for a player, in a script that runs on the other side.

use sharp_luau::game::side::Runs;
use sharp_luau::game::{check, Script};

fn lines(class: &str, path: &str, source: &str) -> Vec<u32> {
    let service = path.split('.').next();
    let runs = Runs::new(class, None, None, service).at(path);
    let script = Script { name: path.rsplit('.').next(), path: Some(path), source, runs };
    let found = check(&[script], &[]);
    found.iter().filter(|one| one.rule.name == "failing-line").map(|one| one.place.line).collect()
}

const FOR_PLAYERS: &str = "\
local remote = game.ReplicatedStorage:WaitForChild(\"Buy\")
if math.random() > 0.5 then remote:FireServer() end
if math.random() > 0.5 then remote.OnClientEvent:Connect(print) end
if math.random() > 0.5 then game:GetService(\"RunService\").RenderStepped:Wait() end
if math.random() > 0.5 then print(game.Players.LocalPlayer.Name) end
local player = game:GetService(\"Players\").LocalPlayer
print(player.UserId)
";

const FOR_SERVER: &str = "\
local remote = Instance.new(\"RemoteEvent\")
if math.random() > 0.5 then remote:FireAllClients() end
if math.random() > 0.5 then remote.OnServerEvent:Connect(print) end
local storage = game:GetService(\"ServerStorage\")
if math.random() > 0.5 then storage.Sword:Clone() end
if math.random() > 0.5 then game:GetService(\"HttpService\"):GetAsync(\"https://example.com\") end
print(storage.Name, storage:FindFirstChild(\"Sword\"))
";

#[test]
fn a_script_on_the_server_has_no_player() {
    assert_eq!(lines("Script", "ServerScriptService.Shop", FOR_PLAYERS), [2, 3, 4, 5, 7]);
    assert!(lines("LocalScript", "StarterPlayer.StarterPlayerScripts.Shop", FOR_PLAYERS).is_empty());
}

#[test]
fn a_player_can_not_do_what_the_server_does() {
    assert_eq!(lines("LocalScript", "StarterGui.Shop", FOR_SERVER), [2, 3, 5, 6]);
    assert!(lines("Script", "ServerScriptService.Shop", FOR_SERVER).is_empty());
}

/// A loader can bring these to the other side first.
#[test]
fn what_may_be_moved_first_is_no_mistake() {
    assert!(lines("Script", "ServerScriptService.Admin.ClientLoader", FOR_PLAYERS).is_empty());
    assert!(lines("Script", "ServerStorage.Gun.Shop", FOR_PLAYERS).is_empty());
    assert!(lines("ModuleScript", "ServerScriptService.Shop", FOR_PLAYERS).is_empty());
    assert!(lines("LocalScript", "ServerStorage.Gun.Shop", FOR_SERVER).is_empty());
}

#[test]
fn who_asks_for_the_side_knows_it() {
    let source = "if game:GetService(\"RunService\"):IsClient() then\n\tgame.ReplicatedStorage.Buy:FireServer()\nend";
    assert!(lines("Script", "ServerScriptService.Shop", source).is_empty());
    let asks = "local player = game.Players.LocalPlayer\nif player then\n\tprint(player.Name)\nend";
    assert!(lines("Script", "ServerScriptService.Shop", asks).is_empty());
    let own = "local Net = require(script.Net)\nNet.Buy:FireServer()\nreturn Net.Buy.OnClientEvent:Connect(print)";
    assert!(lines("Script", "ServerScriptService.Shop", own).is_empty());
}
