//! What a written type means: which type a name stands for, what is in a table, and what a function takes and gives back.
//!
//! This is no type checker. It only follows what somebody wrote, one step at a time and only when asked, and everything
//! that it doesn't know is [`Thing::Any`]. It never works out the type of code by itself, and doesn't compare two types
//! with each other. Luau's own `luau-analyze` does all of that. A type of another script is [`Thing::Elsewhere`]: whoever
//! knows the other scripts can go on from there.

use crate::quick::{Map as HashMap, Set as HashSet};
use std::rc::Rc;

use crate::ast::*;
use crate::lint::roblox::{api, Api};

/// A written type, and what the names in it stand for: in `Box<Player>`, the T of `type Box<T> = {Value: T}` is a Player.
#[derive(Clone)]
pub struct Meant<'a> {
    pub note: &'a TypeNote,
    with: Option<Rc<With<'a>>>,
    /// Where it is written, if that isn't the script itself.
    pub book: Option<&'a Book<'a>>,
}

/// What somebody wrote about a library: its types, and the type of what it gives. See [`crate::own::library`].
pub struct Book<'a> {
    /// What people call the library.
    pub name: &'a str,
    aliases: HashMap<&'a str, Option<&'a Alias>>,
    pub gives: Option<&'a TypeNote>,
    /// Functions that change nothing: who calls one wants its result.
    pub pure: Vec<&'a str>,
}

impl<'a> Book<'a> {
    /// The type of what the library gives.
    pub fn meant(&'a self) -> Option<Meant<'a>> {
        Some(Meant { note: self.gives?, with: None, book: Some(self) })
    }

    pub fn new(name: &'a str, ast: &'a Ast, gives: &str, pure: Vec<&'a str>) -> Self {
        let mut aliases = aliases_of(ast);
        let gives = aliases.remove(gives).flatten().and_then(|alias| alias.value.as_ref());
        Self { name, aliases, gives, pure }
    }
}

/// The types of a script. Nothing for a name that two of them have, each in a part of the script.
fn aliases_of(ast: &Ast) -> HashMap<&str, Option<&Alias>> {
    let mut aliases = HashMap::default();
    ast.main.body.each_stat(&mut |stat| {
        if let StatKind::Type(alias) = &stat.kind {
            aliases.entry(&*alias.name).and_modify(|one| *one = None).or_insert(Some(&**alias));
        }
    });
    aliases
}

struct With<'a> {
    names: &'a [Generic],
    given: &'a [TypeNote],
    /// What the names in `given` stand for.
    outer: Option<Rc<With<'a>>>,
    /// Where `given` is written.
    book: Option<&'a Book<'a>>,
}

