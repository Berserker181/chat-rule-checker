//! Finds code that someone may have hidden on purpose, such as a back door in a free model.

use std::cell::LazyCell;

use super::checker::{Checking, Problem};
use super::facts::{self, At, OWN};
use super::parse::{Name, Parsed, Range};
use super::timings::{self, Part};
use super::token::{Kind, Token};
use super::util::{self, add, Set};

const MANY_CODES: usize = 40;
const LONG_GAP: usize = 120;
const TALL_GAP: u32 = 80;
const LONG_TEXT: usize = 800;
const BIG_NUMBER: f64 = 1000.0;

/// Names that hold an asset number, a list of them, or "require" itself.
struct Names<'a> {
    numbers: Set<&'a str>,
    lists: Set<&'a str>,
    requires: Set<&'a str>,
}

pub(super) fn is_number_value(p: &Parsed, range: Range) -> bool {
    let mut found = false;
    for index in range.first..=range.last {
        let (kind, value) = (p.kind(index), p.value(index));
        if kind == Some(Kind::Number) {
            found = found || util::number(value).unwrap_or(0.0) >= BIG_NUMBER;
        } else if matches!(value, "tonumber" | "GetAttribute") {
            return true;
        } else if !matches!(value, "script" | "." | ":") && kind != Some(Kind::Symbol) {
            return false;
        }
    }
    found
}

impl<'a> Names<'a> {
    fn find(p: &Parsed<'a>) -> Self {
        let requires = std::iter::once("require").collect();
        let mut all = Self { numbers: Set::default(), lists: Set::default(), requires };
        for index in 1..=p.size() {
            if p.code(index) != "=" || !p.is_name(index - 1) {
                continue;
            }
            let name = p.code(index - 1);
            let Some(range) = p.first_value(index + 1, p.size()) else { continue };
            if p.single(range) == "require" {
                all.requires.insert(name);
            } else if p.code(range.first) == "{" {
                let inside = Range { first: range.first + 1, last: range.last - 1 };
                if inside.last >= inside.first && is_number_value(p, inside) {
                    all.lists.insert(name);
                }
            } else if is_number_value(p, range) {
                all.numbers.insert(name);
            }
        }
        all
    }
}

fn count(text: &str, is_match: fn(u8) -> bool) -> usize {
    let (bytes, mut at, mut count) = (text.as_bytes(), 0, 0);
    while at + 1 < bytes.len() {
        if bytes[at] == b'\\' && is_match(bytes[at + 1]) {
            count += 1;
            at += 1;
        }
        at += 1;
    }
    count
}

/// Is this text most likely code that was turned into something nobody can read?
fn is_scrambled(text: &str) -> bool {
    if text.len() < MANY_CODES * 2 {
        return false;
    }
    let codes = count(text, |byte| byte.is_ascii_digit()) + count(text, |byte| byte == b'x');
    let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || b"+/=_-\\".contains(&byte);
    codes >= MANY_CODES || text.len() >= LONG_TEXT && text.bytes().all(is_plain)
}

/// Tools that scramble code use names like IlIlIIl or _0x3fa2.
fn is_lookalike(name: &str) -> bool {
    name.len() >= 6
        && (name.bytes().all(|byte| b"Il1".contains(&byte))
            || name.strip_prefix("_0x").is_some_and(|rest| rest.bytes().all(|byte| byte.is_ascii_hexdigit())))
}

/// Is the bracket at `open` the start of a call's arguments?
fn is_called(p: &Parsed, open: At) -> bool {
    // Nothing can call what ends with "end": the next line starts something new.
    let is_name = p.is_name(open - 1) && !super::parse::not_operand(p.code(open - 1)) && p.code(open - 1) != "end";
    is_name || matches!(p.code(open - 1), ")" | "]")
}

/// "script", or another name for it.
fn is_script(p: &Parsed, index: At) -> bool {
    let is_alias = || p.assigned.get(p.name(index)).is_some_and(|value| p.single(*value) == "script");
    p.code(index) == "script" || p.is_name(index) && is_alias()
}

