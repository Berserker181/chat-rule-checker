//! Reads the text of the settings, field by field. A person may have written it, so each mistake is told with its line and
//! with what can stand there.

use crate::json::Json;
use crate::lint::roblox::closest;

/// What is wrong in the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub line: usize,
    /// The way to it: "game.own[3].must". Studio writes everything into one line, and then the line says little.
    pub way: String,
    pub says: String,
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let way = if self.way.is_empty() { String::new() } else { format!(", at {}", self.way) };
        write!(f, "Line {}{way}: {}", self.line, self.says)
    }
}

/// Longer texts than this are no settings.
pub const LARGEST: usize = 1 << 20;
/// Nobody reads more of them at once.
const MOST_PROBLEMS: usize = 30;
/// A name or a sentence of a person.
const LONGEST: usize = 1000;

/// A value in the text, with its place.
#[derive(Clone, Debug)]
pub struct Spot<'a> {
    pub value: &'a Json,
    /// Counted as in [`Json::parse_with_places`].
    number: usize,
    way: String,
}

pub struct Reader<'t> {
    text: &'t str,
    places: Vec<usize>,
    pub problems: Vec<Problem>,
}

impl<'t> Reader<'t> {
    /// Reads the whole text with `work`. Gives nothing but the mistakes if there are any.
    pub fn read<T>(text: &'t str, work: impl FnOnce(&mut Self, Spot) -> Option<T>) -> Result<T, Vec<Problem>> {
        let line = |at: usize| text.as_bytes()[..at.min(text.len())].iter().filter(|byte| **byte == b'\n').count() + 1;
        let alone = |line, says: String| Err(vec![Problem { line, way: String::new(), says }]);
        if text.len() > LARGEST {
            return alone(1, "This text is too long for settings.".into());
        }
        let (value, places) = match Json::parse_with_places(text) {
            Ok(read) => read,
            Err((at, why)) => return alone(line(at), format!("This isn't written as settings are: {why}.")),
        };
        let mut reader = Self { text, places, problems: Vec::new() };
        let done = work(&mut reader, Spot { value: &value, number: 0, way: String::new() });
        match done {
            Some(done) if reader.problems.is_empty() => Ok(done),
            _ if reader.problems.is_empty() => alone(1, "These aren't settings of Chat Rule Checker.".into()),
            _ => Err(reader.problems),
        }
    }

    pub fn wrong(&mut self, spot: &Spot, says: impl Into<String>) {
        self.wrong_below(spot, 0, says);
    }

    /// The same for something some lines below the start of a text.
    pub fn wrong_below(&mut self, spot: &Spot, lines: usize, says: impl Into<String>) {
        if self.problems.len() < MOST_PROBLEMS {
            let before = &self.text.as_bytes()[..self.places[spot.number]];
            let line = before.iter().filter(|byte| **byte == b'\n').count() + 1 + lines;
            self.problems.push(Problem { line, way: spot.way.clone(), says: says.into() });
        }
    }

    /// The fields of a map. Every one has to be `allowed`, and can be there only once.
    pub fn fields<'a>(&mut self, spot: &Spot<'a>, allowed: &[&'static str]) -> Vec<(&'static str, Spot<'a>)> {
        let entries = match spot.value {
            Json::Map(entries) => &entries[..],
            // An empty table in Luau can be either.
            Json::List(items) if items.is_empty() => &[],
            _ => {
                self.wrong(spot, format!("Here should be a group with {}.", one_of(allowed)));
                return Vec::new();
            }
        };
        let mut found: Vec<(&'static str, Spot)> = Vec::new();
        let mut number = spot.number + 1;
        for (name, value) in entries {
            let way = if spot.way.is_empty() { shown(name) } else { format!("{}.{}", spot.way, shown(name)) };
            let inside = Spot { value, number, way };
            number += value.len();
            match allowed.iter().find(|one| *one == name) {
                Some(name) if found.iter().any(|(known, _)| known == name) => {
                    self.wrong(&inside, format!("\"{name}\" is there twice."));
                }
                Some(name) => found.push((name, inside)),
                None => {
                    let hint = closest(name, allowed.iter().copied());
                    let hint = hint.map_or_else(
                        || format!("Here can be {}.", one_of(allowed)),
                        |hint| format!("Did you mean \"{hint}\"?"),
                    );
                    self.wrong(&inside, format!("Nobody knows \"{}\" here. {hint}", shown(name)));
                }
            }
        }
        found
    }

    /// The names and values of a map in which any name can be.
    pub fn entries<'a>(&mut self, spot: &Spot<'a>) -> Vec<(&'a str, Spot<'a>)> {
        let entries = match spot.value {
            Json::Map(entries) => &entries[..],
            Json::List(items) if items.is_empty() => &[],
            _ => {
                self.wrong(spot, "Here should be a group of names with their values.");
                return Vec::new();
            }
        };
        let mut found: Vec<(&str, Spot)> = Vec::new();
        let mut number = spot.number + 1;
        for (name, value) in entries {
            let inside = Spot { value, number, way: format!("{}.{}", spot.way, shown(name)) };
            number += value.len();
            if found.iter().any(|(known, _)| known == name) {
                self.wrong(&inside, format!("\"{}\" is there twice.", shown(name)));
            }
            found.push((name, inside));
        }
        found
    }

