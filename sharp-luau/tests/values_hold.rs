//! Whether what is said about values is true. Random scripts are looked at first, and then really run in the interpreter:
//! every value that turns up at a place has to be one of those that were said to be possible there, and a place where
//! no run comes to must not be run.
//!
//! `ROUNDS=100000 SEED=7 cargo test --release --test values_hold` tries more of them.

use std::collections::BTreeMap;
use std::fmt::Write as _;

#[path = "support/hold.rs"]
mod hold;

use hold::{is_in, Output, Random};
use sharp_luau::ast::{Expr, ExprKind};
use sharp_luau::parser::parse;
use sharp_luau::possible::*;
use sharp_luau::room::Counts;
use sharp_luau::vm::{Limits, Vm};

/// What the scripts can call and what nobody can know: "unknown" gives any value, and changes tables that it got before.
const OTHERS: &str = r#"
local seed, kept = ..., {}
local function random(n)
	seed = (seed * 16807) % 2147483647
	return seed % n
end
local function any()
	local which = random(9)
	if which == 0 then return nil end
	if which == 1 then return random(2) == 0 end
	if which == 2 then return "a" end
	if which == 3 then return { a = 7, b = "z" } end
	if which == 4 then return 0 / 0 end
	if which == 5 and #kept > 0 then return kept[random(#kept) + 1] end
	return random(5) - 1
end
local names = { "a", "b", 1, 2 }
local function mess()
	for _, one in kept do
		if random(3) == 0 then one[names[random(4) + 1]] = any() end
	end
end
function unknown() mess() return any(), any() end
function maybe() mess() return random(3) ~= 0 end
function keep(one, two)
	for _, value in { one or 1, two or 1 } do
		if type(value) == "table" then
			table.insert(kept, value)
			-- Whoever has a table also has the tables in it.
			for _, inner in value do
				if type(inner) == "table" then table.insert(kept, inner) end
			end
		end
	end
	mess()
	return one
end
function check(place, value)
	local text = type(value) == "number" and string.format("%.17g", value) or type(value) == "string" and value or tostring(value)
	print(place, type(value), text)
end
"#;

/// Writes a script.
struct Writer {
    random: Random,
    text: String,
    names: Vec<String>,
    functions: Vec<String>,
    count: usize,
    places: usize,
    depth: usize,
    loops: usize,
    /// How many variables the function has that is written now.
    room: usize,
    has_tables: bool,
    /// The interpreter should be able to work out some functions of this script, and what Luau's library gives.
    has_help: bool,
    /// The script has much that goes through functions: results that belong together, variables and tables that inner
    /// functions change, and functions that are handed over.
    is_hard: bool,
    /// The functions that give several results which belong together.
    loads: Vec<String>,
    /// The functions that change something, and those that call what they get.
    changers: Vec<String>,
    callers: Vec<String>,
    /// Nothing that is written now can stop with an error.
    is_calm: bool,
    /// How many of the last variables the function has that is written now, if it is one of these.
    own: Option<usize>,
}

impl Writer {
    fn name(&mut self) -> String {
        if self.names.is_empty() {
            return "(nil)".into();
        }
        if let Some(own) = self.own.map(|before| self.names.len() - before).filter(|own| *own > 0) {
            // Mostly, but sometimes it uses something from outside.
            if self.random.below(12) > 0 {
                return self.names[self.names.len() - 1 - self.random.below(own)].clone();
            }
        }
        let at = self.names.len() - 1 - self.random.below(self.names.len()).min(self.random.below(self.names.len()));
        self.names[at].clone()
    }

    fn value(&mut self, depth: usize) -> String {
        let simple = depth == 0;
        if self.is_calm {
            return match self.random.below(if simple { 7 } else { 10 }) {
                0..=2 => self.random.one(&["1", "2", "'a'", "nil", "true", "false", "5"]).into(),
                3..=5 => self.name(),
                6 => "maybe()".into(),
                7 => format!("{{ a = {} }}", self.name()),
                8 => format!("{{ {}, b = {} }}", self.name(), self.name()),
                _ => format!("({} or {})", self.name(), self.name()),
            };
        }
        if self.has_help && self.random.below(4) == 0 {
            return self.library(depth);
        }
        if self.own.is_some() {
            return self.plain(depth);
        }
        // Half of the scripts mostly hand tables around.
        if self.has_tables && self.random.below(3) > 0 {
            return match self.random.below(if simple { 5 } else { 9 }) {
                0..=3 => self.name(),
                4 => format!("{}{}", self.name(), self.random.one(&["[1]", ".a", ".b"])),
                5 | 6 => format!("{{ a = {} }}", self.value(depth - 1)),
                7 => format!("({} or {})", self.name(), self.name()),
                _ => format!("(if maybe() then {} else {})", self.name(), self.name()),
            };
        }
        match self.random.below(if simple { 12 } else { 34 }) {
            0..=2 => self.random.one(&["0", "1", "2", "3", "-1", "0.5", "10", "1e300", "-0"]).into(),
            3 => self.random.one(&["'a'", "'b'", "'1'", "'x'", "''"]).into(),
            4 => self.random.one(&["nil", "true", "false", "math.huge", "nil"]).into(),
            5..=8 => self.name(),
            9 | 10 => format!("{}{}", self.name(), self.random.one(&["[1]", ".a", ".b"])),
            11 => format!("{}[{}]", self.name(), self.random.one(&["1", "2", "'a'"])),
            12 | 13 => "unknown()".into(),
            14 | 15 => format!("{{ a = {}, b = {} }}", self.value(depth - 1), self.value(depth - 1)),
            16 => format!("{{ {}, {} }}", self.value(depth - 1), self.value(depth - 1)),
            17 => self.random.one(&["{}", "{ a = 1 }", "{ unknown() }", "{ a = { b = 2 } }"]).into(),
            18..=21 => {
                let op = self.random.one(&["+", "-", "*", "/", "//", "%", "+", "-", "^"]);
                format!("({} {op} {})", self.value(depth - 1), self.value(depth - 1))
            }
            22 | 23 => self.condition(depth - 1),
            24 | 25 => {
                let op = self.random.one(&["and", "or"]);
                format!("({} {op} {})", self.value(depth - 1), self.value(depth - 1))
            }
            26 => format!("(if {} then {} else {})", self.condition(0), self.value(depth - 1), self.value(depth - 1)),
            27 => format!("({} .. {})", self.value(depth - 1), self.value(0)),
            28 => format!("tostring({})", self.value(depth - 1)),
            29 => format!("`<{{{}}}{{{}}}`", self.value(0), self.value(0)),
            30 => format!("(- {})", self.value(0)),
            31 => format!("{}[{}]", self.name(), self.value(depth - 1)),
            _ => match self.functions.len() {
                0 => "keep(1)".into(),
                many => {
                    let name = self.functions[self.random.below(many)].clone();
                    format!("{name}({}, {})", self.value(depth - 1), self.value(0))
                }
            },
        }
    }