/// for _, script in folder:GetChildren() do: a thing in the game, and not the script that runs.
fn is_from_a_loop(p: &Parsed, index: At) -> bool {
    let name = p.name(index);
    if name.variable == 0 {
        return false;
    }
    let Some(mut at) = (1..=index).find(|at| p.name(*at) == name) else { return false };
    while p.code(at - 1) == "," {
        at -= 2;
    }
    p.code(at - 1) == "for"
}

/// Is a function such as "loadstring" just mentioned here, and neither used nor given another name?
pub(super) fn is_only_named(p: &Parsed, index: At) -> bool {
    let (name, previous, next) = (p.code(index), p.code(index - 1), p.code(index + 1));
    if next == "(" {
        // function loadstring(text), and function Actions.loadstring(text)
        return previous == "function" || p.code(p.chain_start(index) - 1) == "function";
    } else if matches!(previous, "." | ":") {
        // sandbox.loadstring = nil, but not getfenv().loadstring
        // Help.loadstring, after local Help = { loadstring = "runs a text" }
        let is_field = || {
            let holder = p.assigned.get(p.name(index - 2)).filter(|value| p.code(value.first) == "{");
            holder
                .is_some_and(|value| (value.first..value.last).any(|at| p.code(at) == name && p.text(at + 2).is_some()))
        };
        return p.is_name(index - 2) && (next == "=" || is_field());
    } else if matches!(previous, "local" | "if" | "elseif" | "not" | "==" | "~=")
        || matches!(next, "=" | ":" | "then" | "==" | "~=" | "and")
    {
        return true;
    }
    let open = p.outer_open(index);
    if p.code(open) == "(" && open > 0 {
        let asked = p.code(open - 1);
        let is_parameter = asked == "function" || p.code(p.chain_start(open - 1) - 1) == "function";
        return is_parameter || matches!(asked, "type" | "typeof" | "print" | "tostring" | "assert");
    }
    // "local loadstring, print = loadstring, print" keeps the names.
    let mut first = index;
    while p.code(first - 1) == "," && p.is_name(first - 2) {
        first -= 2;
    }
    let mut last = index;
    while p.code(last + 1) == "," && p.is_name(last + 2) {
        last += 2;
    }
    if p.code(first - 1) == "=" {
        let mut at = first - 2;
        while p.is_name(at) {
            if p.code(at) == name {
                return true;
            }
            if p.code(at - 1) != "," {
                return false;
            }
            at -= 2;
        }
        return false;
    }
    first != index && p.code(first - 1) == "local" || last != index && p.code(last + 1) == "="
}

/// "loadstring("return true")" or "pcall(loadstring, "return true")": everybody can read what it runs.
fn runs_shown_text(p: &Parsed, index: At) -> bool {
    let first = if matches!(p.code(index + 1), "(" | ",") { index + 2 } else { return false };
    let is_whole = matches!(p.code(first + 1), ")" | ",");
    let loads_more =
        |text: &str| ["require", "Http", "loadstring", "getfenv", "GetObjects"].iter().any(|word| text.contains(word));
    is_whole && p.text(first).is_some_and(|text| !text.contains('\\') && !loads_more(text))
}

/// Functions that can run or load other code.
fn is_powerful(name: &str) -> bool {
    matches!(name, "require" | "loadstring" | "getfenv" | "setfenv")
}

/// Is this the name of a text that stands in the script, such as Keys.Story after Keys.Story = "__story"?
fn names_a_text(p: &Parsed, first: At, last: At) -> bool {
    let is_name = p.is_name(last) && (first..last).all(|at| p.is_name(at) || p.code(at) == ".");
    let mut set =
        (1..=p.size()).filter(|at| p.code(*at) == "=" && p.code(at - 1) == p.code(last)).map(|at| p.text(at + 1));
    let is_plain = |text: Option<&str>| text.is_some_and(|text| !is_powerful(text) && !text.contains('\\'));
    // local word = "" ... word ..= string.char(code)
    let is_joined = || (1..=p.size()).any(|at| p.code(at) == "..=" && p.code(at - 1) == p.code(last));
    is_name && set.next().is_some_and(is_plain) && set.next().is_none() && !is_joined()
}