    pub fn list<'a>(&mut self, spot: &Spot<'a>, most: usize) -> Vec<Spot<'a>> {
        let Some(items) = spot.value.list() else {
            self.wrong(spot, "Here should be a list.");
            return Vec::new();
        };
        if items.len() > most {
            self.wrong(spot, format!("This list has {} entries, and {most} are allowed.", items.len()));
            return Vec::new();
        }
        let mut number = spot.number + 1;
        let item = |(at, value): (usize, &'a Json)| {
            let inside = Spot { value, number, way: format!("{}[{}]", spot.way, at + 1) };
            number += value.len();
            inside
        };
        items.iter().enumerate().map(item).collect()
    }

    /// A text with something in it.
    pub fn text<'a>(&mut self, spot: &Spot<'a>) -> Option<&'a str> {
        match spot.value.text() {
            Some(text) if text.trim().is_empty() => self.wrong(spot, "This text is empty."),
            Some(text) if text.len() > LONGEST => {
                self.wrong(spot, format!("This text is longer than {LONGEST} bytes."));
            }
            Some(text) => return Some(text),
            None => self.wrong(spot, "Here should be a text."),
        }
        None
    }

    /// One text, or a list of them.
    pub fn texts<'a>(&mut self, spot: &Spot<'a>, most: usize) -> Vec<(&'a str, Spot<'a>)> {
        let all = if spot.value.list().is_some() { self.list(spot, most) } else { vec![spot.clone()] };
        if all.is_empty() && self.problems.is_empty() {
            self.wrong(spot, "This list is empty.");
        }
        all.into_iter().filter_map(|one| Some((self.text(&one)?, one))).collect()
    }

    /// One of a few words.
    pub fn choice<T: Copy>(&mut self, spot: &Spot, all: &[(&'static str, T)]) -> Option<T> {
        let text = spot.value.text().unwrap_or_default();
        let found = all.iter().find(|(name, _)| *name == text).map(|(_, value)| *value);
        if found.is_none() {
            let names: Vec<_> = all.iter().map(|(name, _)| *name).collect();
            self.wrong(spot, format!("Here should be {}.", one_of(&names)));
        }
        found
    }

    pub fn flag(&mut self, spot: &Spot) -> Option<bool> {
        if let Json::Bool(value) = spot.value {
            return Some(*value);
        }
        self.wrong(spot, "Here should be true or false.");
        None
    }

    /// A whole number from 0 to a million.
    pub fn count(&mut self, spot: &Spot) -> Option<u32> {
        let found = spot.value.index().filter(|number| *number <= 1_000_000);
        if found.is_none() {
            self.wrong(spot, "Here should be a whole number, and not more than a million.");
        }
        found.map(|number| number as u32)
    }

    /// Any number above 0.
    pub fn amount(&mut self, spot: &Spot) -> Option<f64> {
        if let Json::Number(number) = spot.value {
            if number.is_finite() && *number > 0.0 {
                return Some(*number);
            }
        }
        self.wrong(spot, "Here should be a number above 0.");
        None
    }
}

/// `"a", "b" or "c"`
pub fn one_of(names: &[&str]) -> String {
    let quoted: Vec<_> = names.iter().map(|name| format!("\"{name}\"")).collect();
    match &quoted[..] {
        [] => "nothing".into(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} or {last}", first.join(", ")),
    }
}

/// A name out of the text, for a message. It can be anything.
pub fn shown(name: &str) -> String {
    let clean: String = name.chars().filter(|c| !c.is_control()).take(60).collect();
    if clean.len() < name.len() {
        format!("{clean}...")
    } else {
        clean
    }
}
