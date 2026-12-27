//! How long a check takes with a hundred own rules, and without any. This measures, and proves nothing:
//! `cargo test --release --test own speed -- --ignored --nocapture`

use std::time::Instant;

use super::game::{list, Game};

const SCRIPTS: usize = 2000;
const ROUNDS: usize = 9;

fn middle(mut all: Vec<f64>) -> f64 {
    all.sort_by(f64::total_cmp);
    all[all.len() / 2]
}

#[test]
#[ignore = "this measures, and proves nothing"]
fn speed() {
    let places: Vec<_> = (0..SCRIPTS).map(|at| format!("ServerScriptService.Part{}.Module{at}", at % 40)).collect();
    let source = |at: usize, edit: usize| {
        let before = at
            .checked_sub(40)
            .map_or(String::new(), |other| format!("local Other = require(game.{})\nOther.Start(1)\n", places[other]));
        let body = "\tlocal total = 0\n\tfor index = 1, amount do\n\t\tif index % 2 == 0 then\n\t\t\ttotal += index\n\t\tend\n\tend\n\treturn total\n";
        let functions: String = (0..6).map(|one| format!("function M.f{one}(amount)\n{body}end\n")).collect();
        format!("{before}local M = {{}}\nM.Edit = {edit}\nfunction M.Start(amount)\n{body}end\n{functions}return M")
    };
    let sources: Vec<_> = (0..SCRIPTS).map(|at| source(at, 0)).collect();
    let things: Vec<_> = places
        .iter()
        .zip(&sources)
        .map(|(place, source)| (place.as_str(), "ModuleScript", Some(source.as_str()), ""))
        .collect();
    let rule = |at: usize| {
        let must = [
            r#"{"exports": ["Start", {"name": "f1", "is": "function", "params": 1}]}"#,
            r#"{"style": "PascalCase", "name": "Module*"}"#,
            r#"{"everyExport": {"name": "f*", "params": {"most": 2}}}"#,
            r#"{"any": [{"requires": {"in": "ServerScriptService"}}, {"not": {"requiredBy": {"in": "Workspace"}}}]}"#,
        ][at % 4];
        format!("{{\"name\": \"r{at}\", \"where\": {{\"in\": \"ServerScriptService.*{}\", \"runs\": \"module\"}}, \"must\": {must}}}", at % 10)
    };
    let rules: Vec<_> = (0..100).map(rule).collect();
    let settings = format!("{{\"chatRuleChecker\": 2, \"game\": {{\"own\": [{}]}}}}", rules.join(","));
    let mut times = [const { Vec::new() }; 4];
    for round in 0..ROUNDS {
        for (with, settings) in [None, Some(settings.as_str())].into_iter().enumerate() {
            let mut game = Game::new(&things);
            let started = Instant::now();
            let answer = game.check(settings);
            times[with].push(started.elapsed().as_secs_f64() * 1000.0);
            assert!(!list(&answer, "findings").iter().any(|one| one.get("rule").is_none()));
            // One script changes.
            let other = source(1000, round + 1);
            game.send(&[(&places[1000], "ModuleScript", Some(&other), "")]);
            let started = Instant::now();
            game.check(settings);
            times[2 + with].push(started.elapsed().as_secs_f64() * 1000.0);
        }
    }
    let [first, first_with, edit, edit_with] = times.map(middle);
    println!("{SCRIPTS} scripts, the middle of {ROUNDS} in turns: a first check {first:.0} ms, with 100 own rules {first_with:.0} ms");
    println!("after one edit {edit:.1} ms, with 100 own rules {edit_with:.1} ms");
}
