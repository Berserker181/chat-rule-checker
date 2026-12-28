//! What the code of one function checks about each name before it uses it.
//!
//! Comparing with zero or one is a "sign" check, anything else a "limit". "object" means it must be a real
//! object, and "owner" that the code checks whose it is.

use std::sync::Arc;

use super::facts::{At, Bits, HAS_LIMIT, HAS_OWNER, HAS_SIGN, IS_CLOSED, IS_LISTED, IS_OBJECT};
use super::parse::{player_like, Func, Name, Parsed};
use super::passed::Passed;
use super::token::Kind;
use super::util::{self, has_any, starts_can, Map, Set, OWNER};

#[derive(Default)]
pub struct Checked<'a> {
    pub names: Map<Name<'a>, Check<'a>>,
    /// The types it insists on, as in: if type(data.words) ~= "string" then return end
    types: Map<(Name<'a>, String), &'a str>,
    /// From where on each name is a real object.
    pub object_at: Map<Name<'a>, At>,
    /// The part of the code that is only run for the owner.
    owner_in: Map<Name<'a>, (At, At)>,
    /// Where each check is, and so which paths go past it.
    passed: Passed,
}

#[derive(Clone, Default)]
pub struct Check<'a> {
    pub bits: Bits,
    pub open: Option<Arc<Set<&'a str>>>,
}

/// Where "machines[machine]" checks something, because the code stops, or does less, when nothing is there.
enum Gate {
    FromHere,
    Within(At, At),
    Nowhere,
}

pub fn is_owner_call(name: &str) -> bool {
    matches!(name, "IsDescendantOf" | "GetAttribute" | "IsAncestorOf")
}

impl<'a> Checked<'a> {
    pub fn bits(&self, name: Name<'a>) -> Bits {
        self.names.get(&name).map_or(0, |check| check.bits)
    }
    /// The checks that every path to `index` goes through, with the value that the name has there. [`Self::bits`] has
    /// those that are anywhere in the function.
    pub fn bits_at(&self, p: &Parsed<'a>, name: Name<'a>, index: At) -> Bits {
        let anywhere = self.bits(name);
        if anywhere == 0 || name.variable == 0 {
            return anywhere;
        }
        anywhere & self.passed.at(p, name, index)
    }
    pub fn is_owned(&self, p: &Parsed<'a>, name: Name<'a>, index: At) -> bool {
        self.bits_at(p, name, index) & HAS_OWNER != 0
            || self.owner_in.get(&name).is_some_and(|(first, last)| index > *first && index < *last)
    }
    /// What a path has to be. `root` is the first name in it.
    pub fn type_of(&self, root: Name<'a>, path: &str) -> &'a str {
        self.types.get(&(root, path.to_owned())).copied().unwrap_or("")
    }
    pub fn has_types(&self) -> bool {
        !self.types.is_empty()
    }
    fn mark(&mut self, name: Name<'a>, bits: Bits, index: At) {
        self.mark_as(name, bits | if bits & HAS_LIMIT != 0 { IS_CLOSED } else { 0 }, index);
    }
    fn mark_as(&mut self, name: Name<'a>, bits: Bits, index: At) {
        if name.text.is_empty() {
            return;
        }
        self.names.entry(name).or_default().bits |= bits;
        self.passed.add(name, bits, index);
        if bits & IS_OBJECT != 0 {
            self.object_at.entry(name).or_insert(index);
        }
    }
}

/// Does what is at `index` have a word of this list? Also looks at the text of strings.
fn word_at(p: &Parsed, index: At, list: util::Words) -> bool {
    match p.kind(index) {
        Some(Kind::Name) => p.has(index, list),
        Some(_) => util::has(p.value(index), list),
        None => false,
    }
}

pub fn root_before<'a>(p: &Parsed<'a>, mut index: At) -> Name<'a> {
    if !p.is_name(index) {
        return Name::word("");
    }
    while p.code(index - 1) == "." && p.is_name(index - 2) {
        index -= 2;
    }
    if p.code(index - 1) == "#" {
        Name::word("")
    } else {
        p.name(index)
    }
}

