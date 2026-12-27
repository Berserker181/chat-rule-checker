//! Rules that people write themselves. A rule is data: which things it is about, and what has to be true for them. It
//! has a fixed list of questions, no loops and no code, so it can't run anything, change anything or reach anything.
//!
//! An answer can be yes, no or "nobody knows". A module can be too clever to see what it gives. Then the rule finds
//! nothing, and the answer to the plugin says for how many things nobody knows.

use std::sync::Arc;

use super::facts::{About, Export, Game, Kind, Table, Thing, VALUES};
use super::patterns::{fits, is_in, Style};
use super::read::{one_of, shown, Reader, Spot};
use crate::budget::{self, Budget, Over, Steps};
use crate::json::Json;
use crate::lint::roblox::{api, closest};
use crate::possible::{Kinds, ANY};

/// All that a person can write in one file.
pub const MOST_RULES: usize = 1000;
/// Names and conditions in one list.
const MOST_IN_LIST: usize = 100;
/// Conditions in conditions.
const DEEPEST: usize = 12;
/// How much one rule may look at. In a game with 20,000 things a usual rule takes a hundredth of it.
pub const STEPS_OF_RULE: u64 = 4 << 20;
/// All of them together: about a second.
pub const STEPS_OF_ALL: u64 = 64 << 20;
/// Nobody goes through more of one kind. The answer says how many there are.
pub const MOST_FOUND: usize = 200;

/// The name of a rule in the findings.
pub const PREFIX: &str = "own-";

#[derive(Clone, Debug)]
pub struct Rule {
    /// With [`PREFIX`].
    pub name: String,
    pub title: String,
    pub why: String,
    pub todo: String,
    pub about: Cond,
    pub must: Cond,
}

/// How many parameters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    pub least: u32,
    pub most: Option<u32>,
}