    /// Something that only depends on what is written there.
    fn plain(&mut self, depth: usize) -> String {
        match self.random.below(if depth == 0 { 9 } else { 20 }) {
            0..=2 => self.random.one(&["0", "1", "2", "3", "-1", "0.5", "10"]).into(),
            3 => self.random.one(&["'a'", "'b'", "'1'", "nil", "true"]).into(),
            4..=7 => self.name(),
            8 => format!("{}{}", self.name(), self.random.one(&["[1]", ".a", ".b"])),
            9..=12 => {
                let op = self.random.one(&["+", "-", "*", "/", "%", "+", "..", "^"]);
                format!("({} {op} {})", self.plain(depth - 1), self.plain(depth - 1))
            }
            13 => format!("{{ a = {}, b = {} }}", self.plain(depth - 1), self.plain(depth - 1)),
            14 => format!("{{ {}, {} }}", self.plain(depth - 1), self.plain(depth - 1)),
            15 | 16 => {
                format!("({} {} {})", self.plain(depth - 1), self.random.one(&["and", "or"]), self.plain(depth - 1))
            }
            17 => format!("({} == {})", self.plain(depth - 1), self.plain(depth - 1)),
            _ => match self.functions.len() {
                0 => "1".into(),
                many => {
                    let name = self.functions[self.random.below(many)].clone();
                    format!("{name}({}, {})", self.plain(depth - 1), self.plain(0))
                }
            },
        }
    }

    /// What Luau's library gives for something.
    fn library(&mut self, depth: usize) -> String {
        let depth = depth.saturating_sub(1);
        let (one, two) = (self.plain(depth), self.plain(0));
        match self.random.below(22) {
            0 | 1 => format!("tonumber({one})"),
            2 => format!("tostring({one})"),
            3 => format!("type({one})"),
            4 => format!("math.{}({one})", self.random.one(&["floor", "ceil", "abs", "sqrt", "round", "sign"])),
            5 => format!("math.{}({one}, {two})", self.random.one(&["max", "min", "fmod"])),
            6 => format!("string.rep('ab', {two})"),
            7 => format!("string.sub('hello', {one}, {two})"),
            8 => format!("('Word'):{}()", self.random.one(&["upper", "lower", "reverse", "len"])),
            9 => format!("string.format('%d %s', {one}, {two})"),
            10 => "#'four'".into(),
            11 => format!("#{one}"),
            12 => format!("select(2, {one}, {two})"),
            13 => format!("table.concat({{ {one}, {two} }}, ',')"),
            14 => format!("table.find({{ 1, 2, 'a' }}, {two})"),
            15 => format!("table.pack({one}, {two})"),
            16 => format!("table.clone({one})"),
            17 => format!("table.create(3, {one})"),
            18 => "table.create(2)".into(),
            19 => format!("('a b'):split({two})"),
            20 => "string.split('a,b', ',')".into(),
            _ => format!("(string.gsub('banana', 'a', {two}))"),
        }
    }

    /// A function that only works with what it gets, for the most part.
    fn pure_function(&mut self) {
        let name = format!("p{}", self.count);
        self.count += 1;
        let (one, two) = (self.new_name(), self.new_name());
        self.line(&format!("local function {name}({one}, {two})"));
        self.own = Some(self.names.len());
        self.names.extend([one, two]);
        self.functions.push(name);
        self.depth += 1;
        for _ in 0..self.random.below(4) {
            match self.random.below(6) {
                0 | 1 => {
                    let (name, value) = (self.new_name(), self.value(1));
                    self.line(&format!("local {name} = {value}"));
                    self.names.push(name);
                }
                2 => {
                    let text = format!("if {} then return {} end", self.plain(1), self.value(1));
                    self.line(&text);
                }
                3 => {
                    let text = format!("{} = {}", self.name(), self.value(1));
                    self.assign(&text);
                }
                4 => {
                    let (name, other) = (self.name(), self.name());
                    let text = format!(
                        "for i = 1, 3 do if type({name}) == 'number' then {name} += i end end\n\tif type({other}) == 'table' then {other}.a = 3 end"
                    );
                    self.assign(&text);
                }
                _ => {
                    let (name, value) = (self.new_name(), self.plain(1));
                    self.line(&format!("local {name} = {{}}\n\tfor i = 1, 3 do table.insert({name}, {value}) end"));
                    self.names.push(name);
                }
            }
        }
        let text = format!("return {}, {}", self.value(2), self.value(1));
        self.line(&text);
        self.depth -= 1;
        self.names.truncate(self.own.take().unwrap_or(0));
        self.line("end");
    }

    fn condition(&mut self, depth: usize) -> String {
        if self.own.is_some() {
            return self.plain(depth);
        }
        if self.is_calm {
            let name = self.name();
            return match self.random.below(4) {
                0 => format!("type({name}) == '{}'", self.random.one(&["number", "string", "table", "nil"])),
                1 => format!("({name} == {})", self.value(0)),
                2 => name,
                _ => "maybe()".into(),
            };
        }
        match self.random.below(12) {
            0..=3 => {
                let op = self.random.one(&["<", "<=", ">", ">=", "==", "~="]);
                format!("({} {op} {})", self.name(), self.value(0))
            }
            4 => format!("(type({}) == '{}')", self.name(), self.random.one(&["number", "string", "table", "nil"])),
            5 => format!("({} ~= nil)", self.name()),
            6 => self.name(),
            7 => format!("(not {})", self.value(depth)),
            8 => format!("({} {} {})", self.condition(0), self.random.one(&["and", "or"]), self.condition(0)),
            9 => format!("({}.{} == {})", self.name(), self.random.one(&["a", "b"]), self.value(0)),
            10 => format!("table.find({{ 1, 'a', 2 }}, {})", self.name()),
            _ => "maybe()".into(),
        }
    }

    fn line(&mut self, text: &str) {
        let _ = writeln!(self.text, "{}{text}", "\t".repeat(self.depth));
    }

    /// Asks what a variable or a field is here.
    fn check(&mut self) {
        let name = self.name();
        if name == "(nil)" {
            return;
        }
        self.places += 1;
        let place = self.places;
        if self.has_help && self.random.below(4) == 0 {
            let value = self.value(1);
            return self.line(&format!("check({place}, {value})"));
        }
        match self.random.below(3) {
            0 => {
                let field = self.random.one(if self.has_help { &["[1]", ".a", "[2]"] } else { &[".a", ".b"] });
                self.line(&format!("if type({name}) == 'table' then check({place}, {name}{field}) end"));
            }
            _ => self.line(&format!("check({place}, {name})")),
        }
    }

