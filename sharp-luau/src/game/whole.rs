//! Everything that is known about the whole game, and who asks for which part of it.
//!
//! [`Game`] puts together what each script told about itself. It is always made again from scratch, in the order of
//! the scripts, and never repaired. What the checks read of it goes through [`Ask`], and only through it:
//!
//! - Every step of the analysis is a [`Step`] that lists the kinds of facts it reads. Reading another kind stops the
//!   program, so the list can't become wrong quietly.
//! - The check of a script writes down which facts it asked for ([`Cell`]), also when the answer was "nothing".
//!   When the game changes, [`changed`] tells which facts are different, and a script has to be checked again exactly
//!   if it asked for one of these.
//!
//! A function of another script is only ever found through a list, such as all functions with one name. So a list
//! counts as different when one of its functions does, and nobody has to write down each function.

use std::cell::RefCell;
use std::hash::Hash;
use std::hash::Hasher;
use std::sync::{Arc, OnceLock};

use super::facts::{
    Dispatch, Facts, File, FileId, Given, How, Id, Key, Listener, Own, Reader, Record, Requires, Target, Which,
};
use super::follow::{is_for_all, related, says_little};
use super::known::Known;
use super::learn::Learned;
use super::links::{mention, Heard, Module, Typed};
use super::places::{is_in, Aims};
use super::shape::{self, print};
use super::side::Side;
use super::timings::{self, Part};
use super::util::{Map, Ordered, Quick, Set};
use super::weigh::{weigh, Seen, Weigh};
use crate::messages::Message;
use crate::picture::Sort;
use crate::sources::{Given as Gives, Kind as Thing};

/// The kinds of facts, one bit for each.
pub type Kinds = u32;
/// All functions with one name.
pub const NAMED: Kinds = 1;
/// The functions with one name in a module, or in `_G`.
pub const FUNCTION: Kinds = 1 << 1;
/// All functions of a module.
pub const FUNCTIONS: Kinds = 1 << 2;
/// The function that a module is.
pub const WHOLE: Kinds = 1 << 3;
/// The module with a name, in any case.
pub const ANY_CASE: Kinds = 1 << 4;
/// The scripts that extend a class.
pub const CHILDREN: Kinds = 1 << 5;
/// What a script says about itself as a whole.
pub const HEAD: Kinds = 1 << 6;
/// What a name means inside another script.
pub const SIBLING: Kinds = 1 << 7;
/// Who uses a stored value, or listens to an event, inside another script.
pub const INSIDE: Kinds = 1 << 8;
/// Who uses a stored value anywhere.
pub const READERS: Kinds = 1 << 9;
/// Who listens to an event anywhere.
pub const LISTENERS: Kinds = 1 << 10;
/// Whether a function with this name registers handlers.
pub const REGISTRAR: Kinds = 1 << 11;
/// Whether something requires a module.
pub const REQUIRED: Kinds = 1 << 12;
/// What runs before the handlers of a router.
pub const BEFORE: Kinds = 1 << 13;
/// How commands that are loaded in a loop are run.
pub const DISPATCH: Kinds = 1 << 14;
/// The functions that change a store, and what is filtered before them.
pub const REDUCERS: Kinds = 1 << 15;
/// Names of value objects that hold an asset number.
pub const NUMBER: Kinds = 1 << 16;
/// Whether something saves when the server closes.
pub const CLOSES: Kinds = 1 << 17;
/// Whether something runs functions with this name inside pcall.
pub const PROTECTED: Kinds = 1 << 18;
/// What a module gives to others.
pub const GIVES: Kinds = 1 << 19;
/// Whether another script adds a function to a module.
pub const PATCHED: Kinds = 1 << 20;
/// Who listens to a remote.
pub const HEARD: Kinds = 1 << 21;
/// Whether a name is anywhere in the game.
pub const MENTIONED: Kinds = 1 << 22;
/// The text and the full name of a script, for showing a line of it.
pub const TEXT: Kinds = 1 << 23;
/// What each script gives to pcall and to helpers.
pub const HANDED: Kinds = 1 << 24;
/// What each module loads.
pub const LOADS: Kinds = 1 << 25;
/// What a function does together with all that it calls.
pub const DOES: Kinds = 1 << 26;
/// Whether a function runs inside pcall.
pub const SAFE: Kinds = 1 << 27;
/// The modules that can't be loaded without each other.
pub const KNOT: Kinds = 1 << 28;
/// Whether every function with a name belongs to objects, and to which.
pub const METHODS: Kinds = 1 << 29;

/// One step of the analysis: which facts about the game it reads, and which it makes.
pub struct Step {
    name: &'static str,
    reads: Kinds,
    /// Only the tests look at this: what a step reads has to be made by one before it.
    #[cfg_attr(not(test), expect(dead_code))]
    makes: Kinds,
}

#[cfg(test)]
impl Step {
    pub fn reads(&self) -> Kinds {
        self.reads
    }
}

/// What the functions that a call could mean depend on.
const CALLS: Kinds = NAMED | FUNCTION | FUNCTIONS | WHOLE | ANY_CASE | CHILDREN | HEAD | SIBLING | GIVES;

/// Puts together what the scripts told about themselves.
#[cfg_attr(not(test), expect(dead_code))]
pub const JOIN: Step = Step { name: "join", reads: 0, makes: ((1 << 26) - 1) | METHODS };
/// `known.rs`
pub const KNOWN: Step = Step { name: "known", reads: CALLS, makes: DOES };
/// `find_safe` in `follow.rs`
pub const PROTECT: Step = Step { name: "protect", reads: CALLS | HANDED | DOES, makes: SAFE };
/// [`knots`]
pub const TIE: Step = Step { name: "tie", reads: GIVES | LOADS, makes: KNOT };
/// What the steps read that work out what follows from the whole game. If nothing of this is different, and every script
/// has the same functions, that stays as it is.
pub const FOLLOWS: Kinds = KNOWN.reads | PROTECT.reads | TIE.reads;
/// Counting who needs whom, for somebody who asks.
pub const COUNTS: Step = Step { name: "counts", reads: LOADS | KNOT, makes: 0 };
/// Finding where something is used, for somebody who asks.
pub const USES: Step = Step { name: "uses", reads: LOADS | GIVES, makes: 0 };
/// The checks of one script.
pub const CHECK: Step = Step {
    name: "check",
    reads: CALLS
        | METHODS
        | INSIDE
        | READERS
        | LISTENERS
        | REGISTRAR
        | REQUIRED
        | BEFORE
        | DISPATCH
        | REDUCERS
        | NUMBER
        | CLOSES
        | PROTECTED
        | GIVES
        | PATCHED
        | HEARD
        | MENTIONED
        | TEXT
        | LOADS
        | DOES
        | SAFE
        | KNOT,
    makes: 0,
};

/// One fact that somebody can ask for: its kind, and the name that it is about. If two of them get the same number,
/// a script is checked once too often, and nothing is missed. The lowest five bits are the kind.
pub type Cell = u64;

fn cell(kind: Kinds, about: impl Hash) -> Cell {
    let mut hasher = Quick::default();
    about.hash(&mut hasher);
    hasher.finish() << 5 | u64::from(kind.trailing_zeros())
}
/// The kinds that these facts have.
pub fn kinds<'c>(cells: impl IntoIterator<Item = &'c Cell>) -> Kinds {
    cells.into_iter().fold(0, |all, cell| all | 1 << (cell & 31))
}
pub fn text_cell(number: usize) -> Cell {
    cell(TEXT, number)
}
pub fn number_cell(name: &str) -> Cell {
    cell(NUMBER, name)
}

