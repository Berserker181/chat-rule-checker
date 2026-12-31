//! Finds serious bugs: lost progress, frozen games, and loops that pile up.

use std::cell::OnceCell;

use super::checker::{Checking, Edit, Handler, Problem};
use super::facts::{self, At, File, Harm, Id, Step, OWN};
use super::follow::{Goal, Seen};
use super::learn::Guards;
use super::links::is_of_roblox;
use super::parse::{is_frame_event, Func, Name, Parsed, Range};
use super::side::Side;
use super::timings::{self, Part};
use super::token;
use super::trace::own;
use super::util::{has_any, is_money, Set};
use super::whole::Ask;
use super::whose::has_word;
use crate::effects;
use crate::lint::roblox::api;
use crate::loops::{self, Act, Kind};
use crate::picture::Why;
use crate::sources::{makes_store, Kind as Thing};

/// Does this call on a store save (true) or load (false)?
fn writes(name: &str) -> Option<bool> {
    match name {
        "GetAsync" | "GetSortedAsync" => Some(false),
        "SetAsync" | "UpdateAsync" | "IncrementAsync" | "RemoveAsync" => Some(true),
        _ => None,
    }
}
fn repeats(name: &str) -> bool {
    matches!(name, "CharacterAdded" | "PlayerAdded" | "Touched" | "CharacterAppearanceLoaded")
}

/// Words that can stand in front of a bracket without calling anything.
const KEYWORDS: [&str; 14] =
    ["and", "do", "else", "elseif", "function", "if", "in", "not", "or", "repeat", "return", "then", "until", "while"];

/// Does Roblox have something with this name that may take its time?
fn waits_in_roblox(name: &str) -> bool {
    matches!(
        name,
        "wait"
            | "Wait"
            | "WaitForChild"
            | "yield"
            | "InvokeServer"
            | "InvokeClient"
            | "Invoke"
            | "require"
            | "LoadCharacter"
            | "GetProductInfo"
            | "LoadAsset"
            | "LoadAssetVersion"
            | "IsFriendsWith"
            | "IsInGroup"
            | "GetRankInGroup"
            | "GetRoleInGroup"
            | "loadstring"
            | "getfenv"
    ) || name.ends_with("Async")
}

/// What runs on a player's device in a module that both sides can use, going by the `LocalPlayer`: the outermost
/// function that asks for it, or the whole module if it is asked for outside of functions or handed on from there.
fn parts_on_device(p: &Parsed) -> Vec<Range> {
    let is_used_here = |at: At| matches!(p.code(at + 1), "." | ":" | "[" | "==" | "~=");
    let is_new = |name: At| p.code(name - 1) == "local" && p.code(name + 1) == "=";
    let part = |at: At| {
        let func = p.around(at).last().map(|func| &p.functions[func])?;
        let name = p.path_start(at) - 2;
        let is_kept =
            || is_new(name) && (name + 2..=func.last).all(|at| p.name(at) != p.name(name) || is_used_here(at));
        (is_used_here(at) || is_kept()).then_some(Range { first: func.first, last: func.last })
    };
    let asks = (1..=p.size()).filter(|at| p.mentions.contains("LocalPlayer") && p.code(*at) == "LocalPlayer");
    let parts: Option<Vec<Range>> = asks.map(part).collect();
    parts.unwrap_or_else(|| vec![Range { first: 1, last: p.size() }])
}

/// Each "while" and "repeat" of a script, by its line, and which kind of loop it is.
pub fn loops<'a>(p: &Parsed<'a>, mut file: File<'a>, game: Option<Ask<'_, 'a>>) -> Vec<(u32, Kind)> {
    let checking = Checking::new(p, &mut file, game);
    let is_loop = |index: &At| matches!(p.code(*index), "while" | "repeat") && p.is_name(*index);
    let kind = |index: At| Some((p.line(index), checking.loop_kind(index)?));
    (1..=p.size()).filter(is_loop).filter_map(kind).collect()
}