/// What something that a module gives has to be.
#[derive(Clone, Debug, PartialEq)]
pub struct Wanted {
    /// `Stats.Damage` is something in a table. A `*` is only possible for [`Cond::Every`].
    pub name: String,
    pub is: Option<(&'static str, Kinds)>,
    pub params: Option<Range>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cond {
    All(Vec<Cond>),
    Any(Vec<Cond>),
    Not(Box<Cond>),
    /// Somewhere in one of these places, but not the place itself.
    In(Vec<String>),
    /// One of these places.
    Path(Vec<String>),
    Class(Vec<String>),
    IsA(Vec<String>),
    Name(Vec<String>),
    Style(Style),
    Attribute {
        name: String,
        is: Option<Json>,
    },
    Tag(String),
    Parent(Box<Cond>),
    /// Something that is right in it.
    Child(Box<Cond>),
    Runs(Vec<Kind>),
    /// The module gives this.
    Exports(Wanted),
    /// Everything with such a name that the module gives is like this.
    Every(Wanted),
    /// It requires at least one such script.
    Requires(Box<Cond>),
    /// At least one such script requires it.
    RequiredBy(Box<Cond>),
}

const CONDITIONS: [&str; 18] = [
    "all",
    "any",
    "not",
    "in",
    "path",
    "class",
    "isA",
    "name",
    "style",
    "attribute",
    "tag",
    "parent",
    "child",
    "runs",
    "exports",
    "everyExport",
    "requires",
    "requiredBy",
];

const SCRIPTS: [&str; 3] = ["Script", "LocalScript", "ModuleScript"];

impl Rule {
    pub fn read(reader: &mut Reader, spot: &Spot) -> Option<Self> {
        let before = reader.problems.len();
        let (mut name, mut title, mut why, mut todo, mut about, mut must) = (None, None, None, None, None, None);
        for (field, value) in reader.fields(spot, &["name", "title", "why", "todo", "where", "must"]) {
            match field {
                "name" => {
                    name = reader.text(&value);
                    let is_plain = |name: &str| {
                        name.len() <= 60 && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                    };
                    if name.is_some_and(|name| !is_plain(name)) {
                        reader.wrong(&value, "The name of a rule has only letters, digits and \"-\", and at most 60.");
                    }
                }
                "title" => title = reader.text(&value),
                "why" => why = reader.text(&value),
                "todo" => todo = reader.text(&value),
                "where" => about = Cond::read(reader, &value, 0, false),
                _ => must = Cond::read(reader, &value, 0, false),
            }
        }
        if reader.problems.len() > before {
            return None;
        }
        let missing = [("name", name.is_none()), ("where", about.is_none()), ("must", must.is_none())];
        if let Some((field, _)) = missing.iter().find(|(_, is_missing)| *is_missing) {
            reader.wrong(spot, format!("This rule has no \"{field}\"."));
            return None;
        }
        let (name, about, must) = (name?, about?, must?);
        Some(Self {
            title: title.map_or_else(|| format!("Your rule {name}"), str::to_owned),
            why: why.map_or_else(|| "It is a rule that you wrote for this game.".into(), str::to_owned),
            todo: todo.map_or_else(|| format!("Change it so that {}.", must.words()), str::to_owned),
            name: format!("{PREFIX}{name}"),
            about,
            must,
        })
    }

    /// What it looks at, in words that say when two rules are the same.
    pub fn words(&self) -> String {
        format!("where {}: {}", self.about.words(), self.must.words())
    }

    /// Whether it asks about what is in the scripts.
    pub fn needs_scripts(&self) -> bool {
        let is_inside =
            |cond: &Cond| matches!(cond, Cond::Exports(_) | Cond::Every(_) | Cond::Requires(_) | Cond::RequiredBy(_));
        self.about.has(&is_inside) || self.must.has(&is_inside)
    }

    /// The places in which the plugin has to look at everything, and not only at scripts. "*" is the whole game.
    pub fn places(&self) -> Vec<String> {
        let has_children = |cond: &Cond| matches!(cond, Cond::Child(_));
        if self.about.is_for_scripts() && !self.about.has(&has_children) && !self.must.has(&has_children) {
            return Vec::new();
        }
        self.about.places().unwrap_or_else(|| vec!["*".into()])
    }
}

/// Yes, no, or nobody knows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Truth {
    No,
    Unknown,
    Yes,
}

impl From<bool> for Truth {
    fn from(is: bool) -> Self {
        if is {
            Self::Yes
        } else {
            Self::No
        }
    }
}

impl Truth {
    fn not(self) -> Self {
        match self {
            Self::No => Self::Yes,
            Self::Unknown => Self::Unknown,
            Self::Yes => Self::No,
        }
    }
    /// The lowest: no as soon as one says no.
    fn all(mut each: impl Iterator<Item = Self>) -> Self {
        let mut found = Self::Yes;
        each.find(|one| {
            found = found.min(*one);
            found == Self::No
        });
        found
    }
    fn any(each: impl Iterator<Item = Self>) -> Self {
        Self::all(each.map(Self::not)).not()
    }
    fn min(self, other: Self) -> Self {
        match (self, other) {
            (Self::No, _) | (_, Self::No) => Self::No,
            (Self::Unknown, _) | (_, Self::Unknown) => Self::Unknown,
            _ => Self::Yes,
        }
    }
}

impl Range {
    fn read(reader: &mut Reader, spot: &Spot) -> Option<Self> {
        if spot.value.index().is_some() {
            let exact = reader.count(spot)?;
            return Some(Self { least: exact, most: Some(exact) });
        }
        let (mut least, mut most) = (0, None);
        let fields = reader.fields(spot, &["least", "most"]);
        if fields.is_empty() {
            reader.wrong(spot, "Here should be a number, or \"least\" and \"most\".");
        }
        for (name, value) in fields {
            let count = reader.count(&value)?;
            if name == "least" {
                least = count;
            } else {
                most = Some(count);
            }
        }
        if most.is_some_and(|most| most < least) {
            reader.wrong(spot, "\"most\" is smaller than \"least\", so nothing can fit.");
        }
        Some(Self { least, most })
    }

    fn words(self) -> String {
        let many = |count: u32| format!("{count} parameter{}", if count == 1 { "" } else { "s" });
        match self.most {
            Some(most) if most == self.least => many(most),
            Some(most) if self.least == 0 => format!("at most {}", many(most)),
            Some(most) => format!("{} to {}", self.least, many(most)),
            None => format!("at least {}", many(self.least)),
        }
    }