fn gate(p: &Parsed, func: &Func, index: At) -> Gate {
    let mut at = index - 1;
    while at > func.first && p.line(at) + 3 >= p.line(index) {
        match p.code(at) {
            "if" | "elseif" | "assert" | "while" | "and" | "or" | "not" | "return" => return Gate::FromHere,
            "=" if p.is_name(at - 1) => {
                let close = p.end_of(index);
                let (name, line) = (p.name(at - 1), p.line(close));
                if matches!(p.code(close + 1), "." | ":") {
                    return Gate::FromHere; // It stops with an error when nothing is there.
                }
                for cursor in close + 1..=func.last {
                    if p.name(cursor) == name && p.code(cursor - 1) != "." && p.line(cursor) >= line {
                        if p.code(cursor - 1) == "if" && p.code(cursor + 1) == "then" {
                            return Gate::Within(cursor, p.end_of(cursor - 1));
                        }
                        return if p.code(cursor + 1) == "=" { Gate::Nowhere } else { Gate::FromHere };
                    }
                }
                return Gate::Nowhere;
            }
            ";" | "then" | "do" | "=" | "end" => break,
            _ => at -= 1,
        }
    }
    if matches!(p.code(p.end_of(index) + 1), ":" | ".") {
        Gate::FromHere
    } else {
        Gate::Nowhere
    }
}

/// `is_option` means that this is one of the functions in a table of checks.
pub fn find_checks<'a>(p: &Parsed<'a>, number: usize, is_option: bool) -> Checked<'a> {
    let func = &p.functions[number];
    let mut all = Checked::default();
    // "local park = Park.Of(player)": whatever comes out of park belongs to that player.
    let mut theirs: Set<Name> = Set::default();
    let player = Some(func.param_name(1)).filter(|name| player_like(name.text));
    let is_theirs = |first: At, last: At| {
        (first..=last).any(|at| {
            Some(p.name(at)) == player && !p.is_part(at) && matches!(p.code(at + 1), ")" | "]") && p.is_name(at)
        })
    };
    // "if not MAPS[name] then return end" means the name must be on the game's own list.
    // "if BANNED[name] then return end" is the opposite, so it doesn't count.
    let is_listed = |mut first: At, last: At| {
        while p.is_part(first) {
            first -= 2;
        }
        match p.code(first - 1) {
            "not" | "=" => true,
            "if" | "elseif" | "and" | "or" | "(" => {
                let mut cursor = last;
                while cursor < func.last && p.code(cursor) != "then" && cursor < last + 40 {
                    cursor += 1;
                }
                !matches!(p.code(cursor + 1), "return" | "continue")
            }
            _ => false,
        }
    };
    for (name, bits, index) in only_fixed(p, func) {
        all.mark(name, bits, index);
    }
    for index in func.first..=func.last {
        let value = p.code(index);
        if value.is_empty() {
            continue;
        }
        let is_name = p.is_name(index);
        if value == "=" && p.code(index - 2) == "local" && p.is_name(index - 1) && p.is_name(index + 1) {
            let last = p.value_end(index + 1, func.last);
            if last - index < 14 && matches!(p.code(last), ")" | "]") && is_theirs(index + 1, last) {
                theirs.insert(p.name(index - 1));
            } else if theirs.contains(&p.name(index + 1))
                && p.code(index + 2) == ":"
                && p.code(index + 4) == "("
                && p.end_of(index + 4) == last
            {
                let name = p.name(index - 1);
                for at in last + 1..=(last + 8).min(func.last) {
                    if p.name(at) == name && matches!(p.code(at - 1), "if" | "not") {
                        all.mark(name, HAS_OWNER, index);
                    }
                }
            }
        }
        // A list or a table that is asked about one name: "MAPS[name]".
        let is_lookup = value == "[" && p.is_name(index - 1) && p.is_name(index + 1) && p.end_of(index) == index + 2;
        if is_lookup && p.code(index + 3) != "=" {
            if is_listed(index - 1, index + 2) {
                all.mark(p.name(index + 1), IS_LISTED, index);
            }
        } else if (value == "FindFirstChild" || value == "find" && p.code(index - 2) == "table")
            && p.code(index + 1) == "("
        {
            let close = p.end_of(index + 1);
            let at = if value == "find" { close - 1 } else { index + 2 };
            if p.is_name(at) && p.code(at - 1) != "." && is_listed(index, close) {
                all.mark(p.name(at), IS_LISTED, index);
            }
        }
        if is_name && p.code(index + 1) == ":" && p.code(index + 3) == "(" {
            // A fake item is a plain table, so calling a method on it stops the script.
            all.mark(p.name(index), IS_OBJECT, index);
            let method = p.code(index + 2);
            let is_other = method == "GetAttribute" && p.text(index + 4).is_some_and(|text| !util::has(text, OWNER));
            let is_workspace = matches!(p.code(index + 4), "workspace" | "Workspace")
                || p.code(index + 4) == "game" && p.code(index + 6) == "Workspace";
            if is_owner_call(method) && !is_other && !is_workspace {
                all.mark(p.name(index), HAS_OWNER, index);
            }
        } else if matches!(value, "typeof" | "type") && p.code(index + 1) == "(" {
            let close = p.end_of(index + 1);
            if let (Some(wanted), "==" | "~=") = (p.text(close + 2), p.code(close + 1)) {
                if wanted != "Instance" {
                    let path = (index + 2..close).map(|at| p.value(at)).collect();
                    all.types.insert((p.name(index + 2), path), wanted);
                } else if close > index + 2 {
                    all.mark(p.name(index + 2), IS_OBJECT, index);
                }
            }
        }
        // if packs[player]:has(item) then
        if matches!(value, "has" | "Has" | "contains" | "Contains" | "owns" | "Owns")
            && p.code(index - 1) == ":"
            && p.code(index - 2) == "]"
            && Some(p.name(index - 3)) == player
            && is_asked(p, func, index)
        {
            for range in p.arguments(index + 1) {
                all.mark(p.single_name(range), HAS_OWNER, index);
            }
        }
        if matches!(value, "==" | "~=") {
            for name in names_of_owner(p, func, index) {
                all.mark(name, HAS_OWNER, index);
            }
        }
        if matches!(value, "<" | ">" | "<=" | ">=" | "==") {
            compare(p, func, index, &mut all);
        } else if is_lookup {
            let name = p.name(index + 1);
            all.mark(name, HAS_SIGN | HAS_LIMIT, index);
            match gate(p, func, index) {
                Gate::FromHere => all.mark(name, HAS_OWNER, index),
                Gate::Within(first, last) => _ = all.owner_in.insert(name, (first, last)),
                Gate::Nowhere => {}
            }
        } else if is_name && p.code(index + 1) == "(" {
            let module = if p.is_part(index) { p.code(index - 2) } else { "" };
            let own = if p.is_part(index) || is_option { None } else { p.function_of(index) };
            if let Some(own) = own.filter(|own| *own != number && is_asked(p, func, index)) {
                asked_own(p, own, index, &mut all);
            } else if p.has(index, util::CHECK)
                || has_any(module, &["valid", "schema", "verif"])
                || starts_lower_can(value)
            {
                asked(p, number, index, is_option, &mut all);
            }
        }
    }
    all
}