/// Who asks, and what for.
pub struct Asker {
    step: &'static Step,
    asked: Option<RefCell<Set<Cell>>>,
}

impl Asker {
    pub fn new(step: &'static Step) -> Self {
        Self { step, asked: None }
    }
    /// One that writes down what it asks for.
    pub fn noting(step: &'static Step) -> Self {
        Self { step, asked: Some(RefCell::default()) }
    }
    pub fn asked(self) -> Box<[Cell]> {
        self.asked.map_or_else(Box::default, |asked| asked.into_inner().into_iter().collect())
    }
    fn may(&self, kind: Kinds) {
        assert!(self.step.reads & kind == kind, "the step {:?} doesn't say that it reads {kind:#b}", self.step.name);
    }
    fn note(&self, kind: Kinds, about: impl Hash) {
        self.may(kind);
        if let Some(asked) = &self.asked {
            asked.borrow_mut().insert(cell(kind, about));
        }
    }
}

/// All functions with one name, if each of them is written like "function Owner:name()".
#[derive(Default)]
pub struct Methods<'a> {
    owners: Set<&'a str>,
    lower_owners: Set<String>,
    /// One of them is something else.
    has_other: bool,
    /// The most parameters that one of them has.
    pub most: usize,
}

weigh!(Methods<'_> { owners, lower_owners } has_other, most);
weigh!(Derived { known, safe, knots });
weigh!(Game<'_> { scripts, numbers, starts, by_name, methods, by_module, modules, lower_names, listeners, readers,
    protected, before, asset_numbers, registrars, required, needed_by, dispatch, children, reducers, cleaned, patched,
    heard, sends, lenders, derived } size, closes);

impl<'a> Methods<'a> {
    fn add(&mut self, record: &Record<'a>) {
        self.has_other |= !record.method;
        self.most = self.most.max(record.params.len());
        if let Some(owner) = record.owner.filter(|_| !self.has_other) {
            if self.owners.insert(owner) {
                self.lower_owners.insert(owner.to_ascii_lowercase());
            }
        }
    }
    /// Is this the name of an owner, but written in another way, like "profile" for Profile?
    pub fn is_object(&self, name: &str) -> bool {
        !self.owners.contains(name) && self.lower_owners.contains(&name.to_ascii_lowercase())
    }
}

/// What follows from all scripts together, and doesn't change when only lines moved.
#[derive(Default)]
pub struct Derived {
    known: Known,
    /// For each function, whether it runs inside pcall.
    safe: Vec<bool>,
    /// For the number of each module that is needed, over some way, by itself: which group it is in, and a number for the
    /// group.
    knots: Map<u32, (u32, u64)>,
}

/// What can stay of the game before.
pub enum Old {
    Nothing,
    /// The scripts at these places have other calls, but every script has the same functions as before.
    Functions(Derived, Vec<usize>),
    /// Only lines are different.
    All(Derived),
}

#[derive(Default)]
pub struct Game<'a> {
    scripts: Vec<Arc<Learned<'a>>>,
    /// The number of each script, which stays the same when others come and go.
    numbers: Vec<usize>,
    /// The position of the first function of each script among all functions.
    starts: Vec<u32>,
    size: usize,
    by_name: Map<&'a str, Vec<Id>>,
    methods: Map<&'a str, Methods<'a>>,
    by_module: Map<&'a str, Ordered<&'a str, Vec<Id>>>,
    modules: Map<&'a str, Vec<FileId>>,
    lower_names: Map<String, &'a str>,
    listeners: Map<Key, Vec<(FileId, Listener<'a>)>>,
    /// The scripts that read each stored value.
    readers: Map<Key, Vec<FileId>>,
    protected: Set<&'a str>,
    before: Map<&'a str, Vec<(Which, FileId, Given<'a>)>>,
    asset_numbers: Arc<Set<String>>,
    registrars: Set<&'a str>,
    required: Set<(&'a str, Which)>,
    /// The scripts that need each module, once somebody asks.
    needed_by: OnceLock<Map<String, Vec<FileId>>>,
    dispatch: Dispatch<'a>,
    children: Map<&'a str, Vec<(Target<'a>, FileId)>>,
    reducers: Vec<Id>,
    cleaned: Ordered<&'a str, (FileId, How<'a>)>,
    closes: bool,
    patched: Map<(&'a str, &'a str), Vec<Which>>,
    /// The script, and the position in its list.
    heard: Map<&'a str, (FileId, usize)>,
    /// The messages to the server through each remote: the script, and the position in its list.
    sends: Map<&'a str, Vec<(FileId, usize)>>,
    /// The scripts that change which names another function knows.
    lenders: Vec<FileId>,
    derived: Derived,
}

fn is_reducer(record: &Record) -> bool {
    let first = record.params.first().map_or("", |first| *first);
    record.params.len() >= 2 && (first.eq_ignore_ascii_case("state") || first.eq_ignore_ascii_case("_state"))
}
fn is_shared(record: &Record) -> bool {
    matches!(record.owner, Some("_G" | "shared"))
}

impl<'a> Game<'a> {
    /// Puts together what was learned about every script. They must be in order, and `numbers` are theirs.
    pub fn new(scripts: Vec<Arc<Learned<'a>>>, numbers: Vec<usize>, asset_numbers: Arc<Set<String>>, old: Old) -> Self {
        let _timer = timings::part(Part::Join);
        let mut game = Self { numbers, asset_numbers, ..Self::default() };
        for (script, id) in scripts.iter().zip(0..) {
            game.add(script, id);
        }
        game.scripts = scripts;
        if let Old::All(derived) = old {
            game.derived = derived;
        } else {
            let _timer = timings::part(Part::Connect);
            if let Old::Functions(derived, scripts) = old {
                game.derived.known = derived.known.after_new_calls(&game, &scripts);
            }
            game.derived.knots = knots(game.ask(&Asker::new(&TIE)));
            game.derived.safe = super::follow::find_safe(game.ask(&Asker::new(&PROTECT)));
        }
        game
    }

    fn add(&mut self, script: &Learned<'a>, id: FileId) {
        let (file, module) = (&script.file, script.file.module);
        self.starts.push(self.size as u32);
        self.size += file.records.len();
        for (index, record) in file.records.iter().enumerate() {
            let is_main = index + 1 == file.records.len();
            let id = Id { file: id, index };
            if is_reducer(record) {
                self.reducers.push(id);
            }
            let Some(name) = record.name.filter(|_| !is_main) else { continue };
            self.by_name.entry(name).or_default().push(id);
            self.methods.entry(name).or_default().add(record);
            if is_shared(record) {
                self.by_module.entry("_G").or_default().entry(&name).push(id);
            }
            if let Some(module) = module {
                self.by_module.entry(module).or_default().entry(&name).push(id);
            }
            if !record.registers.is_empty() {
                self.registrars.insert(name);
            }
        }
        if let Some(module) = module {
            self.modules.entry(module).or_default().push(id);
            if self.by_module.contains_key(module) {
                self.lower_names.insert(module.to_ascii_lowercase(), module);
            }
        }
        for (key, listeners) in &file.listeners.items {
            let list = self.listeners.entry(key.clone()).or_default();
            list.extend(listeners.iter().map(|listener| (id, listener.clone())));
        }
        for (key, _) in &file.readers.items {
            // Most keys are there already, and a copy of one costs more than to look for it twice.
            match self.readers.get_mut(key) {
                Some(files) => files.push(id),
                None => _ = self.readers.insert(key.clone(), vec![id]),
            }
        }
        self.required.extend(file.requires.0.iter().map(|target| (target.name, target.which)));
        for (part, how) in &file.cleans {
            self.cleaned.insert(part, (id, how.clone()));
        }
        for base in &file.extends {
            self.children.entry(base.word()).or_default().push((*base, id));
        }
        self.protected.extend(&script.protected);
        for (module, given) in &script.before {
            self.before.entry(module.name).or_default().push((module.which, id, given.clone()));
        }
        let (all, new) = (&mut self.dispatch, &script.dispatch);
        all.names.extend(&new.names);
        all.any |= new.any;
        all.limited |= new.limited;
        all.checked |= new.checked;
        all.field = new.field.or(all.field);
        all.folders.extend(new.folders.iter().cloned());
        self.closes |= script.closes;
        if script.links.lends {
            self.lenders.push(id);
        }
        for (module, function) in &script.links.patched {
            self.patched.entry((module.name, function)).or_default().push(module.which);
        }
        for (index, (remote, _)) in script.links.sends.iter().enumerate() {
            self.sends.entry(remote).or_default().push((id, index));
        }
        self.heard.extend(script.links.heard.iter().enumerate().map(|(index, (name, _))| (*name, (id, index))));
    }

