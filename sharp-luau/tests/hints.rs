//! What could be tidied up is only told to somebody who asks for it.

use sharp_luau::hints::read;
use sharp_luau::json::{map, Json};
use sharp_luau::server::Server;

fn hints(source: &str) -> String {
    read(source).iter().map(|hint| format!("{}@{}", hint.rule, hint.line)).collect::<Vec<_>>().join(" ")
}

#[test]
fn each_kind_of_hint_is_found() {
    assert_eq!(hints("local Shop = 5"), "unused-code@1");
    assert_eq!(hints("local function a() end\nlocal S = require(script.S)"), "unused-code@1 unused-code@2");
    assert_eq!(hints("local function f()\n\treturn 1\nend\nprint(f())\nwait(1)"), "old-function@5");
    assert_eq!(hints("local t = { a = 1, a = 2 }\nprint(t)"), "odd-code@1");
    assert_eq!(hints("while true do\n\ttask.wait()\nend\nprint(1)"), "unreachable-code@4");
}

#[test]
fn one_line_has_one_hint_of_a_kind_and_good_code_has_none() {
    assert_eq!(hints("local a, b, c = 1, 2, 3"), "unused-code@1");
    assert_eq!(hints("local _ = 1\nlocal function f(x)\n\tif x then return 1 end\nend\nprint(f(1))"), "");
}

/// What stops the script comes first, and has its own words.
#[test]
fn errors_are_no_hints() {
    assert_eq!(hints("local x = 1\nif x then"), "");
    assert_eq!(hints("nothing.x = 1"), "");
}

/// The rules that a check answers, with their lines.
fn check(source: &str, more: &[&'static str]) -> (String, Json) {
    let server = Server::default();
    let ask = |path: &str, body: Json| server.answer(path, &body.to_string(), |_| ()).expect("an answer");
    let check = ask("/start", map([("protocol", 3.into())])).get("check").expect("a name").clone();
    let script = map([("id", 1.into()), ("name", "A".into()), ("path", "A".into()), ("source", source.into())]);
    ask("/scripts", map([("check", check.clone()), ("scripts", Json::List(vec![script]))]));
    let mut body = vec![("check".to_owned(), check), ("numbers".to_owned(), Json::List(vec![]))];
    body.push(("items".to_owned(), Json::List(vec![])));
    body.extend(more.iter().map(|name| ((*name).to_owned(), Json::Bool(true))));
    let answer = ask("/check", Json::Map(body));
    let text = |finding: &Json, name| finding.get(name).and_then(Json::text).unwrap_or("?").to_owned();
    let line = |finding: &Json| finding.get("line").and_then(Json::index).unwrap_or(0);
    let findings = answer.get("findings").and_then(Json::list).expect("a list");
    let all: Vec<_> =
        findings.iter().map(|one| format!("{}@{} {}", text(one, "rule"), line(one), text(one, "sure"))).collect();
    (all.join(", "), answer)
}

#[test]
fn the_plugin_gets_hints_only_if_it_asks() {
    let source = "local unused = 1\nwhile true do\n\tprint(1)\nend";
    assert_eq!(check(source, &[]).0, "freezing-loop@2 likely");
    assert_eq!(check(source, &["hints"]).0, "freezing-loop@2 likely, unused-code@1 look");
}

#[test]
fn a_line_with_a_problem_has_no_hint_too() {
    let source = "local n = nil\nlocal x = n + 1";
    assert_eq!(check(source, &["hints"]).0, check(source, &[]).0);
}

#[test]
fn the_plugin_gets_gaps_only_if_it_asks() {
    let source = "loadstring(code)()\nrequire(script.Shop)\nrequire(script.Shop)";
    assert!(check(source, &[]).1.get("gaps").is_none());
    let answer = check(source, &["gaps"]).1;
    let gaps = answer.get("gaps").and_then(Json::list).expect("a list");
    let told: Vec<_> = gaps
        .iter()
        .map(|gap| {
            let places = gap.get("places").and_then(Json::list).expect("places");
            let code: Vec<_> = places.iter().filter_map(|place| place.get("code")?.text()).collect();
            format!(
                "{} {} {}",
                gap.get("why").and_then(Json::text).unwrap(),
                gap.get("count").and_then(Json::index).unwrap(),
                code.join("; ")
            )
        })
        .collect();
    assert_eq!(told, ["text 1 loadstring(code)()", "missing 2 require(script.Shop); require(script.Shop)"]);
}