/// `if kind ~= "House" and kind ~= "Hotel" then return end`: after that, the text is one of the script's own words. And
/// `if amount ~= 1 and amount ~= Config.Many then return end` leaves only the script's own numbers.
/// Only for an "if" that every run of the function comes to, and that ends the function.
fn only_fixed<'a>(p: &Parsed<'a>, func: &Func) -> Vec<(Name<'a>, Bits, At)> {
    let mut found = Vec::new();
    let mut index = func.first;
    while index < func.last {
        if p.is_name(index) && p.code(index) == "if" && !p.is_part(index) {
            let then = (index..(index + 60).min(func.last)).find(|at| p.code(*at) == "then");
            if let Some(then) = then.filter(|then| matches!(p.code(then + 1), "return" | "error")) {
                refused_unless(p, func, index + 1, then - 1, &mut |name, bits| found.push((name, bits, index)));
            }
        }
        let is_block =
            matches!(p.code(index), "if" | "function" | "do" | "repeat" | "(" | "[" | "{") && !p.is_part(index);
        index = if is_block { p.end_of(index).max(index) + 1 } else { index + 1 };
    }
    found
}

/// Tells the names that make this condition true with anything but some fixed values.
fn refused_unless<'a>(p: &Parsed<'a>, func: &Func, first: At, last: At, tell: &mut dyn FnMut(Name<'a>, Bits)) {
    // Each part between "or" is enough on its own to refuse.
    let mut start = first;
    let mut at = first;
    while at <= last + 1 {
        if at == last + 1 || p.code(at) == "or" {
            let (mut from, mut to) = (start, at - 1);
            while p.code(from) == "(" && p.end_of(from) == to {
                (from, to) = (from + 1, to - 1);
            }
            if (from, to) != (start, at - 1) {
                refused_unless(p, func, from, to, tell);
            } else if let Some(bits) = is_none_of(p, func, from, to) {
                tell(p.name(from), bits);
            }
            start = at + 1;
        }
        at = if matches!(p.code(at), "(" | "[" | "{") { p.end_of(at).max(at) + 1 } else { at + 1 };
    }
}

