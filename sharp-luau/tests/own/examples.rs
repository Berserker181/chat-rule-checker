//! The eight rules that people asked for, and what a rule must never do.

use super::game::{list, own, text, texts, Game, Thing};
use sharp_luau::json::Json;
use sharp_luau::own::settings::Settings;

const SERVICE: &str = "local S = {}\nfunction S.Init(self)\nend\nfunction S:Start(player)\nend\nreturn S";
const HALF: &str = "local S = {}\nfunction S.Init()\nend\nreturn S";
const CLEVER: &str = "return setmetatable({}, { __index = function() end })";
const PLACE: &str = "ServerScriptService.Services";

fn module<'a>(place: &'a str, source: &'a str) -> Thing<'a> {
    (place, "ModuleScript", Some(source), "")
}

#[test]
fn modules_in_a_folder_give_certain_fields() {
    let game = Game::new(&[
        module("ServerScriptService.Services.Shop", SERVICE),
        module("ServerScriptService.Services.Half", HALF),
        module("ServerScriptService.Services.Clever", CLEVER),
        module("ServerScriptService.Other", HALF),
    ]);
    let rule = r#"{"name": "start", "where": {"in": "ServerScriptService.Services", "class": "ModuleScript"}, "must": {"exports": "Start"}}"#;
    let (found, notes) = game.rule(rule);
    assert_eq!(found, [format!("{PLACE}.Half:1")]);
    assert_eq!(notes, ["For 1 thing nobody can tell whether your rule \"Your rule start\" is kept."]);
}

#[test]
fn services_have_init_and_start() {
    let game = Game::new(&[
        module("ServerScriptService.ShopService", SERVICE),
        module("ServerScriptService.HalfService", HALF),
        module("ServerScriptService.Shop", HALF),
        // Only another name for one that is good.
        module("ServerScriptService.LinkService", "return require(script.Parent.ShopService)"),
        // Another script puts it in.
        module("ServerScriptService.LateService", HALF),
        (
            "ServerScriptService.Main",
            "Script",
            Some("local L = require(script.Parent.LateService)\nfunction L.Start() end\nL.Start()"),
            "",
        ),
    ]);
    let rule = r#"{
        "name": "services", "title": "A service needs Init and Start", "why": "The loader calls both.", "todo": "Add it.",
        "where": {"all": [{"runs": "module"}, {"name": "*Service"}]},
        "must": {"exports": ["Init", "Start"]}
    }"#;
    let answer = game.with(&format!("{{\"own\": [{rule}]}}"));
    assert_eq!(own(&answer), ["ServerScriptService.HalfService:1"]);
    let finding = list(&answer, "findings").iter().find(|one| text(one, "rule") == "own-services").expect("one");
    for (name, wanted) in [
        ("title", "A service needs Init and Start"),
        ("why", "The loader calls both."),
        ("todo", "Add it."),
        // It is about the whole script, and not about its first line.
        ("code", ""),
        ("note", "This isn't so here: the module gives \"Start\"."),
    ] {
        assert_eq!(text(finding, name), wanted);
    }
    // Nothing can be changed by itself, and "/fix" can't be asked about it.
    assert!(finding.get("edits").is_none() && finding.get("id").is_none());
}

#[test]
fn configs_have_their_properties() {
    let good = "return { Speed = 16, Name = \"Sword\", Stats = { Damage = 5 }, Color = Color3.new() }";
    let game = Game::new(&[
        module("ReplicatedStorage.Config.Sword", good),
        module(
            "ReplicatedStorage.Config.Bow",
            "return {\n\tSpeed = \"fast\",\n\tName = \"Bow\",\n\tStats = { Damage = 5 },\n}",
        ),
        module("ReplicatedStorage.Config.Cup", "return {\n\tSpeed = 1,\n\tName = \"Cup\",\n\tStats = {},\n}"),
    ]);
    let rule = r#"{"name": "config", "where": {"in": "ReplicatedStorage.Config"}, "must": {"exports": [
        {"name": "Speed", "is": "number"}, {"name": "Name", "is": "text"}, {"name": "Stats.Damage", "is": "number"}
    ]}}"#;
    let (found, notes) = game.rule(rule);
    assert_eq!(found, ["ReplicatedStorage.Config.Bow:2", "ReplicatedStorage.Config.Cup:1"]);
    assert_eq!(notes, [""; 0]);
}

#[test]
fn gui_objects_follow_their_names() {
    let gui = |name, class| -> Thing { (name, class, None, "") };
    let game = Game::new(&[
        gui("StarterGui.Shop", "ScreenGui"),
        gui("StarterGui.Shop.BuyButton", "TextButton"),
        gui("StarterGui.Shop.buy", "TextButton"),
        gui("StarterGui.Shop.sellButton", "ImageButton"),
        gui("StarterGui.Shop.Title", "TextLabel"),
    ]);
    let rule = r#"{"name": "buttons", "where": {"isA": "GuiButton", "in": "StarterGui"}, "must": {"name": "*Button", "style": "PascalCase"}}"#;
    let answer = game.with(&format!("{{\"own\": [{rule}]}}"));
    assert_eq!(own(&answer), ["StarterGui.Shop.buy", "StarterGui.Shop.sellButton"]);
    // The plugin has to know which thing it is, and that it should look at everything there.
    let thing = list(&answer, "findings")[0].get("thing").and_then(Json::index);
    assert_eq!(thing, Some(game.ids["StarterGui.Shop.buy"]));
    assert_eq!(texts(&answer, "own", "places"), ["StarterGui"]);
}

