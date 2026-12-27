//! The last step of a check: what a person set for the game is used on the finished list.
//!
//! A finding always keeps its own label and words. It can only be left out, or stand first or last, and new ones come
//! from the rules, limits and descriptions of the person.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::facts::{About, Game, Load, Thing};
use super::library::Library;
use super::read::Problem;
use super::rules::{self, Found, Rule};
use super::settings::{self, Order, Origin, Settings, OWN_LABEL, OWN_LIMIT};
use crate::budget::{self, Budget, Over, Steps};
use crate::diag::LineMap;
use crate::game::rules::{Label, RULES};
use crate::game::{on_all_cores, shorten, STACK};
use crate::json::{map, Json};
use crate::lint;
use crate::measure::{functions, Measure};
use crate::parser::parse;

/// The rule for what doesn't fit the description of a library.
pub const OWN_LIBRARY: &str = "own-library";
/// The rule for a script that Luau can't read.
const BROKEN: &str = "broken-script";

/// A text of the game: the number of the script, the text, and its version.
pub type Source = (usize, Arc<str>, usize);

type Read = (Arc<str>, Arc<[Measure]>);

/// The text of a script, where it requires which library, and what doesn't fit there.
type Looked = (Arc<str>, Vec<(u32, usize)>, Arc<[Misfit]>);

/// The settings of one game, and what was worked out for them before.
#[derive(Default)]
pub struct Own {
    text: String,
    settings: Settings,
    problems: Vec<Problem>,
    measures: HashMap<usize, Read>,
    /// What doesn't fit the libraries, with the texts and the "require" that it is from.
    misfits: HashMap<usize, Looked>,
}

/// A line that doesn't fit a description.
#[derive(Clone, Debug)]
struct Misfit {
    line: u32,
    message: String,
}

/// What there is to know about the game.
pub struct Now<'n> {
    pub things: Vec<Thing>,
    pub about: Vec<About>,
    pub sources: &'n [Source],
    /// The places of which the plugin sent everything.
    pub complete: Vec<String>,
}

