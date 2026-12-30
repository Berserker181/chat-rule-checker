//! Which classes keep to themselves: their script says everything that they and their objects have, whatever else it
//! loads. A library that isn't in the game can't add anything to what it never gets.

use super::facts::{At, Target};
use super::links::answers_all;
use super::parse::{not_operand, Name, Parsed, Range};

/// `local Door = {}` and `Door.__index = Door`, with nothing behind it, and no function that isn't in the game gets the
/// class or one of its objects. `is_there` tells whether a module and all that it loads are in the game.
pub fn keeps_to_itself<'a>(p: &Parsed<'a>, class: &'a str, is_there: impl Fn(Target<'a>) -> bool) -> bool {
    let is_clever = |at: At| matches!(p.code(at), "rawset" | "loadstring" | "getfenv" | "setfenv");
    if (1..=p.size()).any(|at| is_clever(at) || answers_all(p, at)) {
        return false;
    }
    let mut held = Held { p, class, objects: Vec::new(), made: 0, finds_itself: false, is_there };
    // Each new name for an object is looked for from the start.
    loop {
        let known = held.objects.len();
        held.made = 0;
        if !(1..=p.size()).all(|at| !held.is_it(at) || held.stays(at)) {
            return false;
        }
        if held.objects.len() == known {
            return held.made == 1 && (held.finds_itself || is_service(p, class));
        }
    }
}

/// `local Shop = Knit.CreateService({ Name = "Shop" })`: a table that is its own only object. The framework gives it
/// nothing that a script could mean by another name.
pub fn is_service(p: &Parsed, class: &str) -> bool {
    let is_made = |at: &At| p.code(*at) == class && !p.is_part(*at) && p.code(at + 1) == "=";
    (1..=p.size())
        .find(is_made)
        .and_then(|at| p.first_value(at + 2, p.size()))
        .is_some_and(|value| makes_service(p, value))
}

pub fn makes_service(p: &Parsed, value: Range) -> bool {
    let open = value.first + 3;
    p.is_name(value.first)
        && p.code(value.first + 1) == "."
        && matches!(p.code(value.first + 2), "CreateService" | "CreateController")
        && match p.code(open) {
            "{" => p.end_of(open) == value.last,
            "(" => p.code(open + 1) == "{" && p.end_of(open + 1) + 1 == value.last,
            _ => false,
        }
}

struct Held<'p, 'a, F> {
    p: &'p Parsed<'a>,
    class: &'a str,
    /// The names that objects have besides "self".
    objects: Vec<Name<'a>>,
    made: usize,
    finds_itself: bool,
    is_there: F,
}

impl<'a, F: Fn(Target<'a>) -> bool> Held<'_, 'a, F> {
    fn is_object(&self, at: At) -> bool {
        !self.p.is_part(at) && (self.p.code(at) == "self" || self.objects.contains(&self.p.name(at)))
    }
    fn is_it(&self, at: At) -> bool {
        self.is_object(at) || self.p.code(at) == self.class && self.p.is_name(at) && !self.p.is_part(at)
    }

    /// Whether everything that this place does with the class or an object is known.
    fn stays(&mut self, at: At) -> bool {
        let p = self.p;
        let is_class = !self.is_object(at);
        // "{ self = 1 }" and "function(self)"
        let is_key = p.in_table(at) && p.code(at + 1) == "=";
        if is_key || p.functions.iter().any(|func| func.start < at && at < func.first && p.code(at - 1) != "function") {
            return true;
        }
        match p.code(at + 1) {
            "." if is_class && p.code(at + 2) == "__index" => {
                self.finds_itself = true;
                p.code(at + 3) == "=" && p.code(at + 4) == self.class && !matches!(p.code(at + 5), "." | ":" | "[")
            }
            "." | ":" => true,
            "[" => {
                let close = p.end_of(at + 1);
                // "self[name] = nil" only takes things away.
                let is_nil = || p.code(close + 2) == "nil" && !matches!(p.code(close + 3), "or" | "==" | "~=");
                p.code(close + 1) != "=" || p.text(at + 2).is_some() && close == at + 3 || is_nil()
            }
            "=" => {
                let Some(value) = p.first_value(at + 2, p.size()) else { return false };
                self.made += usize::from(is_class);
                let is_table = p.code(value.first) == "{" && p.end_of(value.first) == value.last;
                is_table || is_class && makes_service(p, value) || !is_class && self.is_own_object(value)
            }
            _ => self.goes(Range { first: at, last: at }, is_class),
        }
    }

    /// Is this an object that was made here, or by something that is in the game?
    fn is_own_object(&self, value: Range) -> bool {
        let p = self.p;
        if value.first == value.last {
            return self.is_object(value.first) || p.code(value.first) == "nil";
        }
        let is_table = p.code(value.first) == "{" && p.end_of(value.first) == value.last;
        // What "setmetatable(...)" gets is looked at where the class stands in it.
        let is_made = p.code(value.first) == "setmetatable" && p.end_of(value.first + 1) == value.last;
        is_table || is_made || {
            // "Door.new()" and "Base.new()"
            let is_call = p.code(value.first + 1) == "." && p.code(value.first + 3) == "(";
            let is_known = || {
                p.functions.iter().any(|func| func.owner == Some(p.code(value.first)))
                    || p.aliases.get(p.name(value.first)).is_some_and(|module| (self.is_there)(*module))
            };
            is_call && p.end_of(value.first + 3) == value.last && is_known()
        }
    }

