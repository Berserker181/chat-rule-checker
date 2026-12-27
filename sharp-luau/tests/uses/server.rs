//! The same questions as the plugin asks them.

use sharp_luau::json::Json;

use crate::game::{list, text, Game, Thing};

const SHOP: &str = "local Shop = {}\nfunction Shop.buy(player, item)\n\treturn player, item\nend\nfunction Shop.sell()\n\treturn Shop.buy(1, 2)\nend\nreturn Shop\n";
const MAIN: &str = "local Shop = require(game.ReplicatedStorage.Items.Shop)\nShop.buy(1, 2)\nworkspace.Door:SetAttribute(\"Open\", true)\n_G.Coins = 1\n";
const OTHER: &str = "local Shop = require(script.Parent.Shop)\nreturn { go = function() return Shop.buy(1, 2) end }\n";

const GAME: [Thing; 5] = [
    ("ReplicatedStorage.Items.Shop", "ModuleScript", Some(SHOP), ""),
    ("ReplicatedStorage.Items.Other", "ModuleScript", Some(OTHER), ""),
    ("ServerScriptService.Main", "Script", Some(MAIN), ""),
    ("ServerScriptService.Behind", "Script", Some("require(game.ReplicatedStorage.Items.Other).go()\n"), ""),
    ("Workspace.Door", "Part", None, "{\"attributes\": {\"Open\": true}, \"tags\": [\"Door\"]}"),
];

fn game() -> Game {
    let game = Game::new(&GAME);
    game.check(None);
    game
}

fn json(text: &str) -> Json {
    Json::parse(text).unwrap_or_else(|why| panic!("{why}: {text}"))
}

/// `#place` in a text is the number of that thing.
fn ask(game: &Game, path: &str, name: &str, body: &str) -> Json {
    let mut body = body.to_owned();
    for (place, id) in &game.ids {
        body = body.replace(&format!("#{place}#"), &id.to_string());
    }
    game.ask(path, vec![(name, json(&body))])
}

fn places(answer: &Json, name: &str) -> Vec<String> {
    let line = |one: &Json| one.get("line").and_then(Json::index).map_or(String::new(), |line| format!(":{line}"));
    list(answer, name).iter().map(|one| format!("{}{}", text(one, "where"), line(one))).collect()
}

const BUY: &str = "{\"kind\": \"field\", \"script\": #ReplicatedStorage.Items.Shop#, \"path\": [\"buy\"]}";

#[test]
fn searching() {
    let game = game();
    let found = |words: &str| -> Vec<String> {
        let answer = game.ask("/find", vec![("text", words.into())]);
        assert_eq!(answer.get("more").and_then(Json::index), Some(0));
        list(&answer, "found")
            .iter()
            .map(|one| format!("{} {} {}", text(one, "kind"), text(one, "name"), text(one, "where")))
            .collect()
    };
    let scripts = ["Shop", "Other", "Main", "Behind"];
    let all = found("");
    assert_eq!(all.len(), scripts.len(), "{all:?}");
    assert_eq!(found("SHOP"), ["thing Shop ReplicatedStorage.Items.Shop"]);
    assert_eq!(found("bu"), ["field buy ReplicatedStorage.Items.Shop"]);
    assert_eq!(found("shop.buy"), ["field buy ReplicatedStorage.Items.Shop"]);
    assert_eq!(found("open"), ["attribute Open "]);
    assert_eq!(found("coin"), ["shared Coins "]);
    assert_eq!(found("door"), ["thing Door Workspace.Door", "tag Door "]);
    assert_eq!(found("nothing like it"), [""; 0]);
}