    pub fn ask<'w>(&'w self, asker: &'w Asker) -> Ask<'w, 'a> {
        Ask { game: self, asker }
    }

    pub fn place(&self, id: Id) -> usize {
        self.starts[id.file as usize] as usize + id.index
    }
    /// The functions with each name.
    pub fn names(&self) -> impl Iterator<Item = &[Id]> {
        self.by_name.values().map(Vec::as_slice)
    }
    /// Where the functions of a script are among all functions.
    pub fn places(&self, script: usize) -> std::ops::Range<usize> {
        let end = self.starts.get(script + 1).map_or(self.size, |start| *start as usize);
        self.starts[script] as usize..end
    }
    pub fn size(&self) -> usize {
        self.size
    }

    pub fn set_asset_numbers(&mut self, numbers: Arc<Set<String>>) {
        self.asset_numbers = numbers;
    }

    /// What can be used again if only lines change.
    pub fn into_derived(self) -> Derived {
        self.derived
    }

    /// Which facts about functions somebody asked for: see [`Known::solved`].
    pub fn solved(&self) -> u32 {
        self.derived.known.solved()
    }

    /// For each function, which of the facts in `solved` it has. The highest bit is for running inside pcall.
    pub fn marks(&self, solved: u32) -> Marks {
        let mut bits = self.derived.known.marks(self, solved);
        for (bits, safe) in bits.iter_mut().zip(&self.derived.safe) {
            *bits |= u32::from(*safe) << 31;
        }
        Marks { starts: self.starts.clone(), bits, knots: self.derived.knots.clone() }
    }
}

/// What followed from the whole game about each function and module, to compare it with later.
#[derive(Default)]
pub struct Marks {
    starts: Vec<u32>,
    bits: Vec<u32>,
    knots: Map<u32, (u32, u64)>,
}

impl Marks {
    /// The ones of the script at this position.
    pub fn of(&self, file: usize) -> &[u32] {
        let end = self.starts.get(file + 1).map_or(self.bits.len(), |start| *start as usize);
        &self.bits[self.starts[file] as usize..end]
    }

    /// The modules that are tied to others in another way than before.
    pub fn retied(&self, before: &Self, cells: &mut Set<Cell>) {
        for (one, other) in [(self, before), (before, self)] {
            let is_new = |(number, (_, print)): &(&u32, &(u32, u64))| {
                other.knots.get(*number).is_none_or(|(_, old)| old != print)
            };
            cells.extend(one.knots.iter().filter(is_new).map(|(number, _)| cell(KNOT, number)));
        }
    }
}

/// A part of an action, and the script that filters it before the functions that change a store.
pub type Clean<'a> = (&'a str, (FileId, How<'a>));

/// Who asks about the game. Every way to read something about it is here, and says so to the asker.
#[derive(Clone, Copy)]
pub struct Ask<'w, 'a> {
    game: &'w Game<'a>,
    asker: &'w Asker,
}

/// What a script says about itself as a whole.
#[derive(Clone, Copy)]
pub struct Head<'w, 'a> {
    pub module: Option<&'a str>,
    pub number: u32,
    pub limited: bool,
    pub reduces: bool,
    pub watches: bool,
    pub side: Side,
    pub requires: &'w Requires<'a>,
}

impl<'w, 'a> Head<'w, 'a> {
    pub fn new(file: &'w File<'a>) -> Self {
        let File { module, number, limited, reduces, watches, side, ref requires, .. } = *file;
        Self { module, number, limited, reduces, watches, side, requires }
    }
}

impl<'a> Head<'_, 'a> {
    /// The script as a module.
    pub fn itself(&self) -> Option<Target<'a>> {
        self.module.map(|name| Target::of(name, Which::Is(self.number)))
    }
}

/// Where a [`Target`] ends.
#[derive(Clone, Copy, Debug)]
pub struct Reached<'a> {
    /// The last module on the way that is known.
    pub module: Target<'a>,
    /// A part of it that isn't a module itself, or of which nobody knows what it is.
    pub part: Option<&'a str>,
}

/// So many modules are looked through at most, to see whether one of them needs something that isn't there.
const MOST: usize = 500;
/// So many modules are looked at, one after the other, for one name.
const FARTHEST: usize = 8;

impl<'w, 'a> Ask<'w, 'a> {
    fn file(self, id: FileId) -> &'w File<'a> {
        &self.game.scripts[id as usize].file
    }
    fn number(self, id: FileId) -> usize {
        self.game.numbers[id as usize]
    }

    // Functions --------------------------------------------------------------------------------

