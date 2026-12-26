//! What a check can't look into, and that nothing else is called that.

use std::sync::Arc;

use sharp_luau::budget::Budget;
use sharp_luau::game::session::{Item, Session};
use sharp_luau::game::side::Runs;

fn item(number: usize, path: &str, source: &str) -> Item {
    let name = path.rsplit('.').next().unwrap_or(path);
    Item { number, name: name.into(), path: path.into(), source: source.into(), runs: Runs::default() }
}

/// The reasons and lines for the first script, next to these other ones.
fn gaps(source: &str, others: &[&str]) -> String {
    let mut items = vec![item(1, "ServerScriptService.Main", source)];
    items.extend(others.iter().enumerate().map(|(at, path)| item(at + 2, path, "return { open = function() end }")));
    let answer = Session::default().check(items, Vec::new(), Arc::new(Budget::default())).expect("an answer");
    let all = answer.gaps.iter().filter(|(script, ..)| *script == 1);
    all.map(|(_, line, kind)| format!("{}@{line}", kind.name())).collect::<Vec<_>>().join(" ")
}

#[test]
fn code_from_a_text_is_a_gap() {
    assert_eq!(gaps("print(1)\nloadstring(code)()", &[]), "text@2");
    assert_eq!(gaps("if loadstring then print(1) end\nlocal t = { loadstring = 1 }", &[]), "");
}

#[test]
fn what_comes_from_the_website_is_a_gap() {
    assert_eq!(gaps("require(1234567890)", &[]), "asset@1");
    assert_eq!(gaps("local id = 1234567890\nlocal m = require(id)", &[]), "asset@2");
    assert_eq!(gaps("game:GetService('InsertService'):LoadAsset(5)", &[]), "asset@1");
}

#[test]
fn a_module_that_is_there_is_no_gap() {
    let there = ["ReplicatedStorage.Shop", "ReplicatedStorage.All.Bank"];
    for source in [
        "require(game.ReplicatedStorage.Shop).open()",
        "local Shop = require(game:GetService('ReplicatedStorage'):WaitForChild('Shop'))",
        "local all = game.ReplicatedStorage.All\nlocal Bank = require(all.Bank)",
        "local module = game.ReplicatedStorage.Shop\nrequire(module)",
        "require(somewhere.Bank)",
    ] {
        assert_eq!(gaps(source, &there), "", "{source}");
    }
}

#[test]
fn a_module_that_nobody_can_find_is_a_gap() {
    assert_eq!(gaps("print(1)\nrequire(game.ReplicatedStorage.Shop)", &[]), "missing@2");
    assert_eq!(gaps("require(script.Parent.Shop)", &["ReplicatedStorage.Shop"]), "missing@1");
    assert_eq!(gaps("require(somewhere.Shop)", &["ReplicatedStorage.Shop", "ServerStorage.Shop"]), "several@1");
}

#[test]
fn a_module_that_is_picked_while_the_game_runs_is_a_gap() {
    let loops = "for _, module in script:GetChildren() do\n\trequire(module)\nend";
    assert_eq!(gaps(loops, &[]), "picked@2");
    assert_eq!(gaps("local function load(what)\n\treturn require(what)\nend", &[]), "picked@2");
    assert_eq!(gaps("require(script.Parent[name])", &[]), "picked@1");
    assert_eq!(gaps("local function find() end\nrequire(find(1))", &[]), "picked@2");
}

/// Another script can make a module findable, or take it away, without any change in the first one.
#[test]
fn gaps_follow_the_game() {
    let mut session = Session::default();
    let main = item(1, "ServerScriptService.Main", "require(game.ReplicatedStorage.Shop)");
    let shop = item(2, "ReplicatedStorage.Shop", "return {}");
    let mut count =
        |items: Vec<Item>| session.check(items, Vec::new(), Arc::new(Budget::default())).expect("an answer").gaps.len();
    assert_eq!(count(vec![main.clone()]), 1);
    assert_eq!(count(vec![main.clone(), shop.clone()]), 0);
    assert_eq!(count(vec![main, Item { path: "ReplicatedStorage.Old.Shop".into(), ..shop }]), 1);
}

/// It already says that nobody can read it.
#[test]
fn a_broken_script_has_no_gaps_of_its_own() {
    assert_eq!(gaps("loadstring(code)()\nif x then", &[]), "");
}
