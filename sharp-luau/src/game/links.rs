//! Finds mistakes between scripts: calling a function that isn't there, modules stuck waiting for each
//! other, and remotes that nobody listens to. It stays quiet whenever a module is too clever to be sure.

use std::cell::LazyCell;
use std::collections::HashSet;
use std::sync::{Arc, LazyLock};

use super::checker::{Checking, Edit, Problem};
use super::facts::{At, Call, File, FileId, Id, Step, Target, Which};
use super::own_class::{is_service, keeps_to_itself, makes_service};
use super::parse::{Func, Name, Parsed, Range};
use super::side::Side;
use super::timings::{self, Part};
use super::token::Kind;
use super::util::{has_any, Map, Set};
use super::whole::Ask;
use crate::budget;
use crate::lint::roblox::{self, api};
use crate::messages::Message;
use crate::picture::Sort;
use crate::remotes::Reach;
use crate::sources::{makes_store, Given, Kind as Thing};

/// What Roblox's older chat listens to on the server, in "DefaultChatSystemChatEvents". No script of the game shows that.
const CHAT_REQUESTS: [&str; 5] =
    ["SayMessageRequest", "GetInitDataRequest", "MutePlayerRequest", "UnMutePlayerRequest", "SetBlockedUserIdsRequest"];

/// What the places where a word stands say about whether the game has something with this name.
pub mod mention {
    /// There can be such a thing: "routes = {}", "if self.routes then", "routes" in a text.
    pub const GIVEN: u16 = 1;
    /// The line fails if there is none: "self.routes[name]".
    pub const NEEDED: u16 = 2;
    /// It's called as a part of something: "door:Open()".
    pub const PART: u16 = 4;
    /// It's called by itself: "open()".
    pub const RUN: u16 = 8;
    /// This script sends messages through a remote with this name, which says nothing about who listens.
    pub const FIRED: u16 = 16;
    /// A type says that something has it.
    pub const TYPED: u16 = 32;
    /// This script changes which names a function of another one knows, and this can be one of them.
    pub const LENT: u16 = 64;
    /// A module calls it on itself: "self:DebugLog(text)".
    pub const OF_SELF: u16 = 128;
    /// This script can put it into something that it doesn't make itself: "door.Opened = true".
    pub const PUT: u16 = 256;
}

/// A function that a module gives to other scripts. We can't always see its parameters.
#[derive(Clone, Default, PartialEq, Hash, Debug)]
pub struct Def<'a> {
    pub method: bool,
    pub params: Option<Vec<&'a str>>,
}

/// What a type says, as far as the script that has it knows.
#[derive(Clone, PartialEq, Hash, Debug)]
pub enum Typed<'a> {
    Is(Sort),
    /// The type with this name that a module exports.
    Of(Target<'a>, Arc<str>),
}

/// What a module gives to the scripts that require it.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Module<'a> {
    /// We can't be sure of the whole list.
    pub open: bool,
    pub defs: Map<&'a str, Def<'a>>,
    /// The modules that it needs right away, and in which line.
    pub loads: Vec<(Target<'a>, u32)>,
    /// It is just another name for this module.
    pub is: Option<Target<'a>>,
    /// The modules, and the functions of others, that are in it.
    pub holds: Map<&'a str, Target<'a>>,
    /// What each function of it gives, if that is an object of a class, or a module.
    pub makes: Map<&'a str, Target<'a>>,
    /// A function of the script puts something into "self" under a name that is only known when it runs.
    pub fills_itself: bool,
    /// The classes that it is built on.
    pub extends: Vec<Target<'a>>,
    /// The types that it exports.
    pub types: Vec<(Arc<str>, Typed<'a>)>,
    /// If what "Module.new()" makes has the functions of the module and nothing unknown: the names of all that is put
    /// into something here.
    pub objects: Option<Vec<&'a str>>,
    /// The data stores and the player that it gives.
    pub things: Vec<Given>,
    /// If it's a class: its methods that need what only its objects have, and what that is.
    pub of_objects: Map<&'a str, &'a str>,
}

/// Who listens to a remote.
#[derive(Clone, PartialEq, Hash, Debug)]
pub struct Heard<'a> {
    pub params: Vec<&'a str>,
    pub call: Option<Arc<Call<'a>>>,
}

/// What one script tells about its connections to others.
#[derive(Default, PartialEq)]
pub struct Learned<'a> {
    pub module: Module<'a>,
    /// Functions that this script adds to a module. "" is any name.
    pub patched: Vec<(Target<'a>, &'a str)>,
    pub heard: Vec<(&'a str, Heard<'a>)>,
    /// What it sends to the server, with each name that the remote has here.
    pub sends: Vec<(&'a str, Arc<Message>)>,
    /// The remotes that it makes and gives out under another name: `{ ask = remote("Ask") }`.
    pub renamed: Vec<(&'a str, &'a str)>,
    /// What it can hear without saying the name.
    pub hears: Vec<Reach>,
    /// The folders of which it loads modules without saying their names. Nothing for one that nobody knows.
    pub folders: Vec<Option<Box<str>>>,
    /// The full name of the script.
    pub path: Box<str>,
    /// It runs by itself. What gives nothing back can't be meant as a module.
    pub starts: bool,
    /// All words and texts of the script, and what the places where one stands say about whether there is such a thing.
    pub mentioned: Map<&'a str, u16>,
    /// It loads something that isn't in the game, or that nobody knows.
    pub needs_more: bool,
    /// The same, apart from functions that answer for each name.
    pub loads_unknown: bool,
    /// A function answers for each name in one of its tables.
    pub answers_all: bool,
    /// It changes which names another function knows.
    pub lends: bool,
    /// The modules that it can't go on without: "require(Shop)", but not in a function that "pcall" runs.
    pub wants: Vec<Target<'a>>,
}

/// The names inside "{ start = f, stop = g }".
fn keys_of<'a>(p: &Parsed<'a>, open: At, info: &mut Module<'a>) {
    let (mut index, last) = (open + 1, p.end_of(open));
    while index < last {
        let is_named = p.code(index + 1) == "=";
        if is_named && p.is_name(index) {
            add_def(p, info, index, index + 2);
        }
        // ["pack"] = pack
        let close = if p.code(index) == "[" { p.end_of(index) } else { index };
        let has_key = close > index && p.code(close + 1) == "=";
        if has_key {
            match p.text(index + 1).filter(|_| close == index + 2) {
                Some(key) => _ = info.defs.insert(key, Def::default()),
                None => info.open = true,
            }
        }
        let start = if has_key { close + 2 } else { index + if is_named { 2 } else { 0 } };
        let value = p.first_value(start, last - 1);
        index = value.map_or(index + 1, |value| (value.last + 1).max(index + 1));
        if matches!(p.code(index), "," | ";") {
            index += 1;
        }
    }
}
fn def_at<'a>(p: &Parsed<'a>, index: At) -> Def<'a> {
    Def { method: false, params: p.function_at(index).map(|func| p.functions[func].params.clone()) }
}

/// Adds the value at `value` to what a module gives, under the name at `name`.
fn add_def<'a>(p: &Parsed<'a>, info: &mut Module<'a>, name: At, value: At) {
    let name = p.code(name);
    info.defs.insert(name, def_at(p, value));
    match p.first_value(value, p.size()).and_then(|value| p.taken_at(value)) {
        Some(target) => _ = info.holds.insert(name, target),
        None => _ = info.holds.remove(name),
    }
}

fn describe<'a>(p: &Parsed<'a>, file: &File<'a>) -> Module<'a> {
    let size = p.size();
    let mut info = Module { open: true, loads: p.loads.clone(), extends: file.extends.clone(), ..Module::default() };
    p.find_made(&mut info.makes);
    info.things.clone_from(&p.sources.gives);
    info.types = p.exports.iter().map(|(name, sort)| (name.clone(), p.typed(*sort))).collect();
    info.fills_itself = (1..size).any(|at| {
        p.code(at + 1) == "[" && p.code(at) == "self" && p.text(at + 2).is_none() && p.code(p.end_of(at + 1) + 1) == "="
    });
    let Some(at) = p.return_at else { return info };
    // "if IsServer() then return require(script.Server) end return require(script.Client)"
    if (1..at).any(|index| p.code(index) == "return" && !p.in_function(index)) {
        return info;
    }
    let at = if (p.code(at + 1), p.code(at + 2), p.code(at + 3)) == ("table", ".", "freeze") { at + 4 } else { at };
    info.is = p.first_value(at + 1, size).and_then(|value| p.taken_at(value)).filter(|target| target.is_whole());
    // "if IsServer() then Kit = require(script.Server) else Kit = require(script.Client) end"
    let sets = |index: &At| p.code(*index) == "=" && p.name(index - 1) == p.name(at + 1) && !p.is_part(index - 1);
    if (2..at).filter(sets).count() > 1 {
        info.is = None;
    }
    if p.code(at + 1) == "{" && p.end_of(at + 1) >= size - 1 {
        info.open = false;
        keys_of(p, at + 1, &mut info);
        return info;
    }
    if !p.is_name(at + 1) || at + 1 < size && !matches!(p.code(at + 2), ";" | ")") {
        return info;
    }
    let name = p.code(at + 1);
    info.open = false;
    // Whether something can be in it that nobody finds here.
    let (mut made, mut is_strange) = (0, false);
    for index in 1..=size {
        if p.code(index) != name || p.is_part(index) {
            continue;
        }
        let (before, after) = (p.code(index - 1), p.code(index + 1));
        if after == "=" {
            made += 1;
            let ends_at = |last: At| p.first_value(index + 2, size).is_some_and(|value| value.last == last);
            if p.code(index + 2) == "{" && ends_at(p.end_of(index + 2)) {
                keys_of(p, index + 2, &mut info);
            } else if is_built_on(p, index + 2, &info.extends) && ends_at(p.end_of(index + 3)) {
                info.open = true;
                if p.code(index + 4) == "{" {
                    keys_of(p, index + 4, &mut info);
                } else {
                    is_strange = true;
                }
            } else {
                is_strange = true;
            }
        } else if after == "[" {
            let close = p.end_of(index + 1);
            if p.code(close + 1) == "=" {
                match p.text(index + 2).filter(|_| close == index + 3) {
                    Some(key) => _ = info.defs.insert(key, Def::default()),
                    None => is_strange = true,
                }
            }
        } else if matches!(after, "." | ":") && before == "function" {
            if let (Some(func), "(" | "<") = (p.function_at(index - 1), p.code(index + 3)) {
                let func = &p.functions[func];
                let def = Def { method: func.method, params: Some(func.params.clone()) };
                info.defs.insert(p.code(index + 2), def);
            }
        } else if after == "." && p.code(index + 3) == "=" {
            add_def(p, &mut info, index + 2, index + 4);
        } else if after == "." && (before == "," || p.code(index + 3) == ",") && sets_several(p, index) {
            info.defs.insert(p.code(index + 2), Def::default());
        } else if matches!(before, "(" | ",") && matches!(after, ")" | ",") {
            // Another function gets the whole module and may add to it. "setmetatable(object, Class)" doesn't.
            let is_class = before == "," && after == ")";
            let mut open = index - 1;
            while open > 0 && p.code(open) != "(" {
                open = p.open_of(open).unwrap_or(open) - 1;
            }
            // "setmetatable(Child, Cart)"
            if is_built_on(p, open - 1, &info.extends) && open == index - 1 {
                info.open = true;
            } else if !(is_class && p.code(open - 1) == "setmetatable") {
                is_strange = true;
            }
        }
    }
    is_strange |= made != 1;
    info.open |= is_strange;
    if !is_strange && info.extends.len() <= 1 {
        info.objects = objects_of(p, name, &info.extends);
    }
    if !info.open {
        info.of_objects = super::class_itself::given_as_class(p, at + 1);
    }
    info
}

/// Whether "setmetatable" at this place gives something the functions of the one class that it is built on, and nothing
/// else: `setmetatable({}, Cart)` and `setmetatable(Child, { __index = Cart })`.
fn is_built_on(p: &Parsed, index: At, bases: &[Target]) -> bool {
    let is_base = |at: At| !p.is_part(at) && p.aliases.get(p.name(at)).is_some_and(|module| bases == [*module]);
    if p.code(index) != "setmetatable" || p.code(index + 1) != "(" || p.in_function(index) {
        return false;
    }
    let [_, second] = p.arguments(index + 1)[..] else { return false };
    if second.first == second.last {
        return is_base(second.first);
    }
    let is_table = p.code(second.first) == "{" && p.end_of(second.first) == second.last;
    let is_only = second.last == second.first + 4 && p.code(second.first + 2) == "=";
    is_table && is_only && p.code(second.first + 1) == "__index" && is_base(second.first + 3)
}

