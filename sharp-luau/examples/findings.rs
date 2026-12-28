//! Checks whole projects from a folder, for `tests/accuracy/projects.mjs`.
//! With `--timings` it says on standard error where the time went.
//! With `--by-words` two variables with the same name are one to see what the difference is.
//! With `--reasons` it says on standard error how many calls, modules and values could be followed, and why not more.
//! With `--loops` it says on standard error how many loops of each kind there are, and prints them instead of the findings.
//! With `--all` it also uses the rules that are still being tried out.
//! With `--fixes` it tries every fix and says whether it is good.
//! With `--gaps` it prints what couldn't be looked into, instead of the findings.
//! With `--interpreter off|fast|balanced|deep` the interpreter helps that much.
//! With `--games` each line of the list is the project file of a Rojo game, and its scripts are where the game has them.
//! Reads lines of "project TAB full name of the script TAB file", and prints each finding as a line of JSON. After another TAB
//! there can be the place of the script in the game, if that isn't its name.

use std::collections::BTreeMap;
use std::io::{BufWriter, Read, Write};
use std::path::Path;
use std::sync::Arc;

use sharp_luau::budget::{self, Budget};
use sharp_luau::game::reasons::{loops, reasons, Reasons};
use sharp_luau::game::session::{Item, Session};
use sharp_luau::game::{check, check_by_words, check_fixes, check_with_all, timings, Place, Script};
use sharp_luau::json::Json;
use sharp_luau::loops::Kind;
use sharp_luau::project::{self, Thing};
use sharp_luau::room::{Counts, Mode};

/// Every script in there, with its place.
fn gather(things: Vec<Thing>, around: &str, to: &mut Vec<(String, String, String)>) {
    for thing in things {
        let place = if around.is_empty() { thing.name.clone() } else { format!("{around}.{}", thing.name) };
        to.extend(thing.source.map(|source| (place.clone(), source, thing.name)));
        gather(thing.children, &place, to);
    }
}