/// Is a name looked up in the list of all names, in a way that doesn't show which one it is?
fn looks_up(p: &Parsed, after: At) -> bool {
    match p.code(after) {
        "." => is_powerful(p.code(after + 1)),
        "[" => {
            // typeof(env[name]) only asks what is there.
            let last = p.end_of(after);
            if names_a_text(p, after + 1, last - 1) {
                return false;
            }
            let open = p.outer_open(after - 1);
            let is_asked = p.code(last + 1) == ")" && matches!(p.code(open - 1), "type" | "typeof");
            !matches!(p.code(last + 1), "=" | "==" | "~=" | "and" | "then") && !is_asked
        }
        _ => false,
    }
}

/// "getfenv()[a .. b]" picks a function without showing its name. "getfenv().print" hides nothing.
fn reads_hidden_names(p: &Parsed, index: At) -> bool {
    if p.code(index - 1) == "(" && p.code(index + 1) == ")" && p.code(index + 2) == "(" && !is_called(p, index - 1) {
        return reads_names(p, index - 1, index + 2); // (getfenv :: any)(0)
    }
    if p.code(index - 1) == "=" && p.is_name(index - 2) && !p.is_part(index - 2) && p.code(index + 1) != "(" {
        // local names = getfenv
        let name = p.name(index - 2);
        let mut uses = (index + 1..=p.size()).filter(|at| p.name(*at) == name && !p.is_part(*at));
        return uses.any(|at| p.code(at + 1) != "(" || reads_names(p, at, at + 1));
    }
    p.code(index + 1) != "(" || reads_names(p, index, index + 1)
}

/// "(getfenv() :: any).task" is "getfenv().task": what stands from `first` to `last`, with the brackets around it.
fn without_brackets(p: &Parsed, mut first: At, mut last: At) -> (At, At) {
    while p.code(first - 1) == "(" && p.code(last + 1) == ")" && !is_called(p, first - 1) {
        (first, last) = (first - 1, last + 1);
    }
    (first, last)
}

/// The same for a call: where it starts, and where its arguments do.
fn reads_names(p: &Parsed, index: At, open: At) -> bool {
    let (index, close) = without_brackets(p, index, p.end_of(open));
    if matches!(p.code(close + 1), "." | "[") {
        // "getfenv(test).expect = expect" gives another function a name, and "getfenv().x = nil" takes one away.
        let is_here = p.code(open + 1) == ")" || p.kind(open + 1) == Some(Kind::Number);
        // Everybody can read this one: getfenv().warn = function() end
        let is_shown = matches!(p.code(close + 4), "nil" | "function") && !is_powerful(p.code(close + 2));
        let sets_name = p.code(close + 1) == "." && p.code(close + 3) == "=" && !is_shown;
        return sets_name && is_here || looks_up(p, close + 1) || p.code(close + 1) == "[";
    }
    if p.code(index - 1) == "=" && p.is_name(index - 2) {
        let name = p.code(index - 2);
        if p.code(index - 3) == "." || name == "__index" {
            return false;
        }
        return (close + 1..=p.size()).any(|at| {
            if p.code(at) != name || p.is_part(at) || !p.is_name(at) {
                return false;
            }
            let is_given = matches!(p.code(at - 1), "(" | ",") && matches!(p.code(at + 1), ")" | ",");
            looks_up(p, at + 1) || is_given && !keeps_names(p, at)
        });
    }
    // for _, module in pairs(getfenv()) do module.start() end
    let is_loop = p.code(index - 2) == "pairs" && p.code(index - 3) == "in" && p.code(close + 2) == "do";
    if is_loop && p.is_name(index - 4) {
        let value = p.name(index - 4);
        let end = p.end_of(close + 2);
        return (close + 2..end).any(|at| p.name(at) == value && !p.is_part(at) && p.code(at + 1) == "(");
    }
    matches!(p.code(index - 1), "(" | ",") && !keeps_names(p, index)
}