/// Is this one of the names in "Shop.open, Shop.close = pair()"?
fn sets_several(p: &Parsed, index: At) -> bool {
    let mut at = index;
    while p.is_name(at) {
        while p.code(at + 1) == "." && p.is_name(at + 2) {
            at += 2;
        }
        at += 1;
        if p.code(at) != "," {
            break;
        }
        at += 1;
    }
    let mut first = index;
    while p.code(first - 1) == "," && p.is_name(first - 2) {
        first = p.chain_start(first - 2);
    }
    p.code(at) == "=" && p.starts_statement(first)
}

/// The names of everything that the script puts into a table, if its class is a simple one:
/// `Cart.__index = Cart` and `setmetatable(self, Cart)`, and no name that is only known when it runs. It can be built on
/// one other class.
fn objects_of<'a>(p: &Parsed<'a>, class: &str, bases: &[Target]) -> Option<Vec<&'a str>> {
    let (mut fields, mut finds_itself, mut is_made) = (Vec::new(), false, false);
    // Other classes in the same script, such as the "Connection" of a "Signal".
    let is_index = |at: &At| p.code(*at) == "__index" && p.code(at - 1) == "." && p.code(at + 1) == "=";
    let is_other = |at: &At| p.code(at - 2) == p.code(at + 2) && p.code(at + 2) != class && !p.is_part(at + 4);
    let others: Vec<&str> = (3..=p.size()).filter(|at| is_index(at) && is_other(at)).map(|at| p.code(at - 2)).collect();
    for index in 1..=p.size() {
        match p.code(index) {
            "setmetatable" => {
                let given = p.arguments(index + 1);
                let is_class_itself = p.code(index - 1) == "=" && p.code(index - 2) == class
                    || given.first().is_some_and(|first| p.single(*first) == class);
                if is_class_itself && is_built_on(p, index, bases) {
                    continue;
                }
                let is_own = given.len() == 2 && p.single(given[1]) == class;
                // "setmetatable({}, { __mode = "k" })" is another table, which gets nothing from there.
                let is_weak = given.len() == 2
                    && p.code(given[1].first) == "{"
                    && given[1].last == given[1].first + 4
                    && p.code(given[1].first + 1) == "__mode";
                if is_weak {
                    continue;
                }
                let makes = |func: &Func| {
                    func.owner == Some(class) && matches!(func.name, Some("new" | "create")) && func.holds(index)
                };
                if given.len() == 2 && others.contains(&p.single(given[1])) && !p.functions.iter().any(makes) {
                    continue;
                }
                // "setmetatable(self, { __index = ... })" could give it anything.
                if !is_own {
                    return None;
                }
                is_made = true;
            }
            "rawset" => return None,
            // function self:sell()
            "function" if p.is_name(index + 1) && p.is_part(index + 3) && p.code(index + 1) != class => {
                fields.push(p.code(index + 3));
            }
            "=" if p.code(index - 1) == "]" => {
                let open = p.open_of(index - 1)?;
                // "self[key] = nil" only takes things away.
                if p.code(index + 1) == "nil" && !matches!(p.code(index + 2), "or" | "==" | "~=") {
                    continue;
                }
                if matches!(p.code(open - 1), "self" | "object") || p.code(open - 1) == class {
                    return None;
                }
            }
            "=" if p.is_name(index - 1) => {
                let name = p.code(index - 1);
                if name == "__index" && p.code(index - 2) == "{" && !p.in_function(index) {
                    continue; // "setmetatable" was asked about it.
                }
                if name == "__index" && p.code(index - 2) == "." && others.contains(&p.code(index - 3)) {
                    continue;
                }
                if name == "__index" {
                    if p.code(index + 1) != class {
                        return None;
                    }
                    finds_itself = true;
                }
                fields.push(name);
            }
            _ => {}
        }
    }
    fields.sort_unstable();
    fields.dedup();
    (finds_itself && is_made).then_some(fields)
}

/// A simple class and the one that it is built on: what they are, what they give, and what is put into their objects.
struct Class<'w, 'a> {
    parts: Vec<(Target<'a>, &'w Module<'a>, &'w [&'a str])>,
}

impl<'w, 'a> Class<'w, 'a> {
    fn def(&self, name: &str) -> Option<&'w Def<'a>> {
        self.parts.iter().find_map(|(_, info, _)| info.defs.get(name))
    }
    fn has_field(&self, name: &str) -> bool {
        self.parts.iter().any(|(_, _, fields)| fields.binary_search(&name).is_ok())
    }
    /// Whether another script puts this into one of them.
    fn is_patched(&self, game: Ask<'w, 'a>, name: &str) -> bool {
        self.parts.iter().any(|(module, ..)| game.is_patched(*module, name))
    }
    /// The function that somebody probably meant.
    fn meant(&self, name: &str) -> Option<&'a str> {
        self.parts.iter().find_map(|(_, info, _)| closest(name, &info.defs))
    }
}

/// The remote that a message is sent through at `index`.
fn fires_at<'a>(p: &Parsed<'a>, index: At) -> Option<&'a str> {
    if matches!(p.code(index), "FireServer" | "InvokeServer") && p.code(index - 1) == ":" {
        remote_at(p, index - 2)
    } else {
        None
    }
}
/// The name of the remote that ends at `index`, also if it comes through a table or a function of this script.
fn remote_at<'a>(p: &Parsed<'a>, index: At) -> Option<&'a str> {
    remote_from(p, index).or_else(|| p.name_ending(index))
}
/// The same, but only if it comes through something. "Make("RemoteEvent", key)" doesn't say its name.
fn remote_from<'a>(p: &Parsed<'a>, index: At) -> Option<&'a str> {
    let last = p.source_at(index)?.last;
    let open = p.open_of(last).filter(|_| p.code(last) == ")");
    let is_named =
        open.is_none_or(|open| open + 2 == last || matches!(p.code(open - 1), "WaitForChild" | "FindFirstChild"));
    p.name_ending(last).filter(|_| is_named)
}
/// Does this script give the field another name than the remote has, as in "{ open = Remotes.get("OpenRequest") }" and
/// "self.buyRemote = Remotes.Buy"?
fn is_called_otherwise(p: &Parsed, field: &str) -> bool {
    let gives = |at: At| p.code(at) == field && p.code(at + 1) == "=" && p.kind(at) != Some(Kind::Text);
    let another = |at: At| {
        let is_same_line = |other: &At| p.line(*other) == p.line(at) && !matches!(p.code(*other), "," | ";");
        let texts = (at + 2..=p.size()).take_while(is_same_line).filter_map(|other| p.text(other));
        let is_other_path = || {
            let value = p.first_value(at + 2, p.size()).filter(|value| p.path_start(value.last) == value.first);
            value.and_then(|value| p.name_ending(value.last)).is_some_and(|name| name != field && name != "nil")
        };
        texts.last().map_or_else(is_other_path, |text| text != field)
    };
    (1..p.size()).any(|at| gives(at) && another(at))
}
/// Is it said which remote ends at `index`, and not only how a variable is called?
pub(super) fn is_known(p: &Parsed, index: At) -> bool {
    !is_bare(p, index) || p.paths.contains(p.name(index)) || remote_from(p, index).is_some()
}
/// Is the thing that ends at `index` just a name, not part of a path?
fn is_bare(p: &Parsed, index: At) -> bool {
    p.is_name(index) && !p.is_part(index)
}

/// "Open" in "door:Open()" and "door.Open()", but not in "function door:Open()".
fn is_called_as_part(p: &Parsed, index: At) -> bool {
    p.code(index + 1) == "("
        && matches!(p.code(index - 1), "." | ":")
        && p.is_name(index)
        && p.code(p.path_start(index).wrapping_sub(1)) != "function"
}

fn mention_at(p: &Parsed, index: At) -> u16 {
    if is_called_as_part(p, index) {
        let is_of_self = p.code(index - 1) == ":" && p.code(index - 2) == "self" && !p.is_part(index - 2);
        mention::PART | if is_of_self { mention::OF_SELF } else { 0 }
    } else if is_needed_part(p, index) {
        mention::NEEDED
    } else if p.is_name(index) && !p.is_part(index) && p.code(index + 1) == "(" && p.code(index - 1) != "function" {
        mention::RUN
    } else {
        mention::GIVEN
    }
}

/// Does a line use what is in this part of something, so that it fails if nothing is there? "self.routes[name]"
pub(super) fn is_needed_part(p: &Parsed, index: At) -> bool {
    if !p.is_name(index) || p.code(index - 1) != "." {
        return false;
    }
    match p.code(index + 1) {
        "." | ":" | "[" => p.code(p.path_start(index).wrapping_sub(1)) != "function",
        _ => is_worked_with(p, index),
    }
}

/// "self.ammo -= 1" and the first part of "self.ammo = self.ammo - 1"
fn is_only_changed(p: &Parsed, index: At) -> bool {
    match p.code(index + 1) {
        "+=" | "-=" | "*=" | "/=" | "//=" | "%=" | "^=" | "..=" => true,
        "=" => {
            let start = p.chain_start(index);
            let size = index - start + 1;
            let is_sum = matches!(p.code(index + 2 + size), "+" | "-" | "*" | "/" | "//" | "%" | "^" | "..");
            is_sum && p.code(start - 1) != "," && (0..size).all(|at| p.code(start + at) == p.code(index + 2 + at))
        }
        _ => false,
    }
}

/// Does a line count, join, compare or go through what is in this part of something? "self.ammo - 1", "#self.items",
/// "pairs(self.items)", and also "self.ammo = self.ammo - 1" and "self.ammo -= 1", which only change what is there.
fn is_worked_with(p: &Parsed, index: At) -> bool {
    let is_sum = |code: &str| matches!(code, "+" | "-" | "*" | "/" | "//" | "%" | "^" | "..");
    let is_size = |code: &str| matches!(code, "<" | "<=" | ">" | ">=");
    let after = p.code(index + 1);
    if is_only_changed(p, index) || is_sum(after) {
        return true;
    }
    if matches!(after, "(" | "{" | "::" | "=") || p.text(index + 1).is_some() {
        return false;
    }
    let start = p.path_start(index);
    let before = p.code(start - 1);
    // "local list: Signal.Signal<string>" is about types.
    let is_type = || {
        (1..=start).rev().take_while(|at| p.line(*at) == p.line(start)).any(|at| {
            p.code(at) == "type"
                || p.code(at) == "->"
                || p.code(at) == "::"
                || p.code(at) == ":" && p.code(at + 2) != "("
        })
    };
    if is_size(after) || is_size(before) {
        return !is_type();
    }
    if is_sum(before) || before == "#" {
        return true;
    }
    // "for _, item in self.items do"
    if before == "in" {
        return after == "do";
    }
    before == "(" && matches!(after, ")" | ",") && {
        let is_whole = !p.is_part(start - 2);
        let of_library = p.code(start - 3) == "." && !p.is_part(start - 4);
        is_whole && matches!(p.code(start - 2), "pairs" | "ipairs" | "next")
            || of_library
                && matches!(p.code(start - 4), "table" | "math" | "string")
                && !matches!(p.code(start - 2), "pack" | "create")
    }
}

/// Where the names of new objects stand that a function of a module gets, which can listen to them:
/// remote.Name = "Swing" Combat.start({ remote = remote })
fn names_handed_on(p: &Parsed) -> Vec<At> {
    let is_plain = |at: At| p.is_name(at) && !p.is_part(at) && matches!(p.code(at + 1), "," | ";" | ")" | "}");
    let opens = (4..p.size()).filter(|open| {
        p.code(*open) == "(" && matches!(p.code(open - 2), "." | ":") && p.aliases.contains(p.name(open - 3))
    });
    let given = opens.flat_map(|open| (open + 1..p.end_of(open)).filter(|at| is_plain(*at)));
    let names: Set<Name> = given.map(|at| p.name(at)).collect();
    let made = names.iter().filter_map(|name| p.assigned.get(*name)).flat_map(|value| value.first..value.last + 1);
    let named = (1..p.size()).filter(|at| {
        let sets_name = p.code(at + 1) == "." && p.code(at + 2) == "Name" && p.code(at + 3) == "=";
        sets_name && names.contains(&p.name(*at))
    });
    made.chain(named.map(|at| at + 4)).filter(|at| p.text(*at).is_some_and(|text| !is_class_of_remote(text))).collect()
}

fn is_class_of_remote(name: &str) -> bool {
    matches!(name, "RemoteEvent" | "RemoteFunction" | "UnreliableRemoteEvent")
}

/// Does this change which names another function knows? "setfenv(start, names)", but not "setfenv(1, names)", which is
/// about this script itself.
fn lends_names(p: &Parsed, index: At) -> bool {
    matches!(p.code(index), "setfenv" | "getfenv")
        && p.kind(index) == Some(Kind::Name)
        && p.code(index + 1) == "("
        && p.code(index + 2) != ")"
        && p.kind(index + 2) != Some(Kind::Number)
}