    fn holds(self, params: &[String]) -> Truth {
        let is_open = params.last().is_some_and(|last| last == "...");
        let count = params.len() - usize::from(is_open);
        if self.most.is_some_and(|most| count > most as usize) {
            Truth::No
        } else if is_open {
            // It takes any number of them.
            Truth::Unknown
        } else {
            (count >= self.least as usize).into()
        }
    }
}

impl Wanted {
    fn read(reader: &mut Reader, spot: &Spot, takes_star: bool) -> Option<Self> {
        let mut wanted = Self { name: String::new(), is: None, params: None };
        if spot.value.text().is_some() {
            wanted.name = reader.text(spot)?.into();
        } else {
            for (field, value) in reader.fields(spot, &["name", "is", "params"]) {
                match field {
                    "name" => wanted.name = reader.text(&value)?.into(),
                    "is" => {
                        let all = VALUES.map(|one| (one.0, one));
                        wanted.is = reader.choice(&value, &all);
                    }
                    _ => wanted.params = Range::read(reader, &value),
                }
            }
        }
        if wanted.name.is_empty() {
            reader.wrong(spot, "The \"name\" of what the module gives is missing.");
        } else if wanted.name.contains('*') && !takes_star {
            reader.wrong(spot, "A \"*\" is only possible in \"everyExport\".");
        } else if takes_star && wanted.is.is_none() && wanted.params.is_none() {
            reader.wrong(spot, "Say with \"is\" or \"params\" what they have to be.");
        }
        Some(wanted)
    }

    fn words(&self) -> String {
        let mut more = Vec::new();
        more.extend(self.is.map(|(name, _)| if name == "yes or no" { name.into() } else { format!("a {name}") }));
        more.extend(self.params.map(Range::words));
        let more = if more.is_empty() { String::new() } else { format!(" ({})", more.join(" with ")) };
        format!("\"{}\"{more}", self.name)
    }

    /// Whether something that the module gives is as it should be.
    fn holds(&self, export: &Export) -> Truth {
        let kind = self.is.map_or(Truth::Yes, |(_, kinds)| {
            if export.kinds & kinds == 0 {
                Truth::No
            } else if export.kinds & !kinds & ANY == 0 {
                Truth::Yes
            } else {
                Truth::Unknown
            }
        });
        let params = self.params.map_or(Truth::Yes, |range| match &export.params {
            Some(params) => range.holds(params),
            None if export.kinds & crate::possible::FUNCTION == 0 => Truth::No,
            None => Truth::Unknown,
        });
        kind.min(params)
    }
}

/// What the module gives under a name. `Err` says whether it surely isn't there.
fn find<'g>(table: &'g Table, name: &str, steps: &Steps) -> Result<&'g Export, Truth> {
    let look = |name: &str| {
        table.fields.iter().find(|field| {
            steps.tick();
            field.name == name
        })
    };
    if let Some(found) = look(name) {
        return Ok(found);
    }
    let missing = if table.is_open { Truth::Unknown } else { Truth::No };
    let Some((first, rest)) = name.split_once('.') else { return Err(missing) };
    match look(first) {
        Some(Export { inside: Some(inside), .. }) => find(inside, rest, steps),
        Some(field) if field.kinds & crate::possible::TABLE == 0 => Err(Truth::No),
        Some(_) => Err(Truth::Unknown),
        None => Err(missing),
    }
}

/// Where a rule is evaluated.
struct Look<'g> {
    game: &'g Game,
    steps: Steps,
}

impl Cond {
    /// `is_near` is for a condition about another thing: that one can't go on to a third.
    fn read(reader: &mut Reader, spot: &Spot, depth: usize, is_near: bool) -> Option<Self> {
        if depth > DEEPEST {
            reader.wrong(spot, format!("More than {DEEPEST} conditions inside each other."));
            return None;
        }
        let mut found = Vec::new();
        for (name, value) in reader.fields(spot, &CONDITIONS) {
            found.push(Self::read_one(reader, name, &value, depth, is_near)?);
        }
        match found.len() {
            0 => {
                let before = "Here should be a condition: ";
                reader.wrong(spot, format!("{before}{}.", one_of(&CONDITIONS)));
                None
            }
            1 => found.pop(),
            // {"class": "Folder", "name": "Maps"} are two conditions that both have to be true.
            _ => Some(Self::All(found)),
        }
    }