    /// This needs no note, because the way to an `Id` goes through a list, and those have one.
    pub fn record(self, id: Id) -> &'w Record<'a> {
        &self.file(id.file).records[id.index]
    }
    pub fn named(self, name: &str) -> Option<&'w [Id]> {
        self.asker.note(NAMED, name);
        self.game.by_name.get(name).map(Vec::as_slice)
    }
    /// The functions with a name, if all of them belong to objects.
    pub fn methods(self, name: &str) -> Option<&'w Methods<'a>> {
        self.asker.note(METHODS, name);
        self.game.methods.get(name).filter(|methods| !methods.has_other)
    }
    /// The functions with a name in the script of a module, or in `_G`.
    pub fn function(self, module: Target, name: &str) -> &'w [Id] {
        self.asker.note(FUNCTION, (module.name, name));
        let all = self.game.by_module.get(module.name).and_then(|all| all.get(name));
        all.map_or(&[], |ids| self.meant(module, ids))
    }
    /// All functions in the script of a module, by their names.
    pub fn functions(self, module: Target<'a>) -> impl Iterator<Item = (&'a str, &'w [Id])> + use<'w, 'a> {
        self.asker.note(FUNCTIONS, module.name);
        let all = self.game.by_module.get(module.name).map_or(&[][..], |all| &all.items);
        all.iter().map(move |(name, ids)| (*name, self.meant(module, ids))).filter(|(_, ids)| !ids.is_empty())
    }
    /// Only those that are in the module that is meant. They are in the order of the scripts.
    fn meant(self, module: Target, ids: &'w [Id]) -> &'w [Id] {
        let number = match module.which {
            Which::ByName => return ids,
            Which::Is(number) => number,
            Which::Nowhere => return &[],
        };
        if let [only] = ids {
            return if self.number(only.file) == number as usize { ids } else { &[] };
        }
        let Some(file) = self.position(number) else { return &[] };
        let first = ids.partition_point(|id| id.file < file);
        let count = ids[first..].partition_point(|id| id.file == file);
        &ids[first..first + count]
    }
    fn position(self, number: u32) -> Option<FileId> {
        self.game.numbers.binary_search(&(number as usize)).ok().map(|at| at as FileId)
    }

    /// The function with a name that a module gives, also if it comes from another one: from one that it extends, or
    /// because it gives a function of that one a name.
    pub fn given(self, module: Target<'a>, name: &str) -> &'w [Id] {
        self.given_after(module, name, FARTHEST)
    }
    fn given_after(self, module: Target<'a>, name: &str, left: usize) -> &'w [Id] {
        let own = self.function(module, name);
        if !own.is_empty() || left == 0 || module.which == Which::Nowhere {
            return own;
        }
        let Some(info) = self.only_module(module) else { return own };
        if let Some(target) = info.holds.get(name) {
            let reached = self.reach_after(*target, left - 1);
            return match reached.part {
                Some(part) => self.given_after(reached.module, part, left - 1),
                None => own,
            };
        }
        let bases = info.is.iter().chain(&info.extends);
        let found = bases.map(|base| {
            let reached = self.reach_after(*base, left - 1);
            if reached.part.is_some() {
                &[][..]
            } else {
                self.given_after(reached.module, name, left - 1)
            }
        });
        found.into_iter().find(|ids| !ids.is_empty()).unwrap_or(own)
    }

    /// Follows what is taken out of a module: `All.Shop` is the Shop that All requires.
    pub fn reach(self, target: Target<'a>) -> Reached<'a> {
        self.reach_after(target, FARTHEST)
    }
    fn reach_after(self, target: Target<'a>, left: usize) -> Reached<'a> {
        let mut now = Reached { module: Target::of(target.name, target.which), part: None };
        if left == 0 {
            return now;
        }
        for (way, makes) in target.steps() {
            let info = if now.part.is_none() { self.info(now.module, left) } else { None };
            let held = info.and_then(|(_, info)| if makes { info.makes.get(way) } else { info.holds.get(way) });
            now = match held {
                Some(held) => self.reach_after(*held, left - 1),
                // "Pet.new()" makes a Pet, unless it says something else.
                None if makes => now,
                None => Reached { module: info.map_or(now.module, |(module, _)| module), part: Some(way) },
            };
        }
        now
    }
    /// The module that a function of another one gives back: "function Kit.shop() return require(script.Shop) end".
    pub fn handed_by(self, target: Target<'a>) -> Option<Target<'a>> {
        let (way, _) = target.steps().last().filter(|(_, makes)| *makes)?;
        let holder = if target.steps().count() == 1 { target.itself() } else { return None };
        let (_, info) = self.info(holder, FARTHEST)?;
        let held = info.makes.get(way).filter(|held| !held.is_made())?;
        let reached = self.reach(*held);
        reached.part.is_none().then_some(reached.module)
    }
    /// The module itself, or the one that it only is another name for.
    pub fn real(self, module: Target<'a>) -> Target<'a> {
        self.info(module, FARTHEST).map_or(module, |(module, _)| module)
    }
    /// The data store or the player that a module gives in this field, or by this function.
    pub fn thing(self, target: Target<'a>) -> Option<Thing> {
        if let [(table, false), (part, false)] = target.steps().collect::<Vec<_>>()[..] {
            let (_, info) = self.info(target.itself(), FARTHEST)?;
            let is_it = |given: &&Gives| given.name.split_once('.') == Some((table, part));
            return info.things.iter().find(is_it).map(|given| given.kind);
        }
        let reached = self.reach(target);
        let last = target.steps().last();
        let (name, is_result) = match (reached.part, last) {
            (Some(part), _) => (part, false),
            (None, Some((way, true))) => (way, true),
            (None, None) => ("", false),
            (None, Some(_)) => return None,
        };
        let info = self.only_module(reached.module)?;
        info.things.iter().find(|given| &*given.name == name && given.is_result == is_result).map(|given| given.kind)
    }
    /// What a module says about itself, or the one that it stands for: "return require(script.Real)".
    fn info(self, module: Target<'a>, left: usize) -> Option<(Target<'a>, &'w Module<'a>)> {
        let info = self.only_module(module)?;
        let Some(other) = info.is.filter(|_| left > 0) else { return Some((module, info)) };
        let reached = self.reach_after(other, left - 1);
        if reached.part.is_some() {
            None
        } else {
            self.info(reached.module, left - 1)
        }
    }

    pub fn whole(self, module: Target) -> Option<Id> {
        self.asker.note(WHOLE, module.name);
        let file = match module.which {
            Which::ByName => *self.game.modules.get(module.name)?.first()?,
            Which::Is(number) => self.position(number)?,
            Which::Nowhere => return None,
        };
        Some(Id { file, index: self.file(file).whole? })
    }
    /// The function that another module is, which this one gives under a name.
    pub fn held(self, module: Target<'a>, name: &str) -> Option<Id> {
        let held = self.only_module(module)?.holds.get(name)?;
        let reached = self.reach(*held);
        self.whole(reached.module).filter(|_| reached.part.is_none())
    }
    pub fn module_in_any_case(self, name: &str) -> Option<&'a str> {
        let name = name.to_ascii_lowercase();
        self.asker.note(ANY_CASE, &name);
        self.game.lower_names.get(&name).copied()
    }
    pub fn children(self, base: Target<'a>) -> impl Iterator<Item = FileId> + use<'w, 'a> {
        self.asker.note(CHILDREN, base.name);
        let all = self.game.children.get(base.name).map_or(&[][..], Vec::as_slice);
        let is_it = move |target: Target<'a>| {
            let which = if target.is_whole() { target.which } else { self.reach(target).module.which };
            which.meets(base.which)
        };
        all.iter().filter(move |(target, _)| is_it(*target)).map(|(_, id)| *id)
    }
    pub fn is_registrar(self, name: &str) -> bool {
        self.asker.note(REGISTRAR, name);
        self.game.registrars.contains(name)
    }
    /// What a function does, itself or through what it calls.
    pub fn does(self, id: Id, fact: Facts, exact_only: bool) -> bool {
        self.asker.may(DOES);
        self.game.derived.known.has(self.game, id, fact, exact_only)
    }
    /// How many of the functions that [`Ask::named`] gives do it.
    pub fn count_named(self, ids: &[Id], fact: Facts) -> usize {
        self.asker.may(DOES);
        self.game.derived.known.count_named(self.game, ids, fact)
    }
    /// The number of a function among all functions.
    pub fn place(self, id: Id) -> usize {
        self.game.place(id)
    }
    pub fn size(self) -> usize {
        self.game.size()
    }
    /// All functions, in order. Only for what looks at the whole game anyway.
    pub fn all_records(self) -> impl Iterator<Item = (FileId, &'w Record<'a>)> {
        let files = self.game.scripts.iter().zip(0..);
        files.flat_map(|(script, id)| script.file.records.iter().map(move |record| (id, record)))
    }

    // Inside another script --------------------------------------------------------------------

    pub fn head(self, id: FileId) -> Head<'w, 'a> {
        self.asker.note(HEAD, self.number(id));
        Head::new(self.file(id))
    }
    pub fn sibling(self, id: FileId, name: &str, own: Own) -> Option<usize> {
        self.asker.note(SIBLING, (self.number(id), name));
        self.file(id).sibling(name, own)
    }
    pub fn readers_in(self, id: FileId, key: &Key) -> &'w [Arc<Reader<'a>>] {
        self.asker.note(INSIDE, (0u8, self.number(id), key));
        self.file(id).readers.get(key).map_or(&[], Vec::as_slice)
    }
    pub fn listeners_in(self, id: FileId, key: &Key) -> &'w [Listener<'a>] {
        self.asker.note(INSIDE, (1u8, self.number(id), key));
        self.file(id).listeners.get(key).map_or(&[], Vec::as_slice)
    }

    // Stored values and events -----------------------------------------------------------------

    /// Everyone who uses a stored value, with what their scripts say about themselves.
    /// Everything that reads a stored value, in the scripts that share it with the one that `from` is about: see
    /// [`related`]. A name like "prices[]" can be in thousands of scripts that have nothing to do with each other.
    pub fn readers(self, from: Head<'w, 'a>, key: &str, closely: bool) -> Vec<(FileId, &'w Reader<'a>)> {
        self.asker.note(READERS, key);
        let Some(all) = self.game.readers.get(key) else { return Vec::new() };
        let is_shared = |id: FileId| {
            let to = Head::new(self.file(id));
            (from.module.is_none() || to.number != from.number) && related(from, to, key, closely)
        };
        let near = self.may_share(from, key, closely, all.len());
        let files = near.as_ref().unwrap_or(all).iter().copied().filter(|file| is_shared(*file));
        let readers = |file: FileId| {
            let own = self.file(file).readers.get(key).map_or(&[][..], Vec::as_slice);
            own.iter().map(move |reader| (file, &**reader))
        };
        files.flat_map(readers).collect()
    }

    /// The scripts that can be [`related`], in order. Nothing if that takes longer than to look at `most` of them.
    fn may_share(self, from: Head<'w, 'a>, key: &str, closely: bool, most: usize) -> Option<Vec<FileId>> {
        if most < 32 || is_for_all(key) || key.ends_with(".Value") || from.reduces {
            return None;
        }
        let needed_by = self.game.needed_by.get_or_init(|| {
            let mut all: Map<String, Vec<FileId>> = Map::default();
            for (script, id) in self.game.scripts.iter().zip(0..) {
                let mut last = "";
                for target in &script.file.requires.0 {
                    if target.name != std::mem::replace(&mut last, target.name) {
                        all.entry(target.name.to_owned()).or_default().push(id);
                    }
                }
            }
            all
        });
        let mut files: Vec<FileId> = Vec::new();
        let requires = || from.requires.0.iter().map(|target| target.name);
        let with_these = requires().filter_map(|module| self.game.modules.get(module));
        let with_this = from.module.and_then(|module| needed_by.get(module));
        let with_same = requires().filter(|_| !closely && !says_little(key)).filter_map(|module| needed_by.get(module));
        for some in with_these.chain(with_this).chain(with_same) {
            if files.len() + some.len() > most {
                return None;
            }
            files.extend(some);
        }
        files.sort_unstable();
        files.dedup();
        Some(files)
    }
    pub fn listeners(self, key: &str) -> impl Iterator<Item = (FileId, &'w Listener<'a>)> {
        self.asker.note(LISTENERS, key);
        self.game.listeners.get(key).into_iter().flatten().map(|(id, listener)| (*id, listener))
    }
    pub fn before(self, module: Target) -> impl Iterator<Item = (FileId, &'w Given<'a>)> {
        self.asker.note(BEFORE, module.name);
        let all = self.game.before.get(module.name).map_or(&[][..], Vec::as_slice);
        all.iter().filter(move |(which, ..)| which.meets(module.which)).map(|(_, id, given)| (*id, given))
    }
    pub fn dispatch(self) -> &'w Dispatch<'a> {
        self.asker.note(DISPATCH, ());
        &self.game.dispatch
    }
    /// The functions that change a store, and the parts of an action that are filtered before.
    pub fn reducers(self) -> (&'w [Id], &'w [Clean<'a>]) {
        self.asker.note(REDUCERS, ());
        (&self.game.reducers, &self.game.cleaned.items)
    }

    // The game as a whole ----------------------------------------------------------------------

    pub fn is_required(self, module: Target) -> bool {
        self.asker.note(REQUIRED, module.name);
        [Which::ByName, module.which].iter().any(|which| self.game.required.contains(&(module.name, *which)))
    }
    /// Whether any script loads modules without saying their names that this one can be among.
    pub fn may_load(self, module: &Aims) -> bool {
        self.asker.note(REQUIRED, "");
        self.game.scripts.iter().any(|script| module.is_in(&script.links.folders))
    }
    pub fn is_asset_number(self, name: &str) -> bool {
        self.asker.note(NUMBER, name);
        self.game.asset_numbers.contains(name)
    }
    pub fn closes(self) -> bool {
        self.asker.note(CLOSES, ());
        self.game.closes
    }
    pub fn is_name_protected(self, name: &str) -> bool {
        self.asker.note(PROTECTED, name);
        self.game.protected.contains(name)
    }
    /// Does this function of another script run inside pcall?
    pub fn is_safe(self, id: Id) -> bool {
        self.asker.may(SAFE);
        self.game.derived.safe[self.place(id)]
    }
    /// The same for the function that starts at a line of a script. While a fix is tried, the script has other
    /// functions than the game knows, but the lines are the same.
    pub fn is_line_safe(self, id: FileId, line: u32) -> bool {
        self.asker.note(SAFE, self.number(id));
        let records = &self.file(id).records;
        // The last one is the code outside every function. The others are in order.
        let functions = &records[..records.len().saturating_sub(1)];
        let first = functions.partition_point(|record| record.line < line);
        let on_line = functions[first..].iter().take_while(|record| record.line == line).count();
        let main = records.last().filter(|main| main.line == line).map(|_| functions.len());
        (first..first + on_line).chain(main).any(|index| self.is_safe(Id { file: id, index }))
    }
    /// What each script gives to pcall and to helpers.
    pub fn handed(self) -> impl Iterator<Item = (FileId, &'w Given<'a>)> {
        self.asker.may(HANDED);
        let scripts = self.game.scripts.iter().zip(0..);
        scripts.flat_map(|(script, id)| script.handed.iter().map(move |given| (id, given)))
    }

    // Connections ------------------------------------------------------------------------------

    /// What a module gives to others, if it is clear which one is meant.
    pub fn only_module(self, module: Target) -> Option<&'w Module<'a>> {
        self.asker.note(GIVES, module.name);
        self.unique(module).map(|file| &self.game.scripts[file as usize].links.module)
    }
    /// What a type says, also if it's one of another script, or that one took it from a third.
    pub fn sort(self, typed: Typed<'a>) -> Sort {
        let mut typed = typed;
        for _ in 0..FARTHEST {
            let (module, name) = match typed {
                Typed::Is(sort) => return sort,
                Typed::Of(module, name) => (module, name),
            };
            let types = self.only_module(module).map_or(&[][..], |module| &module.types);
            let Some((_, next)) = types.iter().find(|(other, _)| *other == name) else { break };
            typed = next.clone();
        }
        Sort::Unknown
    }
    /// How many modules this can be.
    pub fn modules(self, module: Target) -> usize {
        self.asker.note(GIVES, module.name);
        match module.which {
            Which::ByName => self.game.modules.get(module.name).map_or(0, Vec::len),
            Which::Is(_) => 1,
            Which::Nowhere => 0,
        }
    }
    fn unique(self, module: Target) -> Option<FileId> {
        match module.which {
            Which::ByName => match self.game.modules.get(module.name)?[..] {
                [file] => Some(file),
                _ => None,
            },
            Which::Is(number) => self.position(number),
            Which::Nowhere => None,
        }
    }
    pub fn is_patched(self, module: Target, function: &str) -> bool {
        // Somebody can put in anything: "Shop[name] = one".
        [function, ""].into_iter().any(|function| {
            self.asker.note(PATCHED, (module.name, function));
            let all = self.game.patched.get(&(module.name, function));
            all.is_some_and(|all| all.iter().any(|which| which.meets(module.which)))
        })
    }
    pub fn heard(self, remote: &str) -> Option<(FileId, &'w Heard<'a>)> {
        self.asker.note(HEARD, remote);
        let (file, index) = *self.game.heard.get(remote)?;
        Some((file, &self.game.scripts[file as usize].links.heard[index].1))
    }
    /// Whether the scripts of the players are here too, or at least one that sends something to the server.
    pub fn has_senders(self) -> bool {
        self.asker.note(HEARD, ());
        !self.game.sends.is_empty()
    }
    /// What the scripts of the game send to the server through this remote.
    pub fn sent(self, remote: &str) -> impl Iterator<Item = &'w Arc<Message>> {
        self.asker.note(HEARD, remote);
        let all = self.game.sends.get(remote).into_iter().flatten();
        all.map(|(file, index)| &self.game.scripts[*file as usize].links.sends[*index].1)
    }
    /// Whether a listener that doesn't say its name could hear this remote.
    pub fn hears(self, remote: &str, way: Option<&[Arc<str>]>) -> bool {
        self.asker.note(HEARD, ());
        // Few scripts ask this.
        self.game.scripts.iter().any(|script| script.links.hears.iter().any(|reach| reach.hears(remote, way)))
    }
    /// Whether somebody listens to a remote by the name that the script which makes it gives it for others.
    pub fn is_heard_as_other(self, remote: &str) -> bool {
        self.asker.note(HEARD, remote);
        let renamed = self.game.scripts.iter().flat_map(|script| &script.links.renamed);
        renamed.filter(|(text, _)| *text == remote).any(|(_, name)| self.heard(name).is_some())
    }
    pub fn is_mentioned(self, name: &str) -> bool {
        self.stands(name, |all| all & mention::FIRED == 0 && all != mention::TYPED)
    }
    /// Whether the name stands in a script that says this about it.
    fn stands(self, name: &str, says: impl Fn(u16) -> bool) -> bool {
        self.asker.note(MENTIONED, name);
        // Few scripts ask this, and one set with all names of the game takes longer than the rest of the game.
        self.game.scripts.iter().any(|script| script.links.mentioned.get(name).is_some_and(|all| says(*all)))
    }
    /// Whether the name stands in more than one script.
    pub fn is_mentioned_twice(self, name: &str) -> bool {
        self.asker.note(MENTIONED, name);
        self.game.scripts.iter().filter(|script| script.links.mentioned.contains_key(name)).nth(1).is_some()
    }
    /// Whether two scripts call something with this name on themselves.
    pub fn is_twice_of_self(self, name: &str) -> bool {
        self.asker.note(MENTIONED, name);
        let says = self.game.scripts.iter().filter_map(|script| script.links.mentioned.get(name));
        says.filter(|all| *all & mention::OF_SELF != 0).nth(1).is_some()
    }
    /// The only script that this module can be.
    pub fn file_of(self, module: Target<'a>) -> Option<FileId> {
        self.asker.note(GIVES, module.name);
        self.unique(module)
    }
    /// Whether everything that a script could have its functions from is in the game: what it loads, and what that loads.
    pub fn has_all(self, first: FileId) -> bool {
        !self.is_built_on_by_all(first) && self.leads_only_to(first, |links| links.needs_more)
    }
    /// The same, but some of it can have a function that answers for each name.
    pub fn loads_all(self, first: FileId) -> bool {
        !self.is_built_on_by_all(first) && self.leads_only_to(first, |links| links.loads_unknown)
    }
    /// Whether a module and all that it loads are in the game.
    pub fn has_module(self, module: Target) -> bool {
        self.asker.note(GIVES, module.name);
        self.unique(module).is_some_and(|file| self.loads_all(file))
    }
    /// Whether a script that loads this one has a function that answers for each name.
    pub fn is_built_on_by_all(self, first: FileId) -> bool {
        self.asker.note(MENTIONED, "");
        // "setmetatable(Clever, { __index = function(_, name) ... end })" can have everything, also if it builds on this.
        let builds_on = |script: &Arc<Learned<'a>>| {
            script.links.answers_all && script.file.requires.0.iter().any(|target| self.unique(*target) == Some(first))
        };
        self.game.scripts.iter().any(builds_on)
    }
    /// Whether a script can't go on without what this module gives.
    pub fn is_wanted(self, module: FileId) -> bool {
        self.asker.note(REQUIRED, self.game.scripts[module as usize].file.module.unwrap_or_default());
        let wants = |script: &Arc<Learned<'a>>| {
            script
                .links
                .wants
                .iter()
                .any(|target| target.which != Which::ByName && self.unique(*target) == Some(module))
        };
        self.game.scripts.iter().any(wants)
    }
    /// Whether a script that starts by itself loads this module, itself or over other modules, also by loading everything
    /// in its folder.
    pub fn is_loaded(self, first: FileId) -> bool {
        self.asker.note(REQUIRED, "");
        let (mut seen, mut left) = (Set::default(), vec![first]);
        while let Some(file) = left.pop() {
            let script = &self.game.scripts[file as usize];
            if script.links.starts || seen.len() > MOST {
                return true;
            }
            let Some(module) = script.file.module.filter(|_| seen.insert(file)) else { continue };
            self.asker.note(REQUIRED, module);
            let is_it = |target: &Target<'a>| {
                target.name == module && (target.which == Which::ByName || self.unique(*target) == Some(file))
            };
            let loads = |other: &Arc<Learned<'a>>| {
                other.file.requires.0.iter().any(is_it) || is_in(&script.links.path, &other.links.folders)
            };
            left.extend((0..).zip(&self.game.scripts).filter(|(_, other)| loads(other)).map(|(at, _)| at));
        }
        false
    }
    /// Whether this is a module, or was never said to be anything else, and no other script loads it.
    pub fn is_left_alone(self, file: FileId) -> bool {
        let script = &self.game.scripts[file as usize];
        self.asker.note(REQUIRED, "");
        let Some(module) = script.file.module.filter(|_| !script.file.is_started) else { return false };
        self.asker.note(REQUIRED, module);
        let is_it = |target: &Target<'a>| {
            target.name == module && (target.which == Which::ByName || self.unique(*target) == Some(file))
        };
        !self
            .game
            .scripts
            .iter()
            .any(|other| other.file.requires.0.iter().any(is_it) || is_in(&script.links.path, &other.links.folders))
    }
    fn leads_only_to(self, first: FileId, is_open: impl Fn(&super::links::Learned) -> bool) -> bool {
        let (mut seen, mut left) = (Set::default(), vec![first]);
        while let Some(file) = left.pop() {
            if !seen.insert(file) {
                continue;
            }
            self.asker.note(HEAD, self.number(file));
            let script = &self.game.scripts[file as usize];
            if is_open(&script.links) || seen.len() > MOST {
                return false;
            }
            for target in &script.file.requires.0 {
                self.asker.note(GIVES, target.name);
                let Some(next) = self.unique(*target) else { return false };
                left.push(next);
            }
        }
        true
    }
    /// Whether a name stands anywhere in the game where it isn't just called as a part of something.
    pub fn is_given(self, name: &str) -> bool {
        self.stands(name, |all| {
            all & mention::FIRED == 0 && all & (mention::GIVEN | mention::NEEDED | mention::RUN) != 0
        })
    }
    /// Whether a name stands anywhere in the game where the line doesn't fail if there is no such thing. Nearly always
    /// the script that asks has it itself, or it's a function.
    pub fn may_be_there(self, name: &str, own: FileId) -> bool {
        self.asker.note(MENTIONED, name);
        let is_own = self.game.scripts[own as usize].links.mentioned.get(name);
        let is_own = is_own.is_some_and(|all| all & (mention::GIVEN | mention::RUN) != 0);
        // The script with the function has its name.
        if is_own || name.len() > 2 && self.game.by_name.contains_key(name) {
            return true;
        }
        self.stands(name, |all| all & (mention::GIVEN | mention::RUN) != 0)
    }
    /// Whether this name stands anywhere in a script.
    pub fn is_said_in(self, file: FileId, name: &str) -> bool {
        self.asker.note(MENTIONED, name);
        self.game.scripts[file as usize].links.mentioned.contains_key(name)
    }
    /// Whether a script that changes which names a function knows can give it this one.
    pub fn is_lent(self, name: &str) -> bool {
        self.asker.note(MENTIONED, name);
        // Each unknown name of each script asks this, and hardly any script lends one.
        let lent = |id: &FileId| self.game.scripts[*id as usize].links.mentioned.get(name);
        self.game.lenders.iter().filter_map(lent).any(|all| all & mention::LENT != 0)
    }
    /// Whether some script asks for a function that only programs have which run scripts in the games of others: "if
    /// writefile then". So whoever wrote it knows that it may be missing. A script with such a name as a text only looks
    /// for cheats.
    pub fn is_for_executors(self) -> bool {
        let asks = |all: u16| all & mention::GIVEN != 0 && all & mention::PUT == 0;
        crate::lint::OF_EXECUTORS.iter().any(|name| self.stands(name, asks))
    }
    /// Whether a name stands anywhere in the game.
    pub fn is_there(self, name: &str) -> bool {
        self.stands(name, |all| all != 0)
    }
    /// Whether a script can put something with this name into a thing that it doesn't make itself.
    pub fn is_put(self, name: &str) -> bool {
        self.stands(name, |all| all & mention::PUT != 0)
    }
    /// Whether a type says that something has this name.
    pub fn is_typed(self, name: &str) -> bool {
        self.stands(name, |all| all & mention::TYPED != 0)
    }
    /// Whether the game calls something with this name.
    pub fn is_run(self, name: &str) -> bool {
        self.stands(name, |all| all & (mention::PART | mention::RUN) != 0)
    }
    /// Whether everything that any script loads is in the game.
    pub fn is_whole(self) -> bool {
        self.asker.note(MENTIONED, "");
        !self.game.scripts.iter().any(|script| script.links.needs_more)
    }
    /// The group of modules that can't be loaded without this one, and the other way round.
    pub fn knot(self, file: FileId) -> Option<u32> {
        let number = self.numbers(file);
        self.asker.note(KNOT, number);
        self.game.derived.knots.get(&number).map(|(group, _)| *group)
    }
    fn numbers(self, file: FileId) -> u32 {
        self.number(file) as u32
    }
    /// What a module in a knot loads, with its name. The number of its knot has these in it, so this needs no note.
    pub fn loads(self, file: FileId) -> impl Iterator<Item = (FileId, u32)> + use<'w, 'a> {
        self.asker.may(LOADS);
        let loads = self.game.scripts[file as usize].links.module.loads.iter();
        loads.filter_map(move |(target, line)| Some((self.unique(*target)?, *line)))
    }
    /// The one script that this is, if that is known.
    pub fn leads_to(self, module: Target) -> Option<FileId> {
        self.asker.may(LOADS);
        self.unique(module)
    }
    /// The name of a module in a knot, and a number that no other one has.
    pub fn name_in_knot(self, file: FileId) -> (&'a str, u32) {
        self.asker.may(LOADS);
        (self.file(file).module.unwrap_or_default(), self.numbers(file))
    }

    /// A line of another script is about to be shown.
    pub fn shows(self, id: FileId) {
        self.asker.note(TEXT, self.number(id));
    }
}