/// Does something get this name here? "{ log = print }", "names.log = print", `names["log"] = print`
fn gets_name(p: &Parsed, index: At) -> bool {
    if p.kind(index) == Some(Kind::Text) {
        return p.code(index - 1) == "[" && p.code(index + 1) == "]" && p.code(index + 2) == "=";
    }
    let is_function = p.is_part(index) && p.code(p.path_start(index).wrapping_sub(1)) == "function";
    is_function || p.code(index + 1) == "=" && p.code(index - 1) != "local"
}

/// Stands for a script that hands a whole module on, in the list of what is put into modules.
const WHOLE: &str = "*";

/// Does a script do more with the module at `index` than use its parts: "setmetatable(object, Door)", "Base = Door"?
fn goes_on_whole(p: &Parsed, index: At) -> bool {
    p.kind(index) == Some(Kind::Name)
        && !p.is_part(index)
        && !matches!(p.code(index + 1), "." | ":" | "=" | "::")
        && !matches!(p.code(index - 1), "local" | "function")
        && !(p.in_table(index) && p.code(index + 1) == "=")
}

/// Does this put something with this name into a thing that the script got from elsewhere? "door.Opened = true", but not
/// after "local door = {}", and not "self.Opened = true", which is about an object of this script.
fn puts_at(p: &Parsed, index: At) -> bool {
    if !p.is_part(index) || !p.is_name(index) {
        return false;
    }
    let start = p.path_start(index);
    let is_function = p.code(start - 1) == "function";
    if !is_function && p.code(index + 1) != "=" && !sets_several(p, start) {
        return false;
    }
    let is_direct = start + 2 == index && p.is_name(start) && !p.is_part(start);
    let is_new = || {
        p.assigned.get(p.name(start)).is_some_and(|value| {
            let first = if p.code(value.first) == "setmetatable" { value.first + 2 } else { value.first };
            p.code(first) == "{" || makes_service(p, *value)
        })
    };
    !(is_direct && (p.code(start) == "self" || is_new()))
}

/// "__index = function(_, name) ... end"
pub(super) fn answers_all(p: &Parsed, index: At) -> bool {
    p.code(index) == "__index" && p.code(index + 1) == "=" && p.code(index + 2) == "function"
}

/// Does code come from here that isn't in the game, or that nobody can name?
fn loads_unknown(p: &Parsed, index: At) -> bool {
    if p.kind(index) != Some(Kind::Name) {
        return false;
    }
    match p.code(index) {
        "require" => {
            let is_called = p.code(index + 1) == "(" && !p.is_part(index);
            let in_loop = p.code(index + 3) == ")" && p.loop_names.contains(p.name(index + 2));
            !is_called || !in_loop && !p.required_at(index).0.is_some_and(|target| matches!(target.which, Which::Is(_)))
        }
        "loadstring" | "LoadAsset" | "LoadAssetVersion" | "GetObjects" | "LoadAssetAsync" | "getfenv" | "setfenv" => {
            true
        }
        "__index" => answers_all(p, index),
        _ => false,
    }
}

fn wanted<'a>(p: &Parsed<'a>) -> Vec<Target<'a>> {
    let mut all: Vec<Target> = Vec::new();
    for index in (1..=p.size()).filter(|at| p.code(*at) == "require" && p.code(at + 1) == "(" && !p.is_part(*at)) {
        let is_tried = |func: usize| p.functions[func].holds(index) && p.runs_in_place(func);
        if let Some(target) = p.required_at(index).0.filter(|target| !all.contains(target)) {
            if !(0..p.functions.len()).any(is_tried) {
                all.push(target);
            }
        }
    }
    all
}

pub fn learn<'a>(p: &Parsed<'a>, file: &File<'a>) -> Learned<'a> {
    let mut all = Learned::default();
    if file.module.is_some() {
        all.module = describe(p, file);
    }
    // A script that only makes the remotes knows all their names, but doesn't listen to them.
    let is_remote = |at: At| p.text(at).is_some_and(is_class_of_remote);
    let only_makes = !file.hears_players && p.mentions.contains("Instance") && (1..=p.size()).any(is_remote);
    let handed = if only_makes { names_handed_on(p) } else { Vec::new() };
    all.renamed = if only_makes { renamed(p) } else { Vec::new() };
    let mut fired: Set<&str> = Set::default();
    // setfenv(require(module), { log = print })()
    let lends = (1..=p.size()).any(|index| lends_names(p, index));
    for index in 1..=p.size() {
        let (kind, value) = (p.kind(index), p.code(index));
        let word = p.value(index);
        if kind != Some(Kind::Symbol)
            && word.len() > 2
            && !(only_makes && kind == Some(Kind::Text) && !handed.contains(&index))
        {
            let says = mention_at(p, index);
            let is_lent = lends && gets_name(p, index);
            let is_put = kind == Some(Kind::Text) || puts_at(p, index);
            *all.mentioned.entry(word).or_default() |=
                says | if is_lent { mention::LENT } else { 0 } | if is_put { mention::PUT } else { 0 };
        }
        if let Some(module) = p.aliases.get(p.name(index)).filter(|_| goes_on_whole(p, index)) {
            all.patched.push((module.itself(), WHOLE));
        }
        if let Some(name) = fires_at(p, index) {
            fired.insert(name);
            fired.extend(p.name_ending(index - 2));
            if let Some(message) = p.remotes.messages.iter().find(|message| p.index_of(message.at) == Some(index)) {
                all.sends.extend(names_at(p, index - 2).into_iter().map(|name| (name, message.clone())));
            }
        } else if matches!(value, "OnServerEvent" | "OnServerInvoke") && p.code(index - 1) == "." {
            learn_listener(p, index, &mut all);
        } else if value == "OnServer" && p.code(index - 1) == ":" && p.code(index + 1) == "(" {
            // The word of the library Red. Its remotes get their names in another place.
            if !all.hears.contains(&Reach::Any) {
                all.hears.push(Reach::Any);
            }
        } else if value == "[" && p.is_name(index - 1) && super::parse::is_connect(p.code(p.end_of(index) + 2)) {
            // socket[event]:Connect(...), where event is "OnServerEvent" or "OnClientEvent"
            let picks = p.text(index + 1).is_none() && (1..=p.size()).any(|at| p.text(at) == Some("OnServerEvent"));
            if let Some(remote) = p.name_ending(index - 1).filter(|_| picks) {
                all.heard.push((remote, Heard { params: vec!["..."], call: None }));
            }
        } else if p.code(index - 1) == "function" && matches!(p.code(index + 1), "." | ":")
            || p.code(index + 1) == "." && p.code(index + 3) == "="
        {
            if let Some(patched) = p.aliases.get(p.name(index)) {
                all.patched.push((patched.itself(), p.code(index + 2)));
            }
        } else if let Some(name) = fills_at(p, index) {
            if let Some(patched) = p.aliases.get(p.name(index)) {
                all.patched.push((patched.itself(), name));
            }
        }
    }
    all.lends = lends;
    all.folders = p.aims.folders().to_vec();
    all.path = p.aims.path().into();
    all.starts = file.is_started || p.return_at.is_none();
    let unknown: Vec<At> = (1..=p.size()).filter(|index| loads_unknown(p, *index)).collect();
    all.needs_more = file.is_part || !unknown.is_empty();
    // Whatever answers for all names is among them.
    all.answers_all = unknown.iter().any(|index| answers_all(p, *index));
    all.loads_unknown = unknown.iter().any(|index| !answers_all(p, *index));
    all.wants = wanted(p);
    for name in p.type_fields.iter().filter(|name| name.len() > 2) {
        *all.mentioned.entry(name).or_default() |= mention::TYPED;
    }
    for name in fired {
        all.mentioned.entry(name).and_modify(|all| *all |= mention::FIRED);
    }
    all
}

/// The texts in what a field gets, with the name of the field: ("Ask", "ask") for `ask = remote("Ask")`.
fn renamed<'a>(p: &Parsed<'a>) -> Vec<(&'a str, &'a str)> {
    let mut all = Vec::new();
    for equals in (2..p.size()).filter(|at| p.code(*at) == "=" && p.is_name(at - 1)) {
        let is_field = p.is_part(equals - 1) || matches!(p.code(equals - 2), "{" | "," | ";");
        let Some(value) = p.first_value(equals + 1, p.size()).filter(|_| is_field) else { continue };
        let texts = (value.first..=value.last).filter_map(|at| p.text(at));
        all.extend(texts.filter(|text| *text != p.code(equals - 1)).map(|text| (text, p.code(equals - 1))));
    }
    all
}

/// Is this the thing that the script is in? "script.Parent", or a variable with it.
fn is_around_script(p: &Parsed, at: At) -> bool {
    let is_it =
        |at: At| p.code(at) == "Parent" && p.code(at - 1) == "." && p.code(at - 2) == "script" && !p.is_part(at - 2);
    let is_variable = || {
        let value = p.assigned.get(p.name(at)).filter(|_| is_bare(p, at));
        value.is_some_and(|value| value.last == value.first + 2 && is_it(value.last))
    };
    at > 2 && is_it(at) || is_variable()
}

fn learn_listener<'a>(p: &Parsed<'a>, index: At, all: &mut Learned<'a>) {
    // Only the place of the script says what this one is called.
    if let Some(around) = p.aims.path().rsplit('.').nth(1).filter(|_| is_around_script(p, index - 2)) {
        all.hears.push(Reach::Named(around.into()));
    }
    // for name, handler in handlers do folder[name].OnServerEvent:Connect(handler) end
    let open = p.open_of(index - 2).filter(|open| p.is_name(open + 1) && p.end_of(*open) == open + 2);
    if let Some(holder) = open.and_then(|open| p.loop_table.get(p.name(open + 1))) {
        let before = all.heard.len();
        for func in p.owned_by(holder.text).iter().map(|number| &p.functions[*number]) {
            if let Some(name) = func.name {
                all.heard.push((name, Heard { params: func.params.clone(), call: None }));
            }
        }
        for at in p.refs.get(*holder).into_iter().flatten() {
            if p.code(at - 3) == "=" && p.is_name(at - 4) {
                let heard = Heard { params: Vec::new(), call: Some(p.call_at(*at)) };
                all.heard.push((p.code(at - 4), heard));
            }
        }
        if all.heard.len() > before {
            return;
        }
    }
    let remote = remote_at(p, index - 2);
    let is_unknown = !is_known(p, index - 2);
    let Some(remote) = remote.filter(|_| !is_unknown) else {
        let reaches = p.remotes.heard.iter().find(|(at, _)| p.index_of(*at) == Some(index));
        // Without a syntax tree nobody knows what it is.
        let reaches = reaches.map_or(&[Reach::Any][..], |(_, reaches)| reaches);
        for reach in reaches {
            if !all.hears.contains(reach) {
                all.hears.push(reach.clone());
            }
        }
        return;
    };
    let at = if p.code(index + 1) == ":" { index + 4 } else { index + 2 };
    let func = p.function_here(at);
    let is_elsewhere =
        func.is_none() && p.is_name(at) && p.code(at + 1) == "." && p.is_name(at + 2) && p.code(at + 3) != "(";
    let heard = Heard {
        params: func.map_or_else(Vec::new, |func| p.functions[func].params.clone()),
        call: is_elsewhere.then(|| p.call_at(at + 2)),
    };
    // "assets.buy.OnServerEvent" after 'assets.buy = folder:WaitForChild("BuyItem")' is heard by both names.
    let field = p.name_ending(index - 2).filter(|field| *field != remote);
    all.heard.extend(last_name(remote).into_iter().chain(field).map(|name| (name, heard.clone())));
    all.heard.push((remote, heard));
}

/// All names that the remote at `index` has in this script.
pub fn names_at<'a>(p: &Parsed<'a>, index: At) -> Vec<&'a str> {
    let remote = remote_at(p, index);
    let field = p.name_ending(index).filter(|field| Some(*field) != remote);
    remote.into_iter().chain(remote.and_then(last_name)).chain(field).collect()
}

/// The remote at the end of a way that is one text: "Buy" in "Shop.Buy".
fn last_name(remote: &str) -> Option<&str> {
    remote.rsplit_once('.').map(|(_, name)| name).filter(|name| !name.is_empty())
}