    fn read_one(reader: &mut Reader, name: &str, spot: &Spot, depth: usize, is_near: bool) -> Option<Self> {
        let texts = |reader: &mut Reader| {
            let all = reader.texts(spot, MOST_IN_LIST);
            all.into_iter().map(|(text, spot)| (text.to_owned(), spot)).collect::<Vec<_>>()
        };
        let plain = |all: Vec<(String, Spot)>| all.into_iter().map(|(text, _)| text).collect::<Vec<_>>();
        if matches!(name, "parent" | "child" | "requires" | "requiredBy") {
            if is_near {
                reader.wrong(spot, format!("\"{name}\" can't be about a thing that is already another one."));
                return None;
            }
            let inner = Box::new(Self::read(reader, spot, depth + 1, true)?);
            return Some(match name {
                "parent" => Self::Parent(inner),
                "child" => Self::Child(inner),
                "requires" => Self::Requires(inner),
                _ => Self::RequiredBy(inner),
            });
        }
        Some(match name {
            "all" | "any" => {
                let list = reader.list(spot, MOST_IN_LIST);
                if list.is_empty() {
                    reader.wrong(spot, "Here should be a list with at least one condition.");
                    return None;
                }
                let mut all = Vec::new();
                for one in &list {
                    all.push(Self::read(reader, one, depth + 1, is_near)?);
                }
                if name == "all" {
                    Self::All(all)
                } else {
                    Self::Any(all)
                }
            }
            "not" => Self::Not(Box::new(Self::read(reader, spot, depth + 1, is_near)?)),
            "in" => Self::In(plain(texts(reader))),
            "path" => Self::Path(plain(texts(reader))),
            "name" => Self::Name(plain(texts(reader))),
            "class" | "isA" => {
                let classes = texts(reader);
                for (class, spot) in &classes {
                    if api().types.get(class.as_str()).is_some_and(|ty| ty.is_class) {
                        continue;
                    }
                    let known = api().types.iter().filter(|(_, ty)| ty.is_class).map(|(name, _)| *name);
                    let hint = closest(class, known);
                    let hint = hint.map(|hint| format!(" Did you mean \"{hint}\"?"));
                    // One that Roblox made after this program can still be compared by its name.
                    if hint.is_some() || name == "isA" {
                        let hint = hint.unwrap_or_default();
                        reader.wrong(spot, format!("Roblox has no class \"{}\".{hint}", shown(class)));
                    }
                }
                let classes = plain(classes);
                if name == "class" {
                    Self::Class(classes)
                } else {
                    Self::IsA(classes)
                }
            }
            "style" => Self::Style(reader.choice(spot, &Style::ALL)?),
            "attribute" => {
                if spot.value.text().is_some() {
                    return Some(Self::Attribute { name: reader.text(spot)?.into(), is: None });
                }
                let (mut attribute, mut is) = (None, None);
                for (field, value) in reader.fields(spot, &["name", "is"]) {
                    match (field, value.value) {
                        ("name", _) => attribute = reader.text(&value).map(str::to_owned),
                        (_, Json::Text(_) | Json::Number(_) | Json::Bool(_)) => is = Some(value.value.clone()),
                        _ => reader.wrong(&value, "Here should be a text, a number, or true or false."),
                    }
                }
                if attribute.is_none() {
                    reader.wrong(spot, "The \"name\" of the attribute is missing.");
                }
                Self::Attribute { name: attribute?, is }
            }
            "tag" => Self::Tag(reader.text(spot)?.into()),
            "runs" => {
                let mut kinds = Vec::new();
                for (_, spot) in texts(reader) {
                    kinds.push(reader.choice(&spot, &Kind::ALL)?);
                }
                Self::Runs(kinds)
            }
            "exports" if spot.value.list().is_some_and(|list| !list.is_empty()) => {
                let mut all = Vec::new();
                for one in reader.list(spot, MOST_IN_LIST) {
                    all.push(Self::Exports(Wanted::read(reader, &one, false)?));
                }
                Self::All(all)
            }
            "exports" => Self::Exports(Wanted::read(reader, spot, false)?),
            _ => Self::Every(Wanted::read(reader, spot, true)?),
        })
    }