/// The modules that need themselves, over some way: groups in which each one needs all others.
/// This is Tarjan's way to find them, without calling itself, because a chain of modules can be long.
fn knots(game: Ask) -> Map<u32, (u32, u64)> {
    game.asker.may(GIVES);
    let next = |file: FileId| {
        let loads = game.game.scripts[file as usize].links.module.loads.iter();
        loads.filter_map(|(target, _)| game.unique(*target))
    };
    let size = game.game.scripts.len();
    let (mut order, mut low) = (vec![0u32; size], vec![0u32; size]);
    let (mut is_open, mut count) = (vec![false; size], 0);
    let mut open: Vec<FileId> = Vec::new();
    let mut found = Map::default();
    // In the order of the scripts, so that the same game gives the same numbers.
    for start in 0..size as FileId {
        if order[start as usize] != 0 || game.file(start).module.is_none() {
            continue;
        }
        let mut path = vec![(start, None)];
        while let Some((file, ways)) = path.last_mut() {
            let at = *file as usize;
            let ways = ways.get_or_insert_with(|| {
                count += 1;
                (order[at], low[at], is_open[at]) = (count, count, true);
                open.push(at as FileId);
                next(at as FileId)
            });
            if let Some(other) = ways.next() {
                if order[other as usize] == 0 {
                    path.push((other, None));
                } else if is_open[other as usize] {
                    low[at] = low[at].min(order[other as usize]);
                }
                continue;
            }
            path.pop();
            if let Some((before, _)) = path.last() {
                low[*before as usize] = low[*before as usize].min(low[at]);
            }
            if low[at] == order[at] {
                let first = open.iter().rposition(|file| *file as usize == at).expect("it was opened");
                let mut group = open.split_off(first);
                group.sort_unstable();
                for file in &group {
                    is_open[*file as usize] = false;
                }
                if group.len() > 1 || next(group[0]).any(|other| other == group[0]) {
                    let loads = |file: &FileId| -> Vec<u32> { next(*file).map(|other| game.numbers(other)).collect() };
                    // The names decide which one of them shows the circle.
                    let one = |file: &FileId| (game.numbers(*file), game.file(*file).module, loads(file));
                    let print = print(&group.iter().map(one).collect::<Vec<_>>());
                    found.extend(group.iter().map(|file| (game.numbers(*file), (at as u32, print))));
                }
            }
        }
    }
    found
}

