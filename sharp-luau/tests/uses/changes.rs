//! What is said about a change, with a label at each line that fails or notices it.

use sharp_luau::game::side::Side;
use sharp_luau::uses::change::{Change, Kind, Outcome};

use crate::small::{names, Small};

/// Labels are `fails`, `other` for a place that only gets something else, and `unclear`.
fn holds(game: &str, change: impl FnOnce(&Small) -> Change) -> Outcome {
    let mut game = Small::new(game);
    let change = change(&game);
    let outcome = game.change(&change, None);
    let path = |script: usize| &game.items.iter().find(|item| item.number == script).expect("it").path;
    let mut found: Vec<String> = Vec::new();
    for hit in &outcome.hits {
        let word = if hit.fails { "fails" } else { "other" };
        found.push(format!("{}:{} {word}", path(hit.place.script), hit.place.line));
    }
    found.extend(outcome.unclear.iter().map(|place| format!("{}:{} unclear", path(place.script), place.line)));
    found.sort();
    assert_eq!(found, game.labels(), "{change:?}");
    // The game itself is as before.
    let again = game.session.check(game.items.clone(), Vec::new(), Default::default()).expect("it");
    assert_eq!(again.counts.changed, 0);
    outcome
}

const WAYS: &str = r#"
== ReplicatedStorage.Items.Shop
return {
	Other = script.Parent.Other,
}
== ReplicatedStorage.Items.Other
return require(script.Parent.Shop)$NAME
== ServerScriptService.Main (Script)
local Shop = require(game.ReplicatedStorage.Items.Shop)$BOTH
print(Shop)
local items = game.ReplicatedStorage.Items$FOLDER
require(items.Shop)$LATER
print(items.Other)
require("../ReplicatedStorage/Items/Shop")$BOTH
local function get(name)
	return require(items:FindFirstChild(name))$PICK
end
get("Shop")
"#;

/// `later` is behind a variable: it fails there too, because a module is loaded.
fn ways(name: &str, later: &str, folder: &str, both: &str, pick: &str) -> String {
    let label = |word: &str| if word.is_empty() { String::new() } else { format!(" --! {word}") };
    WAYS.replace("$NAME", &label(name))
        .replace("$LATER", &label(later))
        .replace("$FOLDER", &label(folder))
        .replace("$BOTH", &label(both))
        .replace("$PICK", &label(pick))
}

#[test]
fn a_new_name_for_a_module() {
    let outcome = holds(&ways("fails", "fails", "", "fails", "unclear, unclear"), |game| Change::Move {
        thing: game.thing("ReplicatedStorage.Items.Shop"),
        to: names("ReplicatedStorage.Items.Store"),
    });
    assert_eq!(outcome.inside, [1]);
}

#[test]
fn a_new_place_for_a_folder() {
    // Everything in there still finds each other.
    let outcome = holds(&ways("", "fails", "fails", "fails", "unclear"), |game| Change::Move {
        thing: game.thing("ReplicatedStorage.Items"),
        to: names("ReplicatedStorage.Shared.Items"),
    });
    assert_eq!(outcome.inside, [1, 2]);
    assert!(outcome.stays >= 2, "{}", outcome.stays);
}

#[test]
fn a_thing_goes_away() {
    holds(&ways("fails", "fails", "", "fails", "unclear, unclear"), |game| {
        Change::Delete(game.thing("ReplicatedStorage.Items.Shop"))
    });
}

#[test]
fn other_parameters() {
    let game = r#"
== ReplicatedStorage.Shop
local Shop = {}
function Shop.buy(player, item)
	return player, item
end
return Shop
== ServerScriptService.Main (Script)
local Shop = require(game.ReplicatedStorage.Shop)
Shop.buy("One", "Sword") --! fails
Shop.buy("One", "Sword", 3)
Shop:buy("Sword") --! fails
Shop.buy(unpack({ "One" })) --! unclear
task.spawn(Shop.buy, "One", "Sword") --! unclear
== ServerScriptService.Behind (Script)
print(1)
"#;
    let outcome = holds(game, |game| Change::Parameters {
        script: game.number("ReplicatedStorage.Shop"),
        path: names("buy"),
        params: vec!["player".into(), "item".into(), "count".into()],
        is_method: false,
    });
    assert!(outcome.effect.is_some());
}