    fn has(&self, is_it: &impl Fn(&Self) -> bool) -> bool {
        is_it(self)
            || match self {
                Self::All(all) | Self::Any(all) => all.iter().any(|one| one.has(is_it)),
                Self::Not(one) | Self::Parent(one) | Self::Child(one) | Self::Requires(one) | Self::RequiredBy(one) => {
                    one.has(is_it)
                }
                _ => false,
            }
    }

    /// Only a script can fit.
    fn is_for_scripts(&self) -> bool {
        match self {
            Self::All(all) => all.iter().any(Self::is_for_scripts),
            Self::Any(all) => all.iter().all(Self::is_for_scripts),
            Self::Class(classes) => classes.iter().all(|class| SCRIPTS.contains(&class.as_str())),
            Self::IsA(classes) => {
                classes.iter().all(|class| SCRIPTS.contains(&class.as_str()) || class == "LuaSourceContainer")
            }
            Self::Runs(_) | Self::Exports(_) | Self::Every(_) | Self::Requires(_) | Self::RequiredBy(_) => true,
            _ => false,
        }
    }

    /// The places that everything that fits is in, if the condition says so.
    fn places(&self) -> Option<Vec<String>> {
        match self {
            Self::All(all) => all.iter().find_map(Self::places),
            Self::Any(all) => Some(all.iter().map(Self::places).collect::<Option<Vec<_>>>()?.concat()),
            Self::In(places) | Self::Path(places) => Some(places.clone()),
            _ => None,
        }
    }

    /// What it says, as the end of a sentence about a thing.
    pub fn words(&self) -> String {
        let quoted = |all: &[String]| one_of(&all.iter().map(String::as_str).collect::<Vec<_>>());
        // "(a or b) and c" isn't "a or (b and c)".
        let part = |one: &Self| {
            let is_group = matches!(one, Self::All(all) | Self::Any(all) if all.len() > 1);
            if is_group {
                format!("({})", one.words())
            } else {
                one.words()
            }
        };
        let joined = |all: &[Self], word: &str| {
            let is_same =
                |one: &Self| matches!((one, self), (Self::All(_), Self::All(_)) | (Self::Any(_), Self::Any(_)));
            let words = all.iter().map(|one| if is_same(one) { one.words() } else { part(one) });
            words.collect::<Vec<_>>().join(word)
        };
        match self {
            Self::All(all) => joined(all, " and "),
            Self::Any(all) => joined(all, " or "),
            Self::Not(one) => format!("not ({})", one.words()),
            Self::In(places) => format!("it is in {}", quoted(places)),
            Self::Path(places) => format!("its place is {}", quoted(places)),
            Self::Class(classes) => format!("its class is {}", quoted(classes)),
            Self::IsA(classes) => format!("it is a kind of {}", quoted(classes)),
            Self::Name(names) => format!("its name is like {}", quoted(names)),
            Self::Style(style) => format!("its name is written in {}", style.name()),
            Self::Attribute { name, is: None } => format!("it has the attribute \"{name}\""),
            Self::Attribute { name, is: Some(value) } => format!("its attribute \"{name}\" is {value}"),
            Self::Tag(tag) => format!("it has the tag \"{tag}\""),
            Self::Parent(one) => format!("for what it is in: {}", part(one)),
            Self::Child(one) => format!("something is right in it for which {}", part(one)),
            Self::Runs(kinds) => {
                format!("it is a script for {}", one_of(&kinds.iter().map(|kind| kind.name()).collect::<Vec<_>>()))
            }
            Self::Exports(wanted) => format!("the module gives {}", wanted.words()),
            Self::Every(wanted) => format!("everything like {} fits that", wanted.words()),
            Self::Requires(one) => format!("it requires a script for which {}", part(one)),
            Self::RequiredBy(one) => format!("a script requires it for which {}", part(one)),
        }
    }