#[test]
fn what_is_around_a_script() {
    let game = game();
    let answer = ask(&game, "/around", "script", "#ReplicatedStorage.Items.Shop#");
    assert_eq!(places(&answer, "needs"), [""; 0]);
    assert_eq!(places(&answer, "neededBy"), ["ReplicatedStorage.Items.Other:1", "ServerScriptService.Main:1"]);
    let gives: Vec<&str> = list(&answer, "gives").iter().map(|one| text(one, "name")).collect();
    assert_eq!(gives, ["buy", "sell"]);
    let answer = ask(&game, "/around", "script", "#ServerScriptService.Behind#");
    assert_eq!(places(&answer, "needs"), ["ReplicatedStorage.Items.Other:1"]);
}

#[test]
fn where_something_is_used() {
    let game = game();
    let answer = ask(&game, "/uses", "about", BUY);
    assert_eq!(text(&answer, "name"), "Shop.buy");
    let all = [
        "ReplicatedStorage.Items.Shop:2",
        "ReplicatedStorage.Items.Shop:6",
        "ReplicatedStorage.Items.Other:2",
        "ServerScriptService.Main:2",
    ];
    let mut found = places(&answer, "places");
    found.sort();
    let mut sorted = all.map(String::from);
    sorted.sort();
    assert_eq!(found, sorted);
    // The same thing, from a place in the text.
    let here = "{\"kind\": \"at\", \"script\": #ServerScriptService.Main#, \"line\": 2, \"column\": 7}";
    let again = ask(&game, "/uses", "about", here);
    assert_eq!(again.to_string(), answer.to_string());
    // What an answer calls it can be asked again.
    let about = again.get("about").expect("it").to_string();
    assert_eq!(ask(&game, "/uses", "about", &about).to_string(), answer.to_string());
    let at = |line: usize, column: usize| {
        let answer = ask(
            &game,
            "/uses",
            "about",
            &format!(
                "{{\"kind\": \"at\", \"script\": #ServerScriptService.Main#, \"line\": {line}, \"column\": {column}}}"
            ),
        );
        (text(answer.get("about").expect("it"), "kind").to_owned(), text(&answer, "name").to_owned())
    };
    let is = |kind: &str, name: &str| (kind.to_owned(), name.to_owned());
    assert_eq!(at(2, 1), is("at", "Shop"));
    assert_eq!(at(1, 52), is("thing", "ReplicatedStorage.Items.Shop"));
    assert_eq!(at(1, 45), is("thing", "ReplicatedStorage.Items"));
    assert_eq!(at(3, 12), is("thing", "Workspace.Door"));
    assert_eq!(at(3, 31), is("attribute", "Open"));
    assert_eq!(at(4, 5), is("shared", "_G.Coins"));
}