    fn new_name(&mut self) -> String {
        self.count += 1;
        format!("v{}", self.count)
    }

    fn block(&mut self, size: usize) {
        self.depth += 1;
        let (names, functions, loads) = (self.names.len(), self.functions.len(), self.loads.len());
        let (changers, callers) = (self.changers.len(), self.callers.len());
        for _ in 0..size {
            self.statement();
            self.check();
        }
        self.names.truncate(names);
        self.functions.truncate(functions);
        self.loads.truncate(loads);
        self.changers.truncate(changers);
        self.callers.truncate(callers);
        self.depth -= 1;
    }

    /// What a function does with several paths, of which each gives results that belong together.
    fn load(&mut self) {
        let name = format!("r{}", self.count);
        self.count += 1;
        let (one, two) = (self.new_name(), self.new_name());
        self.line(&format!("local function {name}({one}, {two})"));
        self.names.extend([one, two]);
        self.depth += 1;
        for _ in 0..1 + self.random.below(7) {
            let first = self.random.one(&["true", "false", "nil", "1", "2", "'a'"]);
            let (cond, second, third) = (self.condition(0), self.value(1), self.value(0));
            self.line(&format!("if {cond} then return {first}, {second}, {third} end"));
        }
        let last = match (self.random.below(4), self.loads.is_empty()) {
            (0, _) => String::new(),
            (1, false) => {
                let other = self.loads[self.random.below(self.loads.len())].clone();
                format!("return {other}({})", self.value(0))
            }
            _ => format!("return {}, {}", self.random.one(&["true", "false", "nil"]), self.value(1)),
        };
        self.line(&last);
        self.depth -= 1;
        self.names.truncate(self.names.len() - 2);
        self.line("end");
        self.loads.push(name);
    }

    /// Asks for such results, and then looks at one of them because of another one.
    fn use_load(&mut self) {
        let name = self.loads[self.random.below(self.loads.len())].clone();
        let (one, two) = (self.value(0), self.value(0));
        let value = match self.random.below(6) {
            0 => format!("pcall({name}, {one}, {two})"),
            1 => format!("pcall(function() return {name}({one}) end)"),
            2 => format!("assert({name}({one}, {two}))"),
            _ => format!("{name}({one}, {two})"),
        };
        let is_new = self.names.len() < 3 || self.random.below(3) > 0;
        let names: Vec<String> = (0..3).map(|_| if is_new { self.new_name() } else { self.name() }).collect();
        if is_new && self.room < 3 {
            return;
        }
        self.line(&format!("{}{} = {value}", if is_new { "local " } else { "" }, names.join(", ")));
        if is_new {
            self.room -= 3;
            self.names.extend(names.iter().cloned());
        }
        if self.random.below(4) == 0 {
            self.statement();
        }
        let (asked, shown) = (&names[self.random.below(3)], &names[self.random.below(3)]);
        let cond = match self.random.below(6) {
            0 => format!("not {asked}"),
            1 => format!("{asked} == {}", self.random.one(&["1", "'a'", "nil", "false"])),
            2 => format!("type({asked}) == '{}'", self.random.one(&["table", "number", "string"])),
            3 => format!("{asked} and maybe()"),
            _ => asked.clone(),
        };
        let place = self.places + 1;
        self.places += 3;
        self.line(&format!("if {cond} then\n\tcheck({place}, {shown})\nelse\n\tcheck({}, {shown})\nend", place + 1));
        self.line(&format!("check({}, {shown})", place + 2));
    }

    /// The body of a small function that changes what it gets, and what is around it.
    fn changes(&mut self, count: usize) {
        for _ in 0..count {
            let (name, value) = (self.name(), self.value(1));
            let field = self.random.one(&[".a", ".b", "[1]"]);
            let text = match self.random.below(12) {
                0..=2 => format!("{name} = {value}"),
                3 => format!("if {} then {name} = {value} end", self.condition(0)),
                4..=6 => format!("if type({name}) == 'table' then {name}{field} = {value} end"),
                7 => format!("if type({name}) == 'table' then {name}[{}] = {value} end", self.value(0)),
                8 => format!("if type({name}) == 'number' then {name} += 1 end"),
                9 => format!("if {} then return {value} end", self.condition(0)),
                _ => self.list_edit(),
            };
            self.assign(&text);
        }
    }

    /// Something that Luau's library does to a list.
    fn list_edit(&mut self) -> String {
        let (name, value) = (self.name(), self.value(1));
        let what = match self.random.below(8) {
            0..=2 => format!("table.insert({name}, {value})"),
            3 => format!("table.insert({name}, 1, {value})"),
            4 => format!("table.remove({name})"),
            5 => format!("table.remove({name}, 1)"),
            6 => format!("table.clear({name})"),
            _ => format!("{} = table.remove({name})", self.name()),
        };
        format!("if type({name}) == 'table' then {what} end")
    }

    /// A function that changes variables from outside and tables that it gets.
    fn changer(&mut self) {
        let name = format!("c{}", self.count);
        self.count += 1;
        let (one, two) = (self.new_name(), self.new_name());
        self.line(&format!("local function {name}({one}, {two})"));
        self.names.extend([one, two]);
        self.depth += 1;
        if self.random.below(3) == 0 {
            self.line("if maybe() then return end");
            // It calls itself, or another one.
            if self.random.below(2) == 0 {
                self.changers.push(name.clone());
                self.use_changer();
                self.changers.pop();
            } else if !self.changers.is_empty() {
                self.use_changer();
            }
        }
        let count = 1 + self.random.below(4);
        self.changes(count);
        self.depth -= 1;
        let shown = if self.random.below(2) == 0 { self.name() } else { self.names[self.names.len() - 2].clone() };
        self.look_at(&shown);
        self.depth += 1;
        if self.random.below(2) == 0 {
            let text = format!("return {}, {}", self.value(1), self.value(0));
            self.line(&text);
        }
        self.depth -= 1;
        self.names.truncate(self.names.len() - 2);
        self.line("end");
        self.changers.push(name);
    }