#[test]
fn a_function_that_is_gone() {
    let game = r#"
== ReplicatedStorage.Shop
local Shop = {}
function Shop.buy(player, item)
	return player, item
end
return Shop
== ServerScriptService.Main (Script)
local Shop = require(game.ReplicatedStorage.Shop)
Shop.buy("One", "Sword") --! fails
print(Shop.buy) --! fails
if Shop.buy then --! other
	print("there", Shop.buy()) --! other
end
local function safe()
	if not Shop.buy then --! other
		return
	end
	Shop.buy() --! other
end
safe()
Shop.buy() --! fails
== ReplicatedStorage.Uses
local Shop = require(script.Parent.Shop)
return function()
	return Shop.buy() --! fails
end
== ServerScriptService.Behind (Script)
require(game.ReplicatedStorage.Uses)()
"#;
    let outcome =
        holds(game, |game| Change::Remove { script: game.number("ReplicatedStorage.Shop"), path: names("buy") });
    assert_eq!(outcome.behind, [(4, 3)]);
    // The copy is checked like the game itself.
    let new = outcome.effect.expect("it can be tried").new;
    assert!(
        new.iter().any(|finding| finding.place.script == 2),
        "{:?}",
        new.iter().map(|one| one.rule.name).collect::<Vec<_>>()
    );
}

#[test]
fn another_value() {
    let game = r#"
== ReplicatedStorage.Config
return { Speed = 16, Jump = 50 }
== ServerScriptService.Main (Script)
local Config = require(game.ReplicatedStorage.Config)
print(Config.Speed) --! other
print(Config.Jump)
Config.Speed = 5 --! other
for name, value in Config do --! unclear
	print(name, value)
end
"#;
    holds(game, |game| Change::Value { script: game.number("ReplicatedStorage.Config"), path: names("Speed") });
    let game = "
== ServerScriptService.One (Script)
_G.Coins = 5 --! other
== ServerScriptService.Two (Script)
print(_G.Coins) --! other
";
    holds(game, |_| Change::Shared("Coins".into()));
}

#[test]
fn a_module_gives_something_else() {
    let game = r#"
== ReplicatedStorage.Shop
return { buy = print }
== ServerScriptService.Main (Script)
local Shop = require(game.ReplicatedStorage.Shop)
Shop.buy() --! fails
print(Shop.sell) --! fails
"#;
    holds(game, |game| Change::Gives { script: game.number("ReplicatedStorage.Shop"), kind: Kind::Function });
    let game = r#"
== ReplicatedStorage.Shop
return function() end
== ServerScriptService.Main (Script)
local shop = require(game.ReplicatedStorage.Shop)
shop() --! fails
"#;
    holds(game, |game| Change::Gives { script: game.number("ReplicatedStorage.Shop"), kind: Kind::Table });
}

#[test]
fn an_attribute_with_another_name() {
    let game = r#"
== ServerScriptService.Main (Script)
local door = workspace.Door
door:SetAttribute("Open", true) --! fails
print(door:GetAttribute("Open")) --! fails
print(door:GetAttribute("Closed"))
for name in door:GetAttributes() do --! unclear
	print(name)
end
"#;
    holds(game, |_| Change::Attribute { name: "Open".into(), of: None });
}

#[test]
fn a_script_on_the_other_side() {
    let game = r#"
== ReplicatedStorage.Data
local store = game:GetService("DataStoreService") --! fails
return store:GetDataStore("Coins") --! fails
== ServerScriptService.Main (Script)
local Data = require(game.ReplicatedStorage.Data)
game.ReplicatedStorage.Buy.OnServerEvent:Connect(print) --! fails
print(Data)
"#;
    holds(game, |game| Change::Side { script: game.number("ServerScriptService.Main"), side: Side::Client });
    let game = r#"
== StarterPlayer.StarterPlayerScripts.Main (LocalScript)
local player = game.Players.LocalPlayer --! fails
print(player)
game.ReplicatedStorage.Buy:FireServer() --! fails
"#;
    holds(game, |game| Change::Side {
        script: game.number("StarterPlayer.StarterPlayerScripts.Main"),
        side: Side::Server,
    });
}