fn main() {
    let measures = std::env::args().any(|arg| arg == "--timings");
    if measures {
        timings::turn_on();
    }
    let by_words = std::env::args().any(|arg| arg == "--by-words");
    let counts = std::env::args().any(|arg| arg == "--reasons");
    let kinds = std::env::args().any(|arg| arg == "--loops");
    let fixes = std::env::args().any(|arg| arg == "--fixes");
    let gaps = std::env::args().any(|arg| arg == "--gaps");
    let all = std::env::args().any(|arg| arg == "--all");
    let mode = std::env::args().skip_while(|arg| arg != "--interpreter").nth(1);
    let mode = mode.map_or(Mode::default(), |name| Mode::named(&name).expect("off, fast, balanced or deep"));
    let mut counted = BTreeMap::new();
    let mut list = String::new();
    std::io::stdin().read_to_string(&mut list).expect("a list");
    let mut projects: BTreeMap<&str, Vec<(&str, String, &str, &str)>> = BTreeMap::new();
    let is_of_games = std::env::args().any(|arg| arg == "--games");
    for game in list.lines().filter(|_| is_of_games) {
        let mut scripts = Vec::new();
        match project::read(Path::new(game)) {
            Ok(tree) => gather(tree.things, "", &mut scripts),
            Err(why) => eprintln!("{game}: {why}"),
        }
        let kept = |(place, source, name): (String, String, String)| {
            let place = &*place.leak();
            (place, source, place, &*name.leak())
        };
        projects.insert(game, scripts.into_iter().map(kept).collect());
    }
    for line in list.lines().filter(|_| !is_of_games) {
        let parts: Vec<&str> = line.split('\t').collect();
        let [project, name, file, ref place @ ..] = parts[..] else { panic!("not a line of the list: {line:?}") };
        let place = place.first().filter(|place| !place.is_empty()).unwrap_or(&name);
        let source = std::fs::read(file).unwrap_or_else(|error| panic!("{file}: {error}"));
        projects.entry(project).or_default().push((
            name,
            String::from_utf8_lossy(&source).into_owned(),
            *place,
            name.rsplit('.').next().unwrap_or(name),
        ));
    }
    let mut out = BufWriter::new(std::io::stdout().lock());
    let mut all_reasons = Reasons::default();
    let mut all_counts = Counts::default();
    for (project, files) in &projects {
        let scripts: Vec<Script> = files
            .iter()
            .map(|(_, source, place, name)| Script { name: Some(name), path: Some(place), source, ..Script::default() })
            .collect();
        if kinds {
            for (script, line, kind) in loops(&scripts) {
                *counted.entry(kind).or_insert(0) += 1;
                writeln!(out, "{project}\t{}:{line}\t{}", files[script].0, kind.words()).expect("output");
            }
            continue;
        }
        if gaps {
            let item = |(number, script): (usize, &Script)| Item {
                number,
                name: script.name.unwrap_or_default().into(),
                path: script.path.unwrap_or_default().into(),
                source: script.source.into(),
                runs: script.runs,
            };
            let items = scripts.iter().enumerate().map(item).collect();
            let answer = Session::default().check(items, Vec::new(), Arc::default()).expect("nobody stops it");
            for (script, line, kind) in answer.gaps {
                let code = files[script].1.lines().nth(line as usize - 1).unwrap_or_default().trim();
                writeln!(out, "{project}\t{}\t{}:{line}\t{code}", kind.name(), files[script].0).expect("output");
            }
            eprintln!("{project}: {} of {} calls are open", answer.calls.1, answer.calls.0);
            continue;
        }
        let work = || match (by_words, all) {
            (true, _) => check_by_words(&scripts, &[]),
            (_, true) => check_with_all(&scripts, &[]),
            _ => check(&scripts, &[]),
        };
        let budget = Arc::new(Budget::with_mode(mode));
        let found = budget::within(&budget, work).expect("nobody stops it");
        if measures {
            eprintln!("{project}, {} scripts\n{}", scripts.len(), timings::take());
        }
        if counts {
            let of_project = reasons(&scripts, &Arc::default());
            eprintln!("{project}, {} scripts\n{of_project}\n", scripts.len());
            all_reasons.join(&of_project);
            all_counts.add(&budget.counts());
        }
        let fixable: Vec<_> = found.iter().filter(|finding| fixes && !finding.edits.is_empty()).collect();
        let mut verdicts = check_fixes(&scripts, &[], &fixable).into_iter();
        for finding in found {
            let text = |text: &str| Json::from(text);
            let name = |place: &Place| files[place.script].0;
            let step = |place: &Place| {
                let says = place.says.as_ref().map(|says| format!(" ({says})")).unwrap_or_default();
                text(&format!("{}:{} {}{says}", name(place), place.line, place.code))
            };
            let is_tried = fixes && !finding.edits.is_empty();
            let verdict = if is_tried { verdicts.next().map(|one| format!("{one:?}")) } else { None };
            let fields = [
                ("project", text(project)),
                ("rule", text(finding.rule.name)),
                ("script", text(name(&finding.place))),
                ("line", Json::Number(finding.place.line.into())),
                ("code", text(&finding.place.code)),
                ("note", text(finding.note.as_deref().unwrap_or(""))),
                ("why", text(&finding.why)),
                ("todo", text(&finding.todo)),
                ("route", Json::List(finding.path.iter().map(step).collect())),
                ("edits", Json::List(finding.edits.iter().map(|edit| text(&edit.text)).collect())),
            ];
            let mut fields: Vec<_> = fields.map(|(name, value)| (name.to_owned(), value)).into();
            fields.extend(verdict.map(|verdict| ("fix".to_owned(), text(&verdict))));
            let line = Json::Map(fields);
            writeln!(out, "{line}").expect("output");
        }
    }
    for kind in Kind::ALL.iter().filter(|_| kinds) {
        eprintln!("{:26}{:>7}", kind.words(), counted.get(kind).unwrap_or(&0));
    }
    if counts {
        eprintln!("all projects\n{all_reasons}\nthe interpreter: {all_counts:?}");
    }
}