/// What a script puts into each fact, in order. `marks` are for its functions: see [`Game::marks`].
fn parts(script: &Learned, number: usize, marks: &[u32]) -> Vec<(Cell, u64)> {
    let Learned { file, protected, handed, before, dispatch, closes, links } = script;
    let mut all: Vec<(Cell, u64)> = Vec::new();
    let functions: Vec<u64> = file.records.iter().zip(marks).map(|(record, marks)| print(&(record, marks))).collect();
    let function = |index: usize| functions[index];
    macro_rules! put {
        ($kind:expr, $about:expr, $print:expr) => {
            all.push((cell($kind, $about), $print))
        };
    }
    let mut has_functions = false;
    for (index, record) in file.records.iter().enumerate() {
        if is_reducer(record) {
            put!(REDUCERS, (), function(index));
        }
        put!(SAFE, number, u64::from(marks[index] >> 31));
        let Some(name) = record.name.filter(|_| index + 1 < file.records.len()) else { continue };
        has_functions = true;
        put!(NAMED, name, function(index));
        put!(METHODS, name, print(&(record.method, record.owner, record.params.len())));
        for module in is_shared(record).then_some("_G").into_iter().chain(file.module) {
            put!(FUNCTION, (module, name), function(index));
            put!(FUNCTIONS, module, function(index));
        }
        if is_shared(record) {
            put!(ANY_CASE, "_g", 0);
        }
        if !record.registers.is_empty() {
            put!(REGISTRAR, name, 0);
        }
    }
    if let Some(module) = file.module {
        put!(ANY_CASE, module.to_ascii_lowercase(), print(&(module, has_functions)));
        put!(WHOLE, module, file.whole.map_or(0, function));
        put!(GIVES, module, shape::module(&links.module));
        // The lines aren't in it.
        let loads: Vec<Target> = links.module.loads.iter().map(|(target, _)| *target).collect();
        put!(LOADS, module, print(&loads));
    }
    for (name, index) in &file.siblings {
        put!(SIBLING, (number, name), function(*index));
    }
    for ((name, which), index) in &file.twins {
        put!(SIBLING, (number, name), print(&(which, function(*index))));
    }
    let head = shape::head(file);
    put!(HEAD, number, head);
    for (key, listeners) in &file.listeners.items {
        for listener in listeners {
            let print = shape::listener(listener, function);
            put!(LISTENERS, &**key, print);
            put!(INSIDE, (1u8, number, key), print);
        }
    }
    for (key, readers) in &file.readers.items {
        for reader in readers {
            let of = match &reader.does {
                super::facts::Does::Harm { record: Some(index), .. } => function(*index),
                _ => 0,
            };
            let print = print(&(reader, of, head));
            put!(READERS, &**key, print);
            put!(INSIDE, (0u8, number, key), print);
        }
    }
    for target in &file.requires.0 {
        put!(REQUIRED, target.name, print(&(target.which, number, links.starts)));
    }
    for target in &links.wants {
        put!(REQUIRED, target.name, print(&("wants", target.which)));
    }
    if !links.folders.is_empty() {
        put!(REQUIRED, "", print(&(&links.folders, number, links.starts)));
    }
    for clean in &file.cleans {
        put!(REDUCERS, (), print(clean));
    }
    for base in &file.extends {
        put!(CHILDREN, base.word(), print(base));
    }
    for name in protected {
        put!(PROTECTED, name, 0);
    }
    for (module, given) in before {
        put!(BEFORE, module.name, print(&(module.which, shape::given(given, function))));
    }
    for given in handed {
        put!(HANDED, (), shape::given(given, function));
    }
    if *dispatch != Dispatch::default() {
        put!(DISPATCH, (), shape::dispatch(dispatch));
    }
    if *closes {
        put!(CLOSES, (), 0);
    }
    for (module, function) in &links.patched {
        put!(PATCHED, (module.name, function), print(&module.which));
    }
    for (remote, heard) in &links.heard {
        put!(HEARD, remote, print(heard));
    }
    if !links.sends.is_empty() {
        put!(HEARD, (), 0);
    }
    for (remote, message) in &links.sends {
        put!(HEARD, remote, print(&(&message.given, message.rest)));
    }
    for (remote, name) in &links.renamed {
        put!(HEARD, remote, print(name));
    }
    for reach in &links.hears {
        put!(HEARD, (), print(reach));
    }
    for (name, mention) in &links.mentioned {
        put!(MENTIONED, name, u64::from(*mention));
    }
    if links.needs_more {
        let loaded: Vec<_> = file.requires.0.iter().map(|target| (target.name, target.which)).collect();
        let loaded = if links.answers_all { print(&loaded) } else { 0 };
        put!(MENTIONED, "", print(&(links.loads_unknown, loaded)));
    }
    // Together what belongs to one fact, and otherwise as it was.
    all.sort_by_key(|(cell, _)| *cell);
    all
}