/// "local compiled, problem = loadstring(text)" that only looks whether the text is a program, and never runs it.
fn only_compiles(p: &Parsed, index: At) -> bool {
    let mut name = index - 2;
    while p.code(name - 1) == "," && p.is_name(name - 2) {
        name -= 2;
    }
    if p.code(index - 1) != "=" || p.code(index + 1) != "(" || p.code(name - 1) != "local" {
        return false;
    }
    let (compiled, first) = (p.name(name), p.end_of(index + 1) + 1);
    let mut uses = (first..=p.size()).filter(|at| p.name(*at) == compiled && !p.is_part(*at)).peekable();
    let is_asked = |at: At| {
        matches!(p.code(at - 1), "not" | "if" | "elseif") && matches!(p.code(at + 1), "then" | "and" | "or")
            || matches!(p.code(at + 1), "==" | "~=")
    };
    compiled.variable > 0 && p.line(first) > p.line(index) && uses.peek().is_some() && uses.all(is_asked)
}

/// Is what is at `index` given to a function that only runs code with these names?
fn keeps_names(p: &Parsed, index: At) -> bool {
    let mut open = p.outer_open(index);
    if p.code(open) == "{" {
        return true;
    }
    while p.code(open) == "(" && !matches!(p.code(open - 1), "setfenv" | "setmetatable") {
        open = p.outer_open(open);
    }
    p.code(open) == "("
}

/// "setfenv(1, names)" changes what the names in this very script mean.
fn hides_names(p: &Parsed, index: At) -> bool {
    let open = without_brackets(p, index, index).1 + 1; // (setfenv :: any)(run, names)
    if p.code(open) != "(" {
        return true;
    }
    // "setfenv(1, setmetatable({}, { __index = look }))" stands there for everybody to read.
    let is_shown = p.code(open + 3) == "{" || p.code(open + 3) == "setmetatable" && p.code(open + 5) == "{";
    p.kind(open + 1) == Some(Kind::Number) && (!is_shown || gives_power(p, open))
}

/// "setfenv(1, { a = require, b = 99118822 })" has another name for a function that loads code.
fn gives_power(p: &Parsed, open: At) -> bool {
    (open + 3..p.end_of(open)).any(|at| is_powerful(p.code(at)) || p.kind(at) == Some(Kind::Number))
}

/// Is this in a line that nobody can read, as in a program squeezed onto one line?
fn is_in_a_long_line(p: &Parsed, index: At) -> bool {
    let at = p.token(index).map_or(0, |token| token.start());
    let (before, after) = p.source.as_bytes().split_at(at);
    let is_end = |byte: &u8| *byte == b'\n';
    let from_start = before.iter().rev().position(is_end).unwrap_or(before.len());
    from_start + after.iter().position(is_end).unwrap_or(after.len()) > 1000
}

/// Does "getfenv" really take a function here without showing which one, or one that loads code?
/// Everything else that `reads_hidden_names` finds is only unclear.
fn takes_hidden_function(p: &Parsed, index: At) -> bool {
    let (first, last) = without_brackets(p, index, index);
    let is_name_for = |at: At| p.code(at - 1) == "=" && p.is_name(at - 2) && !p.is_part(at - 2);
    // The places where the same name is used later on.
    let uses = |name: At, from: At| {
        let name = p.name(name);
        (from..=p.size()).filter(move |at| p.name(*at) == name && !p.is_part(*at))
    };
    let from_call = |first: At, open: At| {
        let (first, close) = without_brackets(p, first, p.end_of(open));
        takes_function(p, close + 1)
            || is_name_for(first) && uses(first - 2, close + 1).any(|at| takes_function(p, at + 1))
    };
    if p.code(last + 1) == "(" {
        return from_call(first, last + 1);
    }
    // local look = getfenv
    is_name_for(first) && uses(first - 2, last + 1).any(|at| p.code(at + 1) == "(" && from_call(at, at + 1))
}

/// The same for what stands behind the list of names: ".loadstring", "["req" .. "uire"]" or "[word](1234567)".
fn takes_function(p: &Parsed, after: At) -> bool {
    match p.code(after) {
        // getfenv().load = loadstring
        "." => looks_up(p, after) || p.code(after + 2) == "=" && is_powerful(p.code(after + 3)),
        "[" if looks_up(p, after) => {
            let last = p.end_of(after);
            let is_powerful_text =
                || p.text(after + 1).is_some_and(|text| is_powerful(text) || text.contains('\\')) && last == after + 2;
            let is_in_pieces = || (after + 1..last).any(|at| p.code(at) == ".." && p.text(at + 1).is_some());
            p.code(last + 1) == "(" || is_powerful_text() || is_in_pieces()
        }
        _ => false,
    }
}

