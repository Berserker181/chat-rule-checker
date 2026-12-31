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

#[test]
fn only_a_module_can_be_required() {
    let main = "require(script.Shop)\nrequire(script.Items)";
    let runs = |class| Runs::new(class, None, None, Some("ServerScriptService"));
    let script = |path, class, source| Script { name: Some(path), path: Some(path), source, runs: runs(class) };
    let game = |class| {
        let all = [
            Script { name: Some("Main"), ..script("ServerScriptService.Main", "Script", main) },
            Script { name: Some("Shop"), ..script("ServerScriptService.Main.Shop", class, "print(1)\nreturn {}") },
            Script { name: Some("Items"), ..script("ServerScriptService.Main.Items", "ModuleScript", "return {}") },
        ];
        check(&all, &[]).iter().map(|one| (one.place.script, one.place.line, one.rule.name)).collect::<Vec<_>>()
    };
    assert_eq!(game("Script"), [(1, 1, "failing-line")]);
    assert!(game("ModuleScript").is_empty());
}

/// "script" can be a variable, and then a script that requires it doesn't require itself.
#[test]
fn another_script_with_the_name_script() {
    let main = "local script = game.ReplicatedStorage.Kit\nrequire(script)";
    assert!(lines("LocalScript", "StarterGui.Main", main).is_empty());
    assert_eq!(lines("LocalScript", "StarterGui.Main", "require(script)"), [1]);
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

#[test]
fn a_module_that_nothing_loads_belongs_to_what_can_not_be_read() {
    let shop = "local Shop = {}\nfunction Shop:Init()\n\tself:Watch(\"Money\")\n\tself:Tel(1)\nend\nfunction Shop:Tell() end\nreturn Shop";
    let found = |main: &str, has_unseen| {
        let runs = |class| Runs { has_unseen, ..Runs::new(class, None, None, Some("ServerScriptService")) };
        let script =
            |name, path, class, source| Script { name: Some(name), path: Some(path), source, runs: runs(class) };
        let all = [
            script("Main", "ServerScriptService.Main", "Script", main),
            script("Shop", "ServerScriptService.Shop", "ModuleScript", shop),
        ];
        check(&all, &[]).iter().map(|one| one.place.line).collect::<Vec<_>>()
    };
    assert_eq!(found("print(1)", false), [3, 4]);
    assert_eq!(found("print(1)", true), [4], "nearly the name of a function that it has");
    assert_eq!(found("require(script.Parent.Shop):Init()", true), [3, 4]);
    assert_eq!(found("for _, one in script.Parent:GetChildren() do require(one):Init() end", true), [3, 4]);
}

/// Tests that are run on a computer lie next to the modules of a game.
#[test]
fn a_module_for_the_lua_of_a_computer() {
    let source = "package.path = \"./?.lua;\" .. package.path\nlocal shop = require(\"shop\")\nif not shop.works() then\n\tos.exit(1)\nend\nprint(shp.name)";
    let found = |class: &'static str, enabled: Option<bool>, main: &str| {
        let runs = |class, enabled| Runs::new(class, None, enabled, Some("ServerScriptService"));
        let script = |name, path, runs, source| Script { name: Some(name), path: Some(path), source, runs };
        let all = [
            script("Main", "ServerScriptService.Main", runs("Script", None), main),
            script("Test", "ServerScriptService.Test", runs(class, enabled), source),
        ];
        let found = check(&all, &[]);
        found.iter().filter(|one| one.place.script == 1).map(|one| one.place.line).collect::<Vec<_>>()
    };
    assert!(found("ModuleScript", None, "print(1)").is_empty());
    assert_eq!(found("Script", None, "print(1)"), [1, 4, 6]);
    assert_eq!(found("ModuleScript", None, "require(script.Parent.Test)"), [1, 4, 6]);
    // A script that is switched off never runs in the game either.
    assert_eq!(found("Script", Some(false), "print(1)"), [0; 0]);
}
