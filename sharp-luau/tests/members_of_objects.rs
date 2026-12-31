//! What is asked of an object of Roblox that its class doesn't have.

use sharp_luau::game::side::Runs;
use sharp_luau::game::{check, Script};

fn errors(source: &str) -> Vec<(u32, String)> {
    let lines = |at: u32| source[..at as usize].matches('\n').count() as u32 + 1;
    sharp_luau::lint::check_errors(source.as_bytes())
        .into_iter()
        .map(|found| (lines(found.span.start), found.message))
        .collect()
}

fn is_wrong(source: &str, line: u32, message: &str) {
    assert_eq!(errors(source), [(line, message.to_owned())], "{source}");
}

fn is_right(source: &str) {
    assert_eq!(errors(source), [], "{source}");
}

#[test]
fn a_misspelled_event() {
    // It would be a child with that name, and no object of Roblox has a function "Connect".
    is_wrong(
        "local remote = Instance.new(\"RemoteEvent\")\nremote.OnClientEvents:Connect(print)",
        2,
        "RemoteEvent has no 'OnClientEvents', and a child has no function 'Connect'; did you mean 'OnClientEvent'?",
    );
    is_wrong(
        "local Players = game:GetService(\"Players\")\nPlayers.PlayerJoined:Connect(print)",
        2,
        "Players has no 'PlayerJoined', and a child has no function 'Connect'",
    );
    is_wrong(
        "game:GetService(\"RunService\").HeartBeats:Wait()",
        1,
        "RunService has no 'HeartBeats', and a child has no function 'Wait'; did you mean 'Heartbeat'?",
    );
}

#[test]
fn an_event_of_another_class() {
    is_wrong(
        "local storage = game:GetService(\"ReplicatedStorage\")\nstorage.Heartbeat:Connect(print)",
        2,
        "ReplicatedStorage has no 'Heartbeat', and a child has no function 'Connect'",
    );
    // An old name of an event, which still works, on an object that the script names otherwise.
    is_right("local storage = game:GetService(\"ReplicatedStorage\")\nstorage.onServerEvent:Connect(print)");
}

#[test]
fn a_module_that_nobody_loaded() {
    is_wrong(
        "local storage = game:GetService(\"ReplicatedStorage\")\nstorage.Shop:OpenWindow()",
        2,
        "ReplicatedStorage has no 'Shop', and a child has no function 'OpenWindow'",
    );
}

#[test]
fn a_child_or_a_member_of_a_more_specific_class() {
    is_right(
        "local storage = game:GetService(\"ReplicatedStorage\")\nstorage.Shop:FireServer(1)\nstorage.Door:Destroy()",
    );
    // The parent can be a button.
    is_right("script.Parent.Activated:Connect(print)");
    is_right("local Players = game:GetService(\"Players\")\nPlayers.PlayerAdded:Connect(print)");
    // Whoever made this knows what it is.
    is_right("local game = require(script.Game)\ngame.Started:Connect(print)");
    // Some names from the first years still work.
    is_right("local function on(player: Player)\n\tplayer.characterAdded:Connect(print)\nend\nreturn on");
    is_right("local function on(button)\n\tbutton.Clicked:Connect(print)\nend\nreturn on");
}

#[test]
fn a_property_that_no_object_has() {
    is_wrong(
        "local input = game:GetService(\"UserInputService\")\ninput:GetPropertyChangedSignal(\"CurrentInputType\"):Connect(print)",
        2,
        "UserInputService has no property 'CurrentInputType', so asking for its signal fails",
    );
    is_wrong(
        "local part = Instance.new(\"Part\")\npart:GetPropertyChangedSignal(\"Transparancy\"):Connect(print)",
        2,
        "Part has no property 'Transparancy', so asking for its signal fails; did you mean 'Transparency'?",
    );
    is_right("local part = Instance.new(\"Part\")\npart:GetPropertyChangedSignal(\"Transparency\"):Connect(print)");
    is_right("script.Parent:GetPropertyChangedSignal(\"Text\"):Connect(print)");
    is_right("local part = Instance.new(\"Part\")\npart:GetAttributeChangedSignal(\"Health\"):Connect(print)");
}

/// What Roblox's own list says is certain, and it knows the right name. That nothing in the game has such a function is
/// less.
#[test]
fn what_roblox_says_comes_first() {
    let source =
        "local Players = game:GetService(\"Players\")\nfor _, player in Players:GetPlayers() do\n\tplayer:Kik()\nend";
    let runs = Runs::new("Script", None, None, Some("ServerScriptService"));
    let script = Script { name: Some("Main"), path: Some("ServerScriptService.Main"), source, runs };
    let found = check(&[script], &[]);
    let told: Vec<_> = found.iter().map(|one| (one.rule.name, one.place.line)).collect();
    assert_eq!(told, [("failing-line", 3)]);
    assert!(found[0].note.as_ref().is_some_and(|note| note.contains("did you mean 'Kick'?")));
}