/// What the script puts into the table with this name, if it isn't "table.name =". "" can be anything.
fn fills_at<'a>(p: &Parsed<'a>, index: At) -> Option<&'a str> {
    let is_name = p.is_name(index) && !p.is_part(index);
    if is_name && p.code(index + 1) == "[" {
        let end = p.end_of(index + 1);
        let name = p.text(index + 2).filter(|_| end == index + 3);
        return (p.code(end + 1) == "=").then_some(name.unwrap_or_default());
    }
    if is_name && p.code(index - 1) == "(" && p.code(index + 1) == "," {
        return match p.code(index - 2) {
            "rawset" => Some(p.text(index + 2).filter(|_| p.code(index + 3) == ",").unwrap_or_default()),
            "setmetatable" => Some(""),
            // Object.assign(config, given)
            "assign" if p.is_part(index - 2) => Some(""),
            _ => None,
        };
    }
    None
}

/// How many letters differ, to suggest the name that was probably meant.
fn difference(a: &str, b: &str) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.bytes().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, y) in b.bytes().enumerate() {
            let cost = usize::from(!x.eq_ignore_ascii_case(&y));
            let best = (row[j + 1] + 1).min(row[j] + 1).min(corner + cost);
            corner = std::mem::replace(&mut row[j + 1], best);
        }
    }
    row[b.len()]
}
fn closest<'a, T>(name: &str, defs: &Map<&'a str, T>) -> Option<&'a str> {
    let most = (name.len() / 2).max(3);
    let scores = defs.keys().map(|other| (difference(name, other), *other));
    scores.filter(|(score, _)| *score <= most).min().map(|(_, name)| name)
}

/// The shortest circle of modules that starts and ends at this one. It has to be in one.
fn circle(start: FileId, game: Ask) -> Option<Vec<FileId>> {
    let mut came_from: Map<FileId, FileId> = Map::default();
    let (mut queue, mut position) = (vec![start], 0);
    let knot = game.knot(start);
    while position < queue.len().min(4999) {
        let current = queue[position];
        position += 1;
        budget::tick();
        for (file, _) in game.loads(current) {
            if file == start {
                let (mut path, mut at) = (vec![start, current], current);
                while at != start {
                    at = came_from[&at];
                    path.push(at);
                }
                path.reverse();
                return Some(path);
            }
            // Whatever isn't in the same knot can't lead back.
            if !came_from.contains_key(&file) && knot.is_some() && game.knot(file) == knot {
                came_from.insert(file, current);
                queue.push(file);
            }
        }
    }
    None
}