/// Which lists of numbers a script turns into text with "string.char".
struct Decoded<'a> {
    names: Set<Name<'a>>,
    any: bool,
}

impl<'a> Decoded<'a> {
    fn find(p: &Parsed<'a>) -> Self {
        let mut all = Self { names: Set::default(), any: false };
        for index in 1..=p.size() {
            if p.code(index) != "char" || !p.is_part(index) {
                continue;
            }
            all.any = true;
            all.take(p, index + 1, p.end_of(index + 1));
            // decode(codes), where decode uses string.char
            for number in p.around(index) {
                let Some(name) = p.functions[number].name else { continue };
                for call in (1..=p.size()).filter(|at| p.code(*at) == name && p.code(at + 1) == "(") {
                    all.take(p, call + 1, p.end_of(call + 1));
                }
            }
        }
        // for _, code in codes do local letter = code - 3 ...
        for _ in 0..3 {
            for name in all.names.iter().copied().collect::<Vec<_>>() {
                all.names.extend(p.loop_table.get(name));
                all.names.extend(p.picked_from.get(name));
                if let Some(value) = p.assigned.get(name).filter(|value| p.code(value.first) != "{") {
                    all.take(p, value.first, value.last);
                }
            }
        }
        all
    }
    fn take(&mut self, p: &Parsed<'a>, first: At, last: At) {
        self.names.extend((first..=last).filter(|at| p.is_name(*at)).map(|at| p.name(at)));
    }
    /// Is this about the list with the number at `index`?
    fn has(&self, p: &Parsed, index: At) -> bool {
        let mut open = p.outer_open(index);
        while p.code(p.outer_open(open)) == "{" {
            open = p.outer_open(open);
        }
        let is_named = p.code(open) == "{" && p.code(open - 1) == "=" && p.is_name(open - 2);
        self.any && (!is_named || self.names.contains(&p.name(open - 2)))
    }
}

