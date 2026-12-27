//! `node tests/renames.mjs`: new names for what modules give in public projects. Nobody can run these projects here, so
//! the tests ask what can be known without that: only the name changes, the answers about the places stay the same, the
//! way back gives the very same texts, and every other place that looks like the old name is written down to be read.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};

use sharp_luau::json::{map, Json};

use crate::game::{list, text, Game, Thing};

struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % limit as u64) as usize
    }
}

fn index(value: &Json, name: &str) -> usize {
    value.get(name).and_then(Json::index).unwrap_or(0)
}

/// The places of an answer, without what changes with a name.
fn shape(uses: &Json) -> Vec<(usize, usize, String, String)> {
    let one = |place: &Json| {
        (index(place, "script"), index(place, "line"), text(place, "does").to_owned(), text(place, "sure").to_owned())
    };
    list(uses, "places").iter().map(one).collect()
}

/// The texts after a rename. Each edit has to replace exactly the old name.
fn renamed(sources: &BTreeMap<usize, String>, answer: &Json, old: &str) -> BTreeMap<usize, String> {
    let mut new = BTreeMap::new();
    for one in list(answer, "edits") {
        let number = index(one, "script");
        let mut source = sources[&number].clone();
        let mut edits: Vec<(usize, usize, &str)> = list(one, "edits")
            .iter()
            .map(|edit| (index(edit, "start"), index(edit, "end"), text(edit, "text")))
            .collect();
        edits.sort_unstable();
        for (start, end, name) in edits.into_iter().rev() {
            let was = &source[start..end];
            assert_eq!(was.trim_matches(|letter| letter == '"' || letter == '\''), old, "script {number}");
            source.replace_range(start..end, name);
        }
        new.insert(number, source);
    }
    new
}

/// How often `name` stands behind a dot or a colon, or as a text.
fn looks_like(source: &str, name: &str) -> Vec<usize> {
    let is_word = |letter: u8| letter == b'_' || letter.is_ascii_alphanumeric();
    let bytes = source.as_bytes();
    let found = source.match_indices(name).filter(|(at, _)| {
        let after = bytes.get(at + name.len()).copied().unwrap_or(b' ');
        *at > 0 && b".:\"'".contains(&bytes[at - 1]) && !is_word(after)
    });
    found.map(|(at, _)| source[..at].matches('\n').count() + 1).collect()
}

#[derive(Default)]
struct Seen {
    done: usize,
    changed: usize,
    why: BTreeMap<String, usize>,
    left_over: String,
    wrong: Vec<String>,
}

impl Seen {
    fn add(&mut self, other: Self) {
        self.done += other.done;
        self.changed += other.changed;
        self.left_over.push_str(&other.left_over);
        self.wrong.extend(other.wrong);
        for (why, count) in other.why {
            *self.why.entry(why).or_default() += count;
        }
    }
}

/// The place, the name of the file and the text of each script.
type Scripts = Vec<(String, String, String)>;

