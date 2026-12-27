//! Descriptions of libraries: three written by us, for a signal, a promise and a component library.

use super::game::{list, own, text, texts, Game, Thing};
use sharp_luau::json::{map, Json};
use sharp_luau::own::settings::Settings;

/// All three are made in ways that the checker can't see through.
const HIDDEN: &str = "return setmetatable({}, { __index = function(_, name)\n\treturn getfenv()[name]\nend })";

const SIGNAL: &str = r#"{
    "module": "ReplicatedStorage.Packages.Signal",
    "types": [
        "type Connection = { Disconnect: (self: Connection) -> (), Connected: boolean }",
        "type Signal = {",
        "  Connect: (self: Signal, listener: (...any) -> ()) -> Connection,",
        "  Fire: (self: Signal, ...any) -> (),",
        "  Name: string?,",
        "}"
    ],
    "gives": "{ new: (name: string?) -> Signal, count: () -> number }",
    "changes": {"new": "nothing", "count": "nothing"}
}"#;
const PROMISE: &str = r#"{
    "module": "ReplicatedStorage.Packages.Promise",
    "types": "type Promise = {\n\tandThen: (self: Promise, good: (...any) -> ...any, bad: ((...any) -> ...any)?) -> Promise,\n\tawait: (self: Promise) -> (boolean, ...any),\n}",
    "gives": "{ resolve: (...any) -> Promise, delay: (seconds: number) -> Promise }",
    "changes": {"delay": "nothing"}
}"#;
const PARTS: &str = r#"{
    "module": "ReplicatedStorage.Packages.Parts",
    "types": ["type Element = { kind: string }"],
    "gives": "{ make: (kind: string, props: { [string]: any }?, children: { Element }?) -> Element, mount: (element: Element, to: Instance) -> () }",
    "changes": {"make": "nothing"}
}"#;

fn game(source: &str) -> Game {
    let module = |name| -> Thing { (name, "ModuleScript", Some(HIDDEN), "") };
    Game::new(&[
        module("ReplicatedStorage.Packages.Signal"),
        module("ReplicatedStorage.Packages.Promise"),
        module("ReplicatedStorage.Packages.Parts"),
        ("ServerScriptService.Main", "Script", Some(source), ""),
    ])
}

fn with(game: &Game, libraries: &str) -> Json {
    game.with(&format!("{{\"libraries\": [{libraries}]}}"))
}

fn told(source: &str) -> Vec<String> {
    let answer = with(&game(source), &[SIGNAL, PROMISE, PARTS].join(","));
    assert_eq!(texts(&answer, "own", "notes"), [""; 0]);
    let mine = list(&answer, "findings").iter().filter(|one| text(one, "label") == "Your rule");
    let mine: Vec<_> = mine.collect();
    // It is never more than a hint.
    assert!(mine.iter().all(|one| (text(one, "rule"), text(one, "sure")) == ("own-library", "look")));
    let line = |one: &&Json| one.get("line").and_then(Json::index).unwrap_or_default();
    mine.iter().map(|one| format!("{}: {}", line(one), text(one, "note"))).collect()
}

const START: &str = "local Packages = game.ReplicatedStorage.Packages\nlocal Signal = require(Packages.Signal)\nlocal Promise = require(Packages.Promise)\nlocal Parts = require(Packages.Parts)\n";