    fn use_changer(&mut self) {
        let function = self.changers[self.random.below(self.changers.len())].clone();
        let one = self.name();
        let two = match self.random.below(8) {
            0 | 1 => self.value(1),
            2 => one.clone(),
            3 => format!("{{ a = {one} }}"),
            _ => self.name(),
        };
        let call = format!("{function}({one}, {two})");
        let (name, other) = (self.name(), self.name());
        let text = match self.random.below(16) {
            0 => format!("{name} = {call}"),
            1 => format!("{name}, {other} = {other}, {call}"),
            2 => format!("{name} = maybe() and {call}"),
            3 => format!("{name} = {other} or {call}"),
            4 => format!("{name} = if maybe() then {call} else {other}"),
            5 => format!("{name} = {{ a = {other}, b = {call} }}"),
            6 => format!("if {call} and {other} then {name} = {} end", self.value(0)),
            7 => format!("if {name} == {call} then {other} = {} end", self.value(0)),
            8 => format!("{name} = {function}({call}, {other})"),
            9 => format!("pcall(function() {call} end)"),
            10 => format!("{name} = select(2, pcall(function() {other} = {call} return {other} end))"),
            11 => format!("pcall({function}, {one}, {two})"),
            12 => format!("for i = 1, 3 do {call} end"),
            13 => format!("if type({one}) == 'table' then {function}({one}.a, {one}) end"),
            _ => call,
        };
        self.line(&text);
        let name = if self.random.below(2) == 0 { name } else { one };
        self.look_at(&name);
    }

    /// Asks what is in this variable, and in its fields if it is a table.
    fn look_at(&mut self, name: &str) {
        let place = self.places + 1;
        self.places += 3;
        let fields = [self.random.one(&[".a", "[1]"]), self.random.one(&[".b", ".a", "[1]", "[2]"])];
        let inside = format!("check({}, {name}{}) check({}, {name}{})", place + 1, fields[0], place + 2, fields[1]);
        // Whoever gets a table can change it, so mostly nobody gets it here.
        let text = if self.random.below(6) == 0 {
            format!("check({place}, {name}) if type({name}) == 'table' then {inside} end")
        } else {
            format!("if type({name}) == 'table' then {inside} else check({place}, {name}) end")
        };
        self.line(&text);
    }

    /// A function that calls another one, which it gets.
    fn caller(&mut self) {
        let name = format!("e{}", self.count);
        self.count += 1;
        let (one, two) = (self.new_name(), self.new_name());
        self.line(&format!("local function {name}({one}, act)"));
        self.names.extend([one.clone(), two.clone()]);
        self.depth += 1;
        let first = self.random.one(&["0", "nil", "{}"]);
        self.line(&format!("local {two} = {first}"));
        let text = match self.random.below(6) {
            0 | 1 => {
                format!("if type({one}) == 'table' then for key, value in {one} do {two} = act(value, key) end end")
            }
            2 => format!("for i = 1, 3 do {two} = act({one}, i) end"),
            3 => format!("if maybe() then return {two} end\n\t{name}({one}, act)\n\t{two} = act({two}, 1)"),
            4 => format!("{two} = act({one}, {two})"),
            _ if self.callers.is_empty() => format!("act({two}, {one})"),
            _ => format!("{}({one}, act)", self.callers[self.random.below(self.callers.len())]),
        };
        self.line(&text);
        let count = self.random.below(3);
        self.changes(count);
        self.line(&format!("return {two}"));
        self.depth -= 1;
        self.names.truncate(self.names.len() - 2);
        self.line("end");
        self.callers.push(name);
    }

    fn use_caller(&mut self) {
        let function = self.callers[self.random.below(self.callers.len())].clone();
        let (name, list) = (self.name(), self.value(1));
        if self.random.below(4) == 0 && !self.changers.is_empty() {
            let act = self.changers[self.random.below(self.changers.len())].clone();
            return self.line(&format!("{name} = {function}({list}, {act})"));
        }
        let (one, two) = (self.new_name(), self.new_name());
        self.line(&format!("{name} = {function}({list}, function({one}, {two})"));
        self.names.extend([one, two]);
        let (loops, room) = (std::mem::take(&mut self.loops), std::mem::replace(&mut self.room, 20));
        self.block(1);
        self.depth += 1;
        let count = 1 + self.random.below(2);
        self.changes(count);
        let text = format!("return {}", self.value(1));
        self.line(&text);
        self.depth -= 1;
        (self.loops, self.room) = (loops, room);
        self.names.truncate(self.names.len() - 2);
        self.line("end)");
    }

    /// A function that calls itself and hands on another one, which uses the variables of the run before.
    fn round(&mut self) {
        let (name, act, one, two) = (self.new_name(), self.new_name(), self.new_name(), self.new_name());
        let (first, second) = (self.value(1), self.value(1));
        self.line(&format!(
            "local function {name}(n, act)\n\tlocal {one}, {two} = {first}, {second}\n\tlocal function {act}()"
        ));
        self.names.extend([one.clone(), two.clone()]);
        self.depth += 1;
        self.check();
        let count = 1 + self.random.below(3);
        self.changes(count);
        self.depth -= 1;
        let (place, give) = (self.places + 1, format!("function() {act}() end"));
        self.places += 4;
        let give = if self.random.below(3) == 0 { &give } else { &act };
        self.line(&format!(
            "end\n\tcheck({place}, {one})\n\tif n <= 0 then act() check({}, {one}) return end",
            place + 1
        ));
        self.line(&format!("\t{name}(n - 1, {give})\n\tcheck({}, {one})\n\tcheck({}, {two})", place + 2, place + 3));
        self.line(&format!("end\n{name}({}, function() end)", self.names.len() % 3));
        self.names.truncate(self.names.len() - 2);
    }

    /// Variables that hardly any function uses directly, so what is in them is followed for long.
    fn apart(&mut self) {
        self.line("do");
        self.depth += 1;
        self.is_calm = self.random.below(4) > 0;
        let around = std::mem::take(&mut self.names);
        let (changers, functions) = (std::mem::take(&mut self.changers), std::mem::take(&mut self.functions));
        let is_shared = self.random.below(2) == 0;
        let mut own = Vec::new();
        if is_shared {
            own.push(self.new_name());
            self.line(&format!("local {} = 1", own[0]));
            self.names = own.clone();
        }
        for _ in 0..1 + self.random.below(3) {
            self.changer();
        }
        for _ in 0..2 + self.random.below(2) {
            let name = self.new_name();
            let value = self.random.one(&["{ a = 1 }", "{ 1, 2 }", "{ a = { a = 1 } }", "{}", "'x'", "{ b = 2, 'a' }"]);
            self.line(&format!("local {name} = {value}"));
            self.names.push(name);
        }
        for _ in 0..3 + self.random.below(5) {
            match self.random.below(4) {
                0 => self.changes(1),
                1 => {
                    let name = self.name();
                    self.look_at(&name);
                }
                _ => self.use_changer(),
            }
        }
        self.is_calm = false;
        (self.names, self.changers, self.functions) = (around, changers, functions);
        self.depth -= 1;
        self.line("end");
    }

