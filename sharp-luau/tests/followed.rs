//! What becomes of a value on its way through tables, loops, objects, functions and modules. Each case names the lines
//! that stop a script, and most mistakes stand next to the same code without one.

use sharp_luau::game::{check, Script};

const CASES: &str = include_str!("game/followed.txt");
/// The rules that say that a line stops the script.
const STOPS: [&str; 4] = ["failing-line", "missing-function", "wrong-call", "broken-script"];

fn stops(parts: &[(&str, &str)]) -> String {
    let paths: Vec<String> = parts.iter().map(|(name, _)| format!("ServerScriptService.{name}")).collect();
    let script = |((name, source), path)| Script { name: Some(name), path: Some(path), source, ..Script::default() };
    let game: Vec<Script> =
        parts.iter().zip(&paths).map(|((name, source), path)| script(((*name, *source), &**path))).collect();
    let mut lines: Vec<(usize, u32)> = check(&game, &[])
        .iter()
        .filter(|one| STOPS.contains(&one.rule.name))
        .map(|one| (one.place.script, one.place.line))
        .collect();
    lines.sort_unstable();
    lines.dedup();
    let shown: Vec<String> = lines.iter().map(|(script, line)| format!("{}:{line}", parts[*script].0)).collect();
    if shown.is_empty() {
        "nothing".into()
    } else {
        shown.join(" ")
    }
}

#[test]
fn each_line_that_fails_and_no_other() {
    let mut wrong = String::new();
    let cases: Vec<&str> = CASES.split("=== ").skip(1).collect();
    assert_eq!(cases.len(), 408);
    for case in cases {
        let (head, body) = case.split_once("--- ").expect("a script");
        let (title, wanted) = head.trim_end().split_once('\n').expect("the lines");
        let parts: Vec<(&str, &str)> = body.split("--- ").filter_map(|part| part.split_once('\n')).collect();
        let found = stops(&parts);
        if found != wanted {
            wrong += &format!("{title}: wanted {wanted}, found {found}\n");
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}