#[test]
fn right_use_is_quiet() {
    let source = format!(
        "{START}{}",
        "local joined = Signal.new(\"joined\")
local link = joined:Connect(function(player) print(player) end)
joined:Fire(1, 2)
if link.Connected then link:Disconnect() end
Promise.delay(3):andThen(print):andThen(print, warn)
local ok = Promise.resolve(1, 2):await()
Parts.mount(Parts.make(\"Frame\", nil, { Parts.make(\"TextLabel\", { Text = \"Hi\" }) }), workspace)
print(ok, Signal.count() + 1, #(joined.Name or \"\"))"
    );
    assert_eq!(told(&source), [""; 0]);
}

#[test]
fn wrong_use_is_told() {
    for (line, words) in [
        ("print(Signal.now())", "now"),
        ("print(Signal.new(5))", "string"),
        ("local s = Signal.new()\ns:Conect(print)", "Conect"),
        ("local s = Signal.new()\ns:Connect(5)", "function"),
        ("local s = Signal.new()\ns:Connect(print).Conected = true", "Conected"),
        ("print(Promise.delay(\"3\"))", "number"),
        ("Promise.delay(3):andThen(5)", "function"),
        ("Promise.delay(3):then_(print)", "then_"),
        ("print(#Promise.resolve(1).name)", "name"),
        ("print(Parts.make(5))", "string"),
        ("local one = Parts.make(\"Frame\")\nParts.mount(one)", "needs 2 values, but gets 1 value"),
        ("local s = Signal.new()\ns.Fire()", "needs 1 value, but gets 0 values"),
        ("local s = Signal.new()\ns:Connect()", "needs 1 value, but gets 0 values"),
        ("Signal.new(\"x\")", "result"),
        ("Parts.make(\"Frame\")", "result"),
    ] {
        let found = told(&format!("{START}{line}"));
        assert_eq!(found.len(), 1, "{line}: {found:?}");
        assert!(found[0].contains(words), "{line}: {found:?}");
    }
}

#[test]
fn nothing_of_it_reaches_the_interpreter() {
    let sources = [
        "local n = Signal.count()\nlocal t = { 1, 2, 3 }\nprint(t[n].x.y)",
        "if Signal.count() > 0 then local a = nil; print(a.b) end",
        "local s = Signal.new()\nlocal up = s.Name\nprint((\"a\"):rep(#up))",
    ];
    for source in sources {
        let game = game(&format!("{START}{source}"));
        let work = |answer: &Json| {
            let work = answer.get("work").expect("work").clone();
            ["workedOut", "foundErrors", "notRun"].map(|name| work.get(name).and_then(Json::index).expect("a count"))
        };
        let usual = game.check(None);
        let before = work(&usual);
        let answer = with(&game, &[SIGNAL, PROMISE, PARTS].join(","));
        // The first time everything is worked out, and with a description nothing is worked out again.
        assert_eq!(work(&answer)[0], 0, "{before:?}");
        let others = |answer: &Json| {
            list(answer, "findings")
                .iter()
                .filter(|one| text(one, "label") != "Your rule")
                .map(Json::to_string)
                .collect::<Vec<_>>()
        };
        assert_eq!(others(&usual), others(&answer));
        // Also when the descriptions are there from the start.
        let fresh = self::game(&format!("{START}{source}"));
        assert_eq!(work(&with(&fresh, SIGNAL)), before);
    }
}

#[test]
fn a_description_takes_away_a_false_alarm() {
    let store =
        "local Store = {}\nlocal names = { \"load\", \"save\" }\nfunction Store.new() return {} end\nreturn Store";
    let main = "local Store = require(game.ServerStorage.Store)\nStore.load()\nStore.lod()";
    let things: [Thing; 2] = [
        ("ServerStorage.Store", "ModuleScript", Some(store), ""),
        ("ServerScriptService.Main", "Script", Some(main), ""),
    ];
    let game = Game::new(&things);
    let missing =
        |answer: &Json| list(answer, "findings").iter().filter(|one| text(one, "rule") == "missing-function").count();
    assert_eq!(missing(&game.check(None)), 2);
    let library = r#"{"module": "ServerStorage.Store", "gives": "{ new: () -> any, load: () -> () }"}"#;
    let answer = with(&game, library);
    assert_eq!(missing(&answer), 1);
    // It says that the module isn't as described.
    assert_eq!(
        texts(&answer, "own", "notes"),
        ["Your description of ServerStorage.Store says that it gives \"load\", but its script doesn't."]
    );
}

#[test]
fn a_library_that_is_not_in_the_game() {
    let source = "local Signal = require(game.ReplicatedStorage.Packages.Signal)\nSignal.now()";
    let game = Game::new(&[("ServerScriptService.Main", "Script", Some(source), "")]);
    assert_eq!(own(&with(&game, SIGNAL)), ["ServerScriptService.Main:2"]);
    let answer = with(&game, PROMISE);
    assert_eq!(
        texts(&answer, "own", "notes"),
        ["Nothing in this game is the library \"ReplicatedStorage.Packages.Promise\" that you describe."]
    );
}

#[test]
fn mistakes_in_types_are_told_with_their_place() {
    let read = |library: &str| {
        let text = format!("{{\"chatRuleChecker\": 2, \"game\": {{\"libraries\": [\n{library}\n]}}}}");
        let problems = Settings::read(&text).expect_err(library);
        problems.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n")
    };
    for (library, words) in [
        (
            "{\"module\": \"A\",\n\"types\": [\n\"type B = Strng\"], \"gives\": \"B\"}",
            "Line 4, at game.libraries[1].types[1]: There is no type \"Strng\".",
        ),
        (
            "{\"module\": \"A\", \"types\": \"type B = number\\ntype B = string\", \"gives\": \"B\"}",
            "In line 2 of this text: The type \"B\" is there twice.",
        ),
        (
            "{\"module\": \"A\", \"types\": [\"type B = C?\", \"type C = B\"], \"gives\": \"B\"}",
            "only another name for itself",
        ),
        ("{\"module\": \"A\", \"types\": \"type B = typeof(game)\", \"gives\": \"B\"}", "needs code"),
        (
            "{\"module\": \"A\", \"types\": \"type function B() return types.any end\", \"gives\": \"number\"}",
            "nothing runs here",
        ),
        ("{\"module\": \"A\", \"types\": \"os.exit()\", \"gives\": \"number\"}", "and no code"),
        ("{\"module\": \"A\", \"types\": \"type B = {\", \"gives\": \"number\"}", "Line 2"),
        ("{\"module\": \"A\", \"gives\": \"number\\nprint(1)\"}", "and no code"),
        ("{\"module\": \"A\", \"gives\": \"Other.Type\"}", "Nobody knows the type \"Other.Type\""),
        ("{\"module\": \"A\"}", "no \"gives\""),
        ("{\"gives\": \"any\"}", "no \"module\""),
        ("{\"module\": \"A\", \"gives\": \"{ a: () -> () }\", \"changes\": {\"b\": \"nothing\"}}", "gives no \"b\""),
        ("{\"module\": \"A\", \"gives\": \"any\"},\n{\"module\": \"A\", \"gives\": \"any\"}", "Line 3"),
    ] {
        let told = read(library);
        assert!(told.contains(words), "{library}\n{told}");
    }
    // A type can be inside itself.
    let node = "{\"chatRuleChecker\": 2, \"game\": {\"libraries\": [{\"module\": \"A\", \"types\": \"type Node = { next: Node? }\", \"gives\": \"Node\"}]}}";
    assert!(Settings::read(node).is_ok());
}

#[test]
fn a_draft_can_be_used_as_it_is() {
    let source = "--!strict
export type Kind = \"a\" | \"b\"
type Odd = typeof(game)
local Shop = {}
Shop.__index = Shop
Shop.limit = 5
Shop.name = \"Shop\"
function Shop.new(kind: Kind, amount: number?): Shop
	return setmetatable({}, Shop)
end
function Shop.wrap<T>(value: T, ...: string): (T, boolean)
	return value, true
end
function Shop:buy(player: Player, odd: Odd)
end
return Shop";
    let game = Game::new(&[
        ("ReplicatedStorage.Shop", "ModuleScript", Some(source), ""),
        ("ServerStorage.Five", "ModuleScript", Some("return 5"), ""),
    ]);
    let number = game.ids["ReplicatedStorage.Shop"];
    let answer = game.ask("/describe", vec![("script", number.into())]);
    let draft = text(&answer, "text");
    let library = &list(Json::parse(draft).expect("JSON").get("game").expect("a game"), "libraries")[0].clone();
    assert_eq!(text(library, "module"), "ReplicatedStorage.Shop");
    assert_eq!(text(library, "gives"), "{ limit: number, name: string, new: (Kind, number?) -> any, wrap: <T>(T, ...string) -> (T, boolean), buy: (any, Player, Odd) -> ...any }");
    let answer = game.check(Some(draft));
    assert_eq!(texts(&answer, "own", "problems"), [""; 0]);
    assert_eq!(texts(&answer, "own", "notes"), [""; 0]);
    let five = map([("check", "?".into())]);
    assert!(five.get("check").is_some());
}