impl<'a> Checking<'_, 'a> {
    pub fn check_bugs(&mut self, guards: &Guards<'a>) {
        self.check_saves(guards);
        self.check_loops();
        self.check_sides();
        self.check_wrong_side();
    }

    // Saving and loading -----------------------------------------------------------------------

    fn is_guarded(&self, guards: &Guards, index: At) -> bool {
        let (p, world) = (self.p, self.world());
        // The command tool Cmdr runs these modules inside xpcall: return function(context, ...)
        let is_command = |number: &usize| {
            let func = &p.functions[*number];
            func.param(1) == "context" && p.code(func.start - 1) == "return"
        };
        if p.module.is_some_and(|name| name.ends_with("Server")) && p.around(index).any(|number| is_command(&number)) {
            return true;
        }
        // Queue.AddRequest(key, function() return store:SetAsync(key, value) end): the queue runs it.
        let is_queued = |number: usize| {
            let open = p.outer_open(p.functions[number].start);
            let says_queue = |at: At| has_any(p.code(at), &["queue", "addrequest"]);
            p.code(open) == "(" && open > 1 && (p.chain_start(open - 1)..open).any(says_queue)
        };
        // saves:submitAndWait(key, function() store:SetAsync(key, value) end): nobody knows which queue "saves" is, but
        // everything in the game that is called like that catches what goes wrong.
        let is_caught = |number: usize| {
            let (open, func) = (p.outer_open(p.functions[number].start), &p.functions[number]);
            if p.code(open) != "("
                || open < 3
                || func.start < open
                || !p.is_part(open - 1)
                || is_of_roblox(p.code(open - 1))
            {
                return false;
            }
            let found = world.candidates(&p.call_at(open - 1), OWN);
            let guards = |game: Ask<'_, 'a>| game.count_named(&found, facts::GUARDS) == found.len();
            !found.is_empty() && !found.exact && self.game.is_some_and(guards)
        };
        for number in p.around(index) {
            let is_run_safely = || is_queued(number) || is_caught(number);
            if guards.functions.contains(&number) || world.is_protected(own(number)) || is_run_safely() {
                return true;
            }
            if p.runs_alone(number) {
                return false;
            }
        }
        false
    }

    /// A save that stands alone can be wrapped. If its result is used, the owner must decide what to do.
    fn save_fix(&self, index: At) -> Vec<Edit> {
        let p = self.p;
        let (first, last) = (p.chain_start(index - 2), p.end_of(index + 1));
        let is_used = p.kind(last + 1) == Some(token::Kind::Symbol) && !matches!(p.code(last + 1), ";" | "(" | ")");
        if !p.starts_statement(first) || is_used || (first..=last).any(|at| p.code(at) == "...") {
            return Vec::new();
        }
        let (Some(from), Some(to)) = (p.token(first), p.token(last)) else { return Vec::new() };
        let old = p.source[from.start()..to.end()].to_owned();
        let text = format!(
            "do local saved, problem = pcall(function() {old} end) \
             if not saved then warn(\"Saving failed: \" .. tostring(problem)) end end"
        );
        vec![Edit { start: from.start(), end: to.end(), line: from.line, old, text }]
    }

    /// Does nothing look at the name at `ok`, which says since `from` if something worked? A variable from further out
    /// can be looked at anywhere in the script.
    fn is_ignored(&self, ok: At, from: At, inside: At) -> bool {
        let p = self.p;
        if p.code(ok) != "_" && p.code(ok - 1) != "local" {
            return !(1..=p.size()).any(|at| p.name(at) == p.name(ok) && !self.is_set_at(at));
        }
        // In a script with a mistake, nobody knows where a function ends.
        let is_readable = !p.flow.functions.is_empty();
        let end = p.enclosing(inside).map_or(p.size(), |func| func.last);
        let (from, last) = if is_readable { (from, end) } else { (inside, p.size()) };
        let is_asked = |name: At| (from..=last).any(|at| p.code(at) == p.code(name));
        // "local _, problem = pcall(function() data = store:GetAsync(key) end)": what gives nothing back has a second
        // value only if it failed.
        let gives_nothing = || {
            let given = p.arguments(inside + 1).first().and_then(|given| p.function_at(given.first));
            given
                .is_some_and(|number| !p.returns_from.values().any(|from| *from == number) && p.code(inside) == "pcall")
        };
        let problem = ok + 2;
        !is_asked(ok) && !(p.code(ok + 1) == "," && is_asked(problem) && gives_nothing())
    }

    /// "xpcall(load, function() return { coins = 0 } end)": the second function decides what counts after a failure.
    fn has_fallback(&self, index: At) -> bool {
        let p = self.p;
        let handler = p.arguments(index + 1).get(1).and_then(|given| p.function_at(given.first));
        let Some(number) = handler.filter(|_| p.code(index) == "xpcall") else { return false };
        let gives = |(at, from): (&At, &usize)| *from == number && p.code(at + 1) == "{";
        p.returns_from.iter().any(gives)
    }

    /// "if not ok then warn(problem) end" is all that happens after a failed load, and the script saves later. Gives the
    /// place of that "if".
    fn only_tells(&self, ok: At, from: At, inside: At) -> Option<At> {
        let p = self.p;
        let last = p.enclosing(inside).map_or(p.size(), |func| func.last);
        let mut all = (from..=last).filter(|at| p.name(*at) == p.name(ok) && p.is_name(*at) && !p.is_part(*at));
        let (at, None) = (all.next()?, all.next()) else { return None };
        if (p.code(at - 2), p.code(at - 1), p.code(at + 1)) != ("if", "not", "then") {
            return None;
        }
        let mut next = at + 2;
        while matches!(p.code(next), "warn" | "print") && p.code(next + 1) == "(" {
            next = p.end_of(next + 1) + 1;
        }
        let saves = |at: At| self.overwrites(at);
        // A save inside the same pcall is skipped too. And somebody has to use what was loaded.
        let is_safe = (inside..=from).any(saves);
        let is_used = (inside..=from).any(|at| p.code(at) == "=")
            || (next..=last).any(|at| p.is_name(at) && p.name(at) == p.name(ok + 2));
        (is_used && next > at + 2 && p.code(next) == "end" && !is_safe && (1..=p.size()).any(saves)).then_some(at - 2)
    }

    /// Is this a save after which the old value is gone? "store:UpdateAsync(key, function(old) return math.max(old or 0,
    /// score) end)" never makes it smaller, whatever was loaded before.
    fn overwrites(&self, at: At) -> bool {
        let p = self.p;
        if p.code(at) != "UpdateAsync" {
            return p.code(at) == "SetAsync";
        }
        let given = p.arguments(at + 1).get(1).and_then(|given| p.function_at(given.first));
        let Some(number) = given else { return true };
        let old = p.functions[number].param_name(1);
        let keeps = |at: At| {
            let is_max = p.code(at + 1) == "math" && p.code(at + 3) == "max" && p.code(at + 4) == "(";
            is_max && (at + 5..p.end_of(at + 4)).any(|inner| p.name(inner) == old && !p.is_part(inner))
        };
        let mut returns = p.returns_from.iter().filter(|(_, from)| **from == number).peekable();
        returns.peek().is_none() || !returns.all(|(at, _)| keeps(*at))
    }

    /// The block after the "then" of the condition that starts at `index`: its first and its last token.
    fn answer_to(&self, index: At, last: At) -> Option<Range> {
        let p = self.p;
        let then = (index..=last).find(|at| p.code(*at) == "then")?;
        let mut at = then + 1;
        while at <= last && !matches!(p.code(at), "end" | "else" | "elseif") {
            let is_block = matches!(p.code(at), "function" | "do" | "repeat" | "(" | "[" | "{")
                || p.code(at) == "if" && p.starts_statement(at);
            at = if is_block { p.end_of(at) + 1 } else { at + 1 };
        }
        Some(Range { first: then + 1, last: at - 1 })
    }

    /// A failed load of a player's data ends in the same start values as a new player gets, and nothing remembers it:
    /// "if ok and data then cache[player] = data else cache[player] = fresh() end". Gives the place of that "if".
    fn looks_new(&self, ok: At, from: At, inside: At) -> Option<At> {
        const MARKS: &[&str] = &[
            "fail", "temp", "cansave", "nosave", "savable", "saveable", "loaded", "retry", "retries", "attempt",
            "kick", "ready", "safe", "lock", "session", "error", "assert", "status", "locked",
        ];
        let p = self.p;
        let func = p.enclosing(inside)?;
        let is_ok = |at: &At| p.name(*at) == p.name(ok) && p.is_name(*at) && !p.is_part(*at);
        let is_theirs = |at: At| p.is_name(at) && has_any(p.code(at), &["player", "plr", "user"]);
        let saves = |at: At| self.overwrites(at);
        if !(func.start..=from).any(is_theirs) || (inside..=from).any(saves) || !(1..=p.size()).any(saves) {
            return None;
        }
        // Inside a loop it is one of several tries.
        let is_open = |at: At| matches!(p.code(at), "do" | "repeat") && p.end_of(at) > inside;
        if (func.start..inside).any(is_open) {
            return None;
        }
        // The next load of the same function may use the same name again.
        let last = (from + 1..=func.last).filter(is_ok).find(|at| self.is_set_at(*at)).map_or(func.last, |at| at - 2);
        let (mut told, mut good) = (None, Vec::new());
        for at in (from + 1..=last).filter(is_ok) {
            let is_not = p.code(at - 1) == "not";
            let start = if is_not { at - 2 } else { at - 1 };
            let asks = matches!(p.code(start), "if" | "elseif") && matches!(p.code(at + 1), "then" | "and");
            if !asks || p.code(start) == "if" && !p.starts_statement(start) || is_not && p.code(at + 1) == "and" {
                return None;
            }
            told = told.or(Some(start));
            if !is_not {
                good.push(self.answer_to(start, last)?);
            }
        }
        let told = told?;
        let is_good = |at: At| good.iter().any(|range| range.first <= at && at <= range.last);
        let (mut returns_good, mut returns_start, mut gives, mut keeps) = (false, false, false, false);
        let mut at = from + 1;
        while at <= last {
            // What a message says doesn't matter.
            if matches!(p.code(at), "warn" | "print") && p.code(at + 1) == "(" {
                at = p.end_of(at + 1) + 1;
                continue;
            }
            let is_text = p.kind(at) == Some(token::Kind::Text);
            if !is_ok(&at) && (p.is_name(at) || is_text) && has_any(p.value(at), MARKS) {
                return None;
            }
            match p.code(at) {
                "=" if is_good(at) => {
                    if p.code(at + 1) == "true" {
                        return None;
                    }
                    keeps |= p.code(at - 1) == "Value";
                }
                "SetAttribute" if is_good(at) => keeps = true,
                "=" => gives |= p.code(at - 1) != "local" && !matches!(p.code(at + 1), "nil" | "false" | "true"),
                "return" => {
                    let value = p.first_value(at + 1, last)?;
                    let is_bare = matches!(p.code(at + 1), "end" | "nil" | "false" | "true" | "else" | ";");
                    if is_bare || p.code(value.last + 1) == "," {
                        return None;
                    }
                    *if is_good(at) { &mut returns_good } else { &mut returns_start } = true;
                }
                _ => {}
            }
            at += 1;
        }
        let is_used = good.is_empty()
            || good
                .iter()
                .any(|range| (range.first..=range.last).any(|at| p.is_name(at) && p.name(at) == p.name(ok + 2)));
        let goes_on = if returns_good { returns_start } else { returns_start || gives || keeps };
        (goes_on && is_used).then_some(told)
    }

    /// Does the name at `index` only get a value there, as in "local ok, data" or "ok, data = ..."?
    fn is_set_at(&self, index: At) -> bool {
        let p = self.p;
        let (mut first, mut last) = (index, index);
        while p.code(first - 1) == "," && p.is_name(first - 2) {
            first -= 2;
        }
        while p.code(last + 1) == "," && p.is_name(last + 2) {
            last += 2;
        }
        p.code(first - 1) == "local" || (p.code(last + 1) == "=" && p.starts_statement(first))
    }

    /// Does the loop around the load at `index` only end once `ok` is true? "while not ok do ok, data = pcall(...) end"
    fn tries_until(&self, ok: At, index: At) -> bool {
        let p = self.p;
        let first = p.enclosing(index).map_or(1, |func| func.first);
        let is_ok = |at: At| p.name(at) == p.name(ok) && !p.is_part(at);
        (first..index).any(|at| match p.code(at) {
            // "while not ok and tries < 5 do" ends without it too.
            "do" if p.end_of(at) > index => p.code(at - 3) == "while" && p.code(at - 2) == "not" && is_ok(at - 1),
            "repeat" if p.end_of(at) > index => {
                let end = p.end_of(at);
                p.code(end) == "until" && is_ok(end + 1) && p.starts_statement(end + 2)
            }
            _ => false,
        })
    }

    /// Does the script only save to the store that it loads from at `index` with UpdateAsync, and always go on from the
    /// value that is there? Then it can't wipe anything after a failed load.
    fn saves_from_old(&self, index: At) -> bool {
        let p = self.p;
        let is_store = |at: &At| p.is_name(at - 2) && p.code(at - 2) == p.code(index - 2) && p.is_part(*at);
        let is_save = |at: &At| matches!(p.code(*at), "SetAsync" | "UpdateAsync" | "IncrementAsync");
        let mut saves = (1..=p.size()).filter(|at| is_save(at) && is_store(at)).peekable();
        saves.peek().is_some()
            && saves.all(|save| {
                let change = p.arguments(save + 1).get(1).and_then(|change| p.function_here(change.first));
                p.code(save) == "UpdateAsync" && change.is_some_and(|func| self.goes_on_from_first(&p.functions[func]))
            })
    }

    /// Does everything that the function gives back come from its first value, as in `function(old) return old + 1 end`?
    fn goes_on_from_first(&self, func: &Func<'a>) -> bool {
        let p = self.p;
        if func.params.is_empty() {
            return false;
        }
        let mut from: Set<Name> = Set::default();
        from.insert(func.param_name(1));
        // A question about the old value isn't the value: "if old == score then nil else score".
        let is_asked = |at: At| {
            let mut last = at;
            while matches!(p.code(last + 1), "." | "[") {
                last = if p.code(last + 1) == "." { last + 2 } else { p.end_of(last + 1) };
            }
            matches!(p.code(last + 1), "==" | "~=" | "<" | ">" | "<=" | ">=" | "and" | "then")
                || matches!(p.code(at - 1), "==" | "~=" | "<" | ">" | "<=" | ">=" | "not")
                || p.code(at - 1) == "(" && matches!(p.code(at - 2), "type" | "typeof")
        };
        let comes = |range: &Range, from: &Set<Name>| {
            (range.first..=range.last).any(|at| !p.is_part(at) && from.contains(&p.name(at)) && !is_asked(at))
        };
        let mut size = 0;
        while size < from.len() {
            size = from.len();
            for at in (func.first..func.last).filter(|at| p.code(at + 1) == "=" && p.is_name(*at)) {
                if p.first_value(at + 2, func.last).is_some_and(|value| comes(&value, &from)) {
                    from.insert(p.name(p.chain_start(at)));
                }
            }
        }
        let mut returns = (func.first..func.last).filter(|at| p.code(*at) == "return").peekable();
        returns.peek().is_some()
            && returns.all(|at| {
                let is_nothing = p.code(at + 1) == "nil" || p.starts_statement(at + 1) || p.code(at + 1) == "end";
                is_nothing || p.first_value(at + 1, func.last).is_some_and(|value| comes(&value, &from))
            })
    }

    /// "local ok, data = pcall(...)" where ok is never looked at again.
    /// `back` is the last pcall before it.
    fn check_load(&mut self, index: At, back: At) {
        let p = self.p;
        let close = p.end_of(back + 1);
        if close >= index
            && p.code(back - 1) == "="
            && p.is_name(back - 2)
            && p.code(back - 3) == ","
            && p.is_name(back - 4)
            && !self.has_fallback(back)
            && !self.tries_until(back - 4, back)
            && !self.saves_from_old(index)
        {
            if self.is_ignored(back - 4, close, back) {
                self.report(Problem::new("ignored-load-error", p.line(back)));
                return;
            }
            let only_tells = self.only_tells(back - 4, close, back);
            if let Some(told) = only_tells.or_else(|| self.looks_new(back - 4, close, back)) {
                let why = if only_tells.is_some() {
                    "After a failed load this only writes a message and goes on. The player starts from zero, and \
                     saving then wipes their real progress."
                } else {
                    "After a failed load the player gets the same start values as a new player, and nothing remembers \
                     that loading failed. Saving then wipes their real progress."
                };
                let problem = Problem::new("ignored-load-error", p.line(told));
                self.report(Problem { why: Some(why.into()), ..problem });
            }
        }
    }

    /// "Mock.New():GetDataStore("Coins")": a store that is only made up for a test can't fail.
    fn is_mock(&self, index: At) -> bool {
        let p = self.p;
        let is_made_up = |first: At, last: At| {
            (first..=last).any(|at| p.is_name(at) && has_any(p.code(at), &["mock", "fakedata", "fakestore"]))
        };
        let first = p.path_start(index);
        // "Mock.New({ speed = 1 }):GetDataStore", but not "Stores.new(noMock):GetDataStore"
        let own = |at: &At| p.outer_open(*at) == p.outer_open(index);
        let source = p.assigned.get(p.name(first));
        (first..=index).filter(own).any(|at| is_made_up(at, at))
            || source.is_some_and(|value| is_made_up(value.first, value.last))
    }

    fn check_saves(&mut self, guards: &Guards<'a>) {
        let _timer = timings::part(Part::Saves);
        let p = self.p;
        let mut stores: Set<&str> = Set::default();
        let may_store =
            ["GetDataStore", "GetOrderedDataStore", "GetGlobalDataStore"].iter().any(|name| p.mentions.contains(name));
        for index in 1..=if may_store { p.size() } else { 0 } {
            if p.code(index) == "=" && p.is_name(index - 1) {
                let Some(range) = p.first_value(index + 1, p.size()) else { continue };
                let mut inside = (range.first..=range.last).take_while(|at| p.function_at(*at).is_none());
                if inside.any(|at| makes_store(p.code(at)) && !self.is_mock(at)) {
                    stores.insert(p.code(index - 1));
                }
            }
        }
        let mut guard = None;
        let may_use = may_store
            || self.game.is_some() && p.mentions.iter().any(|name| name.ends_with("Async") && writes(name).is_some());
        for index in 1..=if may_use { p.size() } else { 0 } {
            if matches!(p.code(index), "pcall" | "xpcall") && p.code(index + 1) == "(" {
                guard = Some(index);
            }
            let Some(writes) = writes(p.code(index)).filter(|_| p.is_part(index)) else { continue };
            // "function DataStore:GetAsync(key)" only says what a function of that name does.
            if p.code(p.chain_start(index) - 1) == "function" {
                continue;
            }
            let open = p.open_of(index - 2);
            let is_store = match (p.code(index - 2), open) {
                ("]", Some(open)) => stores.contains(p.code(open - 1)), // stores[name]:GetAsync(key)
                (")", Some(open)) => makes_store(p.code(open - 1)),
                (name, _) => p.is_name(index - 2) && stores.contains(name),
            };
            let is_mock = || {
                let made = p.source_at(index - 2).and_then(|source| p.open_of(source.last));
                self.is_mock(index - 2) || made.is_some_and(|open| self.is_mock(open - 1))
            };
            if !is_store && (self.thing_at(index - 2) != Some(Thing::Store) || is_mock()) {
                continue;
            }
            // A sorted list is for everybody, such as the names of the best. No player starts from zero without it.
            let is_theirs = p.code(index) != "GetSortedAsync";
            if let (Some(guard), false, true) = (guard, writes, is_theirs) {
                self.check_load(index, guard);
            }
            if p.code(index - 1) == ":" && p.code(index + 1) == "(" && !self.is_guarded(guards, index) {
                let edits = if writes && p.is_name(index - 2) { self.save_fix(index) } else { Vec::new() };
                self.report(Problem { edits, ..Problem::new("unprotected-save", p.line(index)) });
            }
        }
        self.check_given_loads();
        self.check_raw_saves(guards);
        self.check_closing();
    }

    /// Progress is saved when a player leaves, but nothing saves it when the whole server stops.
    fn check_closing(&mut self) {
        let p = self.p;
        if self.game.map_or_else(|| p.mentions.contains("BindToClose"), |game| game.closes()) {
            return;
        }
        for handler in self.handlers_of("PlayerRemoving") {
            let world = self.world();
            let start = match handler {
                Handler::Here(func) => Some(own(func)),
                Handler::Elsewhere(index) => {
                    let found = world.candidates(&p.reference_to(index), OWN);
                    found.first().copied().filter(|_| found.len() == 1)
                }
            };
            let way =
                start.and_then(|id| world.way_to(id, |record| record.save_line, true, false, &mut Set::default()));
            let Some(way) = way else { continue };
            if matches!(handler, Handler::Here(func) if self.has_saved_all(&p.functions[func])) {
                continue;
            }
            let line = match handler {
                Handler::Here(func) => p.functions[func].line,
                Handler::Elsewhere(index) => p.line(index),
            };
            let is_here = |step: &Step| step.file == OWN || step.file as usize == self.file.script;
            let saves_here = way.last().filter(|step| is_here(step)).map(|step| step.line);
            let trail = std::iter::once(Step { file: OWN, line }).chain(way).collect();
            self.report(Problem { trail, ..Problem::new("no-shutdown-save", saves_here.unwrap_or(line)) });
        }
    }

    /// Is everything that this function saves already saved? It gives `save(player, count)` a value of the table that
    /// only `save` itself changes: `count` is put there and saved in one go.
    fn has_saved_all(&self, leaves: &Func<'a>) -> bool {
        let p = self.p;
        let item = |at: At| p.open_of(at).filter(|open| p.code(at) == "]" && p.is_name(open - 1)).map(|open| open - 1);
        let saves = (1..=p.size()).filter(|at| p.code(*at) == "SetAsync" && p.is_part(*at) && p.code(at + 1) == "(");
        saves.into_iter().any(|save| {
            let Some(value) = p.arguments(save + 1).get(1).copied().filter(|value| value.first == value.last) else {
                return false;
            };
            let count = p.name(value.first);
            let mut around = p.around(save).map(|number| &p.functions[number]);
            let Some((func, param)) = around.find_map(|func| Some((func, func.has_param(count)?))) else {
                return false;
            };
            let kept = (func.first..func.last).find(|at| p.code(at + 1) == "=" && p.name(at + 2) == count);
            let table = kept.and_then(item).filter(|table| p.name(*table).variable > 0);
            let (Some(table), Some(name)) = (table, func.name) else { return false };
            let given = (leaves.first..leaves.last).find(|at| p.code(*at) == name && p.code(at + 1) == "(");
            let given = given.and_then(|call| p.arguments(call + 1).get(usize::try_from(param - 1).ok()?).copied());
            let given = given.map(|given| p.assigned.get(p.name(given.last)).map_or(given.last, |value| value.last));
            let is_kept = |at: At| item(at).is_some_and(|at| p.name(at) == p.name(table));
            // Others only read it, clear it or put there what they load.
            let is_quiet = |at: At| {
                let after = p.end_of(at + 1) + 1;
                let loads = |func: &Func| (func.first..func.last).any(|at| p.code(at) == "GetAsync");
                match p.code(after) {
                    _ if p.code(at + 1) != "[" => p.code(at - 1) == "local",
                    "=" => func.holds(at) || p.code(after + 1) == "nil" || p.enclosing(at).is_some_and(loads),
                    sign => !sign.ends_with('=') && !matches!(sign, "." | ":" | "["),
                }
            };
            given.is_some_and(is_kept) && (1..=p.size()).filter(|at| p.name(*at) == p.name(table)).all(is_quiet)
        })
    }

    /// "local _, data = Retry.run(Stores.read, ...)": the first result says whether loading worked.
    fn check_given_loads(&mut self) {
        let p = self.p;
        for given in p.handed() {
            let first = p.chain_start(given.index);
            if p.code(first - 1) != "="
                || !p.is_name(first - 2)
                || p.code(first - 3) != ","
                || !p.is_name(first - 4)
                || p.code(first - 5) != "local"
            {
                continue;
            }
            let (world, call) = (self.world(), p.call_at(given.index));
            let catches = matches!(call.name, "pcall" | "xpcall") || world.call_surely_has(&call, facts::GUARDS, OWN);
            let loads = || match given.func {
                Some(func) => world.surely_has(super::trace::own(func), facts::LOADS),
                None => world.call_surely_has(&p.call_at(given.range.last), facts::LOADS, OWN),
            };
            let ok = first - 4;
            if catches
                && loads()
                && !self.has_fallback(given.index)
                && (p.code(ok) == "_" || self.is_ignored(ok, p.end_of(given.index + 1), given.index))
            {
                self.report(Problem::new("ignored-load-error", p.line(given.index)));
            }
        }
    }

    /// "Store.write(...)" without protection, while others call it through pcall because it can fail.
    fn check_raw_saves(&mut self, guards: &Guards<'a>) {
        let p = self.p;
        for index in 1..=if self.game.is_some() { p.size() } else { 0 } {
            if !p.is_name(index) || p.code(index + 1) != "(" || p.code(index - 1) == "function" {
                continue;
            }
            let world = self.world();
            let found = world.candidates(&p.call_at(index), OWN);
            let Some(id) = found.first().filter(|_| found.exact && found.len() == 1) else { continue };
            let Some(raw_line) = world.record(*id).raw_line else { continue };
            if world.is_protected(*id) && !self.is_guarded(guards, index) {
                let line = p.line(index);
                let trail = vec![Step { file: OWN, line }, Step { file: id.file, line: raw_line }];
                self.report(Problem { trail, ..Problem::new("unprotected-save", line) });
            }
        }
    }

    // Loops ------------------------------------------------------------------------------------

    /// What a call does that is made, or a function that is handed over, at `index`. Nothing if it surely comes back at
    /// once. `callers` are the functions of this script that are being looked at already.
    fn act_at(&self, index: At, callers: &mut Vec<usize>) -> Option<Act> {
        let (p, world) = (self.p, self.world());
        let value = p.code(index);
        let is_call = p.code(index + 1) == "(";
        if matches!(value, "]" | ")") && is_call {
            return Some(Act::MayWait); // states[state]() may wait for as long as it wants.
        } else if !p.is_name(index) || KEYWORDS.contains(&value) || p.code(p.chain_start(index) - 1) == "function" {
            return None;
        }
        let is_given = matches!(p.code(index - 1), "(" | "," | ".") && matches!(p.code(index + 1), ")" | ",");
        if !is_call && !(is_given && (p.function_of(index).is_some() || waits_in_roblox(value))) {
            return None;
        }
        let call = p.call_at(index);
        let act = match world.follow(&call, OWN) {
            Ok(Goal::Here) => {
                let found = world.candidates(&call, OWN);
                let acts: Vec<_> = found.iter().map(|id| self.act_of(*id, callers)).collect();
                match acts[..] {
                    [act] => act,
                    _ => acts.iter().any(Option::is_some).then_some(Act::MayWait),
                }
            }
            _ if p.is_pause(index) || self.is_named_pause(index) => Some(Act::Waits),
            _ if waits_in_roblox(value) => Some(Act::MayWait),
            Ok(Goal::BuiltIn) => {
                // pcall(work) runs whatever "work" is.
                let runs = matches!(value, "pcall" | "xpcall") && p.function_here(index + 2).is_none();
                (runs && p.function_of(index + 2).is_none()).then_some(Act::MayWait)
            }
            // A method that Roblox has, and no script of this game.
            Err(_) if call.colon && api().methods.contains_key(value) => {
                self.game.is_some_and(|game| game.named(value).is_some()).then_some(Act::MayWait)
            }
            // Nobody gives this global a value here, and Roblox has none with this name. So it is no function that waits.
            Err(Why::Global) if call.receiver.is_none() && !p.assigned.contains(p.name(index)) => None,
            Err(_) => Some(Act::MayWait),
        };
        // Handing a function over isn't calling it.
        act.map(|act| if is_call { act } else { Act::MayWait })
    }

    /// "pause(1)" after "local pause = task.wait".
    fn is_named_pause(&self, index: At) -> bool {
        let p = self.p;
        let is_library = |value: &&Range| {
            matches!(p.code(value.first), "task" | "coroutine") && !p.assigned.contains(p.name(value.first))
        };
        // "local pause = coroutine.yield", and then "local rest = pause"
        let mut at = index;
        for _ in 0..4 {
            let Some(value) = p.assigned.get(p.name(at)).filter(|_| !p.is_part(at)) else { return false };
            if value.first < value.last {
                return is_library(&value) && value.last == value.first + 2 && effects::pauses(p.code(value.last));
            }
            at = value.first;
        }
        false
    }

    /// What a call of this function does. The paths of other scripts aren't here, so there one wait anywhere is enough
    /// to leave it open.
    fn act_of(&self, id: Id, callers: &mut Vec<usize>) -> Option<Act> {
        if id.file != OWN {
            let world = self.world();
            return (world.has(id, facts::WAITS) || world.has(id, facts::OPEN)).then_some(Act::MayWait);
        }
        let paths = &self.p.flow;
        let func = &self.p.functions[id.index];
        let number = paths.function_at(self.p.place_of(func.start));
        if callers.contains(&id.index) || paths.functions[number as usize].start != self.p.place_of(func.start) {
            return Some(Act::MayWait);
        }
        if let Some(act) = self.acts.borrow().get(&id.index) {
            return *act;
        }
        callers.push(id.index);
        let acts = self.acts_between(func.first, func.last, callers);
        callers.pop();
        let act = if loops::always_waits(paths, number, &acts) {
            Some(Act::Waits)
        } else if !acts.is_empty() || paths.can_fail(number) {
            Some(Act::MayWait)
        } else {
            None
        };
        self.acts.borrow_mut().insert(id.index, act);
        act
    }

    fn acts_between(&self, first: At, last: At, callers: &mut Vec<usize>) -> Vec<(u32, Act)> {
        let p = self.p;
        let mut acts = Vec::new();
        let mut index = first;
        while index <= last {
            if let Some(func) = p.function_at(index).filter(|func| !p.runs_in_place(*func)) {
                index = p.functions[func].last;
            } else if let Some(act) = self.act_at(index, callers) {
                acts.push((p.place_of(index), act));
            }
            index += 1;
        }
        acts
    }

    /// Which kind of loop begins at this "while" or "repeat". Nothing for a script that can't be read.
    pub(super) fn loop_kind(&self, index: At) -> Option<Kind> {
        let p = self.p;
        let one = p.flow.loop_at(p.place_of(index))?;
        let last = p.last_before(one.end);
        Some(loops::kind(&p.flow, one, &self.acts_between(index, last, &mut Vec::new())))
    }

    /// Where a "while" has its "do".
    fn body_of(&self, index: At) -> At {
        let p = self.p;
        let mut at = index + 1;
        while at < p.size() && !(p.code(at) == "do" && p.is_name(at)) {
            at = p.function_at(at).map_or(at, |func| p.functions[func].last) + 1;
        }
        at
    }

    fn check_loops(&mut self) {
        let _timer = timings::part(Part::Loops);
        let p = self.p;
        let handlers = OnceCell::new();
        for index in 1..=p.size() {
            let value = p.code(index);
            if matches!(value, "while" | "repeat") && p.is_name(index) {
                let is_stuck = p.flow.loop_at(p.place_of(index)).is_some_and(|one| !p.flow.can_leave(one));
                if is_stuck && self.loop_kind(index) == Some(Kind::Freezes) {
                    let after = if value == "while" { self.body_of(index) } else { index };
                    self.report_freeze(index, after);
                } else if is_stuck {
                    self.check_endless(index);
                }
            } else if p.code(index - 1) != "." || p.code(index + 1) != ":" {
                continue;
            } else if is_frame_event(value) {
                if p.code(index + 2) == "Connect" && p.starts_statement(p.path_start(index)) {
                    self.check_stacking(index, &handlers);
                }
            } else if repeats(value) && matches!(p.code(index + 2), "Connect" | "connect") && p.code(index + 3) == "(" {
                self.check_calls_of(index + 4);
            }
        }
    }
    /// A loop without an end that starts with every new character. An error ends it too: "character.Head" is gone with
    /// the old character.
    fn check_endless(&mut self, index: At) {
        let p = self.p;
        let Some(func) = p.enclosing(index) else { return };
        let event = p.code(func.start - 4);
        if p.code(func.start - 1) != "(" || !matches!(event, "CharacterAdded" | "CharacterAppearanceLoaded") {
            return;
        }
        let character = func.param(1);
        let last = p.flow.loop_at(p.place_of(index)).map_or(func.last, |one| p.last_before(one.end));
        let can_fail = |at: At| {
            p.code(at) == character
                && p.code(at + 1) == "."
                && !matches!(p.code(at + 2), "Parent" | "Name" | "PrimaryPart" | "Archivable" | "WorldPivot")
        };
        if !character.is_empty() && !(index..=last).any(can_fail) {
            let todo = "End the loop when the character is gone, for example with: while character.Parent do";
            self.report(Problem { todo: Some(todo.into()), ..Problem::new("stacking-loop", p.line(index)) });
        }
    }

    fn report_freeze(&mut self, index: At, after: At) {
        let edits = vec![self.insert_after(after, " task.wait()".into())];
        self.report(Problem { edits, ..Problem::new("freezing-loop", self.p.line(index)) });
    }

    /// Nobody keeps this connection, so it can never be stopped. Does it start again and again?
    /// `handlers` are the names of all functions that are given to such an event, once somebody needs them.
    fn check_stacking(&mut self, index: At, handlers: &OnceCell<Set<&'a str>>) {
        let p = self.p;
        let is_given = |at: At| p.code(at - 1) == "(" && repeats(p.code(at - 4));
        let find = || (1..=p.size()).filter(|at| p.code(at + 1) == ")" && is_given(*at)).map(|at| p.code(at)).collect();
        let starts_again = p.around(index).map(|number| &p.functions[number]).any(|func| {
            is_given(func.start) || func.name.is_some_and(|name| handlers.get_or_init(find).contains(name))
        });
        if starts_again {
            self.report(Problem::new("stacking-loop", p.line(index)));
        }
    }

    /// The loop may start in a function that this event calls, here or in another script.
    fn check_calls_of(&mut self, given: At) {
        let p = self.p;
        let func = p.function_here(given);
        let ways = if let Some(func) = func {
            self.file.records[func].calls.clone()
        } else if p.is_name(given) && p.code(given + 1) == "." && p.is_name(given + 2) && p.code(given + 3) == ")" {
            vec![p.reference_to(given + 2)]
        } else {
            Vec::new()
        };
        for call in ways {
            let world = self.world();
            let found = world.candidates(&call, OWN);
            if !found.exact || found.len() != 1 {
                continue;
            }
            let way = world.way_to(found[0], |record| record.stack_line, false, true, &mut Set::default());
            let Some(mut way) = way else { continue };
            let is_elsewhere = way[0].file != OWN && world.head(way[0].file).module != self.file.module;
            self.notes(&way);
            if way.len() > 1 || is_elsewhere {
                way.insert(0, Step { file: OWN, line: call.line });
                self.report(Problem { trail: way, ..Problem::new("stacking-loop", call.line) });
            } else if func.is_some() {
                self.report(Problem::new("stacking-loop", way[0].line));
            }
        }
    }

    /// Does "remote:InvokeClient(player)" run in a thread of its own, so that a player who never answers holds up nothing
    /// else? task.spawn(function() local answer = remote:InvokeClient(player) ... end), also with a pcall in between.
    fn nobody_waits(&self, index: At) -> bool {
        let p = self.p;
        for number in p.around(index) {
            let start = p.functions[number].start;
            if p.code(start - 1) != "(" {
                return false;
            }
            match (p.code(start - 4), p.code(start - 2)) {
                (_, "spawn" | "defer" | "Spawn" | "Defer") | ("coroutine", "create") => return true,
                // A promise runs its function on its own, too: Promise.new(function(resolve) ... end)
                ("Promise", "new" | "try" | "Try") => return true,
                // service.threadTask(function() ... end)
                (_, name) if p.is_name(start - 2) && has_word(name, "thread spawn defer") => return true,
                (_, "pcall") => {}
                _ => return false,
            }
        }
        false
    }

    // Client and server mix-ups ----------------------------------------------------------------

    fn check_sides(&mut self) {
        let _timer = timings::part(Part::Sides);
        let p = self.p;
        let mut local_players: Set<&str> = std::iter::once("LocalPlayer").collect();
        let mut local_stats: Set<&str> = Set::default();
        let side = self.file.side;
        // On a player's device it doesn't matter how the script found the player.
        let is_client = side == Side::Client;
        let on_device = if side == Side::Unknown { parts_on_device(p) } else { Vec::new() };
        let is_local = |at: At| is_client || on_device.iter().any(|part| (part.first..=part.last).contains(&at));
        let any =
            |first: At, last: At, names: &Set<&str>| is_client || (first..=last).any(|at| names.contains(p.code(at)));
        let is_stats = |first: At, last: At| (first..=last).any(|at| p.code(at) == "leaderstats");
        for index in 1..=p.size() {
            let value = p.code(index);
            match value {
                "=" | "+=" | "-=" if is_local(index) => {
                    let range = if value == "=" { p.first_value(index + 1, p.size()) } else { None };
                    if let (Some(range), true) = (range, p.is_name(index - 1) && p.code(index - 2) != ".") {
                        let name = p.code(index - 1);
                        if p.code(range.last) == "LocalPlayer" {
                            local_players.insert(name);
                        } else if range.last - range.first < 16 && any(range.first, range.last, &local_players) {
                            let has_stats = (range.first..=range.last).any(|at| p.value(at) == "leaderstats");
                            if has_stats && p.code(range.last) != "Value" {
                                local_stats.insert(name);
                            } else {
                                local_stats.remove(name);
                            }
                        }
                    } else if p.code(index - 1) == "Value" && p.code(index - 2) == "." {
                        let first = p.chain_start(index - 1);
                        // "self.player.leaderstats.Coins.Value"
                        let is_players = || {
                            let stats = (first..index).find(|at| p.code(*at) == "leaderstats");
                            stats.is_some_and(|at| at > first && self.thing_at(at - 2) == Some(Thing::Player))
                        };
                        if local_stats.contains(p.code(first))
                            || any(first, index, &local_players) && is_stats(first, index)
                            || is_players()
                        {
                            self.report(Problem::new("client-stats", p.line(index)));
                        }
                    }
                }
                "(" if p.is_name(index - 1)
                    && is_local(index)
                    && p.code(index - 2) != "function"
                    && p.code(index + 1) != ")" =>
                {
                    // Is this the player's own stat, as seen on their device: stats.Coins
                    let is_local_stat = |Range { first, last }: Range| {
                        last > first
                            && last - first < 8
                            && p.code(last) != "Value"
                            && (local_stats.contains(p.code(first))
                                || any(first, last, &local_players) && is_stats(first, last))
                    };
                    for (argument, range) in (1..).zip(p.arguments(index)) {
                        if is_local_stat(range) {
                            let call = p.call_at(index - 1);
                            let seen = &mut Seen::default();
                            let way = self.world().reaches(&call, argument, Harm::Value, OWN, seen);
                            if let Some((_, trail)) = way {
                                let trail = self.from(index, trail);
                                self.report(Problem { trail, ..Problem::new("client-stats", p.line(index)) });
                            }
                        }
                    }
                }
                "InvokeClient"
                    if p.code(index - 1) == ":"
                        && p.code(index + 1) == "("
                        && !self.is_own_invoke(index)
                        && !self.nobody_waits(index) =>
                {
                    self.report(Problem::new("invoke-client", p.line(index)));
                }
                // On the player's device it only shows something. Giving is up to the server.
                "PromptProductPurchaseFinished"
                    if p.code(index + 1) == ":" && p.code(index + 3) == "(" && !p.mentions.contains("LocalPlayer") =>
                {
                    if let Some(func) = p.function_here(index + 4).map(|func| &p.functions[func]) {
                        let gives = |at: At| p.is_name(at) && (p.code(at) == "Clone" || is_money(p.code(at)));
                        if (func.first..=func.last).any(gives) {
                            self.report(Problem::new("wrong-receipt", p.line(index)));
                        }
                    }
                }
                _ => {}
            }
        }
    }
}