impl<'a> Checking<'_, 'a> {
    /// Is this what "require" would need to load something from outside the game?
    /// Is this name a thing in the game, such as a folder, and no table?
    fn is_in_the_game(&self, index: At) -> bool {
        let p = self.p;
        let mut at = index;
        // local ReplicatedStorage = game:GetService("ReplicatedStorage") ... local Combat = ReplicatedStorage.Combat
        for _ in 0..5 {
            if p.name(at).variable == 0 {
                return matches!(p.code(at), "game" | "workspace" | "script");
            }
            let Some(range) = p.assigned.get(p.name(at)) else { return false };
            if (range.first..=range.last).any(|at| matches!(p.code(at), "GetAttribute" | "Value")) {
                return false;
            }
            at = range.first;
        }
        false
    }

    fn is_asset_number(&self, names: &Names, range: Range) -> bool {
        let (p, Range { mut first, mut last }) = (self.p, range);
        while p.code(first) == "(" && p.end_of(first) == last {
            (first, last) = (first + 1, last - 1);
        }
        let mut index = first;
        while index <= last {
            let value = p.code(index);
            let is_zero = || util::number(p.value(index)) == Some(0.0);
            if p.kind(index) == Some(Kind::Number) && !is_zero() || matches!(value, "tonumber" | "GetAttribute") {
                return true;
            } else if matches!(value, "(" | "[") {
                index = p.end_of(index);
            }
            index += 1;
        }
        let name = p.code(last);
        if p.is_name(last) {
            // local Combat = ReplicatedStorage.Combat ... require(Combat.Sequence): a module, whatever else has that name.
            return names.numbers.contains(name) && !(last > first && self.is_in_the_game(first))
                || name == "Value" && self.game.is_some_and(|game| game.is_asset_number(p.code(last - 2)));
        }
        if let (")", Some(open)) = (name, p.open_of(last)) {
            if open > first && p.is_name(open - 1) {
                // require(join(parts)), where "join" ends with: return tonumber(...)
                let world = self.world();
                let found = world.candidates(&p.call_at(open - 1), OWN);
                let is_number = found.first().is_some_and(|id| world.record(*id).own & facts::NUMBER != 0);
                return found.exact && is_number;
            }
        }
        p.is_name(first) && p.code(first + 1) == "[" && names.lists.contains(p.code(first))
    }

    pub fn check_hidden(&mut self) {
        let _timer = timings::part(Part::Hidden);
        let p = self.p;
        let names = Names::find(p);
        // Roblox's own way to run a script in parallel is to copy it into Actors.
        let runs_parallel =
            p.mentions.contains("GetActor") || (1..=p.size()).any(|index| p.text(index) == Some("Actor"));
        // A module that only holds data, such as a map or a picture, can't unpack a text and run it.
        let does_something = LazyCell::new(|| {
            let is_call = |open: At| {
                p.code(open) == "(" && is_called(p, open) && !(p.is_name(open - 1) && p.code(open - 2) == "function")
            };
            let gives = |at: At| p.code(at) == "return" && p.is_name(at) && p.enclosing(at).is_none();
            // The points of a mesh, or the bytes of a picture.
            let is_data =
                ["EncodingService", "EditableMesh", "EditableImage"].iter().any(|word| p.mentions.contains(word));
            !is_data && !(1..=p.size()).any(gives) || !is_data && (1..=p.size()).any(is_call)
        });
        let mut lookalikes: Set<&str> = Set::default();
        let (mut run, mut run_start) = (0, 0);
        // Where a list of codes starts.
        let mut codes: Vec<At> = Vec::new();
        let (mut line_start, mut functions_on_line) = (1, 0);
        for index in 1..=p.size() {
            let token = *p.token(index).expect("the index is in range");
            let before = p.token(index - 1);
            let mut found = Vec::new();
            if token.kind == Kind::Name {
                self.check_name(index, &names, runs_parallel, &mut found);
                if is_lookalike(token.value) && lookalikes.insert(token.value) && lookalikes.len() == 6 {
                    found.push("scrambled-code");
                }
            } else if token.kind == Kind::Text
                && is_scrambled(token.value)
                && !is_picture(token.value)
                && *does_something
            {
                found.push("scrambled-code");
            }

            // A long list of numbers from 0 to 255 is often hidden text.
            let number = if token.kind == Kind::Number { util::number(token.value) } else { None };
            if number.is_some_and(|number| number <= 255.0 && number % 1.0 == 0.0) {
                run += 1;
                if run == 1 {
                    run_start = index;
                }
            } else if p.code(index) != "," {
                run = 0;
            }
            // Those of string.char(...) are looked at below.
            if run == MANY_CODES && p.code(p.outer_open(index) - 1) != "char" {
                add(&mut codes, run_start);
            }

            // A whole program squeezed onto one line.
            if before.is_some_and(|before| before.line != token.line) {
                (line_start, functions_on_line) = (index, 0);
            }
            functions_on_line += u32::from(p.code(index) == "function");
            if index - line_start == 2500 && functions_on_line >= 15 {
                found.push("scrambled-code");
            }

            if is_out_of_sight(p.source, &token, before) {
                found.push("off-screen-code");
            }
            for rule in found {
                self.report(Problem::new(rule, token.line));
            }
        }
        if !codes.is_empty() {
            let decoded = Decoded::find(p);
            for index in codes.into_iter().filter(|index| decoded.has(p, *index)) {
                self.report(Problem::new("scrambled-code", p.line(index)));
            }
        }
    }

    fn check_name(&self, index: At, names: &Names, runs_parallel: bool, found: &mut Vec<&'static str>) {
        let p = self.p;
        let (name, previous, next) = (p.code(index), p.code(index - 1), p.code(index + 1));
        let is_require = names.requires.contains(name);
        if is_require && next == "(" && !matches!(previous, "." | ":" | "function") {
            let range = p.arguments(index + 1).into_iter().next();
            if range.is_some_and(|range| self.is_asset_number(names, range)) {
                found.push("hidden-code");
            }
        } else if is_require && previous == "(" && next == "," {
            // pcall(require, 123)
            if p.first_value(index + 2, p.size()).is_some_and(|range| self.is_asset_number(names, range)) {
                found.push("hidden-code");
            }
        } else if name == "loadstring"
            && !is_only_named(p, index)
            && !runs_shown_text(p, index)
            && !only_compiles(p, index)
            || matches!(name, "LoadAsset" | "LoadAssetVersion" | "GetObjects" | "LoadAssetAsync")
                && previous == ":"
                && next == "("
                && p.code(index + 2) != ")"
                && p.code(p.chain_start(index) - 1) != "function"
        {
            found.push("hidden-code");
        } else if name == "getfenv" && previous != "." && !is_only_named(p, index) {
            let is_plain = || {
                let open = without_brackets(p, index, index).1 + 1;
                p.code(open) == "(" && p.code(without_brackets(p, index, p.end_of(open)).1 + 1) == "."
            };
            if takes_hidden_function(p, index) || is_in_a_long_line(p, index) && !is_plain() {
                found.push("hidden-code");
            } else if reads_hidden_names(p, index) {
                found.push("unclear-names");
            }
        } else if name == "setfenv" && previous != "." && !is_only_named(p, index) && hides_names(p, index) {
            let is_clear = p.code(index + 1) == "(" && gives_power(p, index + 1) || is_in_a_long_line(p, index);
            found.push(if is_clear { "hidden-code" } else { "unclear-names" });
        } else if name == "Clone"
            && previous == ":"
            && p.code(index - 3) != "."
            && is_script(p, index - 2)
            && !is_from_a_loop(p, index - 2)
            && !runs_parallel
        {
            found.push("self-copy");
        } else if matches!(name, "PostAsync" | "RequestAsync")
            && previous == ":"
            && p.code(p.chain_start(index) - 1) != "function"
        {
            found.push("sends-data");
        } else if name == "reverse" && next == "(" {
            let is_text = match previous {
                // ("txet"):reverse(), but not text:gsub("(%d%d%d)", "%1,"):reverse()
                ":" => {
                    let open = p.open_of(index - 2).filter(|open| *open == index - 4);
                    p.text(index - 3).is_some() && open.is_some_and(|open| !is_called(p, open))
                }
                "." => p.text(index + 2).is_some() && p.end_of(index + 1) == index + 3,
                _ => false,
            };
            if is_text {
                found.push("scrambled-code");
            }
        } else if name == "char" && previous == "." && next == "(" {
            let numbers = (index + 2..=p.end_of(index + 1)).filter(|at| p.kind(*at) == Some(Kind::Number));
            let codes: Vec<f64> = numbers.filter_map(|at| util::number(p.value(at))).collect();
            // The bytes of a picture or of a message for a network are no text.
            let letters =
                codes.iter().filter(|code| (32.0..127.0).contains(*code) || matches!(**code, 9.0 | 10.0 | 13.0));
            if codes.len() >= MANY_CODES && letters.count() * 10 >= codes.len() * 9 {
                found.push("scrambled-code");
            }
        }
    }
}