    /// Two results of a call, new tables among them, and what is written into them later.
    fn new_tables(&mut self) {
        self.count += 1;
        let [made, x, y, z] = ["make", "x", "y", "z"].map(|name| format!("{name}{}", self.count));
        let one = |random: &mut Random| {
            random.one(&["{}", "{ a = 1 }", "{ 1, 'x' }", "table.create(2, 1)", "10", "nil", "{ b = { a = 1 } }"])
        };
        let (first, second) = (one(&mut self.random), one(&mut self.random));
        self.line(&format!("local function {made}() return {first}, {second} end"));
        self.line(&format!("local {x}, {y} = {made}()"));
        for _ in 0..1 + self.random.below(3) {
            let name = if self.random.below(3) == 0 { &x } else { &y };
            let field = self.random.one(&[".a", "[1]", ".b"]);
            let value = self.random.one(&["2", "'b'", "nil", "{ a = 2 }"]);
            let text = match self.random.below(3) {
                0 => format!("if maybe() and type({name}) == 'table' then {name}{field} = {value} end"),
                1 => format!("if type({name}) == 'table' then {name}{field} = {value} end"),
                _ => format!("{x}, {y} = {made}()"),
            };
            self.line(&text);
        }
        let place = self.places + 1;
        self.places += 2;
        for (at, name) in [x, y].iter().enumerate() {
            let (field, place) = (self.random.one(&[".a", "[1]", ".b"]), place + at);
            self.line(&format!("if type({name}) == 'table' then local {z} = {name}{field} check({place}, {z}) end"));
        }
    }

    /// A few variables with a few short functions around them. Nothing else touches them, so nearly everything about them
    /// is known, and one forgotten change is enough for a wrong answer.
    fn small(&mut self) {
        self.count += 1;
        let id = self.count;
        let [t, u, x, y] = ["t", "u", "x", "y"].map(|name| format!("{name}{id}"));
        let key = |random: &mut Random| random.one(&["a", "b"]);
        let plain = |random: &mut Random| random.one(&["1", "2", "'x'", "nil", "true"]);
        self.line("do");
        self.depth += 1;
        let list = self.random.one(&["{ a = 1 }", "{ 1 }", "{ 1, 'x' }", "{}", "{ a = 1, b = 'x' }"]);
        let (first, second) = (plain(&mut self.random), plain(&mut self.random));
        self.line(&format!("local {t}, {u}, {x}, {y} = {list}, {{ b = 1 }}, {first}, {second}"));
        let mut names = Vec::new();
        for at in 0..2 + self.random.below(2) {
            let name = format!("s{id}_{at}");
            let (one, two, value) = (key(&mut self.random), key(&mut self.random), plain(&mut self.random));
            let body = match self.random.below(12) {
                0 => "return p".into(),
                1 => format!("p.{one} = {value}"),
                2 => format!("p[if maybe() then '{one}' else '{two}'] = {value}"),
                3 => format!("p[q] = {value}"),
                4 => format!("{u} = p"),
                5 => format!("{x} = {value} return {}", plain(&mut self.random)),
                6 => format!("if maybe() then {x} = {value} end return p"),
                7 => format!("return {{ {one} = p }}"),
                8 => format!("return function() p.{one} = {value} return p end"),
                9 => format!("table.insert(p, {value}) return #p"),
                10 => "return table.remove(p)".into(),
                _ => format!("p.{one} = q return p.{two}"),
            };
            self.line(&format!("local function {name}(p, q) {body} end"));
            names.push(name);
        }
        for _ in 0..4 + self.random.below(5) {
            let call = {
                let (name, table) = (self.random.below(names.len()), self.random.one(&[&t, &t, &u]).to_owned());
                let second =
                    [format!("'{}'", key(&mut self.random)), x.clone(), t.clone()][self.random.below(3)].clone();
                format!("{}({table}, {second})", names[name])
            };
            let (field, value) = (key(&mut self.random), plain(&mut self.random));
            let text = match self.random.below(16) {
                0 | 1 => call,
                2 | 3 => format!("{y} = {call}"),
                4 if self.random.below(2) == 0 => format!("{y} = {{ a = {t}.{field}, b = {call} }}"),
                4 if self.random.below(2) == 0 => format!("{x}, {y} = {y}, {call}"),
                4 => format!("{y} = {{ a = {x}, b = {call} }}"),
                5 => format!("{y} = {{ a = {call}, b = {x} }}"),
                6 => format!("{x} = {value}"),
                7 => format!("{t}.{field} = {value}"),
                8 | 9 => format!("if type({y}) == 'table' then {y}.{field} = {value} end"),
                10 => format!("if type({u}) == 'table' then {u}.{field} = {value} end"),
                11 => format!("{y} = table.remove({t})"),
                12 => format!("table.insert({t}, {value})"),
                13 => {
                    self.places += 2;
                    let places = (self.places - 1, self.places);
                    let asked = self.random.one(&["== 1", "== 'x'", "== nil"]);
                    format!(
                        "local is = {x} {asked} {call} if is then check({}, {x}) else check({}, {x}) end",
                        places.0, places.1
                    )
                }
                14 => format!("if type({y}) == 'function' then {y}() end"),
                _ => format!("pcall(function() {call} end)"),
            };
            self.line(&text);
            for shown in [&x, &t, &y] {
                self.look_at(shown);
            }
        }
        self.depth -= 1;
        self.line("end");
    }