impl<'a> Checking<'_, 'a> {
    /// The data store or the player that the value ending at `index` stands for, also if another script gives it.
    pub fn thing_at(&self, index: At) -> Option<Thing> {
        let p = self.p;
        let range = p.source_at(index).unwrap_or_else(|| Range { first: p.path_start(index), last: index });
        let open = p.open_of(range.last).filter(|_| p.code(range.last) == ")");
        if p.code(range.last) == "LocalPlayer" {
            return Some(Thing::Player);
        } else if open.is_some_and(|open| makes_store(p.code(open - 1))) {
            return Some(Thing::Store);
        } else if makes_store(p.code(range.last)) {
            return Some(Thing::Store); // pcall(service.GetDataStore, service, "Coins")
        }
        let game = self.game?;
        let is_result = open.is_some() && p.code(range.first) != "require";
        // "Shared.Stores.Coins"
        let is_deeper = !is_result && range.first + 4 == range.last && p.code(range.first + 1) == ".";
        let target = if is_result {
            p.made_at(range).filter(Target::is_made)
        } else if is_deeper {
            let table = p.taken_at(Range { first: range.first, last: range.last - 2 });
            table.and_then(|table| table.field(p.code(range.last)))
        } else {
            p.taken_at(range)
        }?;
        game.thing(target)
    }

    /// The module that the value ending at `index` stands for, if it comes through a table, a function or an object.
    fn source_module(&self, index: At) -> Option<Target<'a>> {
        let (p, game) = (self.p, self.game?);
        let source = p.source_at(index).or_else(|| {
            // "require(Shop).buy()"
            let first = p.path_start(index);
            (p.code(index) == ")" && p.code(first) == "require").then_some(Range { first, last: index })
        })?;
        p.taken_at(source).or_else(|| game.handed_by(p.made_at(source)?))
    }

    pub fn check_links(&mut self) {
        let Some(game) = self.game else { return };
        let _timer = timings::part(Part::Links);
        self.check_circle();
        self.check_gives_nothing();
        self.check_class_itself();
        let p = self.p;
        // How often each variable gets a value.
        let changes: LazyCell<Map<Name, usize>, _> = LazyCell::new(|| {
            let mut all = Map::default();
            for equals in (2..p.size()).filter(|at| p.code(*at) == "=") {
                // "a, b = b, a"
                let mut at = equals - 1;
                while p.is_name(at) && !p.is_part(at) {
                    *all.entry(p.name(at)).or_default() += 1;
                    at -= if p.code(at - 1) == "," { 2 } else { break };
                }
            }
            all
        });
        // The names in "Door.__index = Door", and those of all functions.
        let is_class = |at: &At| p.code(*at) == "__index" && p.code(at - 1) == "." && p.code(at + 1) == "=";
        let classes: Map<&str, ()> = (3..p.size()).filter(is_class).map(|at| (p.code(at - 2), ())).collect();
        let defined: Map<&str, ()> = p.functions.iter().filter_map(|func| Some((func.name?, ()))).collect();
        // What is taken from everything with the same name: "Character" and "Name" from "player".
        let taken: LazyCell<Map<&str, Vec<&str>>, _> = LazyCell::new(|| {
            let mut all: Map<&str, Vec<&str>> = Map::default();
            for at in (3..=p.size()).filter(|at| p.is_part(*at) && p.is_name(*at) && p.is_name(at - 2)) {
                all.entry(p.code(at - 2)).or_default().push(p.code(at));
            }
            all
        });
        for index in 1..=p.size() {
            if matches!(p.code(index + 1), "." | ":") && p.is_name(index + 2) && p.code(index + 3) == "(" {
                let is_in_table = p.code(index) == "]";
                let source = || p.source_at(index).and_then(|source| p.made_only_at(source)).filter(Target::is_made);
                let is_one = || is_in_table || changes.get(&p.name(index)) == Some(&1);
                if let Some(object) = p.object_at(index + 2).filter(|_| is_one()) {
                    self.check_made_call(index, object);
                } else if let Some(object) =
                    source().filter(|object| self.is_simple(*object) && !game.is_put(p.code(index + 2)))
                {
                    let before = self.problems.len();
                    self.check_made_call(index, object);
                    self.problems[before..].iter_mut().for_each(|problem| problem.yields = true);
                }
            }
            if matches!(p.code(index - 1), "." | ":") && p.is_name(index) && p.code(index + 1) == "(" {
                self.check_unknown(index);
            }
            let is_method =
                p.code(index + 1) == ":" && p.code(index + 3) == "(" && p.is_name(index) && !p.is_part(index);
            if is_method && !classes.is_empty() && !defined.contains_key(p.code(index + 2)) {
                self.check_own_object(index, &classes);
            }
            if p.is_part(index) && p.is_name(index) {
                self.check_module_field(index);
                self.check_made_field(index, |name| changes.get(&name) == Some(&1));
                self.check_absent(index);
                self.check_typo(index, || taken.get(p.code(index - 2)).map_or(&[][..], Vec::as_slice));
            }
            if p.code(index) == "self" && p.code(index + 1) == "." && p.code(index + 3) == "(" && !p.is_part(index) {
                self.check_own_dot(index);
            }
            if p.code(index) == "self" && p.code(index + 1) == ":" && !p.is_part(index) {
                self.check_own_call(index);
            }
            // "return Tools", and not "return table.freeze(Tools)"
            let is_own = || {
                let named = p.return_at.filter(|at| matches!(p.code(at + 2), "" | ";" | "::"));
                p.is_name(index) && named.is_some_and(|at| p.name(at + 1) == p.name(index))
            };
            if matches!(p.code(index + 1), "." | ":") && p.code(index + 3) == "(" && !p.is_part(index) && is_own() {
                if let Some(own) = p.itself() {
                    self.check_nowhere(index, own);
                    self.check_own_table(index, own);
                }
            }
            if p.is_name(index) {
                let is_call = p.is_name(index + 2) && p.code(index + 3) == "(";
                let separator = p.code(index + 1);
                let is_first = !p.is_part(index) && p.code(index - 1) != "function";
                if is_call && matches!(separator, "." | ":") {
                    // "All.Shop.buy()", but not "self.All.Shop.buy()".
                    let is_second = || p.code(index - 1) == "." && !p.is_part(index - 2);
                    let module = p.stands_for(index + 2).filter(|module| is_first || !module.is_whole() && is_second());
                    match module {
                        Some(module)
                            if !module.is_made() && !(module.is_whole() && p.parts.contains(p.name(index))) =>
                        {
                            self.check_module_call(index, module)
                        }
                        // "self.shop.buy()", "shops.food.buy()"
                        None if self.source_module(index).is_some() => {
                            let module = self.source_module(index).expect("it was just there");
                            self.check_module_call(index, module);
                        }
                        None if is_first && separator == "." => self.check_object_call(index),
                        _ => {}
                    }
                    if let Some(module) = module.filter(Target::is_made).and_then(|made| game.handed_by(made)) {
                        self.check_module_call(index, module);
                    }
                    if separator == "." && p.code(index - 1) == "." {
                        self.check_part_call(index);
                    }
                }
            }
            if p.code(index) == ")" && matches!(p.code(index + 1), "." | ":") && p.code(index + 3) == "(" {
                if let Some(module) = self.source_module(index) {
                    self.check_module_call(index, module);
                }
            }
            if let Some(remote) = fires_at(p, index) {
                self.check_message(index, remote, game);
            }
        }
    }

    /// "door:FindFirstChil(...)" and "door.GetChildren()", also if nobody knows what "door" is: nothing in the whole game
    /// has such a function, and only one that every object has can be meant.
    fn check_unknown(&mut self, index: At) {
        let (p, game) = (self.p, self.game.expect("only called with a game"));
        let (object, called) = (p.code(index - 2), p.code(index));
        // Names of one word, such as "Destroy", are in many libraries.
        let has_words = |name: &str| name.bytes().skip(1).filter(u8::is_ascii_uppercase).count() > 0;
        if called.len() < 6 || !has_words(called) || !is_called_as_part(p, index) {
            return;
        }
        let of_every_object = || ["Instance", "Object"].iter().flat_map(|class| api().types[*class].members.iter());
        if p.code(index - 1) == "." {
            let has_all = of_every_object().any(|(name, member)| *name == called && member.is_method());
            // A library that isn't there can have "Net.FireAllClients(...)".
            // "game.GetService(...)": nobody can have put another one there.
            let is_of_game =
                || p.name(index - 2).variable == 0 && !p.is_part(index - 2) && matches!(object, "game" | "workspace");
            let knows_all = || is_of_game() || !self.needs_more() && game.has_all(self.file.script as FileId);
            let is_there = has_all || api().methods.contains_key(called) && knows_all();
            if !is_there || !lacks_object(p, called, index + 1) || game.is_given(called) {
                return;
            }
            let why =
                format!("\"{called}\" needs the object before a \":\", so this line stops the script with an error.");
            let object = if p.is_name(index - 2) { object } else { "" };
            let todo = format!("Write {object}:{called}(...) instead of {object}.{called}(...).");
            let mut problem = self.swap(index - 2, ":", todo);
            problem.rule = "failing-line";
            self.report(Problem { why: Some(why), ..problem });
            return;
        }
        if api().methods.contains_key(called) || api().hidden.contains_key(called) {
            return;
        }
        let methods = of_every_object().filter(|(_, member)| member.is_method()).map(|(name, _)| *name);
        let meant_by = |called: &str| {
            let near = roblox::closest(called, methods.clone()).filter(|meant| is_misspelled(called, meant));
            near.or_else(|| methods.clone().filter(|meant| leaves_out_words(called, meant)).min())
        };
        // Most are functions of the game itself, and asking for that is much quicker than looking for a near name.
        if game.is_given(called) {
            return;
        }
        let Some(meant) = meant_by(called) else { return };
        // "t:setAttribute(path, true)" next to "t:respawn()" is a function of a library that isn't in the game.
        let mut others = (1..=p.size())
            .filter(|at| p.is_name(index - 2) && p.name(*at) == p.name(index - 2) && !p.is_part(*at))
            .filter(|at| p.code(at + 1) == ":" && p.code(at + 3) == "(")
            .map(|at| p.code(at + 2));
        let is_near =
            |name: &str| is_of_roblox(name) || roblox::closest(name, names_of_roblox().iter().copied()).is_some();
        let is_of_library = |name: &str| !game.is_given(name) && !is_near(name) && meant_by(name).is_none();
        if !others.any(is_of_library) {
            let why =
                format!("Nothing has a function called \"{called}\", so this line stops the script with an error.");
            let todo = format!("Did you mean \"{meant}\"?");
            self.report(Problem { why: Some(why), todo: Some(todo), ..Problem::new("failing-line", p.line(index)) });
        }
    }

    /// Does this script load something that isn't in the game?
    fn needs_more(&self) -> bool {
        (1..=self.p.size()).any(|index| loads_unknown(self.p, index))
    }

    /// "door:sharpen()" after "local door = Door.new()", and "self:sharpen()" in a function of "Door", if Door is in this
    /// script and no script has anything called "sharpen".
    fn check_own_object(&mut self, index: At, classes: &Map<&str, ()>) {
        let p = self.p;
        let object = p.name(index);
        let class = if p.code(index) == "self" {
            let of_class = p.functions.iter().filter(|func| func.method && func.holds(index));
            of_class.min_by_key(|func| func.last - func.first).and_then(|func| func.owner)
        } else {
            let made = p.assigned.get(object).filter(|value| {
                let is_call = p.code(value.first + 1) == "." && p.code(value.first + 3) == "(";
                is_call && p.end_of(value.first + 3) == value.last && !p.is_part(value.first)
            });
            made.map(|value| (p.code(value.first), p.code(value.first + 2)))
                .filter(|(class, makes)| {
                    p.functions.iter().any(|func| func.owner == Some(class) && func.name == Some(makes) && !func.method)
                })
                .map(|(class, _)| class)
        };
        // The one that the module gives is looked at as a whole.
        let own = p.return_at.filter(|_| p.module.is_some()).map(|at| p.code(at + 1));
        if let Some(class) = class.filter(|class| Some(*class) != own && classes.contains_key(class)) {
            let called = p.code(index + 2);
            let defs: Map<&str, ()> = p
                .functions
                .iter()
                .filter(|func| func.owner == Some(class))
                .filter_map(|func| Some((func.name?, ())))
                .collect();
            if self.is_nowhere(index, self.file.script as FileId) {
                self.report_nowhere(index, class, closest(called, &defs));
            }
        }
    }

    /// "self.routes[name]" and "graph:nodes()" if nothing in the whole game ever gives anything called that.
    fn check_absent(&mut self, index: At) {
        let (p, game) = (self.p, self.game.expect("only called with a game"));
        let (name, own) = (p.code(index), self.file.script as FileId);
        let is_field = p.code(index + 1) != "(";
        let is_of_self = p.code(index - 2) == "self" && !p.is_part(index - 2);
        let is_given = || matches!(mention_at(p, index), mention::GIVEN | mention::RUN);
        let is_of_other = is_field && !is_of_self;
        // "self.Client.Sold:Fire(player)" in a service.
        let is_of_client = p.code(index - 2) == "Client" && p.code(index - 4) == "self" && !p.is_part(index - 4);
        if is_of_client && name.len() > 2 && mention_at(p, index) == mention::NEEDED {
            return self.check_own_absent(index);
        }
        if name.len() < 3 || is_of_other && (!is_only_changed(p, index) || is_of_roblox(name)) || is_given() {
            return;
        }
        // Other checks know what a module has.
        let is_module = || p.stands_for(index).is_some() || self.source_module(index - 2).is_some();
        let is_known = || matches!(name, "typeof" | "disconnect") || is_of_roblox(name) || is_module();
        if !is_field && is_known() {
            return;
        }
        if game.may_be_there(name, own) {
            if is_of_self {
                self.check_own_absent(index);
            }
            return;
        }
        let is_own = || is_of_self && self.is_own_object(index);
        let has_own = || self.has_own(own) || self.is_of_own_class(index);
        let mut meant = None;
        if is_field && !is_of_self {
            // What somebody saved or sent can have more than the game says.
            let comes_from_outside =
                || ["JSONDecode", "GetAsync", "UpdateAsync"].iter().any(|word| game.is_there(word));
            if !game.is_whole()
                || comes_from_outside()
                || game.is_typed(name)
                || is_put_together(game, name)
                || is_module()
            {
                return;
            }
        } else if is_field {
            meant = is_of_self.then(|| self.near_field(index)).flatten();
            if !is_own() || meant.is_none() && !has_own() {
                return;
            }
        } else {
            let is_open = || !game.is_whole() && !(is_own() && has_own());
            if game.is_typed(name) || is_put_together(game, name) || is_open() {
                return;
            }
        }
        let start = p.path_start(index);
        let first = p.open_of(start - 2).filter(|_| p.is_part(start)).map_or(start, |open| open + 1);
        // "if door then (door):open() end"
        let is_word = matches!(p.code(first), "then" | "do" | "else" | "return" | "and" | "or" | "not" | "in" | "end");
        let first = if is_word && p.code(first + 1) == "(" { first + 2 } else { first };
        // Nobody may ever call "function Maid:givePromise(promise)" in this game, or only something outside of it.
        let is_never_run = |name: Name<'a>| {
            let is_param = |func: &&Func| func.holds(index) && func.names.contains(&name);
            let of_param = p.functions.iter().filter(is_param).min_by_key(|func| func.last - func.first);
            of_param.is_some_and(|func| !func.name.is_some_and(|name| game.is_run(name)))
        };
        // "local next, last = promise.resolved(promise), nil"
        let made = p.assigned.get(p.name(first));
        let comes_from_param = || {
            let start = (1..=index).find(|at| p.name(*at) == p.name(first)).unwrap_or(index);
            let is_same_line = |at: &At| p.line(*at) == p.line(start);
            // "local settings" without a value, and nothing ever gives it one.
            let is_empty = p.code(start - 1) == "local" && !matches!(p.code(start + 1), "=" | ",") && made.is_none();
            is_empty
                || is_never_run(p.name(first))
                || (start + 1..=p.size()).take_while(is_same_line).any(|at| p.is_name(at) && is_never_run(p.name(at)))
        };
        if !is_own() && comes_from_param() || is_of_self && self.is_of_framework(index - 2, name) {
            return;
        }
        // "expect(sum).to.equal(5)" of a test library that isn't in the game. Another rule tells who has no "expect".
        let root = p.name(first);
        let is_global = p.is_name(first) && root.variable == 0 && !p.is_part(first) && !root.text.is_empty();
        let is_known_root = || root.text == "self" || api().globals.contains_key(root.text);
        let is_made_here = || {
            p.assigned.contains(root)
                || p.functions.iter().any(|func| func.owner.is_none() && func.name == Some(root.text))
        };
        // The other half of the program knows what is in "os", and whether that line ever runs.
        if !is_field && is_global && index == first + 2 && api().libraries.contains_key(root.text) && !is_made_here() {
            return;
        }
        let is_from_outside = is_global && !is_known_root() && !is_made_here();
        if !(is_field && is_of_self) && (is_from_outside || self.is_optional(first, index)) {
            return;
        }
        // "local service = game:GetService("NewestService")" can have what the list doesn't know yet.
        let is_method = p.code(index - 1) == ":" && name.starts_with(|first: char| first.is_ascii_uppercase());
        let is_object = |value: &Range| {
            let gives_object = |name: &str| name == "GetService" || is_of_roblox(name);
            (value.first..value.last).any(|at| p.is_part(at) && gives_object(p.code(at)))
        };
        if !is_field && is_method && (is_object(&Range { first, last: index }) || made.is_some_and(is_object)) {
            return;
        }
        let rule = if is_method { "missing-function" } else { "failing-line" };
        if self.has_seen("failing-line", p.line(index)) || self.has_seen("missing-function", p.line(index)) {
            return;
        }
        let what = if is_field { "" } else { "function " };
        let why = format!("Nothing in the game has a {what}\"{name}\", so this line stops the script with an error.");
        let todo = meant.map(|meant| format!("Did you mean \"{meant}\"?"));
        self.report(Problem { why: Some(why), todo, ..Problem::new(rule, p.line(index)) });
    }

    /// "player.Characer:FindFirstChild(...)" next to "player.Character", if nothing in the game has the first name.
    /// `taken` are all names that the script takes from something with this name, as often as it does.
    fn check_typo<'t>(&mut self, index: At, taken: impl FnOnce() -> &'t [&'a str])
    where
        'a: 't,
    {
        let (p, game) = (self.p, self.game.expect("only called with a game"));
        let (name, line) = (p.code(index), p.line(index));
        if name.len() < 7 || mention_at(p, index) & (mention::NEEDED | mention::PART) == 0 || is_of_roblox(name) {
            return;
        }
        let taken = taken();
        let Some(meant) = taken.iter().copied().find(|other| is_typo(name, other)) else { return };
        // "Sounds.Divegent:Clone()" is about an object, and its name can have the same mistake.
        let is_object = p.code(index + 1) == ":" && api().member("Instance", p.code(index + 2)).is_some();
        if is_object && !is_of_roblox(meant) {
            return;
        }
        let count = |name: &str| taken.iter().filter(|other| **other == name).count();
        let is_there = game.may_be_there(name, self.file.script as FileId)
            || game.is_typed(name)
            || game.is_mentioned_twice(name)
            || is_put_together(game, name);
        let is_meant = || is_of_roblox(meant) || game.may_be_there(meant, self.file.script as FileId);
        if is_there || count(name) > count(meant) || !is_meant() {
            return;
        }
        if self.has_seen("failing-line", line) || self.has_seen("missing-function", line) {
            return;
        }
        let why = format!("Nothing in the game has a \"{name}\", so this line stops the script with an error.");
        let todo = format!("Did you mean \"{meant}\"?");
        self.report(Problem { why: Some(why), todo: Some(todo), ..Problem::new("failing-line", line) });
    }

    /// The same if other things in the game have that name, but this class certainly doesn't: its script says everything
    /// about it and never gives it that, and no other script puts something with that name into what it gets.
    fn check_own_absent(&mut self, index: At) {
        let (p, game) = (self.p, self.game.expect("only called with a game"));
        let name = p.code(index);
        let of_class = p.functions.iter().filter(|func| func.owner.is_some() && func.holds(index));
        let class = of_class.min_by_key(|func| func.last - func.first).and_then(|func| func.owner);
        let Some(class) = class else { return };
        let (is_service, makes_object) = self.kind_of_class(class);
        // Whoever makes the objects decides what is in them.
        if !is_service && !makes_object || is_service && matches!(name, "Client" | "KnitComm") {
            return;
        }
        let is_there = |at: At| {
            if p.value(at) != name || p.kind(at) == Some(Kind::Symbol) {
                return false;
            }
            let is_part = p.is_part(at) && p.is_name(at);
            is_part && mention_at(p, at) == mention::GIVEN || p.text(at).is_some() || p.in_table(at) && !is_part
        };
        if (1..=p.size()).any(is_there) || game.is_put(name) {
            return;
        }
        let is_given = p.return_at.is_some_and(|at| class == p.code(at + 1));
        // Somebody can build another class on one that a library gives, and call its functions on that.
        let is_closed = || match p.itself().filter(|_| is_given) {
            Some(own) => {
                // The framework finds its services by itself.
                (game.is_required(own) || is_service)
                    && game.children(own).next().is_none()
                    && !game.is_patched(own, WHOLE)
            }
            None => true,
        };
        if !self.is_own_object(index) || !is_closed() || !self.is_of_own_class(index) {
            return;
        }
        let line = p.line(index);
        if self.has_seen("failing-line", line) || self.has_seen("missing-function", line) {
            return;
        }
        let is_call = p.code(index + 1) == "(";
        let (what, rule) = if is_call { ("function ", "missing-function") } else { ("", "failing-line") };
        let why = format!(
            "This script never gives an object of {class} a {what}\"{name}\", so this line stops the script with an error."
        );
        let todo = self.near_field(index).map(|meant| format!("Did you mean \"{meant}\"?"));
        self.report(Problem { why: Some(why), todo, ..Problem::new(rule, line) });
    }

    /// Whether a class of this script is a service of a framework, and whether the script makes objects of it.
    fn kind_of_class(&self, class: &'a str) -> (bool, bool) {
        let p = self.p;
        *self.classes.borrow_mut().entry(class).or_insert_with(|| {
            let makes_object = |at: At| {
                p.code(at) == "setmetatable"
                    && p.arguments(at + 1).get(1).is_some_and(|given| p.single(*given) == class)
            };
            (is_service(p, class), (1..=p.size()).any(makes_object))
        })
    }

    /// Does this object come from a call that also says whether there is one, and does somebody ask for that before
    /// `index`? "local found, Promise = findPromise()", and then "if found then Promise.resolve() end".
    fn is_optional(&self, object: At, index: At) -> bool {
        let p = self.p;
        let is_declared = |at: &At| p.name(*at) == p.name(object) && p.code(at - 1) == "," && p.code(at + 1) == "=";
        let Some(at) = (1..index).find(is_declared) else { return false };
        let answer = at - 2;
        p.code(answer - 1) == "local"
            && p.first_value(at + 2, p.size()).is_some_and(|value| p.code(value.last) == ")")
            && (at..index)
                .any(|ask| p.name(ask) == p.name(answer) && matches!(p.code(ask - 1), "if" | "elseif" | "not" | "and"))
    }

    /// "self.draw()" in a function of a class whose "function Screen:draw()" uses the object.
    fn check_own_dot(&mut self, index: At) {
        let (p, called) = (self.p, self.p.code(index + 2));
        let of_class = p.functions.iter().filter(|func| func.owner.is_some() && func.holds(index));
        let Some(owner) = of_class.min_by_key(|func| func.last - func.first).filter(|func| func.method) else { return };
        let mut named = p.functions.iter().filter(|func| func.name == Some(called));
        let (Some(func), None) = (named.next(), named.next()) else { return };
        let uses_object = || (func.first..func.last).any(|at| p.code(at) == "self" && !p.is_part(at));
        // "self.draw = draw", or a text that something is put in with.
        let is_given =
            || (1..=p.size()).any(|at| p.code(at) == called && p.code(at + 1) == "=" || p.text(at) == Some(called));
        let is_same = func.method && func.owner == owner.owner;
        if is_same && p.arguments(index + 3).is_empty() && uses_object() && !is_given() {
            self.report(self.wrong_dot(index));
        }
    }

    /// The name of another field of "self" in this script that differs by one letter: "Settings" for "self.Setting[name]".
    fn near_field(&self, index: At) -> Option<&'a str> {
        let p = self.p;
        let is_near = |at: &At| {
            p.is_part(*at)
                && p.code(at - 2) == "self"
                && p.code(index).len() > 4
                && p.code(*at) != p.code(index)
                && difference(p.code(index), p.code(*at)) == 1
        };
        (3..=p.size()).find(is_near).map(|at| p.code(at))
    }

    /// Can the objects of this script only have what the game gives them? A framework that isn't in the game can put its
    /// own things into a service, which is a table without objects.
    fn has_own(&self, file: FileId) -> bool {
        let (p, game) = (self.p, self.game.expect("only called with a game"));
        let has_objects = || (1..=p.size()).any(|at| p.code(at) == "__index");
        // Only what the class is built on can answer for a name that nothing has.
        let is_alone = self.file.extends.is_empty() && !(1..=p.size()).any(|at| answers_all(p, at));
        game.is_whole() || has_objects() && if is_alone { game.loads_all(file) } else { game.has_all(file) }
    }

    /// Is this in a function of a class about which this script says everything? Libraries that aren't in the game can't
    /// add anything to it then.
    fn is_of_own_class(&self, index: At) -> bool {
        let (p, own) = (self.p, self.file.script as FileId);
        let of_class = p.functions.iter().filter(|func| func.owner.is_some() && func.holds(index));
        let class = of_class.min_by_key(|func| func.last - func.first).and_then(|func| func.owner);
        let is_there = |module| self.game.is_some_and(|game| game.has_module(module));
        let is_alone = || self.file.extends.is_empty() && self.game.is_some_and(|game| !game.is_built_on_by_all(own));
        // The framework can give functions to its services.
        let is_whole = |class: &str| !is_service(p, class) || p.code(index + 1) != "(";
        class.is_some_and(|class| is_whole(class) && is_alone() && keeps_to_itself(p, class, is_there))
    }

    /// Is "self" at this place an object of a class of this script, and are the names of all that is put into it written
    /// down?
    fn is_own_object(&self, index: At) -> bool {
        let p = self.p;
        let of_class = p.functions.iter().filter(|func| func.owner.is_some() && func.holds(index));
        let Some(func) = of_class.min_by_key(|func| func.last - func.first) else { return false };
        // "local self = setmetatable({}, Door)"
        let is_made = || {
            (func.first..index).any(|at| {
                p.code(at) == "self" && p.code(at + 1) == "=" && matches!(p.code(at + 2), "setmetatable" | "{")
            })
        };
        let is_filled = |at: At| {
            p.code(at) == "rawset"
                || p.code(at) == "self" && p.code(at + 1) == "[" && {
                    let end = p.end_of(at + 1);
                    let is_nil = p.code(end + 2) == "nil" && !matches!(p.code(end + 3), "or" | "==" | "~=");
                    p.code(end + 1) == "=" && !is_nil && !(p.text(at + 2).is_some() && end == at + 3)
                }
        };
        // "function Door.open(self: Door)", but "self" can be anything if there are no objects of Door.
        // "function Door.greet(self: Guest.Guest)" gets an object of another script's class.
        let is_of_other = || {
            let typed = func.sorts.first().map(|sort| p.typed(*sort));
            matches!(typed, Some(Typed::Of(module, name)) if module.name == &*name && func.owner != Some(module.name))
        };
        let has_object =
            func.method || func.params.first() == Some(&"self") && !is_of_other() && self.is_of_own_class(index);
        (has_object || is_made()) && !(1..=p.size()).any(is_filled)
    }

    /// "Option.new(value)" in the module that gives "Option", if it's a simple one that never gets a "new".
    fn check_own_table(&mut self, index: At, own: Target<'a>) {
        let (p, game) = (self.p, self.game.expect("only called with a game"));
        let Some(info) = game.only_module(own) else { return };
        let called = p.code(index + 2);
        let has_said = self.has_seen("failing-line", p.line(index));
        let is_there = has_said
            || !is_called_as_part(p, index + 2)
            || info.open
            || info.defs.contains_key(called)
            || game.is_patched(own, called);
        if is_there || called == "typeof" || !info.extends.is_empty() || self.asks_for(index) {
            return;
        }
        if p.code(index + 1) == ":" && !self.has_own(self.file.script as FileId) {
            return;
        }
        let todo = closest(called, &info.defs).map(|meant| format!("Did you mean \"{meant}\"?"));
        let why = format!(
            "This script never gives {} a \"{called}\", so this line stops the script with an error.",
            own.name
        );
        self.report(Problem { why: Some(why), todo, ..Problem::new("missing-function", p.line(index)) });
    }

    /// "Tools.sharpen()" if no script has anything called "sharpen", also if somebody could add something to the module.
    fn check_nowhere(&mut self, index: At, module: Target<'a>) {
        let game = self.game.expect("only called with a game");
        // "return PluginManager()" gives something that nobody knows.
        let Some(info) = game.only_module(module).filter(|info| !info.defs.is_empty()) else { return };
        let Some(file) = game.file_of(module) else { return };
        if self.is_nowhere(index, file) {
            self.report_nowhere(index, module.name, closest(self.p.code(index + 2), &info.defs));
        }
    }

    /// Has nothing in the game a function with the name in this call, going by what the script `file` can have it from?
    fn is_nowhere(&self, index: At, file: FileId) -> bool {
        let (p, game, called) = (self.p, self.game.expect("only called with a game"), self.p.code(index + 2));
        // "Tools: typeof(Tools)" is a type.
        if called.len() < 3 || called == "typeof" || !is_called_as_part(p, index + 2) {
            return false;
        }
        !game.is_given(called) && !is_of_roblox(called) && game.has_all(file) && !self.is_of_framework(index, called)
    }

    /// Can a framework that isn't in the game have put this function into the module? No script of the game loads the
    /// module, so only somebody else can run its "function Shop:Start()", with whatever is in "self" by then. Either
    /// some files of the game can't be read, or other modules use the same function: "Shop:DebugLog(text)". `index` is the object.
    fn is_of_framework(&self, index: At, called: &str) -> bool {
        let (p, game) = (self.p, self.game.expect("only called with a game"));
        let (Some(own), Some(at)) = (p.itself(), p.return_at) else { return false };
        let of_module = |func: &&Func<'a>| func.method && func.owner == Some(p.code(at + 1));
        let names: Vec<_> = p.functions.iter().filter(of_module).filter_map(|func| func.name).collect();
        let is_run_here = || names.iter().all(|name| game.is_run(name)) && game.may_load(&p.aims);
        // Tests of a class call its functions on what it made, also those that are gone.
        // "setmetatable(Part, { __index = Shop })" once at the start only lends the functions.
        let is_base = |index: At| p.code(index - 1) == "{" && (p.in_function(index) || p.code(index - 2) != ",");
        let is_class = (3..p.size())
            .filter(|index| p.code(*index) == "__index")
            .any(|index| p.code(index - 2) == p.code(at + 1) || is_base(index) && p.code(index + 2) == p.code(at + 1));
        // "self:GetController("Shop")", but not nearly the name of something that it has.
        let is_plain = || p.assigned.get(p.name(at + 1)).is_some_and(|value| p.code(value.first) == "{");
        let is_near = || names.iter().any(|name| difference(called, name) <= 2) || self.near_field(index + 2).is_some();
        let is_put_in = || {
            let is_of_module = self.file.has_unseen && p.code(index) == "self" && is_plain();
            is_of_module && !is_near() && !game.is_loaded(self.file.script as FileId)
        };
        let is_shared = || game.is_twice_of_self(called) || !is_class && game.is_mentioned_twice(called);
        let is_known_by_name = || !game.is_required(own) && is_shared() && !is_run_here();
        !names.is_empty() && (is_known_by_name() || !is_class && is_put_in())
    }

    fn report_nowhere(&mut self, index: At, owner: &str, meant: Option<&str>) {
        let (p, called) = (self.p, self.p.code(index + 2));
        let why = format!(
            "{owner} has no function called \"{called}\", and no other script has one, so this line stops the script with an error."
        );
        let todo = meant.map(|meant| format!("Did you mean \"{meant}\"? If not, add \"{called}\" to {owner}."));
        self.report(Problem { why: Some(why), todo, ..Problem::new("failing-line", p.line(index)) });
    }

    fn check_circle(&mut self) {
        let (Some(game), Some(_)) = (self.game, self.p.module) else { return };
        let own = self.file.script as FileId;
        if game.knot(own).is_none() {
            return;
        }
        let Some(path) = circle(own, game) else { return };
        if path.iter().any(|file| game.name_in_knot(own) > game.name_in_knot(*file)) {
            return; // Report each circle once.
        }
        let step = |(position, file): (usize, &FileId)| {
            let next = path.get(position + 1).unwrap_or(&path[1]);
            let line = game.loads(*file).find(|(other, _)| other == next).map_or(0, |(_, line)| line);
            Step { file: *file, line }
        };
        let trail: Vec<Step> = path.iter().enumerate().map(step).collect();
        self.report(Problem { trail: trail.clone(), ..Problem::new("load-loop", trail[0].line) });
    }

    /// A module without a "return" at its end: whoever requires it stops with an error.
    fn check_gives_nothing(&mut self) {
        let (p, own) = (self.p, self.file.script as FileId);
        let (Some(game), Some(_)) = (self.game, p.module) else { return };
        if self.file.is_started {
            if game.is_wanted(own) {
                let why = "This is no ModuleScript, so each script that requires it stops with an error.";
                let todo = "Make it a ModuleScript that gives something back, or don't require it.";
                self.report(Problem {
                    why: Some(why.into()),
                    todo: Some(todo.into()),
                    ..Problem::new("failing-line", 1)
                });
            }
            return;
        }
        let gives =
            |at: At| p.token(at + 1).is_some() && !matches!(p.code(at + 1), ";" | "end" | "else" | "elseif" | "until");
        // "export function open() end" gives something as well.
        let exports = |at: At| p.code(at) == "export" && matches!(p.code(at + 1), "local" | "const" | "function");
        let mut returns = (1..=p.size()).filter(|at| p.code(*at) == "return" && !p.in_function(*at)).map(gives);
        // A loop at the end can run forever, and then nobody comes to the end.
        let ends = match returns.next() {
            Some(gives) => !gives && !returns.any(|gives| gives),
            None => !p.flow.functions.is_empty() && p.flow.ends_by_itself(0),
        };
        if !ends || (1..=p.size()).any(exports) || !game.is_wanted(own) {
            return;
        }
        let line = p.line(p.size()).max(1);
        let why = "This module gives nothing back, so each script that requires it stops with an error.";
        let todo = "Give back what the others need with \"return\" in the last line.";
        self.report(Problem { why: Some(why.into()), todo: Some(todo.into()), ..Problem::new("failing-line", line) });
    }

    /// The fix for a call that needs the other separator.
    fn swap(&self, index: At, right: &str, todo: String) -> Problem {
        let token = self.p.token(index + 1).expect("the separator was read before");
        let edit = Edit {
            start: token.start(),
            end: token.end(),
            text: right.into(),
            line: token.line,
            old: token.value.into(),
        };
        Problem { todo: Some(todo), edits: vec![edit], ..Problem::new("wrong-call", self.p.line(index)) }
    }
    fn wrong_dot(&self, index: At) -> Problem {
        let (p, called) = (self.p, self.p.code(index + 2));
        // The "carts[player]" of carts[player].put().
        let first = p.open_of(index).map_or(index, |open| open - 1);
        let ends = p.token(first).zip(p.token(index));
        let name = ends.map_or("", |(first, last)| &p.source[first.start()..last.end()]);
        self.swap(index, ":", format!("Write {name}:{called}(...) instead of {name}.{called}(...)."))
    }

    /// Knit gives a player only the "Client" part of a service: after "Pets = Knit.GetService(...)", "Pets:Feed()" is the
    /// function "Pets.Client:Feed(player)".
    fn is_for_players(&self, index: At, service: Target<'a>) -> bool {
        let (p, game) = (self.p, self.game.expect("only called with a game"));
        let is_of_client = |id: &Id| game.record(*id).owner == Some("Client");
        self.file.side != Side::Server
            && p.services.contains(p.name(index))
            && game.function(service, p.code(index + 2)).iter().any(is_of_client)
    }

    /// Does the script look whether "Module.name" is there, as in: if Module.name then Module.name() end
    /// Loops do that as well: while Module.name do Module.name() end
    fn asks_for(&self, call: At) -> bool {
        let p = self.p;
        (1..=p.size()).any(|index| {
            p.code(index) == p.code(call)
                && p.code(index + 1) == "."
                && p.code(index + 2) == p.code(call + 2)
                && (matches!(p.code(index - 1), "if" | "elseif" | "not" | "and" | "or" | "while" | "until")
                    || p.code(index - 1) == "(" && matches!(p.code(index - 2), "type" | "typeof")
                    || matches!(p.code(index + 3), "then" | "and" | "or" | "==" | "~="))
                && p.code(index + 3) != "("
        })
    }

    fn check_module_call(&mut self, index: At, module: Target<'a>) {
        // In a folder that isn't a whole game, a module with the right name can be another one.
        if self.file.is_part && module.which == Which::ByName {
            return;
        }
        let (p, game) = (self.p, self.game.expect("only called with a game"));
        let (name, separator, called) = (p.code(index), p.code(index + 1), p.code(index + 2));
        let reached = game.reach(module);
        let None = reached.part else { return };
        let module = game.real(reached.module);
        let Some(info) = game.only_module(module) else { return };
        let word = module.name;
        let Some(def) = info.defs.get(called) else {
            // "Maid: typeof(Maid)" is a type, not a call.
            let is_type = separator == ":" && called == "typeof";
            let is_patched = game.is_patched(module, called);
            let is_there = is_patched || is_type || self.asks_for(index) || self.is_for_players(index, module);
            if !info.open && !is_there {
                let todo = closest(called, &info.defs)
                    .map(|meant| format!("Did you mean \"{meant}\"? If not, add \"{called}\" to {word}."));
                let why =
                    format!("{word} has no function called \"{called}\", so this line stops the script with an error.");
                let line = p.line(index);
                self.report(Problem { why: Some(why), todo, ..Problem::new("missing-function", line) });
            } else if info.open && !is_patched {
                self.check_nowhere(index, module);
            }
            return;
        };
        if let Some(field) =
            info.of_objects.get(called).filter(|field| separator == ":" && !game.is_patched(module, field))
        {
            self.report_class_itself(index, word, called, field);
            return;
        }
        let Some(params) = &def.params else { return };
        let given = p.arguments(index + 3);
        if is_rest(p, &given) {
            return;
        }
        let is_shifted = if def.method && separator == "." {
            let passes_object = given.first().is_some_and(|first| {
                first.first == first.last
                    && (p.code(first.first) == name
                        || p.code(first.first) == "self"
                        || p.value(first.first).eq_ignore_ascii_case(module.name))
            });
            // "Set.forEach(self.waiting, tell)" says which object is meant. The class itself is never the right one.
            let is_class = ["new", "create"].iter().any(|name| info.defs.contains_key(name)) && !given.is_empty();
            !params.is_empty() && given.len() <= params.len() && !passes_object && !is_class
        } else if !def.method && separator == ":" {
            let owner = params.first().map_or_else(|| "self".into(), |first| first.to_ascii_lowercase());
            !matches!(owner.as_str(), "self" | "_" | "class" | "this" | "...") && given.len() >= params.len()
        } else {
            false
        };
        if is_shifted {
            let right = if separator == "." { ":" } else { "." };
            let start = p.token(if name == ")" { p.path_start(index) } else { index });
            let name = start.zip(p.token(index)).map_or(name, |(first, last)| &p.source[first.start()..last.end()]);
            let todo = format!("Write {name}{right}{called}(...) instead of {name}{separator}{called}(...).");
            self.report(self.swap(index, right, todo));
        }
    }

    /// "Prices.food[name]" and "Prices.food * 2" after "local Prices = require(...)", if the module has nothing called "food".
    fn check_module_field(&mut self, index: At) {
        let p = self.p;
        if p.code(index - 1) != "." || p.is_part(index - 2) || mention_at(p, index) != mention::NEEDED {
            return;
        }
        let object = p.name(index - 2);
        let Some(module) = p.aliases.get(object).copied().filter(Target::is_whole) else { return };
        // "local prices = require(Prices).get()" is something else, and so is what gets another value later.
        let is_module = |value: &Range| p.code(value.first) == "require" && p.end_of(value.first + 1) == value.last;
        let is_set =
            |at: &At| p.code(*at) == "=" && p.name(at - 1) == object && !p.is_part(at - 1) && !p.in_table(at - 1);
        if !p.assigned.get(object).is_some_and(is_module) || (2..p.size()).filter(is_set).count() != 1 {
            return;
        }
        let game = self.game.expect("only called with a game");
        // One that is only known by its name can be another one with the same name.
        let reached =
            Some(game.reach(module)).filter(|reached| reached.part.is_none() && module.which != Which::ByName);
        let Some(module) = reached.map(|reached| game.real(reached.module)) else { return };
        let (Some(info), Some(file)) = (game.only_module(module), game.file_of(module)) else { return };
        let (name, line) = (p.code(index), p.line(index));
        // Nobody keeps an eye on shorter names.
        if name.len() < 3 || info.open || info.defs.contains_key(name) || !info.extends.is_empty() {
            return;
        }
        // Its functions can put it into the module, by whatever name that has there.
        if info.defs.is_empty() || info.fills_itself || game.is_said_in(file, name) || game.is_patched(module, name) {
            return;
        }
        // Who gets the whole module can put more into it, if anybody puts something with this name anywhere.
        if game.is_patched(module, WHOLE) && game.is_put(name) || self.asks_for(index - 2) {
            return;
        }
        if self.has_seen("failing-line", line) || self.has_seen("missing-function", line) {
            return;
        }
        let word = module.name;
        let why = format!("{word} has nothing called \"{name}\", so this line stops the script with an error.");
        let todo = closest(name, &info.defs)
            .map(|meant| format!("Did you mean \"{meant}\"? If not, add \"{name}\" to {word}."));
        self.report(Problem { why: Some(why), todo, ..Problem::new("failing-line", line) });
    }

    /// A module that is a simple class, together with the one that it is built on, if that is a simple one as well.
    fn class_of(&self, module: Target<'a>) -> Option<Class<'_, 'a>> {
        let game = self.game.expect("only called with a game");
        let look = |module: Target<'a>| {
            let info = game.only_module(module)?;
            Some((module, info, info.objects.as_deref()?))
        };
        let own = look(module)?;
        let base = match own.1.extends[..] {
            [] => None,
            [base] => Some(look(base).filter(|(_, info, _)| info.extends.is_empty())?),
            _ => return None,
        };
        Some(Class { parts: std::iter::once(own).chain(base).collect() })
    }

    /// Whether everything is known that an object like this has.
    fn is_simple(&self, object: Target<'a>) -> bool {
        let reached = self.game.expect("only called with a game").reach(object);
        reached.part.is_none() && self.class_of(reached.module).is_some()
    }

    /// "self:sel()" in a function of a class that has "sell". Only if the names are nearly the same: "self:update()" is
    /// often there for a class that somebody builds on this one.
    fn check_own_call(&mut self, index: At) {
        let (p, game) = (self.p, self.game.expect("only called with a game"));
        let (Some(own), Some(at), called) = (p.itself(), p.return_at, p.code(index + 2)) else { return };
        let is_method =
            p.functions.iter().any(|func| func.method && func.owner == Some(p.code(at + 1)) && func.holds(index));
        if !is_method {
            return;
        }
        let Some(class) = self.class_of(own) else { return self.check_nowhere(index, own) };
        let is_there = class.def(called).is_some() || class.has_field(called) || class.is_patched(game, called);
        let is_near = |meant: &&str| difference(called, meant) <= (called.len() / 4).clamp(1, 2);
        let is_alone = || game.children(own).next().is_none();
        let Some(meant) = class.meant(called).filter(is_near).filter(|_| !is_there && is_alone()) else {
            return self.check_nowhere(index, own);
        };
        let why =
            format!("{} has no function called \"{called}\", so this line stops the script with an error.", own.name);
        let (line, todo) =
            (p.line(index), format!("Did you mean \"{meant}\"? If not, add \"{called}\" to {}.", own.name));
        self.report(Problem { why: Some(why), todo: Some(todo), ..Problem::new("missing-function", line) });
    }

    /// "cart:sell()" and "cart.put(thing)" after "local cart = Cart.new()".
    fn check_made_call(&mut self, index: At, object: Target<'a>) {
        let (p, game) = (self.p, self.game.expect("only called with a game"));
        let (separator, called) = (p.code(index + 1), p.code(index + 2));
        let is_new = object
            .steps()
            .last()
            .is_some_and(|(way, makes)| makes && matches!(way.to_ascii_lowercase().as_str(), "new" | "create"));
        let reached = game.reach(object);
        let None = reached.part else { return };
        let Some(class) = self.class_of(reached.module).filter(|_| is_new) else {
            // Something that another script loads can be given to the module and come back.
            if separator == ":" && object.is_made() && !is_put_together(game, called) && !self.needs_more() {
                self.check_nowhere(index, reached.module);
            }
            return;
        };
        // This script may build another class on it, or give it more functions.
        let owner = p.name(p.open_of(index).unwrap_or(index + 1) - 1);
        // Builder.new():withTitle("Open"):create(door)
        let goes_on = |value: &Range| {
            let mut open = value.first;
            while open < value.last && p.code(open) != "(" {
                open += 1;
            }
            p.code(p.end_of(open) + 1) == ":" && p.end_of(open) < value.last
        };
        if p.assigned.get(owner).is_some_and(goes_on) {
            return;
        }
        let is_changed = || {
            (1..=p.size()).any(|at| {
                p.code(at) == "setmetatable" && p.name(at + 2) == owner
                    || p.code(at) == "function" && p.name(at + 1) == owner && p.is_part(at + 3)
                    || p.code(at) == called && p.is_part(at) && p.code(at + 1) == "="
            })
        };
        let word = reached.module.name;
        match class.def(called) {
            None => {
                if !class.has_field(called) && !class.is_patched(game, called) && !is_changed() {
                    let todo = class
                        .meant(called)
                        .map(|meant| format!("Did you mean \"{meant}\"? If not, add \"{called}\" to {word}."));
                    let why = format!(
                        "An object of {word} has no function called \"{called}\", so this line stops the script with an error."
                    );
                    let line = p.line(index);
                    self.report(Problem { why: Some(why), todo, ..Problem::new("missing-function", line) });
                }
            }
            Some(Def { method: true, params: Some(params) }) if separator == "." => {
                let given = p.arguments(index + 3);
                let passes_object = given.first().is_some_and(|first| p.name(first.first) == owner);
                let is_wrong = !class.has_field(called) && given.len() <= params.len() && !passes_object;
                if is_wrong && !is_rest(p, &given) && !is_changed() {
                    self.report(self.wrong_dot(index));
                }
            }
            Some(_) => {}
        }
    }

    /// "zone.partEntred:Connect(...)" and "self.zone:Remove()" if "zone" is an object of a simple class of another script,
    /// and nobody ever gives such an object that. `is_set_once` tells it for a variable.
    fn check_made_field(&mut self, index: At, is_set_once: impl Fn(Name<'a>) -> bool) {
        let p = self.p;
        if !matches!(p.code(index - 1), "." | ":") {
            return;
        }
        let said = mention_at(p, index);
        if said & (mention::NEEDED | mention::PART) == 0 {
            return;
        }
        let object = index - 2;
        let is_variable = p.is_name(object) && !p.is_part(object);
        let made = if is_variable || p.code(object) == "]" {
            // Another check knows about calls of these.
            let is_one = said == mention::NEEDED && (!is_variable || is_set_once(p.name(object)));
            p.object_at(index).filter(|_| is_one)
        } else {
            p.source_at(object).and_then(|source| p.made_only_at(source))
        };
        let Some(made) = made.filter(Target::is_made) else { return };
        let is_new =
            |(way, makes): (&str, bool)| makes && matches!(way.to_ascii_lowercase().as_str(), "new" | "create");
        if !made.steps().last().is_some_and(is_new) {
            return;
        }
        let game = self.game.expect("only called with a game");
        let reached = game.reach(made);
        let None = reached.part else { return };
        let Some(class) = self.class_of(reached.module) else { return };
        let (name, line) = (p.code(index), p.line(index));
        if class.def(name).is_some() || class.has_field(name) || class.is_patched(game, name) || game.is_put(name) {
            return;
        }
        // "if zone.partEntered then", and "setmetatable(zone, Part)" in this script.
        let is_given = |at: At| p.code(at) == name && p.is_part(at) && mention_at(p, at) == mention::GIVEN;
        let is_changed = |at: At| {
            p.code(at) == "setmetatable"
                && p.arguments(at + 1).first().is_some_and(|first| p.code(first.last) == p.code(object))
        };
        if (1..=p.size()).any(|at| is_given(at) || is_changed(at)) {
            return;
        }
        if self.has_seen("failing-line", line) || self.has_seen("missing-function", line) {
            return;
        }
        let word = reached.module.name;
        let is_call = said & mention::PART != 0;
        let (what, rule) = if is_call { ("no function", "missing-function") } else { ("nothing", "failing-line") };
        let why =
            format!("An object of {word} has {what} called \"{name}\", so this line stops the script with an error.");
        let todo =
            class.meant(name).map(|meant| format!("Did you mean \"{meant}\"? If not, add \"{name}\" to {word}."));
        self.report(Problem { why: Some(why), todo, ..Problem::new(rule, line) });
    }

    /// "profile.Release()" where the only functions called Release belong to objects: function Profile:Release()
    fn check_object_call(&mut self, index: At) {
        let (p, game) = (self.p, self.game.expect("only called with a game"));
        let name = p.code(index);
        let Some(methods) = game.methods(p.code(index + 2)).filter(|methods| methods.is_object(name)) else { return };
        let given = p.arguments(index + 3);
        let passes_object = given.first().is_some_and(|first| p.code(first.last) == name || p.single(*first) == "self");
        if given.len() <= methods.most && !passes_object && !is_rest(p, &given) {
            self.report(self.wrong_dot(index));
        }
    }

    /// "self.wallet.Add(5)" where Wallet:Add needs the object before the dot.
    fn check_part_call(&mut self, index: At) {
        let (p, game) = (self.p, self.game.expect("only called with a game"));
        let name = p.code(index);
        let Some(like) = game.module_in_any_case(name) else { return };
        let class = game.only_module(Target::by_name(like)).filter(|_| Some(like) != p.module);
        let method = class.and_then(|class| class.defs.get(p.code(index + 2))).filter(|def| def.method);
        let Some(params) = method.and_then(|method| method.params.as_ref()) else { return };
        let given = p.arguments(index + 3);
        let passes_object = given.first().is_some_and(|first| p.code(first.last) == name || p.single(*first) == "self");
        if given.len() <= params.len() && !passes_object && !is_rest(p, &given) {
            self.report(self.wrong_dot(index));
        }
    }

    fn check_message(&mut self, index: At, remote: &str, game: Ask<'_, 'a>) {
        let p = self.p;
        // Resources:Get("Shop.Buy") can be a remote with this name, or "Buy" in "Shop".
        let names = || std::iter::once(remote).chain(last_name(remote));
        let Some((file, listener)) = names().find_map(|name| game.heard(name)) else {
            let sent = p.remotes.sent.iter().find(|sent| p.index_of(sent.at) == Some(index));
            let way = sent.map(|sent| &*sent.steps);
            let is_heard = |name| game.hears(name, way) || game.is_mentioned(name) || game.is_heard_as_other(name);
            let is_missing = is_known(p, index - 2) && !names().any(is_heard);
            let is_of_chat = || names().any(|name| CHAT_REQUESTS.contains(&name));
            if is_missing
                && !is_of_chat()
                && !is_called_otherwise(p, remote)
                && !asks_for_class(p, index - 2)
                && !is_only_in_studio(p, index)
            {
                self.report(Problem::new("unheard-remote", p.line(index)));
            }
            return;
        };
        let mut params = &listener.params;
        if let Some(call) = &listener.call {
            let world = self.world();
            let found = world.candidates(call, file);
            if found.exact && found.len() == 1 {
                params = &world.record(found[0]).params;
            }
        }
        let [first, second, ..] = params[..] else { return };
        let maybe_player = [
            "player", "plr", "target", "other", "victim", "who", "from", "to", "friend", "user", "opponent", "partner",
        ];
        if first == "..." || second == "..." || has_any(second, &maybe_player) {
            return;
        }
        let Some(sent) = p.arguments(index + 1).into_iter().next() else { return };
        let is_local = |range: &Range| p.code(range.last) == "LocalPlayer";
        let is_named = || sent.first == sent.last && p.assigned.get(p.name(sent.first)).is_some_and(is_local);
        if is_local(&sent) || is_named() || self.thing_at(sent.last) == Some(Thing::Player) {
            let todo =
                format!("Leave the player out: start with \"{second}\", because Roblox adds the player for you.");
            self.report(Problem { todo: Some(todo), ..Problem::new("player-sent-twice", p.line(index)) });
        }
    }
}