#[test]
fn what_a_change_would_do() {
    let game = game();
    let change = |change: &str| ask(&game, "/impact", "change", change);
    let shop = "{\"kind\": \"thing\", \"id\": #ReplicatedStorage.Items.Shop#}";
    let answer = change(&format!("{{\"kind\": \"rename\", \"about\": {shop}, \"to\": \"Store\"}}"));
    assert_eq!(places(&answer, "hits"), ["ReplicatedStorage.Items.Other:1", "ServerScriptService.Main:1"]);
    assert_eq!(places(&answer, "behind"), ["ServerScriptService.Behind"]);
    assert!(list(answer.get("effect").expect("it was tried"), "new").is_empty(), "{answer}");
    let folder = "{\"kind\": \"thing\", \"id\": #ReplicatedStorage.Items#}";
    let answer = change(&format!("{{\"kind\": \"move\", \"about\": {folder}, \"into\": [\"ServerStorage\"]}}"));
    assert_eq!(places(&answer, "hits"), ["ServerScriptService.Main:1", "ServerScriptService.Behind:1"]);
    assert_eq!(list(&answer, "inside").len(), 2);
    let answer = change(&format!("{{\"kind\": \"delete\", \"about\": {shop}}}"));
    assert_eq!(places(&answer, "hits"), ["ReplicatedStorage.Items.Other:1", "ServerScriptService.Main:1"]);
    let answer = change(&format!("{{\"kind\": \"parameters\", \"about\": {BUY}, \"parameters\": [\"player\"]}}"));
    assert_eq!(answer.get("counts").and_then(|counts| counts.get("fails")).and_then(Json::index), Some(3));
    let answer = change(&format!("{{\"kind\": \"remove\", \"about\": {BUY}}}"));
    assert_eq!(list(&answer, "hits").len(), 3);
    assert!(!list(answer.get("effect").expect("it was tried"), "new").is_empty(), "{answer}");
    let answer = change(&format!("{{\"kind\": \"value\", \"about\": {BUY}}}"));
    assert_eq!(list(&answer, "hits").len(), 3);
    let answer = change("{\"kind\": \"gives\", \"script\": #ReplicatedStorage.Items.Shop#, \"is\": \"function\"}");
    assert_eq!(list(&answer, "hits").len(), 2, "{answer}");
    let answer = change("{\"kind\": \"rename\", \"about\": {\"kind\": \"attribute\", \"name\": \"Open\"}}");
    assert_eq!(places(&answer, "hits"), ["ServerScriptService.Main:3"]);
    let answer = change("{\"kind\": \"side\", \"script\": #ServerScriptService.Main#, \"side\": \"client\"}");
    assert_eq!(list(&answer, "hits").len(), 0);
    // Nothing of it stays.
    let work = game.check(None);
    assert_eq!(work.get("work").and_then(|work| work.get("changed")).and_then(Json::index), Some(0));
}

#[test]
fn another_name() {
    let game = game();
    let rename = |about: &str, to: &str| {
        let mut about = about.to_owned();
        for (place, id) in &game.ids {
            about = about.replace(&format!("#{place}#"), &id.to_string());
        }
        game.ask("/rename", vec![("about", json(&about)), ("to", to.into())])
    };
    let edits = |answer: &Json| -> usize {
        assert_eq!(text(answer, "why"), "", "{answer}");
        list(answer, "edits").iter().map(|one| list(one, "edits").len()).sum()
    };
    assert_eq!(edits(&rename(BUY, "purchase")), 4);
    assert!(text(&rename(BUY, "sell"), "why").contains("already"));
    let shop = "{\"kind\": \"thing\", \"id\": #ReplicatedStorage.Items.Shop#}";
    assert_eq!(edits(&rename(shop, "Store")), 2);
    assert!(text(&rename(shop, "Other"), "why").contains("already"));
    let folder = "{\"kind\": \"thing\", \"id\": #ReplicatedStorage.Items#}";
    assert_eq!(edits(&rename(folder, "Things")), 2);
    let here = "{\"kind\": \"at\", \"script\": #ServerScriptService.Main#, \"line\": 2, \"column\": 1}";
    assert_eq!(edits(&rename(here, "Store")), 2);
}

#[test]
fn only_about_the_last_check() {
    let mut game = game();
    game.send(&[("ServerScriptService.New", "Script", Some("print(1)\n"), "")]);
    let answer =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| game.ask("/find", vec![("text", "a".into())])));
    assert!(answer.is_err());
    game.check(None);
    assert!(!list(&game.ask("/find", vec![("text", "New".into())]), "found").is_empty());
}

#[test]
fn what_could_be_tidied_up() {
    let mut game = game();
    game.send(&[
        ("ServerStorage.Old", "ModuleScript", Some("return 1"), ""),
        ("ServerStorage.Script", "Script", Some("print(\"Hello world!\")"), ""),
        ("Workspace.Script", "Script", Some("print(1)"), ""),
    ]);
    game.check(None);
    let answer = game.ask("/tidy", Vec::new());
    assert_eq!(places(&answer, "unused"), ["ServerStorage.Old"]);
    assert_eq!(places(&answer, "empty"), ["ServerStorage.Script"]);
    assert_eq!(places(&answer, "plain"), ["ServerStorage.Script", "Workspace.Script"]);
}
