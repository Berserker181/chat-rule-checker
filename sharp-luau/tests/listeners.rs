//! Which remotes a listener can hear when its script doesn't say their names. It is quiet about these, and about no others.

use sharp_luau::game::{check, Script};

const CLIENT: &str = "local RS = game:GetService('ReplicatedStorage')\nlocal Shop = RS:WaitForChild('Shop')\nShop.Buy:FireServer(1)\nRS.Pets.Feed:FireServer(1)";

/// The lines of the client that send something that nobody hears.
fn unheard(client: &str, server: &str) -> Vec<u32> {
    let script = |path: &'static str, source| Script {
        name: path.rsplit('.').next(),
        path: Some(path),
        source,
        ..Script::default()
    };
    let scripts =
        [script("StarterPlayer.StarterPlayerScripts.Client", client), script("ServerScriptService.Server", server)];
    let all = check(&scripts, &[]);
    all.iter().filter(|found| found.rule.name == "unheard-remote").map(|found| found.place.line).collect()
}

fn listens(remote: &str) -> String {
    format!("local RS = game:GetService('ReplicatedStorage')\n{remote}\nremote.OnServerEvent:Connect(function(player, value)\n\tprint(value)\nend)")
}

#[test]
fn without_a_listener_both_are_unheard() {
    assert_eq!(unheard(CLIENT, "print('hello')"), [3, 4]);
}

#[test]
fn a_loop_over_a_folder_hears_what_is_in_it() {
    let each = |all: &str| {
        format!("local RS = game:GetService('ReplicatedStorage')\nlocal folder = RS.Shop\nfor _, remote in {all} do\n\tremote.OnServerEvent:Connect(print)\nend")
    };
    for all in [
        "RS.Shop:GetChildren()",
        "pairs(RS.Shop:GetChildren())",
        "ipairs(folder:GetDescendants())",
        "RS:WaitForChild('Shop'):GetChildren()",
    ] {
        assert_eq!(unheard(CLIENT, &each(all)), [4], "{all}");
    }
    // All of them are in there.
    assert!(unheard(CLIENT, &each("RS:GetDescendants()")).is_empty());
    // Nobody knows where these are.
    for all in ["CollectionService:GetTagged('Remote')", "pairs(remotes)", "find():GetChildren()"] {
        assert!(unheard(CLIENT, &each(all)).is_empty(), "{all}");
    }
}

#[test]
fn a_name_that_is_worked_out_can_only_be_in_its_folder() {
    for remote in [
        "RS.Shop[script.Kind.Value]",
        "RS.Shop:WaitForChild(script.Kind.Value)",
        "RS.Shop:FindFirstChild(tostring(kind))",
    ] {
        assert_eq!(unheard(CLIENT, &listens(&format!("local remote = {remote}"))), [4], "{remote}");
    }
    assert!(unheard(CLIENT, &listens("local remote = getRemote(kind)")).is_empty());
}

#[test]
fn a_script_inside_a_remote_hears_it() {
    let unheard = |inside: &str| {
        let script = |path: &'static str, source| Script {
            name: path.rsplit('.').next(),
            path: Some(path),
            source,
            ..Script::default()
        };
        let all = [
            script("StarterPlayer.StarterPlayerScripts.Client", CLIENT),
            script("ReplicatedStorage.Shop.Buy.Server", inside),
        ];
        let found = check(&all, &[]);
        found.iter().filter(|one| one.rule.name == "unheard-remote").map(|one| one.place.line).collect::<Vec<_>>()
    };
    assert_eq!(unheard("script.Parent.OnServerEvent:Connect(print)"), [4]);
    assert_eq!(unheard("script.Parent.OnServerEvent:connect(function(player, value)\n\tprint(value)\nend)"), [4]);
    assert_eq!(unheard("local remote = script.Parent\nremote.OnServerEvent:Connect(print)"), [4]);
    // This is about the thing around it.
    assert_eq!(unheard("script.Parent.Parent.OnServerEvent:Connect(print)"), [3, 4]);
    assert_eq!(unheard("print(script.Parent)"), [3, 4]);
}

#[test]
fn a_remote_that_the_script_makes_has_the_name_that_it_gets() {
    let made = "local remote = Instance.new('RemoteEvent')";
    assert_eq!(unheard(CLIENT, &listens(made)), [3, 4]);
    assert_eq!(unheard(CLIENT, &listens(&format!("{made}\nremote.Name = 'Other'"))), [3, 4]);
    assert_eq!(unheard(CLIENT, &listens(&format!("{made}\nremote.Name = 'Buy'"))), [4]);
    assert!(unheard(CLIENT, &listens(&format!("{made}\nremote.Name = script.Kind.Value"))).is_empty());
    // It is there already, or it is made.
    let either = "local remote = RS.Shop:FindFirstChild(script.Kind.Value)\nif not remote then\n\tremote = Instance.new('RemoteEvent')\nend";
    assert_eq!(unheard(CLIENT, &listens(either)), [4]);
}