fn look_at(project: &str, scripts: &Scripts, rounds: usize, seed: usize) -> Seen {
    let Seen { mut done, mut changed, mut why, mut left_over, mut wrong } = Seen::default();
    let mut seen = BTreeSet::new();
    let class = |name: &str, source: &str| match name {
        _ if name.ends_with(".server") => "Script",
        _ if name.ends_with(".client") => "LocalScript",
        _ if source.contains("return") => "ModuleScript",
        _ => "Script",
    };
    let things: Vec<Thing> = (scripts.iter())
        .filter(|(place, ..)| seen.insert(place.as_str()))
        .map(|(place, name, source)| (place.as_str(), class(name, source), Some(source.as_str()), ""))
        .collect();
    let mut game = Game::new(&things);
    let before = game.check(None);
    let of = |place: &str, game: &Game| game.ids[place];
    let sources: BTreeMap<usize, String> =
        things.iter().map(|(place, _, source, _)| (of(place, &game), source.expect("a text").to_owned())).collect();
    let mut fields = Vec::new();
    for (place, class, ..) in &things {
        if *class == "ModuleScript" {
            let script = of(place, &game);
            for one in list(&game.ask("/around", vec![("script", script.into())]), "gives") {
                fields.push((script, *place, text(one, "name").to_owned()));
            }
        }
    }
    let mut random = Random(seed as u64 * 77 + 1);
    for _ in 0..rounds.min(fields.len()) {
        let (script, place, name) = fields.swap_remove(random.below(fields.len()));
        let about = |name: &str| {
            map([("kind", "field".into()), ("script", script.into()), ("path", Json::List(vec![name.into()]))])
        };
        let old = game.ask("/uses", vec![("about", about(&name))]);
        let to = format!("{name}Renamed");
        let answer = game.ask("/rename", vec![("about", about(&name)), ("to", to.as_str().into())]);
        if answer.get("edits").is_none() {
            let words: String = text(&answer, "why").split('"').step_by(2).collect();
            let words = words.trim_start_matches(|letter: char| letter.is_ascii_digit()).trim().to_owned();
            *why.entry(words).or_default() += 1;
            continue;
        }
        done += 1;
        let what = format!("{project} {place} {name}");
        let new = renamed(&sources, &answer, &name);
        changed += new.len();
        let send = |game: &mut Game, texts: &BTreeMap<usize, String>| {
            let some: Vec<Thing> = (things.iter())
                .filter_map(|(place, class, ..)| {
                    Some((*place, *class, Some(texts.get(&game.ids[*place])?.as_str()), ""))
                })
                .collect();
            game.send(&some);
            game.check(None)
        };
        let after = send(&mut game, &new);
        if list(&after, "findings").len() != list(&before, "findings").len() {
            wrong.push(format!("{what}: other findings"));
        }
        if shape(&game.ask("/uses", vec![("about", about(&to))])) != shape(&old) {
            wrong.push(format!("{what}: other places"));
        }
        let back = game.ask("/rename", vec![("about", about(&to)), ("to", name.as_str().into())]);
        if back.get("edits").is_none() {
            wrong.push(format!("{what}: no way back, {}", text(&back, "why")));
        } else if renamed(&new, &back, &to).iter().any(|(script, text)| sources[script] != *text) {
            wrong.push(format!("{what}: the way back gives another text"));
        }
        for (place, _, source, _) in &things {
            let now = new.get(&of(place, &game)).map_or(source.expect("a text"), String::as_str);
            for line in looks_like(now, &name) {
                let code = now.lines().nth(line - 1).unwrap_or_default().trim();
                let is_there = new.contains_key(&of(place, &game));
                let _ = writeln!(left_over, "{what}\t{place}:{line}\t{is_there}\t{code}");
            }
        }
        let some: BTreeMap<usize, String> = new.keys().map(|script| (*script, sources[script].clone())).collect();
        send(&mut game, &some);
    }
    Seen { done, changed, why, left_over, wrong }
}

#[test]
#[ignore = "needs a list of projects: node tests/renames.mjs"]
fn new_names_in_public_projects() {
    let all = std::fs::read_to_string(std::env::var("PROJECTS").expect("a list")).expect("the list");
    let number = |name: &str, other: usize| std::env::var(name).map_or(other, |text| text.parse().expect("a number"));
    let (rounds, seed) = (number("ROUNDS", 10), number("SEED", 1));
    let mut projects: BTreeMap<&str, Scripts> = BTreeMap::new();
    for line in all.lines() {
        let [project, name, file, place] = line.split('\t').collect::<Vec<_>>()[..] else { panic!("{line:?}") };
        let source = String::from_utf8_lossy(&std::fs::read(file).expect(file)).into_owned();
        let mut place = if place.is_empty() { format!("ReplicatedStorage.Lost.{name}") } else { place.to_owned() };
        // A dot in a name isn't the end of it.
        for part in file.trim_end_matches(".luau").trim_end_matches(".lua").split('/') {
            let part = part.trim_end_matches(".server").trim_end_matches(".client");
            if part.contains('.') {
                place = place.replace(part, &part.replace('.', "_"));
            }
        }
        projects.entry(project).or_default().push((place, name.to_owned(), source));
    }
    let next = AtomicUsize::new(0);
    let work = || {
        let mut seen = Seen::default();
        while let Some((project, scripts)) = projects.iter().nth(next.fetch_add(1, Ordering::Relaxed)) {
            seen.add(look_at(project, scripts, rounds, seed));
        }
        seen
    };
    let mut all = Seen::default();
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..3).map(|_| scope.spawn(work)).collect();
        workers.into_iter().for_each(|worker| all.add(worker.join().expect("it ends")));
    });
    let Seen { done, changed, why, left_over, wrong } = all;
    if let Ok(file) = std::env::var("LEFT") {
        std::fs::write(file, &left_over).expect("written");
    }
    println!("{done} new names in {} projects, {changed} scripts changed. Not done: {why:#?}", projects.len());
    println!("{} other places look like one of the old names", left_over.lines().count());
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}