    /// Whether a value that is the class or an object only gets to places that are known.
    fn goes(&mut self, value: Range, is_class: bool) -> bool {
        let (p, Range { first, last }) = (self.p, value);
        // Only something else comes out of "self == other" and "self and self.door".
        if matches!(p.code(last + 1), "==" | "~=" | ".." | "and") {
            return true;
        }
        match p.code(first - 1) {
            "(" => {
                let open = first - 1;
                let is_call = p.is_name(open - 1) && !not_operand(p.code(open - 1));
                if is_call || matches!(p.code(open - 1), ")" | "]") {
                    self.is_given(open, 0, is_class)
                } else {
                    p.end_of(open) == last + 1 && self.goes(Range { first: open, last: last + 1 }, is_class)
                }
            }
            "{" | ";" if p.in_table(first) => self.goes_in_table(first, is_class),
            "," => match self.opener(first) {
                Ok(open) if p.code(open) == "(" => {
                    let number = p.arguments(open).iter().position(|value| value.first <= first && first <= value.last);
                    number.is_some_and(|number| self.is_given(open, number, is_class))
                }
                Ok(_) => self.goes_in_table(first, is_class),
                Err(word) => word == "return",
            },
            "=" if p.in_table(first) => self.goes_in_table(first, is_class),
            "=" if is_class => p.code(first - 2) == "__index" && p.code(first - 4) == self.class,
            "=" if p.is_part(first - 2) || p.code(first - 2) == "]" => true,
            "=" => {
                // "local door = self"
                self.add(p.name(first - 2));
                p.is_name(first - 2) && p.code(first - 3) != ","
            }
            "[" => p.code(last + 1) == "]",
            "return" | "==" | "~=" | "in" | "#" | ".." | "not" | "if" | "elseif" | "while" | "until" => true,
            _ => false,
        }
    }

    /// "{ door = self }" goes where the table goes.
    fn goes_in_table(&mut self, inside: At, is_class: bool) -> bool {
        let open = self.p.outer_open(inside);
        self.p.code(open) == "{" && self.goes(Range { first: open, last: self.p.end_of(open) }, is_class)
    }

    /// Whether the function that is called with the "(" at `open` is known, and what it does with this argument.
    fn is_given(&mut self, open: At, number: usize, is_class: bool) -> bool {
        let (p, called) = (self.p, open - 1);
        if p.is_part(called) {
            let owner = p.code(called - 2);
            if owner == "table" {
                let is_kept = ["insert", "find", "freeze", "remove", "clear", "concat", "sort", "unpack", "maxn"];
                return is_kept.contains(&p.code(called));
            }
            if is_class || p.code(called - 1) == ":" {
                return false;
            }
            // "Door.count(self)"
            let is_meant = |func: &&super::parse::Func| func.owner == Some(owner) && func.name == Some(p.code(called));
            let mut meant = p.functions.iter().filter(is_meant);
            return match (meant.next(), meant.next()) {
                (Some(func), None) => match number.checked_sub(usize::from(func.method)) {
                    Some(number) => func.names.get(number).is_some_and(|name| self.add(*name)),
                    None => true,
                },
                (Some(_), _) => false,
                _ => p.aliases.get(p.name(p.path_start(called))).is_some_and(|module| (self.is_there)(*module)),
            };
        }
        match p.code(called) {
            "setmetatable" => {
                // An object keeps what it is, but nobody knows what is behind another class.
                let is_right = match (number, &p.arguments(open)[..]) {
                    (0, _) => !is_class,
                    (1, [object, _]) => is_class && self.becomes_object(*object),
                    _ => false,
                };
                // "setmetatable(door, Door)" alone gives it to nobody.
                let is_alone = || p.starts_statement(called) && !p.is_part(p.end_of(open) + 2);
                is_right && (is_alone() || self.goes(Range { first: called, last: p.end_of(open) }, false))
            }
            "typeof" | "type" | "tostring" | "print" | "warn" | "next" | "pairs" | "ipairs" | "rawget" | "rawequal"
            | "rawlen" | "assert" | "error" => true,
            _ if is_class => false,
            _ => {
                let func = p.function_of(called).map(|func| &p.functions[func]);
                func.and_then(|func| func.names.get(number)).is_some_and(|name| self.add(*name))
            }
        }
    }

    /// "local door = {}" and then "setmetatable(door, Door)"
    fn becomes_object(&mut self, value: Range) -> bool {
        let (p, name) = (self.p, self.p.name(value.first));
        let is_variable = value.first == value.last && !p.is_part(value.first) && p.assigned.contains(name);
        let is_given = || p.functions.iter().any(|func| func.has_param(name).is_some());
        // "function Door.wrap(self)" gets something that isn't an object yet.
        let of_name = p.functions.iter().filter(|func| func.holds(value.first) && func.params.contains(&"self"));
        let is_wrapped = name.text == "self" && of_name.max_by_key(|func| func.start).is_some_and(|func| !func.method);
        !is_wrapped && self.is_own_object(value) || is_variable && !is_given() && self.add(name)
    }

    fn add(&mut self, name: Name<'a>) -> bool {
        if name.text != "self" && !self.objects.contains(&name) {
            self.objects.push(name);
        }
        true
    }

    /// The bracket that a value is in, or the word that its statement starts with.
    fn opener(&self, index: At) -> Result<At, &'a str> {
        let (p, mut at) = (self.p, index - 1);
        while at > 0 {
            match p.code(at) {
                "(" | "{" | "[" => return Ok(at),
                ")" | "}" | "]" => at = p.open_of(at).unwrap_or(at),
                "end" if p.open_of(at).is_some_and(|open| p.function_at(open).is_some()) => {
                    at = p.open_of(at).unwrap_or(at);
                }
                word @ ("end" | "for" | "while" | "until" | "repeat") => return Err(word),
                word if not_operand(word) && !matches!(word, "and" | "or" | "not") => return Err(word),
                _ => {}
            }
            at -= 1;
        }
        Err("")
    }
}
