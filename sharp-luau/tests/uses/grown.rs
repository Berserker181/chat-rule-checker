//! Made-up projects of any size, and the promise that edits change nothing about the answers: after any number of them,
//! every question gets the answer that a program would give that was just opened.

use sharp_luau::json::{map, Json};

use crate::game::Game;
use crate::hold::Random;

const FOLDER: usize = 40;

pub fn places(count: usize) -> Vec<String> {
    (0..count).map(|at| format!("ServerScriptService.Part{}.Module{at}", at / FOLDER)).collect()
}

/// One module. It uses the ones before it, and a few of these are used by many. `edit` says which version it is.
pub fn source(places: &[String], at: usize, edit: usize) -> String {
    let mut text = String::new();
    let mut used = vec![at % 10, at / 2, at.saturating_sub(FOLDER), at.saturating_sub(1 + edit % 3)];
    used.sort_unstable();
    used.dedup();
    for other in used.into_iter().filter(|other| *other < at) {
        text += &format!("local M{other} = require(game.{})\nM{other}.Start({})\n", places[other], edit + 1);
    }
    let body = "\tlocal total = 0\n\tfor index = 1, amount do\n\t\tif index % 2 == 0 then\n\t\t\ttotal += index\n\t\tend\n\tend\n\treturn total\n";
    text += &format!("local M = {{}}\nM.Edit = {edit}\nfunction M.Start(amount)\n{body}end\n");
    for one in 0..3 {
        text += &format!("function M.f{one}(amount)\n{body}end\n");
    }
    text + "return M"
}

/// Texts have other numbers in a program that was just opened.
fn without_versions(value: &Json) -> Json {
    match value {
        Json::Map(all) => {
            let is_version =
                |name: &str| name == "text" && value.get("script").is_some() && value.get("start").is_none();
            let keep =
                all.iter().filter(|(name, _)| !(is_version(name) || name == "text" && value.get("does").is_some()));
            Json::Map(keep.map(|(name, value)| (name.clone(), without_versions(value))).collect())
        }
        Json::List(all) => Json::List(all.iter().map(without_versions).collect()),
        other => other.clone(),
    }
}

#[test]
fn after_edits_the_answers_are_those_of_a_new_start() {
    let read = |name: &str, usual: u64| std::env::var(name).map_or(usual, |one| one.parse().expect("a number"));
    let (rounds, seed) = (read("ROUNDS", 4), read("SEED", 1));
    for round in 0..rounds {
        let mut random = Random((seed + round).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let size = 20 + random.below(60);
        let places = places(size);
        let mut sources: Vec<String> = (0..size).map(|at| source(&places, at, 0)).collect();
        fn things<'a>(places: &'a [String], sources: &'a [String]) -> Vec<crate::game::Thing<'a>> {
            let one = |(place, source): (&'a String, &'a String)| (&**place, "ModuleScript", Some(&**source), "");
            places.iter().zip(sources).map(one).collect()
        }
        let mut game = Game::new(&things(&places, &sources));
        game.check(None);
        for step in 1..=6 {
            for _ in 0..=random.below(3) {
                let at = random.below(size);
                sources[at] = match random.below(5) {
                    0 => "return {}".into(),
                    1 => "local M = {".into(), // Nobody can read it now.
                    2 => format!("{}\n-- {step}", sources[at]),
                    _ => source(&places, at, step),
                };
                game.send(&[(&places[at], "ModuleScript", Some(&sources[at]), "")]);
            }
            game.check(None);
            let fresh = Game::new(&things(&places, &sources));
            fresh.check(None);
            assert_eq!(game.ids, fresh.ids);
            let number = game.ids[&places[random.below(size)]];
            let path = Json::List(vec!["Start".into()]);
            let field = map([("kind", "field".into()), ("script", number.into()), ("path", path)]);
            let thing = map([("kind", "thing".into()), ("id", number.into())]);
            let change = |kind: &str, about: &Json| {
                map([("kind", kind.into()), ("about", about.clone()), ("to", "Other".into())])
            };
            for (path, body) in [
                ("/find", vec![("text", "Start".into())]),
                ("/around", vec![("script", number.into())]),
                ("/uses", vec![("about", field.clone())]),
                ("/uses", vec![("about", thing.clone())]),
                ("/impact", vec![("change", change("remove", &field))]),
                ("/impact", vec![("change", change("rename", &thing))]),
                ("/impact", vec![("change", change("delete", &thing))]),
                ("/rename", vec![("about", field.clone()), ("to", "Begin".into())]),
                ("/rename", vec![("about", thing.clone()), ("to", "Other".into())]),
                ("/tidy", Vec::new()),
            ] {
                let (one, other) = (game.ask(path, body.clone()), fresh.ask(path, body));
                let (one, other) = (without_versions(&one).to_string(), without_versions(&other).to_string());
                assert!(one == other, "seed {}, step {step}, {path}:\n{one}\n{other}", seed + round);
            }
        }
    }
}