    /// A class, objects of it, and functions that change them, keep them or give them back.
    fn objects(&mut self) {
        self.count += 1;
        let id = self.count;
        let [class, o, u, x, y] = ["C", "o", "u", "x", "y"].map(|name| format!("{name}{id}"));
        let key = |random: &mut Random| random.one(&["a", "b", "c"]);
        let plain = |random: &mut Random| random.one(&["1", "2", "'x'", "nil", "true", "{ a = 1 }", "{}"]);
        self.line("do");
        self.depth += 1;
        self.line(&format!("local {class} = {{}}\n\t{class}.__index = {class}\n\tlocal {u}, {x} = nil, 1"));
        let (first, second) = (plain(&mut self.random), plain(&mut self.random));
        let text = match self.random.below(4) {
            0 => format!("function {class}.new(p) return setmetatable({{ a = p, b = {first} }}, {class}) end"),
            1 => format!("function {class}.new(p) local self = setmetatable({{}}, {class}) self.a = p self.b = {first} return self end"),
            2 => format!("function {class}.new(p) local self = {{ a = {first} }} self.b = {second} setmetatable(self, {class}) return self end"),
            _ => format!("function {class}.new(p) local new = setmetatable({{ a = {first}, c = p }}, {class}) {u} = maybe() and new return new end"),
        };
        self.line(&text);
        // Those that always give a table can be called one after another.
        let (mut methods, mut chained): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
        for at in 0..3 + self.random.below(3) {
            let name = format!("m{at}");
            let (one, two, value) = (key(&mut self.random), key(&mut self.random), plain(&mut self.random));
            let before =
                if chained.is_empty() { "m9".into() } else { chained[self.random.below(chained.len())].clone() };
            let (body, is_chained) = match self.random.below(20) {
                0 | 1 => (format!("self.{one} = {value} return self"), true),
                2 => (format!("self.{one} = p return self"), true),
                3 => (format!("if maybe() then self.{one} = {value} end return self"), true),
                4 => (format!("if maybe() then return end self.{one} = p return self"), false),
                5 => (format!("return self.{one}"), false),
                6 => (format!("self.{one} = {value}"), false),
                7 => (format!("if type(p) == 'table' then p.{one} = {value} end return p"), false),
                8 => (format!("self.{one} = p {u} = self return self"), true),
                9 => (format!("if type({u}) == 'table' then {u}.{one} = {value} end return self"), true),
                10 => (format!("return {{ a = self, {one} = p }}"), false),
                11 => (format!("return function() self.{one} = {value} return self end"), false),
                12 => (format!("return if maybe() then self else {class}.new({value})"), true),
                13 => (format!("local other = {class}.new({value}) other.{one} = self.{two} return other"), true),
                14 if before != "m9" => (format!("self:{before}({value}) return self"), true),
                15 | 16 if before != "m9" => (format!("return self:{before}({value})"), true),
                17 if before != "m9" => (format!("local it = self:{before}(p) it.{one} = {value} return it"), true),
                18 => (format!("return self, self.{one}"), true),
                _ => (format!("self.{one} = self.{two} return self"), true),
            };
            self.line(&format!("function {class}:{name}(p) {body} end"));
            if is_chained {
                chained.push(name.clone());
            }
            methods.push(name);
        }
        let (field, value) = (key(&mut self.random), plain(&mut self.random));
        let text = match self.random.below(6) {
            0 => format!("local function f{id}(p, q) return p end"),
            1 => format!("local function f{id}(p, q) p.{field} = {value} return p end"),
            2 => format!("local function f{id}(p, q) if maybe() then return q end return p end"),
            3 => format!("local function f{id}(p, q) {x} = q return p end"),
            4 => format!("local function f{id}(p, q) p.{field} = q return p, q end"),
            _ => format!("local function f{id}(p, q) return if type(q) == 'table' then q else p end"),
        };
        self.line(&text);
        let made = format!("{class}.new({})", plain(&mut self.random));
        self.line(&format!("local {o}, {y} = {made}, nil"));
        for _ in 0..4 + self.random.below(5) {
            let given = |random: &mut Random| {
                let value = plain(random).to_owned();
                [value.clone(), value, x.clone(), o.clone()][random.below(4)].clone()
            };
            let mut from = match self.random.below(4) {
                0 => format!("{class}.new({})", given(&mut self.random)),
                1 => format!("f{id}({o}, {})", given(&mut self.random)),
                _ => o.clone(),
            };
            for _ in 0..self.random.below(3) {
                if !chained.is_empty() && !from.starts_with('f') {
                    let name = &chained[self.random.below(chained.len())];
                    from = format!("{from}:{name}({})", given(&mut self.random));
                }
            }
            let last = &methods[self.random.below(methods.len())];
            if !from.starts_with('f') && (from == o || self.random.below(3) == 0) {
                from = format!("{from}:{last}({})", given(&mut self.random));
            }
            let is_statement = from.ends_with(')');
            let (field, value) = (key(&mut self.random), plain(&mut self.random));
            let text = match self.random.below(16) {
                0..=2 if is_statement => from,
                3..=6 => format!("{y} = {from}"),
                7 => format!("{x} = {from}"),
                8 => format!("{x}, {y} = {from}"),
                9 => format!("{y} = {{ a = {from}, b = {o} }}"),
                10 => format!("{o}.{field} = {value}"),
                11 | 12 => format!("if type({y}) == 'table' then {y}.{field} = {value} end"),
                13 => format!("if type({u}) == 'table' then {u}.{field} = {value} end"),
                14 => format!("if type({y}) == 'function' then {y}() end"),
                _ => format!("if maybe() then {y} = {from} end"),
            };
            self.line(&text);
            for shown in [&x, &o, &y] {
                self.look_at(shown);
            }
        }
        self.depth -= 1;
        self.line("end");
    }

    /// A function that makes another one, which keeps the values of what is around it.
    fn maker(&mut self) {
        let (name, made, one, two) = (self.new_name(), self.new_name(), self.new_name(), self.new_name());
        self.line(&format!("local function {name}({one})"));
        self.names.push(one.clone());
        self.depth += 1;
        let text = format!("if {} then return function() return {one} end end", self.condition(0));
        self.line(&text);
        let value = self.value(1);
        self.line(&format!("local {two} = {value}\n\treturn function(x)"));
        self.names.push(two.clone());
        let shown = self.name();
        [&one, &two, &shown].iter().for_each(|name| self.look_at(name));
        let text = format!("return {}, {}", self.value(1), self.value(0));
        self.line(&format!("{text}\n\tend"));
        self.depth -= 1;
        self.names.truncate(self.names.len() - 2);
        let (first, second, place) = (self.value(1), self.value(0), self.places + 1);
        self.places += 3;
        self.line(&format!("end\nlocal {made} = {name}({first})\ncheck({place}, {made}({second}))"));
        self.line(&format!("check({}, {name}({second})({first}))\ncheck({}, {made}(1))", place + 1, place + 2));
    }

    /// A condition that is asked before something changes.
    fn remembered(&mut self) {
        let (cond, name, value) = (self.condition(0), self.name(), self.value(0));
        self.line(&format!("local is = {cond}"));
        if self.changers.is_empty() || self.random.below(2) == 0 {
            self.assign(&format!("{name} = {value}"));
        } else {
            self.use_changer();
        }
        self.line("if is then");
        self.block(1);
        self.line("end");
    }