#[test]
fn folders_have_only_approved_things() {
    let game = Game::new(&[
        ("Workspace.Map.Door", "Part", None, ""),
        ("Workspace.Map.Door.Hinge", "Part", None, ""),
        ("Workspace.Map.Evil", "Script", Some("print(1)"), ""),
        ("Workspace.Main", "Script", Some("print(1)"), ""),
    ]);
    let rule = r#"{"name": "map", "where": {"in": "Workspace.Map"}, "must": {"isA": ["BasePart", "Folder"]}}"#;
    assert_eq!(game.rule(rule).0, ["Workspace.Map.Evil:1"]);
    let rule = r#"{"name": "map", "where": {"parent": {"path": "Workspace.Map"}}, "must": {"not": {"class": "Part"}}}"#;
    assert_eq!(game.rule(rule).0, ["Workspace.Map.Door"]);
}

#[test]
fn modules_are_only_used_by_approved_ones() {
    let game = Game::new(&[
        module("ServerStorage.Data.Store", "return {}"),
        module(
            "ServerScriptService.Core.Saver",
            "local a = 1\nlocal Store = require(game.ServerStorage.Data.Store)\nreturn {}",
        ),
        (
            "ServerScriptService.Shop",
            "Script",
            Some("local a = 1\nlocal b = 2\nlocal Store = require(game.ServerStorage.Data.Store)"),
            "",
        ),
        ("ServerScriptService.Else", "Script", Some("print(1)"), ""),
    ]);
    let rule = r#"{"name": "layers", "where": {"requires": {"in": "ServerStorage.Data"}}, "must": {"in": "ServerScriptService.Core"}}"#;
    assert_eq!(game.rule(rule).0, ["ServerScriptService.Shop:3"]);
    // The same from the other side.
    let rule = r#"{"name": "layers", "where": {"in": "ServerStorage.Data"}, "must": {"not": {"requiredBy": {"not": {"in": "ServerScriptService.Core"}}}}}"#;
    assert_eq!(game.rule(rule).0, ["ServerStorage.Data.Store:1"]);
}