/// "if RunService:IsStudio() and debugger then debugger:FireServer() end": a plugin of Studio listens.
fn is_only_in_studio(p: &Parsed, index: At) -> bool {
    p.conditions(index).into_iter().filter(|(_, is_true)| *is_true).any(|(start, _)| {
        let then = (start..index).find(|at| p.code(*at) == "then").unwrap_or(start);
        // local isStudio = RunService:IsStudio()
        let value = |at: At| p.assigned.get(p.name(at)).filter(|_| p.is_name(at) && !p.is_part(at));
        let is_it = |at: At| {
            let is_asked = p.code(at) == "IsStudio" && p.code(at - 1) == ":" && p.code(p.path_start(at) - 1) != "not";
            let is_kept =
                || value(at).is_some_and(|value| (value.first..=value.last).any(|at| p.code(at) == "IsStudio"));
            is_asked || is_kept() && p.code(at - 1) != "not"
        };
        !(start..then).any(|at| p.code(at) == "or") && (start..then).any(is_it)
    })
}

/// "if step.Event:IsA("RemoteEvent") then step.Event:FireServer()": whoever calls this decides which one it is.
fn asks_for_class(p: &Parsed, object: At) -> bool {
    let name = p.name(object);
    let first = p.assigned.get(name).map_or_else(|| p.path_start(object), |value| value.first);
    if !p.functions.iter().any(|func| func.holds(object) && func.has_param(p.name(first)).is_some()) {
        return false;
    }
    (1..p.size()).any(|at| {
        matches!(p.code(at + 2), "IsA" | "ClassName") && p.name(at) == name && p.is_part(at) == p.is_part(object)
    })
}