    fn harder(&mut self) {
        match self.random.below(20) {
            0 => self.load(),
            1 | 2 if !self.loads.is_empty() => self.use_load(),
            3 | 4 => self.changer(),
            5..=8 if !self.changers.is_empty() => self.use_changer(),
            9 => self.caller(),
            10 | 11 if !self.callers.is_empty() => self.use_caller(),
            12 if self.random.below(2) == 0 => self.round(),
            12 => self.remembered(),
            13 if self.room > 0 => {
                self.room -= 1;
                let (name, value) = (self.new_name(), self.value(1));
                let second = self.random.one(&["1", "'a'", "nil", "{}"]);
                self.line(&format!("local {name} = {{ {value}, {second} }}"));
                self.names.push(name);
            }
            14 => self.maker(),
            15..=17 => self.apart(),
            _ => {
                let text = self.list_edit();
                self.assign(&text);
            }
        }
    }

    fn statement(&mut self) {
        if self.is_hard && self.random.below(3) == 0 {
            return self.harder();
        }
        if self.has_help && self.random.below(5) == 0 {
            if self.functions.is_empty() || self.random.below(3) == 0 {
                return self.pure_function();
            }
            if self.room > 1 {
                self.room -= 2;
                let function = self.functions[self.random.below(self.functions.len())].clone();
                let (one, two) = (self.new_name(), self.new_name());
                let text = format!("local {one}, {two} = {function}({}, {})", self.plain(1), self.plain(0));
                self.line(&text);
                return self.names.extend([one, two]);
            }
        }
        if self.has_help && self.random.below(20) == 0 {
            return self.new_tables();
        }
        if self.has_help && self.random.below(6) == 0 {
            let (name, other) = (self.name(), self.value(1));
            let text = match self.random.below(4) {
                0 | 1 => format!("if type({name}) == 'table' then table.insert({name}, {other}) end"),
                2 => format!("if type({name}) == 'table' then table.clear({name}) end"),
                _ => format!("if type({name}) == 'table' then {name}[1] = {other} end"),
            };
            return self.assign(&text);
        }
        let mut choice = self.random.below(if self.depth > 4 { 14 } else { 30 });
        if self.has_tables && self.random.below(3) == 0 {
            choice = 6 + self.random.below(5);
        }
        match choice {
            0..=4 if self.room > 0 => {
                self.room -= 1;
                let (name, value) = (self.new_name(), self.value(2));
                self.line(&format!("local {name} = {value}"));
                self.names.push(name);
            }
            5 if self.room > 1 => {
                self.room -= 2;
                let (one, two, value) = (self.new_name(), self.new_name(), self.value(2));
                self.line(&format!("local {one}, {two} = {value}"));
                self.names.extend([one, two]);
            }
            6..=8 => {
                let text = format!("{} = {}", self.name(), self.value(2));
                self.assign(&text);
            }
            9 | 10 => {
                let (name, field) = (self.name(), self.random.one(&["a", "b", "b.a"]));
                let text = format!("if type({name}) == 'table' then {name}.{field} = {} end", self.value(2));
                self.assign(&text);
            }
            11 => {
                let name = self.name();
                let text = format!("if type({name}) == 'table' then {name}[{}] = {} end", self.value(1), self.value(1));
                self.assign(&text);
            }
            12 => {
                let (name, op) = (self.name(), self.random.one(&["+=", "-=", "*="]));
                let text = format!("if type({name}) == 'number' then {name} {op} {} end", self.value(0));
                self.assign(&text);
            }
            13 => {
                let text = format!("{}, {} = {}, {}", self.name(), self.name(), self.value(1), self.value(1));
                self.assign(&text);
            }
            14..=17 => {
                let cond = self.condition(1);
                self.line(&format!("if {cond} then"));
                let size = 1 + self.random.below(3);
                self.block(size);
                if self.random.below(2) == 0 {
                    self.line("else");
                    self.block(size);
                }
                self.line("end");
            }
            18 | 19 => {
                let cond = if self.random.below(2) == 0 { "maybe()".into() } else { self.condition(1) };
                self.line(&format!("while {cond} do"));
                self.in_loop();
                self.line("end");
            }
            20 => {
                self.line("repeat");
                self.in_loop();
                self.line("until maybe()");
            }
            21 | 22 => {
                let name = self.new_name();
                let range = match self.random.below(3) {
                    0 => "1, 3".into(),
                    1 => "3, 1, -1".into(),
                    _ => format!("1, {}", self.value(0)),
                };
                self.line(&format!("for {name} = {range} do"));
                self.names.push(name);
                self.in_loop();
                self.names.pop();
                self.line("end");
            }
            23 => {
                let (key, name, list) = (self.new_name(), self.new_name(), self.name());
                let list = if self.random.below(2) == 0 { format!("pairs({list})") } else { list };
                self.line(&format!("for {key}, {name} in {list} do"));
                self.names.extend([key, name]);
                self.in_loop();
                self.names.truncate(self.names.len() - 2);
                self.line("end");
            }
            24 | 25 => {
                let name = format!("f{}", self.count);
                self.count += 1;
                let (one, two) = (self.new_name(), self.new_name());
                self.line(&format!("local function {name}({one}, {two})"));
                // The function can use what is around it, and call itself.
                self.functions.push(name);
                self.names.extend([one, two]);
                let (loops, room) = (std::mem::take(&mut self.loops), std::mem::replace(&mut self.room, 20));
                let size = 1 + self.random.below(3);
                self.depth += 1;
                self.line("if maybe() then return end");
                self.depth -= 1;
                self.block(size);
                self.depth += 1;
                match self.random.below(4) {
                    0 => {}
                    1 => {
                        let text = format!("return {}, {}", self.value(1), self.value(1));
                        self.line(&text);
                    }
                    2 => self.line("local made = { a = 1 }\n\treturn made"),
                    _ => {
                        let text = format!("return {}", self.value(2));
                        self.line(&text);
                    }
                }
                self.depth -= 1;
                self.names.truncate(self.names.len() - 2);
                (self.loops, self.room) = (loops, room);
                self.line("end");
            }
            26 => {
                let text = format!("keep({}, {})", self.name(), self.name());
                self.line(&text);
            }
            27 if !self.functions.is_empty() => {
                let at = self.random.below(self.functions.len());
                let name = self.functions[at].clone();
                let text = format!("{name}({}, {})", self.value(1), self.value(1));
                self.line(&text);
            }
            28 if self.loops > 0 => self.line("if maybe() then break end"),
            29 if self.loops > 0 => self.line("if maybe() then continue end"),
            _ => self.line("unknown()"),
        }
    }

    fn assign(&mut self, text: &str) {
        if !text.contains("nil =") && !text.contains("nil,") || !self.names.is_empty() {
            self.line(text);
        }
    }

    fn in_loop(&mut self) {
        self.loops += 1;
        let size = 1 + self.random.below(3);
        self.block(size);
        self.loops -= 1;
    }
}