#[test]
fn objects_have_their_attributes() {
    let game = Game::new(&[
        ("Workspace.Shops.A", "Model", None, r#"{"attributes": {"Price": 5, "Open": true}, "tags": ["Shop"]}"#),
        ("Workspace.Shops.B", "Model", None, r#"{"attributes": {"Open": false}, "tags": ["Shop"]}"#),
        ("Workspace.Shops.C", "Model", None, ""),
    ]);
    let price = r#"{"name": "price", "where": {"tag": "Shop"}, "must": {"attribute": "Price"}}"#;
    assert_eq!(game.rule(price).0, ["Workspace.Shops.B"]);
    let open = r#"{"name": "open", "where": {"tag": "Shop"}, "must": {"attribute": {"name": "Open", "is": true}}}"#;
    assert_eq!(game.rule(open).0, ["Workspace.Shops.B"]);
}

#[test]
fn functions_keep_their_contracts() {
    let source = "local C = {}\nfunction C.OnJoin(player)\nend\nfunction C.OnLeave(player, why)\nend\nfunction C.OnAny(...)\nend\nC.OnTick = 5\nreturn C";
    let game = Game::new(&[
        module("ServerStorage.C", source),
        module("ServerStorage.D", "local D = {}\nfunction D.OnJoin(player)\nend\nreturn D"),
    ]);
    let every = |more: &str| {
        format!(
            r#"{{"name": "on", "where": {{"in": "ServerStorage"}}, "must": {{"everyExport": {{"name": "On*", {more}}}}}}}"#
        )
    };
    assert_eq!(game.rule(&every(r#""is": "function""#)).0, ["ServerStorage.C:8"]);
    assert_eq!(game.rule(&every(r#""params": {"most": 1}"#)).0, ["ServerStorage.C:4"]);
    let one =
        r#"{"name": "on", "where": {"in": "ServerStorage"}, "must": {"exports": {"name": "OnJoin", "params": 2}}}"#;
    assert_eq!(game.rule(one).0, ["ServerStorage.C:2", "ServerStorage.D:2"]);
}

#[test]
fn what_is_right_in_something_needs_a_whole_look() {
    let mut game = Game::new(&[
        ("Workspace.Shops.A", "Model", None, ""),
        ("Workspace.Shops.A.Sign", "Part", None, ""),
        ("Workspace.Shops.B", "Model", None, ""),
    ]);
    let rule = r#"{"name": "sign", "where": {"in": "Workspace.Shops", "class": "Model"}, "must": {"child": {"name": "Sign"}}}"#;
    let (found, notes) = game.rule(rule);
    assert_eq!((found.len(), notes.len()), (0, 1), "nobody said that this is all");
    game.complete = vec!["Workspace.Shops".into()];
    assert_eq!(game.rule(rule).0, ["Workspace.Shops.B"]);
}

#[test]
fn a_cut_off_way_to_a_module_is_no_proof() {
    let game = Game::new(&[
        module("ServerStorage.A", "return {}"),
        ("ServerScriptService.Main", "Script", Some("require(script[tostring(math.random())])"), ""),
    ]);
    let rule = r#"{"name": "used", "where": {"in": "ServerStorage"}, "must": {"requiredBy": {"runs": "server"}}}"#;
    let (found, notes) = game.rule(rule);
    assert_eq!((found.len(), notes.len()), (0, 1), "{found:?} {notes:?}");
}

#[test]
fn rules_against_each_other_are_both_told() {
    let game = Game::new(&[("Workspace.A", "Part", None, "")]);
    let rules = r#"{"own": [
        {"name": "one", "where": {"class": "Part"}, "must": {"name": "B"}},
        {"name": "other", "where": {"class": "Part"}, "must": {"name": "C"}}
    ]}"#;
    assert_eq!(own(&game.with(rules)), ["Workspace.A", "Workspace.A"]);
}

#[test]
fn a_rule_about_everything_ends() {
    let places: Vec<String> = (0..2000).map(|number| format!("Workspace.P{number}")).collect();
    let things: Vec<Thing> = places.iter().map(|place| (place.as_str(), "Part", None, "")).collect();
    let game = Game::new(&things);
    let (found, notes) = game.rule(r#"{"name": "all", "where": {"name": "*"}, "must": {"name": "Never"}}"#);
    assert_eq!(
        (found.len(), notes),
        (200, vec!["Your rule \"Your rule all\" isn't kept by 1801 things more.".to_owned()])
    );
}

#[test]
fn too_much_work_is_stopped_and_named_and_the_others_go_on() {
    let places: Vec<String> = (0..3000).map(|number| format!("Workspace.{}{number}", "a".repeat(80))).collect();
    let things: Vec<Thing> = places.iter().map(|place| (place.as_str(), "Part", None, "")).collect();
    let game = Game::new(&things);
    let star = "*a".repeat(80);
    let names = vec![format!("\"{star}b\""); 50].join(",");
    let rules = format!(
        r#"{{"own": [{{"name": "slow", "where": {{"name": [{names}]}}, "must": {{"class": "Model"}}}},
        {{"name": "quick", "where": {{"path": "Workspace.{}7"}}, "must": {{"class": "Model"}}}}]}}"#,
        "a".repeat(80)
    );
    let answer = game.with(&rules);
    assert_eq!(own(&answer).len(), 1);
    let notes = texts(&answer, "own", "notes");
    assert_eq!(
        notes,
        ["Your rule \"Your rule slow\" takes too long in this game, so it was stopped and found nothing."]
    );
}

#[test]
fn a_thousand_rules_have_a_limit_together() {
    let places: Vec<String> = (0..5000).map(|number| format!("Workspace.{}{number}", "a".repeat(80))).collect();
    let things: Vec<Thing> = places.iter().map(|place| (place.as_str(), "Part", None, "")).collect();
    let game = Game::new(&things);
    let rule = |number| {
        format!(r#"{{"name": "r{number}", "where": {{"name": "*aaaaab{number}"}}, "must": {{"class": "Model"}}}}"#)
    };
    let rules: Vec<String> = (0..1000).map(rule).collect();
    let started = std::time::Instant::now();
    let answer = game.with(&format!("{{\"own\": [{}]}}", rules.join(",")));
    // Far more than it takes, but a computer can be busy.
    assert!(started.elapsed().as_secs() < 60);
    let notes = texts(&answer, "own", "notes");
    assert!(notes.iter().all(|note| note.contains("takes too long")), "{notes:?}");
    assert!((1..1000).contains(&notes.len()), "some fit, and all others are named: {}", notes.len());
}

#[test]
fn the_page_about_rules_is_right() {
    let page = include_str!("../../../docs/rules.md");
    let blocks: Vec<&str> =
        page.split("```json\n").skip(1).filter_map(|rest| Some(rest.split_once("```")?.0)).collect();
    let (whole, rules): (Vec<&str>, Vec<&str>) = blocks.into_iter().partition(|one| one.contains("chatRuleChecker"));
    assert_eq!((whole.len(), rules.len()), (3, 8));
    let all = format!("{{\"chatRuleChecker\": 2, \"game\": {{\"own\": [{}]}}}}", rules.join(","));
    for text in whole.into_iter().chain([all.as_str()]) {
        if let Err(problems) = Settings::read(text) {
            panic!("{problems:?}\n{text}");
        }
    }
}