/// The first bytes of a picture, or of data that a known program made smaller. The last ones are written as Base64.
fn is_picture(text: &str) -> bool {
    let text = text.trim_start_matches(['"', '\'']);
    if ["iVBORw0KGgo", "/9j/", "KLUv/", "H4sI", "R0lGOD", "UklGR"].iter().any(|start| text.starts_with(start)) {
        return true;
    }
    ["\\137\\080\\078\\071", "\\137PNG", "\\x89PNG", "\\x89\\x50\\x4E\\x47"].iter().any(|start| text.starts_with(start))
}

/// Code pushed a long way to the right or down.
fn is_out_of_sight(source: &str, token: &Token, before: Option<&Token>) -> bool {
    let mut gap = 0;
    for byte in source.as_bytes()[..token.start()].iter().rev() {
        gap += match byte {
            b' ' => 1,
            b'\t' => 4,
            _ => break,
        };
    }
    let is_empty = |before: &Token| {
        let between = &source.as_bytes()[before.end()..token.start()];
        between.iter().all(|byte| byte.is_ascii_whitespace() || *byte == 0x0b)
    };
    // The token before may be a long text, so count from its end.
    let is_far = |before: &Token| {
        let lines = source.as_bytes()[before.end()..token.start()].iter().filter(|byte| **byte == b'\n').count();
        lines >= TALL_GAP as usize && is_empty(before)
    };
    gap >= LONG_GAP || before.is_some_and(is_far)
}