/// Something of Roblox with this name. A module can stand in for an object, or for a library:
/// local table = require(script.Table)
pub(super) fn is_of_roblox(name: &str) -> bool {
    names_of_roblox().contains(name)
}

fn names_of_roblox() -> &'static HashSet<&'static str> {
    // Hundreds of classes have members, and every call in a game asks for its name.
    static NAMES: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
        let members = api().types.values().flat_map(|class| class.members.keys());
        let own = members.copied().chain(api().hidden.keys().copied());
        own.chain(api().libraries.values().flat_map(|members| members.keys().copied())).collect()
    });
    &NAMES
}

/// "BuildClient" can make "FailAsync" out of "Fail" and "Async".
fn is_put_together(game: Ask, name: &str) -> bool {
    let ends = name.char_indices().skip(1).filter(|(_, letter)| !letter.is_ascii_lowercase());
    ends.map(|(at, _)| name.split_at(at)).any(|(one, other)| game.is_given(one) && game.is_given(other))
}

/// Whether the object is missing in "door.FindFirstChild(name)": no value is there for it, or one that isn't an object, or
/// so few that something else is missing.
fn lacks_object(p: &Parsed, called: &str, open: At) -> bool {
    let given = p.arguments(open);
    if is_rest(p, &given) {
        return false;
    }
    let is_value = |first: &Range| {
        let is_text = first.first == first.last && p.text(first.first).is_some();
        let is_made = matches!(p.code(first.first), "CFrame" | "Vector3" | "Enum") && p.code(first.first + 1) == ".";
        is_text || is_made
    };
    // "door.IsA(pair())" can give two.
    let is_one = |only: &Range| given.len() == 1 && p.code(only.last) != ")";
    let needs_two = ["FindFirst", "WaitFor", "IsA", "Tag", "Attribute", "Descendant", "Ancestor", "Signal"];
    let is_list = matches!(called, "GetTags" | "GetAttributes" | "GetDescendants");
    match given.first() {
        None => true,
        Some(first) => {
            is_value(first) || is_one(first) && !is_list && needs_two.iter().any(|part| called.contains(part))
        }
    }
}