impl Own {
    /// The settings in this text. With mistakes in it, nothing is set, and the answer says so.
    pub fn take(&mut self, text: &str) {
        if self.text != text || text.is_empty() {
            let read = if text.is_empty() { Ok(Settings::default()) } else { Settings::read(text) };
            let (settings, problems) = read.map_or_else(|why| (Settings::default(), why), |all| (all, Vec::new()));
            *self = Self { text: text.into(), settings, problems, ..Self::default() };
        }
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Whether anything needs to know more than the list itself.
    pub fn needs_facts(&self) -> bool {
        !self.settings.own.is_empty() || !self.settings.libraries.is_empty()
    }

    /// Uses the settings on the list. Gives what there is to say about them.
    ///
    /// # Errors
    /// If the check was stopped.
    pub fn apply(&mut self, findings: &mut Vec<Json>, now: Now, budget: &Arc<Budget>) -> Result<Json, Over> {
        let game = Game::new(now.things, now.about, now.complete);
        let sources: HashMap<usize, &Source> = now.sources.iter().map(|source| (source.0, source)).collect();
        let mut notes = Vec::new();
        self.trust_libraries(findings, &game);
        let outcome = rules::look(&self.settings.own, &game, budget)?;
        findings.extend(outcome.found.iter().filter_map(|one| tell_found(&self.settings.own, one, &game, &sources)));
        for one in &outcome.trouble {
            let title = &self.settings.own[one.rule].title;
            let many = |count: usize| if count == 1 { "1 thing".into() } else { format!("{count} things") };
            if one.is_stopped {
                notes.push(format!(
                    "Your rule \"{title}\" takes too long in this game, so it was stopped and found nothing."
                ));
            }
            if one.unknown > 0 {
                notes.push(format!("For {} nobody can tell whether your rule \"{title}\" is kept.", many(one.unknown)));
            }
            if one.more > 0 {
                notes.push(format!("Your rule \"{title}\" isn't kept by {} more.", many(one.more)));
            }
        }
        self.above_limits(findings, now.sources, &game, budget)?;
        self.unlike_libraries(findings, &game, &sources, &mut notes, budget)?;
        if budget.is_cancelled() {
            return Err(Over::Cancelled);
        }
        let hidden = self.choose(findings, &game);
        let texts = |all: Vec<String>| Json::List(all.iter().map(|one| one.as_str().into()).collect());
        Ok(map([
            ("problems", texts(self.problems.iter().map(ToString::to_string).collect())),
            ("hidden", Json::List(hidden)),
            ("notes", texts(notes)),
            ("places", texts(self.settings.places())),
        ]))
    }

    /// Leaves out what is hidden, and marks what comes first or last. Says how much of what matters most is hidden.
    fn choose(&self, findings: &mut Vec<Json>, game: &Game) -> Vec<Json> {
        let steps = Steps::default();
        let choices = &self.settings.choices;
        // What is hidden from everybody everywhere is told, even if there is nothing of it now.
        let mut counts = CRITICAL.map(|(name, is_it)| {
            let is_everywhere = |choice: &&settings::Choice| choice.places.is_empty() && choice.runs.is_empty();
            let mut is_off = false;
            for choice in choices.iter().filter(is_everywhere) {
                let covers = RULES.iter().any(|rule| {
                    let about = settings::About {
                        rule: rule.name,
                        label: rule.label.name(),
                        sure: rule.sure.name(),
                        place: "",
                        kind: None,
                    };
                    is_it(about.rule, about.label) && choice.fits(&about, &steps)
                });
                is_off = choice.show.map_or(is_off, |show| covers && !show || is_off && !covers);
            }
            (name, is_it, 0, is_off)
        });
        findings.retain_mut(|finding| {
            let text = |name| finding.get(name).and_then(Json::text).unwrap_or_default();
            let script = finding.get("script").and_then(Json::index).and_then(|id| game.thing(id));
            let about = settings::About {
                rule: text("rule"),
                label: text("label"),
                sure: text("sure"),
                place: text("where"),
                kind: script.and_then(|thing| thing.kind),
            };
            let (mut is_shown, mut order) = (true, None);
            for choice in choices.iter().filter(|choice| choice.fits(&about, &steps)) {
                is_shown = choice.show.unwrap_or(is_shown);
                order = choice.order.or(order);
            }
            if !is_shown {
                for (_, is_it, count, _) in &mut counts {
                    *count += usize::from(is_it(about.rule, about.label));
                }
            }
            if let (Some(order), Json::Map(entries)) = (order, finding) {
                let order = if order == Order::First { "first" } else { "last" };
                entries.push(("order".into(), order.into()));
            }
            is_shown
        });
        let told = counts.into_iter().filter(|(_, _, count, is_off)| *count > 0 || *is_off);
        told.map(|(name, _, count, _)| map([("what", name.into()), ("count", count.into())])).collect()
    }

    /// Takes away what says that a function is missing, if the person described it. The module can be made in a way that
    /// the checker doesn't see.
    fn trust_libraries(&self, findings: &mut Vec<Json>, game: &Game) {
        for library in &self.settings.libraries {
            let is_promised = |finding: &Json| {
                let script = finding.get("script").and_then(Json::index).and_then(|id| game.about(id));
                finding.get("rule").and_then(Json::text) == Some("missing-function")
                    && script.is_some_and(|script| script.loads.iter().any(|load| leads_to(load, library, game)))
                    && finding.get("why").and_then(Json::text).is_some_and(|why| {
                        let start = format!("{} has no function called \"", library.name());
                        let name = why.strip_prefix(&start).and_then(|rest| rest.split('"').next());
                        name.is_some_and(|name| library.gives.iter().any(|one| one == name))
                    })
            };
            findings.retain(|finding| !is_promised(finding));
        }
    }

    fn above_limits(
        &mut self,
        findings: &mut Vec<Json>,
        sources: &[Source],
        game: &Game,
        budget: &Arc<Budget>,
    ) -> Result<(), Over> {
        if self.settings.functions.is_empty() {
            return Ok(());
        }
        let mut before = std::mem::take(&mut self.measures);
        let mut new = Vec::new();
        for (number, source, _) in sources {
            match before.remove(number) {
                Some((text, found)) if text == *source => _ = self.measures.insert(*number, (text, found)),
                _ => new.push((*number, source.clone())),
            }
        }
        for (number, source, found) in in_depth(new, budget, |_, source| {
            let parsed = parse(source.as_bytes());
            let mut all = if parsed.errors.is_empty() { functions(source, &parsed) } else { Vec::new() };
            // The first one is the script itself, and that is no function.
            all.drain(..all.len().min(1));
            all
        })? {
            self.measures.insert(number, (source, found.into()));
        }
        for source in sources {
            let Some((_, all)) = self.measures.get(&source.0) else { continue };
            for one in all.iter() {
                let over = self.settings.functions.iter().filter(|(counted, limit, _)| counted.of(one) > *limit);
                let over: Vec<_> = over
                    .map(|(counted, limit, _)| {
                        format!("{} {}, and your limit is {limit}", counted.of(one), counted.name())
                    })
                    .collect();
                if over.is_empty() {
                    continue;
                }
                let note = format!("{}: {}.", one.name, over.join("; "));
                let words = [
                    "A function is above your limit",
                    "You set a limit for functions in this game, and this one is above it. That is no mistake by itself.",
                    "Move a part of it into a function of its own, or raise the limit in Settings.",
                ];
                findings.extend(tell(
                    OWN_LIMIT,
                    "sure",
                    words,
                    &note,
                    game.thing(source.0),
                    Some(one.line),
                    Some(source),
                ));
            }
        }
        Ok(())
    }

    fn unlike_libraries(
        &mut self,
        findings: &mut Vec<Json>,
        game: &Game,
        sources: &HashMap<usize, &Source>,
        notes: &mut Vec<String>,
        budget: &Arc<Budget>,
    ) -> Result<(), Over> {
        let libraries = &self.settings.libraries;
        if libraries.is_empty() {
            return Ok(());
        }
        for library in libraries {
            let Some(module) = game.module(&library.module) else {
                let is_used = game.things.iter().filter_map(|thing| game.about(thing.id));
                if !is_used.flat_map(|about| &about.loads).any(|load| leads_to(load, library, game)) {
                    notes
                        .push(format!("Nothing in this game is the library \"{}\" that you describe.", library.module));
                }
                continue;
            };
            let missing: Vec<_> =
                game.about(module.id).map_or(Vec::new(), |about| library.missing_in(&about.gives).collect());
            if !missing.is_empty() {
                let names: Vec<_> = missing.iter().map(|name| format!("\"{name}\"")).collect();
                notes.push(format!(
                    "Your description of {} says that it gives {}, but its script doesn't.",
                    library.module,
                    names.join(", ")
                ));
            }
        }
        let mut before = std::mem::take(&mut self.misfits);
        let mut new = Vec::new();
        for thing in &game.things {
            let (Some(about), Some(source)) = (game.about(thing.id), sources.get(&thing.id)) else { continue };
            let described = about.loads.iter().filter_map(|load| {
                Some((load.at, libraries.iter().position(|library| leads_to(load, library, game))?))
            });
            let described: Vec<_> = described.collect();
            if described.is_empty() {
                continue;
            }
            match before.remove(&thing.id) {
                Some((text, at, found)) if text == source.1 && at == described => {
                    self.misfits.insert(thing.id, (text, at, found));
                }
                _ => new.push((thing.id, source.1.clone(), described)),
            }
        }
        let at: HashMap<usize, Vec<(u32, usize)>> = new.iter().map(|(id, _, at)| (*id, at.clone())).collect();
        let work = new.into_iter().map(|(id, source, _)| (id, source)).collect();
        for (id, source, found) in in_depth(work, budget, |id, source| misfits(source, &at[&id], libraries))? {
            self.misfits.insert(id, (source, at[&id].clone(), found.into()));
        }
        for thing in &game.things {
            let Some((_, _, all)) = self.misfits.get(&thing.id) else { continue };
            for one in all.iter() {
                let words = [
                    "This doesn't fit your description of a library",
                    "You wrote down what the library gives and takes, and this line does something else. Nobody checks these types while your game runs, so it can still work.",
                    "Correct the line, or the description in your settings.",
                ];
                let source = sources.get(&thing.id).copied();
                findings.extend(tell(OWN_LIBRARY, "look", words, &one.message, Some(thing), Some(one.line), source));
            }
        }
        Ok(())
    }
}

type IsIt = fn(&str, &str) -> bool;
/// What a person should never lose sight of by accident.
const CRITICAL: [(&str, IsIt); 3] = [
    ("Hackable", |_, label| label == "Hackable"),
    ("Hidden code", |rule, label| label == "Hidden code" || rule == "scrambled-code"),
    ("Broken scripts", |rule, _| rule == BROKEN),
];

fn leads_to(load: &Load, library: &Library, game: &Game) -> bool {
    match game.module(&library.module) {
        Some(module) => load.script == Some(module.id),
        // It isn't there, as in a project whose packages were never downloaded.
        None => load.script.is_none() && load.name == library.name(),
    }
}

/// Works through these texts with all cores and room for deeply nested code. A script that takes too long gives nothing.
fn in_depth<T: Send + Default>(
    texts: Vec<(usize, Arc<str>)>,
    budget: &Arc<Budget>,
    work: impl Fn(usize, &str) -> T + Sync,
) -> Result<Vec<(usize, Arc<str>, T)>, Over> {
    let all = || {
        on_all_cores(texts, |(number, source)| {
            let found = budget::within(budget, || work(number, &source));
            (number, source, found)
        })
    };
    let done = std::thread::scope(|scope| {
        let thread = std::thread::Builder::new().stack_size(STACK).spawn_scoped(scope, all);
        thread.ok().and_then(|thread| thread.join().ok())
    });
    if budget.is_cancelled() {
        return Err(Over::Cancelled);
    }
    Ok(done
        .unwrap_or_default()
        .into_iter()
        .map(|(id, source, found)| (id, source, found.unwrap_or_default()))
        .collect())
}

fn misfits(source: &str, described: &[(u32, usize)], libraries: &[Library]) -> Vec<Misfit> {
    let read: Vec<_> = libraries.iter().map(Library::parsed).collect();
    let books: Vec<_> = libraries.iter().zip(&read).map(|(library, parsed)| library.book(parsed)).collect();
    let parsed = parse(source.as_bytes());
    let lines = LineMap::new(source.as_bytes());
    let books = described.iter().map(|(at, library)| (*at, &books[*library])).collect();
    let mut seen = HashSet::new();
    let found = lint::described(source.as_bytes(), &parsed, books).into_iter();
    let found = found.map(|one| Misfit { line: lines.line(one.span.start), message: one.message });
    found.filter(|one| seen.insert((one.line, one.message.clone()))).collect()
}

fn tell_found(own: &[Rule], one: &Found, game: &Game, sources: &HashMap<usize, &Source>) -> Option<Json> {
    let rule = &own[one.rule];
    let words = [&*rule.title, &*rule.why, &*rule.todo];
    tell(&rule.name, "sure", words, &one.note, game.thing(one.thing), one.line, sources.get(&one.thing).copied())
}

/// A finding in the same form as all others.
fn tell(
    rule: &str,
    sure: &str,
    [title, why, todo]: [&str; 3],
    note: &str,
    thing: Option<&Thing>,
    line: Option<u32>,
    source: Option<&Source>,
) -> Option<Json> {
    let thing = thing?;
    let mut entries = vec![
        ("where", thing.path.as_str().into()),
        ("rule", rule.into()),
        ("label", OWN_LABEL.into()),
        ("sure", sure.into()),
        ("title", title.into()),
        ("why", why.into()),
        ("todo", todo.into()),
        ("note", note.into()),
    ];
    match source {
        Some((id, source, version)) => {
            entries.extend([
                ("script", (*id).into()),
                ("text", (*version).into()),
                ("line", (line.unwrap_or(1) as usize).into()),
            ]);
            // What is about the whole script says nothing about its first line. The plugin knows a finding by its code,
            // so an ignored one would come back with every change there.
            if let Some(line) = line {
                let code = shorten(LineMap::new(source.as_bytes()).text(source, line));
                entries.push(("code", code.as_str().into()));
            }
        }
        None => entries.push(("thing", thing.id.into())),
    }
    Some(Json::Map(entries.into_iter().map(|(name, value)| (name.to_owned(), value)).collect()))
}

/// Which findings make a run on the command line fail. The words are the labels.
pub fn labels() -> Vec<&'static str> {
    Label::ALL.iter().map(|label| label.name()).chain([OWN_LABEL]).collect()
}