    fn ask(&self, look: &Look, thing: &Thing) -> Truth {
        let steps = &look.steps;
        steps.tick();
        let any = |all: &[String], is_it: &dyn Fn(&str) -> bool| Truth::from(all.iter().any(|one| is_it(one)));
        match self {
            Self::All(all) => Truth::all(all.iter().map(|one| one.ask(look, thing))),
            Self::Any(all) => Truth::any(all.iter().map(|one| one.ask(look, thing))),
            Self::Not(one) => one.ask(look, thing).not(),
            Self::In(places) => {
                let inside = thing.path.strip_suffix(&*thing.name).and_then(|path| path.strip_suffix('.'));
                any(places, &|place| inside.is_some_and(|path| is_in(place, path, steps)))
            }
            Self::Path(places) => any(places, &|place| {
                let dots = |text: &str| text.bytes().filter(|byte| *byte == b'.').count();
                dots(place) == dots(&thing.path) && is_in(place, &thing.path, steps)
            }),
            Self::Class(classes) => any(classes, &|class| {
                steps.tick();
                class == thing.class
            }),
            Self::IsA(classes) => {
                if !api().types.contains_key(thing.class.as_str()) {
                    // Roblox made this class after the program.
                    return if classes.contains(&thing.class) { Truth::Yes } else { Truth::Unknown };
                }
                any(classes, &|class| {
                    steps.tick();
                    api().inherits(&thing.class, class)
                })
            }
            Self::Name(names) => any(names, &|name| fits(name, &thing.name, steps)),
            Self::Style(style) => style.fits(&thing.name).into(),
            Self::Attribute { name, is } => {
                let found = thing.attributes.iter().find(|(one, _)| {
                    steps.tick();
                    one == name
                });
                found.is_some_and(|(_, value)| is.as_ref().is_none_or(|is| is == value)).into()
            }
            Self::Tag(tag) => any(&thing.tags, &|one| one == tag),
            Self::Parent(one) => match thing.parent {
                // What is right in the game is in nothing.
                None => Truth::No,
                Some(parent) => look.game.thing(parent).map_or(Truth::Unknown, |parent| one.ask(look, parent)),
            },
            Self::Child(one) => {
                let known = Truth::any(look.game.children(thing.id).map(|child| one.ask(look, child)));
                let is_complete =
                    || look.game.complete.iter().any(|place| place == "*" || is_in(place, &thing.path, steps));
                if known == Truth::No && !is_complete() {
                    Truth::Unknown
                } else {
                    known
                }
            }
            Self::Runs(kinds) => thing.kind.is_some_and(|kind| kinds.contains(&kind)).into(),
            Self::Exports(wanted) => look.given(thing, |about| match find(&about.gives, &wanted.name, steps) {
                Ok(export) => wanted.holds(export),
                Err(missing) => missing,
            }),
            Self::Every(wanted) => look.given(thing, |about| {
                let fitting = about.gives.fields.iter().filter(|field| fits(&wanted.name, &field.name, steps));
                let known = Truth::all(fitting.map(|field| wanted.holds(field)));
                // One more that nobody sees could be wrong.
                known.min(if about.gives.is_open { Truth::Unknown } else { Truth::Yes })
            }),
            Self::Requires(one) => {
                let Some(about) = look.game.about(thing.id) else {
                    return thing.kind.map_or(Truth::No, |_| Truth::Unknown);
                };
                let known = Truth::any(about.needs().map(|(other, _)| look.other(one, other)));
                if known == Truth::No && about.is_lost() {
                    Truth::Unknown
                } else {
                    known
                }
            }
            Self::RequiredBy(one) => {
                if thing.kind != Some(Kind::Module) {
                    return Truth::No;
                }
                let known = Truth::any(look.game.needed_by(thing.id).iter().map(|(other, _)| look.other(one, *other)));
                if known == Truth::No && look.game.has_lost {
                    Truth::Unknown
                } else {
                    known
                }
            }
        }
    }

    /// The first part of it that isn't so, for the note of a finding.
    fn broken<'c>(&'c self, look: &Look, thing: &Thing) -> &'c Self {
        match self {
            Self::All(all) => {
                let wrong = all.iter().find(|one| one.ask(look, thing) == Truth::No);
                wrong.map_or(self, |one| one.broken(look, thing))
            }
            _ => self,
        }
    }

    /// The line of the script that makes this true, or that makes it false.
    fn line(&self, look: &Look, thing: &Thing, is_true: bool) -> Option<u32> {
        let about = look.game.about(thing.id)?;
        match self {
            Self::All(all) | Self::Any(all) => all.iter().find_map(|one| one.line(look, thing, is_true)),
            Self::Not(one) => one.line(look, thing, !is_true),
            Self::Exports(wanted) => find(&about.gives, &wanted.name, &look.steps).ok()?.line,
            Self::Every(wanted) if !is_true => {
                let mut fields = about.gives.fields.iter();
                fields
                    .find(|field| fits(&wanted.name, &field.name, &look.steps) && wanted.holds(field) == Truth::No)?
                    .line
            }
            Self::Requires(one) if is_true => {
                let is_it = |(other, _): &(usize, u32)| look.other(one, *other) == Truth::Yes;
                about.needs().filter(is_it).map(|(_, line)| line).min()
            }
            _ => None,
        }
    }
}

