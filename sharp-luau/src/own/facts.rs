//! What a rule of a person can ask about: the things in the game, and what is known about its scripts without running them.

use std::collections::HashMap;

use crate::json::Json;
use crate::possible::{Kinds, FALSE, FUNCTION, NUMBER, TABLE, TEXT, TRUE};

/// What kind of script it is, as people say it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Server,
    Client,
    Module,
}

impl Kind {
    pub const ALL: [(&'static str, Self); 3] =
        [("server", Self::Server), ("client", Self::Client), ("module", Self::Module)];

    pub fn name(self) -> &'static str {
        Self::ALL.iter().find(|(_, kind)| *kind == self).map_or("", |(name, _)| name)
    }

    /// Nothing for what isn't a script.
    pub fn of(class: &str, context: Option<&str>) -> Option<Self> {
        match class {
            "ModuleScript" => Some(Self::Module),
            "LocalScript" => Some(Self::Client),
            "Script" if context == Some("Client") => Some(Self::Client),
            "Script" => Some(Self::Server),
            _ => None,
        }
    }
}

/// A thing in the game.
#[derive(Clone, Debug, Default)]
pub struct Thing {
    pub id: usize,
    pub class: String,
    pub name: String,
    pub path: String,
    pub parent: Option<usize>,
    pub tags: Vec<String>,
    /// Only plain values: texts, numbers, and yes or no.
    pub attributes: Vec<(String, Json)>,
    /// Only for scripts.
    pub kind: Option<Kind>,
}

/// Something that a module gives, or that is in a table that it gives.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Export {
    pub name: String,
    /// What it can be. [`crate::possible::ANY`] if nobody knows.
    pub kinds: Kinds,
    /// Without the `self` that nobody wrote. The last one can be "...".
    pub params: Option<Vec<String>>,
    pub line: Option<u32>,
    pub inside: Option<Table>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    /// There can be more in it than what is known.
    pub is_open: bool,
    pub fields: Vec<Export>,
}

/// A "require" in a script.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Load {
    /// The module, if it is certain which one it is.
    pub script: Option<usize>,
    /// Surely nothing is there.
    pub is_gone: bool,
    /// The last name on the way to it.
    pub name: String,
    pub line: u32,
    /// Where the call begins, in bytes.
    pub at: u32,
}

/// What is known about one script.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct About {
    pub number: usize,
    pub gives: Table,
    pub loads: Vec<Load>,
    /// One of its "require" loads something that is only known while the game runs.
    pub picks: bool,
}

impl About {
    /// Whether one of its "require" leads somewhere that nobody knows.
    pub fn is_lost(&self) -> bool {
        self.picks || self.loads.iter().any(|load| load.script.is_none() && !load.is_gone)
    }
    /// The scripts that it surely requires, and in which line.
    pub fn needs(&self) -> impl Iterator<Item = (usize, u32)> + '_ {
        self.loads.iter().filter_map(|load| Some((load.script?, load.line)))
    }
}

/// The words for what a value can be, and which kinds they stand for.
pub const VALUES: [(&str, Kinds); 5] =
    [("function", FUNCTION), ("number", NUMBER), ("text", TEXT), ("table", TABLE), ("yes or no", TRUE | FALSE)];

/// All of it, ready to be asked.
#[derive(Default)]
pub struct Game {
    pub things: Vec<Thing>,
    /// Where each thing is in the list, by its id.
    at: HashMap<usize, usize>,
    children: HashMap<usize, Vec<usize>>,
    about: HashMap<usize, About>,
    /// Who requires a script, and in which line.
    needed_by: HashMap<usize, Vec<(usize, u32)>>,
    /// Some scripts require something that isn't known, so there can always be one more.
    pub has_lost: bool,
    /// The places of which everything is known that is in them.
    pub complete: Vec<String>,
}

impl Game {
    pub fn new(things: Vec<Thing>, about: Vec<About>, complete: Vec<String>) -> Self {
        let mut game = Self { complete, ..Self::default() };
        for (at, thing) in things.iter().enumerate() {
            game.at.insert(thing.id, at);
            if let Some(parent) = thing.parent {
                game.children.entry(parent).or_default().push(at);
            }
        }
        for one in &about {
            game.has_lost |= one.is_lost();
            for (other, line) in one.needs() {
                game.needed_by.entry(other).or_default().push((one.number, line));
            }
        }
        game.about = about.into_iter().map(|one| (one.number, one)).collect();
        game.things = things;
        game
    }
    pub fn thing(&self, id: usize) -> Option<&Thing> {
        self.things.get(*self.at.get(&id)?)
    }
    pub fn children(&self, id: usize) -> impl Iterator<Item = &Thing> {
        self.children.get(&id).into_iter().flatten().map(|at| &self.things[*at])
    }
    pub fn about(&self, id: usize) -> Option<&About> {
        self.about.get(&id)
    }
    pub fn needed_by(&self, id: usize) -> &[(usize, u32)] {
        self.needed_by.get(&id).map_or(&[], Vec::as_slice)
    }
    /// The only module with this place, or with this name if it is only a name.
    pub fn module(&self, place: &str) -> Option<&Thing> {
        let is_it = |thing: &&Thing| {
            thing.kind == Some(Kind::Module) && (thing.path == place || !place.contains('.') && thing.name == place)
        };
        let mut found = self.things.iter().filter(is_it);
        found.next().filter(|_| found.next().is_none())
    }
}