fn script(seed: u64, kind: Kind) -> String {
    let random = Random((seed + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let mut writer = Writer {
        random,
        text: String::new(),
        names: Vec::new(),
        functions: Vec::new(),
        count: 0,
        places: 0,
        depth: 0,
        loops: 0,
        room: 60,
        has_tables: seed.is_multiple_of(2),
        has_help: kind == Kind::Interpreter,
        is_hard: kind == Kind::Hard,
        loads: Vec::new(),
        changers: Vec::new(),
        callers: Vec::new(),
        is_calm: false,
        own: None,
    };
    // Before anything can stop the script.
    if kind == Kind::Objects {
        (0..3).for_each(|_| writer.objects());
        return writer.text;
    }
    if writer.is_hard && writer.random.below(2) == 0 {
        (0..3).for_each(|_| writer.apart());
    } else if writer.is_hard {
        (0..4).for_each(|_| writer.small());
    }
    for name in ["v0", "w0"] {
        let value = writer.value(1);
        writer.line(&format!("local {name} = {value}"));
        writer.names.push(name.into());
    }
    for _ in 0..12 {
        writer.statement();
        writer.check();
    }
    writer.text
}

/// The lines that a run prints: place, type and value.
fn run(source: &str, seed: u32) -> String {
    let limits = Limits { steps: 40_000, memory: 16 << 20, ..Limits::default() };
    let mut vm = Vm::with_limits(limits);
    let output = Output::default();
    vm.set_output(output.clone());
    let others = vm.load(OTHERS.as_bytes(), "others").expect("the others");
    vm.call(others, &[sharp_luau::value::Value::Number(seed.into())]).expect("the others run");
    let script = vm.load(source.as_bytes(), "script").unwrap_or_else(|errors| panic!("{source}\n{errors:?}"));
    // Most of them end with an error at some point. What came before that counts.
    let _ = vm.call(script, &[]);
    vm.flush();
    let bytes = output.0.borrow().clone();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// How many values turned up, and at how many of these places something was known.
fn try_one(source: &str, seed: u64) -> Result<(usize, usize, Counts), String> {
    let parsed = parse(source.as_bytes());
    if !parsed.errors.is_empty() {
        return Ok((0, 0, Counts::default()));
    }
    let flow = parsed.flow();
    let mut asked: BTreeMap<usize, &Expr> = BTreeMap::new();
    parsed.ast.main.body.each_expr(&mut |expr| {
        let ExprKind::Call(call) = &expr.kind else { return };
        if let (ExprKind::Global(name), Some(ExprKind::Number(place))) =
            (&call.func.kind, call.args.first().map(|arg| &arg.kind))
        {
            if &**name == "check" {
                asked.insert(*place as usize, &call.args[1]);
            }
        }
    });
    // A call that always fails gives nothing that could be checked.
    let fails = |expr: &Expr| {
        flow.failures().iter().any(|(span, _)| expr.span.start <= span.start && span.end <= expr.span.end)
    };
    let (mut count, mut known) = (0, 0);
    for run_seed in [1, 7919] {
        for line in run(source, run_seed + seed as u32).lines() {
            let mut parts = line.splitn(3, ['\t', ' ']);
            let (Some(place), Some(kind), Some(text)) = (parts.next(), parts.next(), parts.next()) else { continue };
            let Ok(place) = place.parse::<usize>() else { continue };
            let expr = asked[&place];
            let value = flow.value(expr).unwrap_or(&Value::ALL);
            let is_right = flow.paths.is_reached(expr.span.start) && is_in(kind, text, value);
            count += 1;
            known += usize::from(!value.is_any());
            if fails(expr) && matches!(expr.kind, ExprKind::Call(_)) {
                return Err(format!("check({place}) was reached, but the call in it should always fail"));
            }
            if !is_right {
                let is_reached = flow.paths.is_reached(expr.span.start);
                let said = if is_reached { value.describe() } else { "a place where no run comes to".into() };
                return Err(format!("at check({place}) there was {kind} {text}, but it should be {said}"));
            }
        }
    }
    Ok((count, known, flow.counts()))
}

/// The same mistake in a shorter script: leaves out lines as long as it is still there.
fn shorten(mut source: String, seed: u64) -> String {
    for size in [16, 8, 4, 3, 2, 1, 4, 3, 2, 1] {
        let mut at = 0;
        while at < source.lines().count() {
            let lines = source.lines().enumerate().filter(|(line, _)| !(at..at + size).contains(line));
            let shorter: String = lines.map(|(_, line)| format!("{line}\n")).collect();
            if parse(shorter.as_bytes()).errors.is_empty() && try_one(&shorter, seed).is_err() {
                source = shorter;
            } else {
                at += 1;
            }
        }
    }
    source
}

#[test]
fn whatever_is_said_about_a_value_holds() {
    values_hold(Kind::Plain);
}

/// The same for scripts in which the interpreter can work out much.
#[test]
fn whatever_the_interpreter_works_out_holds() {
    values_hold(Kind::Interpreter);
}

/// The same for scripts in which much goes through functions.
#[test]
fn whatever_goes_through_functions_holds() {
    values_hold(Kind::Hard);
}

/// The same for scripts with objects, whose methods can give them back.
#[test]
fn whatever_objects_have_holds() {
    values_hold(Kind::Objects);
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Plain,
    Interpreter,
    Hard,
    Objects,
}

fn values_hold(kind: Kind) {
    let number = |name: &str, or: u64| std::env::var(name).ok().and_then(|text| text.parse().ok()).unwrap_or(or);
    let (rounds, seed) = (number("ROUNDS", 1_500), number("SEED", 1));
    let (mut count, mut known, mut counts) = (0, 0, Counts::default());
    for seed in seed..seed + rounds {
        let source = script(seed, kind);
        let errors = parse(source.as_bytes()).errors;
        assert!(errors.is_empty(), "{source}\n{errors:?}");
        let (more, more_known, done) = try_one(&source, seed).unwrap_or_else(|_| {
            let short = shorten(source, seed);
            panic!("SEED={seed}: {}\n{short}", try_one(&short, seed).expect_err("it is still wrong"))
        });
        (count, known) = (count + more, known + more_known);
        counts.add(&done);
    }
    println!("{count} values in {rounds} scripts, something was known about {known} of them. {counts:?}");
    if kind == Kind::Interpreter {
        let enough = 2 * rounds;
        assert!(counts.known > enough && counts.failed > enough / 10, "the interpreter did too little: {counts:?}");
    }
    assert!(known * 4 > count, "only {known} of {count} values were known, so this test proves too little");
}