impl Look<'_> {
    /// Asks about what a module gives.
    fn given(&self, thing: &Thing, ask: impl FnOnce(&About) -> Truth) -> Truth {
        if thing.kind != Some(Kind::Module) {
            return Truth::No;
        }
        self.game.about(thing.id).map_or(Truth::Unknown, ask)
    }
    fn other(&self, cond: &Cond, id: usize) -> Truth {
        self.game.thing(id).map_or(Truth::Unknown, |thing| cond.ask(self, thing))
    }
}

/// Something that isn't as a rule wants it.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    /// Where the rule is in the list.
    pub rule: usize,
    pub thing: usize,
    pub line: Option<u32>,
    pub note: String,
}

/// How it went for one rule, if there is something to say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trouble {
    pub rule: usize,
    /// It took too long, so nothing that it found counts.
    pub is_stopped: bool,
    /// For so many things nobody knows whether they are as they should be.
    pub unknown: usize,
    /// So many more were found than are shown.
    pub more: usize,
}

#[derive(Default, Debug, PartialEq)]
pub struct Outcome {
    pub found: Vec<Found>,
    pub trouble: Vec<Trouble>,
}

/// Looks at the game with all rules. `budget` is the one of the whole check, and only says whether that was stopped.
///
/// # Errors
/// If the check was stopped.
pub fn look(rules: &[Rule], game: &Game, budget: &Budget) -> Result<Outcome, Over> {
    look_within(rules, game, budget, STEPS_OF_RULE, STEPS_OF_ALL)
}

/// The same with other limits.
pub fn look_within(rules: &[Rule], game: &Game, budget: &Budget, each: u64, all: u64) -> Result<Outcome, Over> {
    let mut outcome = Outcome::default();
    let mut left = all;
    for (number, rule) in rules.iter().enumerate() {
        if budget.is_cancelled() {
            return Err(Over::Cancelled);
        }
        let steps = each.min(left);
        let mut own = Budget::default();
        own.steps = steps;
        let own = Arc::new(own);
        let mut trouble = Trouble { rule: number, is_stopped: false, unknown: 0, more: 0 };
        let done = if steps == 0 { Err(Over::Steps) } else { budget::within(&own, || rule.look(number, game)) };
        match done {
            Ok((mut found, unknown, spent)) => {
                left = left.saturating_sub(spent);
                trouble.unknown = unknown;
                trouble.more = found.len().saturating_sub(MOST_FOUND);
                found.truncate(MOST_FOUND);
                outcome.found.append(&mut found);
            }
            Err(_) => {
                left = left.saturating_sub(steps);
                trouble.is_stopped = true;
            }
        }
        if trouble.is_stopped || trouble.unknown > 0 || trouble.more > 0 {
            outcome.trouble.push(trouble);
        }
    }
    Ok(outcome)
}

impl Rule {
    fn look(&self, number: usize, game: &Game) -> (Vec<Found>, usize, u64) {
        let look = Look { game, steps: Steps::default() };
        let (mut found, mut unknown) = (Vec::new(), 0);
        for thing in &game.things {
            let about = self.about.ask(&look, thing);
            if about == Truth::No {
                continue;
            }
            match (about, self.must.ask(&look, thing)) {
                (_, Truth::Yes) => {}
                (Truth::Yes, Truth::No) => {
                    let broken = self.must.broken(&look, thing);
                    let line = broken.line(&look, thing, false).or_else(|| self.about.line(&look, thing, true));
                    let note = format!("This isn't so here: {}.", broken.words());
                    found.push(Found { rule: number, thing: thing.id, line, note });
                }
                _ => unknown += 1,
            }
        }
        (found, unknown, budget::spent())
    }
}