/// What `kind ~= "House" and kind ~= "Hotel"`, and nothing else, checks about the name. Nothing for other conditions.
fn is_none_of(p: &Parsed, func: &Func, first: At, last: At) -> Option<Bits> {
    let name = p.name(first);
    let (mut at, mut texts, mut numbers) = (first, 0, 0);
    loop {
        if !p.is_name(at) || p.name(at) != name || p.code(at + 1) != "~=" {
            return None;
        }
        at += 2;
        if p.text(at).is_some() {
            texts += 1;
        } else if p.kind(at) == Some(Kind::Number) {
            numbers += 1;
        } else {
            // "Config.MultiSpin" or "MAX_SPINS", but nothing that the player sent.
            let is_own = p.is_name(at) && func.has_param(p.name(at)).is_none();
            if !is_own || !p.code(at).starts_with(|letter: char| letter.is_ascii_uppercase()) {
                return None;
            }
            while p.code(at + 1) == "." && p.is_name(at + 2) {
                at += 2;
            }
        }
        if at == last {
            break;
        } else if at > last || p.code(at + 1) != "and" {
            return None;
        }
        at += 2;
    }
    // One fixed name alone doesn't say what it is.
    match (texts, numbers) {
        (0, 0) => None,
        (_, 0) => Some(IS_LISTED),
        (0, _) => Some(HAS_SIGN | HAS_LIMIT),
        _ => Some(0),
    }
}

fn starts_lower_can(name: &str) -> bool {
    name.starts_with('c') && starts_can(name)
}

/// `world:Get(entity, Components.Owner).userId == player.UserId` is about the owner of entity.
fn names_of_owner<'a>(p: &Parsed<'a>, func: &Func, index: At) -> Vec<Name<'a>> {
    // item.Parent == player.Backpack
    let is_theirs = p.name(index + 1) == func.param_name(1) && matches!(p.code(index + 3), "Backpack" | "Character");
    if is_theirs && p.code(index - 1) == "Parent" && p.is_name(index - 3) && !p.is_part(index - 3) {
        return vec![p.name(index - 3)];
    }
    let other = if p.code(index + 3).is_empty() { index + 1 } else { index + 3 };
    let mut is_about = p.is_name(index + 1) && word_at(p, other, OWNER);
    let (mut first, mut names) = (index - 1, Vec::new());
    // pet.Owner.Value == player
    let is_player = p.name(index + 1) == func.param_name(1) && !matches!(p.code(index + 2), "." | ":" | "[" | "(");
    while first >= func.first && first > index - 30 {
        let open = if p.code(first) == ")" { p.open_of(first) } else { None };
        if let Some(open) = open {
            for range in p.values(open + 1, first - 1) {
                if range.first == range.last && p.is_name(range.first) {
                    names.push(p.name(range.first));
                }
                is_about = is_about || word_at(p, range.last, OWNER);
            }
            first = open - 1;
        } else if p.is_name(first) {
            is_about = is_about || p.has(first, OWNER);
            if is_player && first < index - 1 && !p.is_part(first) {
                names.push(p.name(first));
                break;
            }
            first -= 1;
        } else if matches!(p.code(first), "." | ":") {
            first -= 1;
        } else {
            break;
        }
    }
    if is_about {
        names
    } else {
        Vec::new()
    }
}