/// What `/settings` answers about a text.
pub fn answer(text: &str, old: Option<&str>) -> Json {
    let texts = |all: &[String]| Json::List(all.iter().map(|one| one.as_str().into()).collect());
    let settings = match Settings::read(text) {
        Ok(settings) => settings,
        Err(problems) => {
            let problems: Vec<_> = problems.iter().map(ToString::to_string).collect();
            return map([("good", Json::Bool(false)), ("problems", texts(&problems))]);
        }
    };
    let before = old.and_then(|old| Settings::read(old).ok()).unwrap_or_default();
    // The person's own entries in "rules" are told with their number, so that the plugin can take one away.
    let mut own = settings.choices.iter().filter(|choice| choice.origin == Origin::Own).map(settings::Choice::words);
    let mut next = own.next();
    let mut number = 0;
    let words = settings.words().into_iter().map(|(says, origin)| {
        let mut told = vec![("says".to_owned(), says.as_str().into()), ("from".to_owned(), origin.name().into())];
        if origin == Origin::Own && next.as_ref() == Some(&says) {
            number += 1;
            told.push(("rule".to_owned(), number.into()));
            next = own.next();
        }
        Json::Map(told)
    });
    let words: Vec<_> = words.collect();
    let pretty = Json::parse(text).map(|read| read.pretty()).unwrap_or_default();
    let limits = settings.playtest.iter().map(|(name, limit, _)| ((*name).to_owned(), Json::Number(*limit)));
    map([
        ("good", Json::Bool(true)),
        ("problems", Json::List(Vec::new())),
        ("words", Json::List(words)),
        ("text", pretty.as_str().into()),
        ("changes", texts(&before.changes(&settings))),
        ("places", texts(&settings.places())),
        ("playtest", Json::Map(limits.collect())),
    ])
}