#[test]
fn a_helper_hears_what_it_is_given() {
    let helper = "local RS = game:GetService('ReplicatedStorage')\nlocal function listen(remote, work)\n\tremote.OnServerEvent:Connect(work)\nend\n";
    assert_eq!(unheard(CLIENT, &format!("{helper}listen(RS.Shop.Buy, print)")), [4]);
    assert_eq!(
        unheard(CLIENT, &format!("{helper}for _, one in RS.Pets:GetChildren() do\n\tlisten(one, print)\nend")),
        [3]
    );
    // Anybody can call it with anything.
    assert!(unheard(CLIENT, &format!("{helper}return listen")).is_empty());
    assert!(unheard(
        CLIENT,
        "local M = {}\nfunction M.listen(remote)\n\tremote.OnServerEvent:Connect(print)\nend\nreturn M"
    )
    .is_empty());
}

#[test]
fn a_message_from_an_unknown_place_can_be_heard_by_any_loop() {
    let client = "local folder = script.Folder.Value\nfolder.Feed:FireServer(1)";
    assert_eq!(unheard(client, "print('hello')"), [2]);
    let server =
        "for _, remote in game.ReplicatedStorage.Shop:GetChildren() do\n\tremote.OnServerEvent:Connect(print)\nend";
    assert!(unheard(client, server).is_empty());
}

#[test]
fn a_way_that_is_one_text_ends_at_the_remote() {
    let client = "local Find = require(game:GetService('ReplicatedStorage').Find)\nlocal buy = Find:GetResource('Shop.Buy')\nbuy:FireServer(1)\nFind.get('Pets.Feed'):FireServer(1)";
    assert_eq!(unheard(client, "print('hello')"), [3, 4]);
    let made = "local remote = Instance.new('RemoteEvent')\nremote.Name = 'Buy'";
    assert_eq!(unheard(client, &listens(made)), [4]);
    assert_eq!(unheard(client, &listens("local remote = RS.Shop.Buy")), [4]);
    // The whole text can be a name as well.
    assert_eq!(unheard(client, &listens(&made.replace("Buy", "Shop.Buy"))), [4]);
    // The listener can say it in the same way.
    let found = "local Find = require(RS.Find)\nlocal remote = Find:GetResource('Shop.Buy')";
    assert_eq!(unheard(CLIENT, &listens(found)), [4]);
    assert_eq!(unheard(client, &listens(found)), [4]);
}

#[test]
fn a_remote_that_a_module_makes_and_gives_out_under_another_name() {
    let makes = "\
local folder = Instance.new('Folder')
local function remote(name)
	local made = Instance.new('RemoteEvent')
	made.Name = name
	made.Parent = folder
	return made
end
local Screens = { ask = remote('Ask') }
Screens.say = remote('Say')
return Screens";
    let hears = |field: &str| {
        format!("local Screens = require(script.Parent.Screens)\nScreens.{field}.OnServerEvent:Connect(print)")
    };
    let client = "\
local folder = game.ReplicatedStorage:WaitForChild('Link')
local ask, say = folder:WaitForChild('Ask'), folder:WaitForChild('Say')
ask:FireServer(1)
say:FireServer(1)";
    fn script<'a>(path: &'a str, source: &'a str) -> Script<'a> {
        Script { name: path.rsplit('.').next(), path: Some(path), source, ..Script::default() }
    }
    for (field, left) in [("ask", vec![4]), ("say", vec![3]), ("other", vec![3, 4])] {
        let hears = hears(field);
        let scripts = [
            script("StarterPlayer.StarterPlayerScripts.Client", client),
            script("ServerScriptService.Screens", makes),
            script("ServerScriptService.Requests", &hears),
        ];
        let all = check(&scripts, &[]);
        let lines = all.iter().filter(|found| found.rule.name == "unheard-remote").map(|found| found.place.line);
        assert_eq!(lines.collect::<Vec<_>>(), left, "{field}");
    }
}

#[test]
fn the_older_chat_of_roblox_listens_by_itself() {
    let client = "\
local events = game.ReplicatedStorage:WaitForChild('DefaultChatSystemChatEvents')
events.SayMessageRequest:FireServer('hello', 'All')
events.SayMessage:FireServer('hello', 'All')";
    assert_eq!(unheard(client, "print('hello')"), [3]);
}