fn compare<'a>(p: &Parsed<'a>, func: &Func, index: At, all: &mut Checked<'a>) {
    if p.token(index - 1).is_none() || p.token(index + 1).is_none() {
        return;
    }
    let is_equal = p.code(index) == "==";
    if is_equal && p.code(index - 1) == p.code(index + 1) {
        return; // "value == value" only stops a number that isn't one.
    }
    let is_fixed_name = |at: At| p.kind(at) == Some(Kind::Name) && !matches!(p.code(at), "nil" | "true" | "false");
    let kind_for = |other: At| -> Bits {
        let is_number = p.kind(other) == Some(Kind::Number);
        if !is_equal {
            return if is_number && util::number(p.value(other)).unwrap_or(2.0) <= 1.0 { HAS_SIGN } else { HAS_LIMIT };
        }
        // "if amount == 0 then return end" stops one number, not all the bad ones.
        let then = (index + 2..=(index + 14).min(func.last)).find(|at| p.code(*at) == "then");
        if is_number && then.is_some_and(|at| p.code(at + 1) == "return") {
            0
        } else if is_number || is_fixed_name(other) {
            HAS_SIGN | HAS_LIMIT
        } else {
            0
        }
    };
    let left = root_before(p, index - 1);
    if !is_equal || is_fixed_name(index + 1) {
        all.mark(left, HAS_OWNER, index);
    }
    for (name, bits) in [
        (left, kind_for(index + 1)),
        (if p.is_name(index + 1) { p.name(index + 1) } else { Name::word("") }, kind_for(index - 1)),
    ] {
        if bits != 0 {
            all.mark(name, bits, index);
        }
    }
    // "if bet < 50 then return end" stops the negative ones too. Which side is the good one is worked out later.
    let is_least = |at: At| {
        util::number(p.value(at)).is_some_and(|number| p.kind(at) == Some(Kind::Number) && number > 1.0)
            || p.is_name(at) && p.code(at).to_ascii_lowercase().starts_with("min")
    };
    if !is_equal && is_least(index + 1) {
        all.mark(left, HAS_SIGN, index);
    }
}

/// Does the code do something else when this call says no, as in: if not isPrice(price) then return end
fn is_asked(p: &Parsed, func: &Func, index: At) -> bool {
    let words = |at: &At| matches!(p.code(*at), "if" | "elseif" | "assert" | "while" | "then" | ";" | "=" | "return");
    let word = (func.first..index).rev().take(40).find(words);
    word.is_some_and(|at| matches!(p.code(at), "if" | "elseif" | "assert" | "while") && p.line(at) + 3 >= p.line(index))
}

/// A function of this script is asked about some values: look at what it really checks.
fn asked_own<'a>(p: &Parsed<'a>, own: usize, index: At, all: &mut Checked<'a>) {
    let checks = find_checks(p, own, true);
    for (number, range) in (1..).zip(p.arguments(index + 1)) {
        let (name, param) = (p.name(range.first), p.functions[own].param_name(number));
        if range.first == range.last && p.is_name(range.first) && !param.text.is_empty() {
            all.mark(name, checks.bits(param) & (HAS_LIMIT | HAS_SIGN | IS_OBJECT | HAS_OWNER), index);
        }
    }
}

/// A function that sounds like a check is asked about some values.
fn asked<'a>(p: &Parsed<'a>, number: usize, index: At, is_option: bool, all: &mut Checked<'a>) {
    let value = p.code(index);
    // "local check = checks[action.type]": some of those functions may forget about the amount.
    let mut forgets: Vec<(&str, usize, Checked)> = Vec::new();
    if let (Some(table), false) = (p.picked_from.get(p.name(index)), is_option) {
        for &other in p.owned_by(table.text) {
            if let (Some(name), true) = (p.functions[other].name, other != number) {
                let checks = find_checks(p, other, true);
                match forgets.iter_mut().find(|(known, ..)| *known == name) {
                    Some(known) => *known = (name, other, checks),
                    None => forgets.push((name, other, checks)),
                }
            }
        }
    }
    let sounds_owned = value.to_ascii_lowercase().contains("own");
    let mut position = 1;
    for inner in index + 2..p.end_of(index + 1) {
        if p.code(inner) == "," {
            position += 1;
        } else if p.is_name(inner) {
            let name = p.name(inner);
            if p.code(inner - 1) != "." && !forgets.is_empty() {
                let forgetful = |(_, option, checks): &&(&'a str, usize, Checked)| {
                    let param = p.functions[*option].param_name(position);
                    !param.text.is_empty() && checks.bits(param) & HAS_LIMIT == 0
                };
                let open: Set<&str> = forgets.iter().filter(forgetful).map(|(name, ..)| *name).collect();
                all.names.entry(name).or_default().open = (!open.is_empty()).then(|| Arc::new(open));
            }
            // "stillOwns(player, offer.pets)" says nothing about offer.coins.
            let is_part = p.code(inner + 1) == "." && sounds_owned;
            let bits = if is_part { HAS_OWNER } else { HAS_SIGN | HAS_LIMIT | IS_OBJECT | HAS_OWNER };
            // It isn't certain, so this doesn't say IS_CLOSED.
            all.mark_as(name, bits, index);
        }
    }
}