/// Adds the facts that are different when a script goes from `old` to `new`. Nothing stands for no script.
pub fn changed(old: Option<(&Learned, &[u32])>, new: Option<(&Learned, &[u32])>, number: usize, cells: &mut Set<Cell>) {
    let parts = |script: Option<(&Learned, &[u32])>| {
        script.map_or_else(Vec::new, |(script, marks)| parts(script, number, marks))
    };
    let (old, new) = (parts(old), parts(new));
    let (mut old, mut new) = (&old[..], &new[..]);
    while let Some(cell) = old.first().into_iter().chain(new.first()).map(|(cell, _)| *cell).min() {
        let count = |parts: &[(Cell, u64)]| parts.iter().take_while(|(other, _)| *other == cell).count();
        let (before, after) = (old.split_at(count(old)), new.split_at(count(new)));
        if before.0 != after.0 {
            cells.insert(cell);
        }
        (old, new) = (before.1, after.1);
    }
}

/// Everything that a script tells the others, without the lines. If it stays the same, so do they.
pub fn tells(script: &Learned, number: usize) -> (Vec<(Cell, u64)>, Vec<u64>) {
    let records = &script.file.records;
    (parts(script, number, &vec![0; records.len()]), records.iter().map(print).collect())
}

/// Would every call, in any script, still mean the same functions? This is everything that
/// [`candidates`](super::follow::World::candidates) looks at, except the call.
pub fn has_same_names(old: &Learned, new: &Learned) -> bool {
    let gives = |script: &Learned| {
        let Module {
            is,
            holds,
            makes,
            extends,
            open: _,
            defs: _,
            loads: _,
            types: _,
            objects: _,
            things: _,
            of_objects: _,
            fills_itself: _,
        } = &script.links.module;
        print(&(is, shape::by_name(holds), shape::by_name(makes), extends))
    };
    if gives(old) != gives(new) {
        return false;
    }
    let (old, new) = (&old.file, &new.file);
    let is_same = |(old, new): (&Record, &Record)| (old.name, old.owner) == (new.name, new.owner);
    (old.module, old.whole, &old.extends) == (new.module, new.whole, &new.extends)
        && old.siblings == new.siblings
        && old.twins == new.twins
        && old.records.len() == new.records.len()
        && old.records.iter().zip(&new.records).all(is_same)
}

