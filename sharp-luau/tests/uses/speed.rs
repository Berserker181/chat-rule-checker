//! How long the questions about a whole game take. This measures, and proves nothing:
//! `SIZE=2000 cargo test --release --test uses speed -- --ignored --nocapture`

use std::time::Instant;

use sharp_luau::json::{map, Json};

use crate::game::{list, Game};
use crate::grown::{places, source};

/// What it is called, which question it is, and what is asked.
type Asked<'a> = (&'a str, &'a str, Vec<(&'a str, Json)>);

const ROUNDS: usize = 5;

fn middle(mut all: Vec<f64>) -> f64 {
    all.sort_by(f64::total_cmp);
    all[all.len() / 2]
}

/// The most memory that this process ever had, in MB. Only Linux tells.
fn most_memory() -> usize {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find_map(|line| line.strip_prefix("VmHWM:"));
    line.and_then(|line| line.split_whitespace().next()?.parse::<usize>().ok()).unwrap_or(0) / 1024
}

#[test]
#[ignore = "this measures, and proves nothing"]
fn speed() {
    let size = std::env::var("SIZE").map_or(2000, |size| size.parse().expect("SIZE: a number"));
    let places = places(size);
    let sources: Vec<_> = (0..size).map(|at| source(&places, at, 0)).collect();
    let things: Vec<_> = places
        .iter()
        .zip(&sources)
        .map(|(place, source)| (place.as_str(), "ModuleScript", Some(source.as_str()), ""))
        .collect();
    let mut game = Game::new(&things);
    let started = Instant::now();
    game.check(None);
    println!("{size} scripts: a check {:.0} ms, {} MB", started.elapsed().as_secs_f64() * 1000.0, most_memory());
    let number = game.ids[&places[7]];
    let field = map([("kind", "field".into()), ("script", number.into()), ("path", Json::List(vec!["Start".into()]))]);
    let thing = map([("kind", "thing".into()), ("id", number.into())]);
    let change = |kind: &str, about: &Json, more: Option<(&'static str, Json)>| {
        let all = [("kind", kind.into()), ("about", about.clone())];
        ("change", Json::Map(all.into_iter().chain(more).map(|(name, value)| (name.to_owned(), value)).collect()))
    };
    let questions: [Asked; 8] = [
        ("a search", "/find", vec![("text", "Start".into())]),
        ("what is around a script", "/around", vec![("script", number.into())]),
        ("where a function is used", "/uses", vec![("about", field.clone())]),
        ("where a module is used", "/uses", vec![("about", thing.clone())]),
        ("a function is taken out", "/impact", vec![change("remove", &field, None)]),
        ("a module gets another name", "/impact", vec![change("rename", &thing, Some(("to", "Other".into())))]),
        ("a new name in all scripts", "/rename", vec![("about", field.clone()), ("to", "Begin".into())]),
        ("tidying up", "/tidy", Vec::new()),
    ];
    for (name, path, body) in questions {
        let (mut first, mut again) = (Vec::new(), Vec::new());
        for round in 0..ROUNDS {
            // After an edit nothing may be left of the answers before.
            let edited = source(&places, size / 2, round + 1);
            game.send(&[(&places[size / 2], "ModuleScript", Some(&edited), "")]);
            game.check(None);
            for times in [&mut first, &mut again] {
                let started = Instant::now();
                let answer = game.ask(path, body.clone());
                times.push(started.elapsed().as_secs_f64() * 1000.0);
                assert!(answer.get("why").is_none(), "{answer}");
                if path == "/uses" {
                    assert!(list(&answer, "places").len() > 1);
                }
            }
        }
        println!("{size} scripts: {name}: {:.1} ms after an edit, {:.1} ms again", middle(first), middle(again));
    }
    println!("{size} scripts: at most {} MB", most_memory());
}
