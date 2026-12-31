//! A class that is used as if it were one of its objects: `Bucket:Add(5)` when only `Bucket.new()` makes the list that
//! `Add` needs.

use super::checker::{Checking, Problem};
use super::facts::At;
use super::links::is_needed_part;
use super::own_class::keeps_to_itself;
use super::parse::{Func, Parsed};
use super::util::{Map, Set};

/// What a class doesn't have itself, because only its objects get it.
#[derive(Default)]
struct Class<'a> {
    /// The fields that its objects get where they are made.
    fields: Set<&'a str>,
    /// The methods that can't do without one of these, and which one that is.
    methods: Map<&'a str, &'a str>,
}

/// "local self = setmetatable({}, Door)" and "local door = {}"
fn is_made(p: &Parsed, name: At) -> bool {
    let is_new = |code: &str| matches!(code, "setmetatable" | "{");
    p.assigned.get(p.name(name)).is_some_and(|value| is_new(p.code(value.first)))
}

/// Is this the "queue" of "self.queue", where "self" can be the class itself?
fn is_of_self(p: &Parsed, field: At) -> bool {
    p.code(field - 1) == "." && p.code(field - 2) == "self" && !p.is_part(field - 2) && !is_made(p, field - 2)
}

/// Can the class itself have the field, going by what its script says?
fn has_itself(p: &Parsed, class: &str, field: &str) -> bool {
    // "Door.size, Door.color = 5, red"
    let is_given = |at: At| {
        p.code(at + 1) == "=" || {
            let start = p.chain_start(at);
            p.code(at + 1) == "," && (p.starts_statement(start) || p.code(start - 1) == ",")
        }
    };
    let own = p.functions.iter().any(|func| func.owner == Some(class) && func.name == Some(field));
    own || (1..=p.size()).any(|at| {
        if p.text(at) == Some(field) {
            return true;
        }
        if p.code(at) != field || !is_given(at) {
            return false;
        }
        let is_of_class = || p.code(at - 1) == "." && p.code(at - 2) == class && !p.is_part(at - 2);
        // "local Door = { size = 5 }"
        let is_inside = || {
            let open = p.outer_open(at);
            p.in_table(at) && p.code(open - 1) == "=" && p.code(open - 2) == class && !p.is_part(open - 2)
        };
        is_of_class() || is_of_self(p, at) || is_inside()
    })
}

/// Does each run of the function come to this place, so that nothing before it can end the run or go around it?
fn always_comes(p: &Parsed, func: &Func, at: At) -> bool {
    let ends = |word: &str| matches!(word, "return" | "break" | "continue");
    let is_around = |word: At| matches!(p.code(word), "if" | "do" | "repeat" | "function") && p.end_of(word) >= at;
    let start = (func.first..=at).rev().find(|word| p.starts_statement(*word)).unwrap_or(func.first);
    !(func.first..at).any(|word| ends(p.code(word)) || is_around(word))
        && !(start..at).any(|word| matches!(p.code(word), "and" | "or" | "if" | "then" | "else"))
}

fn learn<'a>(p: &Parsed<'a>, class: &'a str) -> Class<'a> {
    let mut all = Class::default();
    let is_given = |at: At| p.is_name(at) && p.code(at + 1) == "=" && (p.in_table(at) || p.is_part(at));
    for at in (1..=p.size()).filter(|at| is_given(*at)) {
        let of_object = p.code(at - 1) == "." && p.is_name(at - 2) && !p.is_part(at - 2) && is_made(p, at - 2);
        let in_object = || {
            let open = p.outer_open(at);
            p.in_table(at) && p.code(open - 1) == "(" && p.code(open - 2) == "setmetatable"
        };
        if of_object || in_object() {
            all.fields.insert(p.code(at));
        }
    }
    all.fields.retain(|field| !has_itself(p, class, field));
    for func in p.functions.iter().filter(|func| func.method && func.owner == Some(class)) {
        let is_missing = |at: &At| all.fields.contains(p.code(*at)) && is_of_self(p, *at);
        let asked = (func.first..=func.last).find(|at| is_missing(at));
        if let Some(at) = asked.filter(|at| is_needed_part(p, *at) && always_comes(p, func, *at)) {
            all.methods.extend(func.name.map(|name| (name, p.code(at))));
        }
    }
    all
}

/// "Door.__index = Door"
fn is_class(p: &Parsed, name: At) -> bool {
    p.code(name + 2) == "__index"
        && p.code(name + 1) == "."
        && p.code(name + 3) == "="
        && p.name(name + 4) == p.name(name)
        && !p.is_part(name)
}

/// The methods that need what only objects have, for the class that a module gives at `name`.
pub fn given_as_class<'a>(p: &Parsed<'a>, name: At) -> Map<&'a str, &'a str> {
    let is_there = || (1..=p.size()).any(|at| is_class(p, at) && p.name(at) == p.name(name));
    if p.mentions.contains("__index") && is_there() && keeps_to_itself(p, p.code(name), |_| false) {
        learn(p, p.code(name)).methods
    } else {
        Map::default()
    }
}

impl<'a> Checking<'_, 'a> {
    pub(super) fn check_class_itself(&mut self) {
        let (Some(game), p) = (self.game, self.p) else { return };
        if !p.mentions.contains("__index") {
            return;
        }
        for made in (1..=p.size()).filter(|at| is_class(p, *at)) {
            let class = p.code(made);
            let is_it = |at: &At| p.name(*at) == p.name(made) && !p.is_part(*at) && p.is_name(at + 2);
            let is_used = |at: &At| p.code(at + 1) == ":" || is_needed_part(p, at + 2);
            let is_use = |at: &At| is_it(at) && is_used(at) && p.code(at - 1) != "function";
            let used: Vec<At> = (1..=p.size()).filter(is_use).collect();
            if used.is_empty() || !keeps_to_itself(p, class, |module| game.has_module(module)) {
                continue;
            }
            let known = learn(p, class);
            for at in used {
                let name = p.code(at + 2);
                let is_call = p.code(at + 1) == ":";
                let field = if is_call { known.methods.get(name) } else { known.fields.get(name) };
                let Some(field) = field.filter(|field| !p.itself().is_some_and(|own| game.is_patched(own, field)))
                else {
                    continue;
                };
                self.report_class_itself(at, class, if is_call { name } else { "" }, field);
            }
        }
    }

    /// `method` is what is called, or nothing if the line takes the field itself.
    pub(super) fn report_class_itself(&mut self, index: At, class: &str, method: &str, field: &str) {
        let has = if method.is_empty() {
            format!("Only the objects of {class} have a \"{field}\"")
        } else {
            format!("\"{method}\" needs \"{field}\", but only the objects of {class} have it")
        };
        let why = format!("{has}, not {class} itself, so this line stops the script with an error.");
        self.report(Problem { why: Some(why), ..Problem::new("failing-line", self.p.line(index)) });
    }
}