/// Do two versions of a script have the same functions in the same order, apart from the lines?
pub fn has_same_functions(old: &Learned, new: &Learned) -> bool {
    let (old, new) = (&old.file.records, &new.file.records);
    old.len() == new.len() && old.iter().zip(new).all(|(old, new)| print(old) == print(new))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_step_reads_is_made_by_one_before_it() {
        let mut made = 0;
        for step in [&JOIN, &KNOWN, &PROTECT, &TIE, &CHECK] {
            assert_eq!(step.reads & !made, 0, "{} reads something that isn't there yet", step.name);
            assert_eq!(step.makes & made, 0, "{} makes something that is there already", step.name);
            made |= step.makes;
        }
        assert_eq!(made.count_ones(), 30, "every kind of fact is made by a step");
    }

    #[test]
    #[should_panic(expected = "the step \"known\" doesn't say that it reads")]
    fn asking_for_a_fact_that_the_step_does_not_list_stops_the_program() {
        let asker = Asker::new(&KNOWN);
        Game::default().ask(&asker).is_mentioned("Remote");
    }

    #[test]
    fn an_asker_remembers_also_what_was_not_there() {
        let asker = Asker::noting(&CHECK);
        let game = Game::default();
        assert!(game.ask(&asker).named("sell").is_none());
        assert!(!game.ask(&asker).is_mentioned("sell"));
        assert_eq!(asker.asked().len(), 2);
    }
}
