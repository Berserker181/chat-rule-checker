//! A name with a wrong letter, next to the right one for the same thing: nothing in the game has the wrong one.

use sharp_luau::game::{check, Script};

/// The lines of the first script that stop with an error, and the names that were meant.
fn typos(all: &[&str]) -> Vec<(u32, String)> {
    let scripts: Vec<Script> = all.iter().map(|source| Script { source, ..Script::default() }).collect();
    let found = check(&scripts, &[]).into_iter().filter(|found| found.place.script == 0);
    found.map(|found| (found.place.line, found.todo.to_string())).filter(|(_, todo)| todo.contains("mean")).collect()
}

fn meant(line: u32, name: &str) -> Vec<(u32, String)> {
    vec![(line, format!("Did you mean \"{name}\"?"))]
}

/// Loads something that isn't in the game, so nobody knows the whole of it.
const LOADS: &str = "local Library = require(script.Parent.Packages.Library)\nLibrary.start()\n";

#[test]
fn one_wrong_letter_next_to_the_right_name() {
    let source = "return function(player)\n\treturn player.Character and player.Characer:FindFirstChild(\"Head\")\nend";
    assert_eq!(typos(&[&format!("{LOADS}{source}")]), meant(4, "Character"));
    let source = "return function(shop)\n\tshop.Settings.open = true\n\tprint(shop.Setitngs.open)\nend";
    let other = "return { Settings = {} }";
    assert_eq!(typos(&[&format!("{LOADS}{source}"), other]), meant(5, "Settings"));
}

#[test]
fn two_names_that_only_look_alike() {
    let is_right = |source: &str| assert_eq!(typos(&[&format!("{LOADS}{source}")]), [], "{source}");
    // It is there, or can be.
    is_right("return function(player)\n\tplayer.Characer = {}\n\tprint(player.Character, player.Characer.Head)\nend");
    is_right(
        "return function(player)\n\tplayer.name = \"Characer\"\n\tprint(player.Character, player.Characer.Head)\nend",
    );
    // Several of a kind.
    is_right("return function(gui)\n\tgui.Buttons = 1\n\tprint(gui.Buttons, gui.Button.Text)\nend");
    is_right("return function(gui)\n\tgui.ButtonA = 1\n\tprint(gui.ButtonA, gui.ButtonB.Text)\nend");
    is_right("return function(gui)\n\tgui.Counter1 = 1\n\tprint(gui.Counter1, gui.Counter2.Text)\nend");
    is_right("return function(door)\n\tdoor.InnerSide = 1\n\tprint(door.InnerSide, door.OuterSide.Size)\nend");
    // An object of Roblox, which has whatever name somebody gave it.
    is_right("return function(sounds)\n\tprint(sounds.Divergent)\n\treturn sounds.Divegent:Clone()\nend");
    // Nobody works with it.
    is_right("return function(player)\n\treturn player.Character, player.Characer\nend");
}