/// Is there one letter too many, too few or a wrong one in the middle of a longer word? Two things can well be called
/// "Slot" and "Slots", "LeftDoor" and "RightDoor", or "Beam" and "Beam2".
fn is_typo(called: &str, meant: &str) -> bool {
    if called.len().abs_diff(meant.len()) > 1 || called.eq_ignore_ascii_case(meant) {
        return false;
    }
    let is_plain = |name: &str| name.bytes().all(|letter| letter.is_ascii_alphabetic() || letter == b'_');
    if !is_plain(called) || !is_plain(meant) {
        return false;
    }
    let (called, meant) = (words(called), words(meant));
    let mut others = called.iter().zip(&meant).filter(|(one, other)| one != other);
    let (Some((one, other)), None) = (others.next(), others.next()) else { return false };
    let is_long = called.len() == meant.len() && one.len().min(other.len()) >= 5;
    is_long
        && one.as_bytes()[..2] == other.as_bytes()[..2]
        && one.as_bytes().last() == other.as_bytes().last()
        && !one.starts_with(other)
        && !other.starts_with(one)
        && roblox::distance(one, other, 1).is_some()
}

/// Is this name so near to the one of a function of every object that no library has it by chance?
fn is_misspelled(called: &str, meant: &str) -> bool {
    let is_same = called.eq_ignore_ascii_case(meant);
    let starts_same = || called.bytes().zip(meant.bytes()).take(3).all(|(one, other)| one.eq_ignore_ascii_case(&other));
    if is_same {
        called.len() > 11
    } else {
        // A library can have "GetTag" where Roblox has "GetTags".
        let is_plural = called.trim_end_matches('s') == meant.trim_end_matches('s') && called.len() < 12;
        called.len() > 7 && !is_plural && starts_same() && !says_something_else(called, meant)
    }
}

/// "WaitForChildBy" has one word more than "WaitForChild", and the "Flags" of "GetFlags" aren't the "Tags" of "GetTags":
/// whoever wrote that meant another function.
fn says_something_else(called: &str, meant: &str) -> bool {
    let (called, meant) = (words(called), words(meant));
    if called.len() > meant.len() {
        return has_in_order(&called, &meant);
    }
    let is_other = |(one, other): (&&str, &&str)| {
        one != other && {
            let edits = one.len().max(other.len()) / 3;
            roblox::distance(&one.to_ascii_lowercase(), &other.to_ascii_lowercase(), edits).is_none()
        }
    };
    called.len() == meant.len() && called.iter().zip(&meant).any(is_other)
}

/// "FindFirstOfClass" instead of "FindFirstChildOfClass"
fn leaves_out_words(called: &str, meant: &str) -> bool {
    let (called, meant) = (words(called), words(meant));
    called.len() > 2 && called.len() < meant.len() && has_in_order(&meant, &called)
}

/// "Wait", "For" and "Child" of "WaitForChild"
fn words(name: &str) -> Vec<&str> {
    let starts = |(at, letter): (usize, char)| (at > 0 && letter.is_ascii_uppercase()).then_some(at);
    let mut from = 0;
    let ends = name.char_indices().filter_map(starts).chain([name.len()]);
    ends.map(|end| &name[std::mem::replace(&mut from, end)..end]).collect()
}

fn has_in_order(all: &[&str], some: &[&str]) -> bool {
    let mut rest = all.iter();
    some.iter().all(|word| rest.any(|other| other == word))
}

/// Is the last argument "..."? Then we can't tell how many there are.
fn is_rest(p: &Parsed, given: &[Range]) -> bool {
    given.last().is_some_and(|last| p.code(last.last) == "...")
}