/// One of the things that a value of some type can be.
#[derive(Clone)]
pub enum Thing<'a> {
    /// Nobody says, or it isn't followed.
    Any,
    Nil,
    Bool,
    Number,
    Text,
    /// This very text. Only [`Types::words`] asks for these, for all others it is a [`Thing::Text`].
    Word(&'a [u8]),
    /// Something that Roblox makes: a class, a data type such as `Vector3`, or `EnumItem`.
    Object(&'static str),
    Table(Meant<'a>),
    Function(Meant<'a>),
    /// `A & B`: all of these at once.
    Both(Meant<'a>),
    /// `Shop.Item`: the module as this script calls it, and the name of the type.
    Elsewhere(&'a str, &'a str),
}

/// What a type says about one of its fields.
pub enum Field<'a> {
    Has(Meant<'a>),
    /// It isn't there. These are.
    Missing(Vec<&'a str>),
    Unknown,
}

/// How many names are followed for one answer. A type can go round in a circle, or double with every step.
const FAR: u32 = 100;

pub struct Types<'a> {
    api: &'static Api,
    /// Nothing for a name that two types have, each in a part of the script.
    aliases: HashMap<&'a str, Option<&'a Alias>>,
    /// The T of `function f<T>(x: T)`. It can be anything.
    open: HashSet<&'a str>,
    /// Descriptions of modules, by the names that this script has for them.
    pub books: HashMap<&'a str, &'a Book<'a>>,
}

impl<'a> From<&'a TypeNote> for Meant<'a> {
    fn from(note: &'a TypeNote) -> Self {
        Self { note, with: None, book: None }
    }
}

impl<'a> Meant<'a> {
    /// A type that is written inside this one.
    fn inner(&self, note: &'a TypeNote) -> Self {
        Self { note, with: self.with.clone(), book: self.book }
    }
}

impl<'a> Types<'a> {
    pub fn new(ast: &'a Ast) -> Self {
        let mut types =
            Self { api: api(), aliases: HashMap::default(), open: HashSet::default(), books: HashMap::default() };
        if ast.types.is_empty() {
            return types;
        }
        types.aliases = aliases_of(ast);
        let functions = ast.functions();
        let open = functions.into_iter().flatten().flat_map(|func| &func.generics).map(|one| &*one.name);
        types.open.extend(open);
        types
    }

    /// Everything that a value of this type can be.
    pub fn things(&self, meant: &Meant<'a>) -> Vec<Thing<'a>> {
        let mut things = self.exact_things(meant);
        for thing in &mut things {
            if matches!(thing, Thing::Word(_)) {
                *thing = Thing::Text;
            }
        }
        things
    }

    fn exact_things(&self, meant: &Meant<'a>) -> Vec<Thing<'a>> {
        let (mut things, mut left) = (Vec::new(), FAR);
        self.add_things(meant.clone(), &mut left, &mut things);
        things
    }

    /// The only texts that a value of this type can be, if it can't be every text: `"easy" | "hard"`.
    pub fn words(&self, meant: &Meant<'a>) -> Option<Vec<&'a [u8]>> {
        let things = self.exact_things(meant);
        let is_other =
            |thing: &Thing| matches!(thing, Thing::Text | Thing::Any | Thing::Both(_) | Thing::Elsewhere(..));
        if things.iter().any(is_other) {
            return None;
        }
        let words = things.iter().filter_map(|thing| if let Thing::Word(word) = thing { Some(*word) } else { None });
        let words: Vec<_> = words.collect();
        (!words.is_empty()).then_some(words)
    }

    /// Whether the type says that there may be no value.
    pub fn is_optional(&self, meant: &Meant<'a>) -> bool {
        let things = self.things(meant);
        let is_nil = |thing: &Thing| matches!(thing, Thing::Nil);
        things.iter().any(is_nil)
            && !things.iter().all(is_nil)
            && !things.iter().any(|thing| matches!(thing, Thing::Any))
    }

    /// The fields that a table of this type always has, unless the type says more about it than that.
    pub fn needed(&self, meant: &Meant<'a>) -> Vec<&'a str> {
        let Some(Thing::Table(table)) = self.one(meant) else { return Vec::new() };
        let TypeKind::Table(fields) = &table.note.kind else { return Vec::new() };
        let is_needed = |field: &&'a TypeField| {
            let things = self.things(&table.inner(&field.value));
            !things.iter().any(|thing| matches!(thing, Thing::Nil | Thing::Any | Thing::Elsewhere(..)))
        };
        let names = fields.iter().filter(is_needed).filter_map(|field| match &field.key {
            TypeKey::Name(name) => Some(&**name),
            _ => None,
        });
        names.collect()
    }

    /// The forms of a function that can be called in several ways: `((number) -> number) & ((string) -> string)`.
    pub fn forms(&self, meant: &Meant<'a>) -> Option<Vec<Meant<'a>>> {
        let Some(Thing::Both(both)) = self.one(meant) else { return None };
        let TypeKind::Both(parts) = &both.note.kind else { return None };
        let is_function = |part: &Meant<'a>| matches!(self.one(part), Some(Thing::Function(_)));
        let forms: Vec<_> = parts.iter().map(|part| both.inner(part)).collect();
        forms.iter().all(is_function).then_some(forms)
    }

    /// Whether a name stands for a type here, as far as this can tell.
    pub fn is_type(&self, name: &str) -> bool {
        const OTHERS: [&str; 24] = [
            "nil",
            "boolean",
            "number",
            "string",
            "any",
            "unknown",
            "never",
            "thread",
            "buffer",
            "table",
            "vector",
            "userdata",
            "integer",
            "keyof",
            "rawkeyof",
            "index",
            "rawget",
            "getmetatable",
            "setmetatable",
            "getfenv",
            "types",
            "class",
            "object",
            "extern",
        ];
        OTHERS.contains(&name) || self.aliases.contains_key(name) || self.api.types.contains_key(name)
    }

    /// The names of the types that this script and Luau have.
    pub fn names(&self) -> impl Iterator<Item = &'a str> + '_ {
        self.aliases.keys().copied().chain(["boolean", "number", "string", "unknown", "thread", "buffer"])
    }

    /// What a value of this type is if it isn't nil, unless it can be one of several things.
    pub fn one(&self, meant: &Meant<'a>) -> Option<Thing<'a>> {
        let mut things = self.things(meant);
        things.retain(|thing| !matches!(thing, Thing::Nil));
        let first = things.pop()?;
        let is_same = |other: &Thing| match (&first, other) {
            (Thing::Object(a), Thing::Object(b)) => a == b,
            (Thing::Bool, Thing::Bool) | (Thing::Number, Thing::Number) | (Thing::Text, Thing::Text) => true,
            _ => false,
        };
        things.iter().all(is_same).then_some(first)
    }

    fn add_things(&self, meant: Meant<'a>, left: &mut u32, things: &mut Vec<Thing<'a>>) {
        if *left == 0 {
            return things.push(Thing::Any);
        }
        *left -= 1;
        let thing = match &meant.note.kind {
            TypeKind::Nil => Thing::Nil,
            TypeKind::Bool(_) => Thing::Bool,
            TypeKind::Text(text) => Thing::Word(text),
            TypeKind::Table(_) => Thing::Table(meant),
            TypeKind::Function { .. } => Thing::Function(meant),
            TypeKind::Both(_) => Thing::Both(meant),
            TypeKind::Typeof(_) | TypeKind::Pack(_) | TypeKind::Rest(_) | TypeKind::Generic(_) => Thing::Any,
            TypeKind::Optional(inner) => {
                self.add_things(meant.inner(inner), left, things);
                Thing::Nil
            }
            TypeKind::Union(all) => return all.iter().for_each(|one| self.add_things(meant.inner(one), left, things)),
            TypeKind::Name { module: Some(module), name, args } => {
                let book = self.books.get(&**module).filter(|_| meant.book.is_none());
                if let Some(next) = book.and_then(|book| self.in_book(&meant, book, name, args)) {
                    return self.add_things(next, left, things);
                }
                let is_enum = &**module == "Enum" && self.api.enums.contains_key(&**name);
                if is_enum {
                    Thing::Object("EnumItem")
                } else if args.is_empty() {
                    Thing::Elsewhere(module, name)
                } else {
                    Thing::Any
                }
            }
            TypeKind::Name { module: None, name, args } => match self.look_up(&meant, name, args) {
                Some(Some(next)) => return self.add_things(next, left, things),
                Some(None) => Thing::Any,
                None => self.built_in(name),
            },
        };
        things.push(thing);
    }

    /// The type that a name stands for in this script. Some(None) if the script gives it a meaning that isn't known.
    fn look_up(&self, meant: &Meant<'a>, name: &str, args: &'a [TypeNote]) -> Option<Option<Meant<'a>>> {
        if let Some(with) = &meant.with {
            if let Some(at) = with.names.iter().position(|one| &*one.name == name) {
                // One "..." in front can take several of them.
                let is_clear = !with.names[..=at].iter().any(|one| one.is_pack);
                let given = with.given.get(at).filter(|_| is_clear);
                return Some(given.map(|note| Meant { note, with: with.outer.clone(), book: with.book }));
            }
        }
        if let Some(book) = meant.book {
            return book.aliases.contains_key(name).then(|| self.in_book(meant, book, name, args));
        }
        if self.open.contains(name) {
            return Some(None);
        }
        let alias = *self.aliases.get(name)?;
        Some(alias.and_then(|alias| from_alias(meant, alias, args, None)))
    }

    fn in_book(&self, meant: &Meant<'a>, book: &'a Book<'a>, name: &str, args: &'a [TypeNote]) -> Option<Meant<'a>> {
        from_alias(meant, (*book.aliases.get(name)?)?, args, Some(book))
    }

    fn built_in(&self, name: &str) -> Thing<'a> {
        match name {
            "nil" => Thing::Nil,
            "boolean" => Thing::Bool,
            "number" => Thing::Number,
            "string" => Thing::Text,
            _ => self.api.types.get_key_value(name).map_or(Thing::Any, |(name, _)| Thing::Object(name)),
        }
    }

    /// The type of a field, if the value is a table.
    pub fn field(&self, meant: &Meant<'a>, name: &str) -> Field<'a> {
        self.near_field(meant, name, 0)
    }

    fn near_field(&self, meant: &Meant<'a>, name: &str, depth: u32) -> Field<'a> {
        match self.one(meant) {
            Some(Thing::Table(table)) => {
                let TypeKind::Table(fields) = &table.note.kind else { return Field::Unknown };
                let mut names = Vec::new();
                let mut is_open = false;
                for field in fields {
                    match &field.key {
                        TypeKey::Name(one) if &**one == name => return Field::Has(table.inner(&field.value)),
                        TypeKey::Name(one) => names.push(&**one),
                        TypeKey::Of(_) | TypeKey::List => is_open = true,
                    }
                }
                if is_open {
                    Field::Unknown
                } else {
                    Field::Missing(names)
                }
            }
            Some(Thing::Both(both)) if depth < 10 => {
                let TypeKind::Both(parts) = &both.note.kind else { return Field::Unknown };
                let mut found = parts.iter().map(|part| self.near_field(&both.inner(part), name, depth + 1));
                found.find(|field| matches!(field, Field::Has(_))).unwrap_or(Field::Unknown)
            }
            _ => Field::Unknown,
        }
    }

    /// The types of the keys and the values of a table that holds many of the same kind. A list has no type for its keys:
    /// they are numbers.
    pub fn items(&self, meant: &Meant<'a>) -> Option<(Option<Meant<'a>>, Meant<'a>)> {
        let Some(Thing::Table(table)) = self.one(meant) else { return None };
        let TypeKind::Table(fields) = &table.note.kind else { return None };
        let [TypeField { key, value, .. }] = fields.as_slice() else { return None };
        match key {
            TypeKey::Name(_) => None,
            TypeKey::Of(key) => Some((Some(table.inner(key)), table.inner(value))),
            TypeKey::List => Some((None, table.inner(value))),
        }
    }

    /// The type of a parameter, counted from 0, if the value is a function.
    pub fn param(&self, meant: &Meant<'a>, at: usize) -> Option<Meant<'a>> {
        let Some(Thing::Function(function)) = self.one(meant) else { return None };
        let TypeKind::Function { params, .. } = &function.note.kind else { return None };
        self.of_several(&function, params, at)
    }

    /// The type of one of the values that a function gives back, counted from 0, if the value is a function.
    pub fn result(&self, meant: &Meant<'a>, at: usize) -> Option<Meant<'a>> {
        let Some(Thing::Function(function)) = self.one(meant) else { return None };
        let TypeKind::Function { returns, .. } = &function.note.kind else { return None };
        self.nth(&function.inner(returns), at)
    }

    /// The type of one value of several, counted from 0.
    pub fn nth(&self, pack: &Meant<'a>, at: usize) -> Option<Meant<'a>> {
        match &pack.note.kind {
            TypeKind::Pack(all) => self.of_several(pack, all, at),
            _ => self.of_several(pack, std::slice::from_ref(pack.note), at),
        }
    }

    /// The same for a list of types, whose last one can stand for more than one value.
    fn of_several(&self, around: &Meant<'a>, all: &'a [TypeNote], at: usize) -> Option<Meant<'a>> {
        let last = all.len().checked_sub(1)?;
        let note = &all[at.min(last)];
        match &note.kind {
            TypeKind::Rest(inner) => Some(around.inner(inner)),
            TypeKind::Generic(name) => {
                let with = around.with.as_ref()?;
                let place = with.names.iter().position(|one| one.is_pack && one.name == *name)?;
                // Only the last one, because the ones before it could have any number of types.
                let given = with.given.get(place..).filter(|_| place + 1 == with.names.len())?;
                let given = match given {
                    [TypeNote { kind: TypeKind::Pack(inner), .. }] => &inner[..],
                    _ => given,
                };
                let note = given.get(at - at.min(last))?;
                let is_plain = !matches!(note.kind, TypeKind::Rest(_) | TypeKind::Generic(_));
                is_plain.then(|| Meant { note, with: with.outer.clone(), book: with.book })
            }
            _ => (at <= last).then(|| around.inner(note)),
        }
    }
}

/// What a name stands for that was found as `alias`, when it is written in `meant` with these arguments.
fn from_alias<'a>(
    meant: &Meant<'a>,
    alias: &'a Alias,
    args: &'a [TypeNote],
    book: Option<&'a Book<'a>>,
) -> Option<Meant<'a>> {
    let with = With { names: &alias.generics, given: args, outer: meant.with.clone(), book: meant.book };
    Some(Meant { note: alias.value.as_ref()?, with: Some(Rc::new(with)), book })
}

/// How many values there are at least and at most, if every one of them is written down. `is_optional` tells whether a
/// value may be missing.
pub fn count<'a>(pack: &'a TypeNote, is_optional: &dyn Fn(&'a TypeNote) -> bool) -> (usize, Option<usize>) {
    let all = match &pack.kind {
        TypeKind::Pack(all) => &all[..],
        _ => std::slice::from_ref(pack),
    };
    let is_plain = |note: &TypeNote| !matches!(note.kind, TypeKind::Rest(_) | TypeKind::Generic(_));
    let plain = all.iter().take_while(|note| is_plain(note)).count();
    let least = all[..plain].iter().rposition(|note| !is_optional(note)).map_or(0, |last| last + 1);
    (least, (plain == all.len()).then_some(plain))
}
