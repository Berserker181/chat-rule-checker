//! Whether a script really does the same after it was written in a simpler way. Random scripts are full of places for each
//! kind, and of places that only look like one. Each script runs as it was and with each new text, with values such as
//! nil, "not a number", minus zero and tables whose metatables say what they are asked. What comes back, what happens in
//! which order, and the words of errors have to be equal.
//!
//! `ROUNDS=100000 SEED=7 cargo test --release --test simpler_hold` tries more of them. With `PAIRS=FOLDER` the scripts are
//! written down as well, so that official Luau can run them too: `node tests/run.mjs agreement` does that.

use std::collections::BTreeMap;
use std::fmt::Write as _;

#[path = "support/hold.rs"]
#[allow(dead_code)]
mod hold;

use hold::{Output, Random};
use sharp_luau::parser::parse;
use sharp_luau::simpler::{check, find, Kind, Simpler};
use sharp_luau::vm::{Limits, Vm};

/// Stands in front of every script.
const START: &str = include_str!("support/simpler.luau");

struct Writer {
    random: Random,
    text: String,
    depth: usize,
    names: Vec<String>,
    count: usize,
    loops: usize,
}

impl Writer {
    fn new(seed: u64) -> Self {
        let mut random = Random(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        (0..4).for_each(|_| _ = random.below(2));
        let names = ["p", "q", "r"].map(String::from).to_vec();
        Self { random, text: String::new(), depth: 1, names, count: 0, loops: 0 }
    }

    fn is(&mut self, one_in: usize) -> bool {
        self.random.below(one_in) == 0
    }

    fn name(&mut self) -> String {
        let at = self.random.below(self.names.len());
        self.names[at].clone()
    }

    /// Between two words. Now and then with a comment or on a new line, which makes a difference for a new text.
    fn gap(&mut self) -> &'static str {
        match self.random.below(60) {
            0 => " --[[ why ]] ",
            1 => "\n",
            2 => " -- why\n",
            3 => "  ",
            _ => " ",
        }
    }

    fn atom(&mut self) -> String {
        match self.random.below(9) {
            0 => self
                .random
                .one(&["nil", "true", "false", "0", "-0", "1", "0/0", "'a'", "'1'", "''", "math.huge"])
                .into(),
            1 => format!("see({})", self.name()),
            2 => format!("two({})", self.name()),
            3 => format!("{}.a", self.name()),
            _ => self.name(),
        }
    }

    /// Something that is compared.
    fn compared(&mut self, deep: usize) -> String {
        let (a, b) = (self.operand(deep), self.operand(deep));
        let op = self.random.one(&["==", "==", "~=", "~=", "<", "<=", ">", ">="]);
        let (before, after) = (self.gap(), self.gap());
        format!("{a}{before}{op}{after}{b}")
    }

    fn operand(&mut self, deep: usize) -> String {
        match self.random.below(8) {
            0 if deep > 0 => format!("({})", self.value(deep - 1)),
            1 => format!("{} .. ''", self.name()),
            2 => format!("#{}", self.name()),
            3 => format!("{} + 1", self.name()),
            _ => self.atom(),
        }
    }

    /// Mostly true or false, but not always.
    fn asked(&mut self, deep: usize) -> String {
        if deep == 0 {
            return if self.is(3) { self.atom() } else { self.compared(0) };
        }
        let deep = deep - 1;
        match self.random.below(14) {
            // Without parentheses, it goes on as far as it can.
            13 => {
                let (first, op) = (self.atom(), self.random.one(&["and", "or"]));
                let (cond, both) = (self.name(), self.asked(deep));
                format!("{first} {op} if {cond} then {both} else {both}")
            }
            0 | 1 => self.compared(deep),
            2 | 3 => {
                let (value, gap) = (self.asked(deep), self.gap());
                let op = self.random.one(&["==", "~="]);
                let with = self.random.one(&["true", "false"]);
                let value = if self.is(3) { value } else { format!("({value})") };
                if self.is(4) {
                    format!("{with}{gap}{op} {value}")
                } else {
                    format!("{value}{gap}{op} {with}")
                }
            }
            4 | 5 => {
                let (value, gap) = (self.compared(deep), self.gap());
                let double = self.is(8);
                if double {
                    format!("not{gap}(({value}))")
                } else {
                    format!("not{gap}({value})")
                }
            }
            6 => format!("not not {}", self.atom()),
            7 => format!("not not ({})", self.asked(deep)),
            8 => format!("not {}", self.atom()),
            9 | 10 => {
                let (a, b) = (self.asked(deep), self.asked(deep));
                let op = self.random.one(&["and", "or"]);
                let (before, after) = (self.gap(), self.gap());
                format!("{a}{before}{op}{after}{b}")
            }
            11 => format!("({})", self.asked(deep)),
            _ => {
                let value = self.asked(deep);
                format!("yes({value})")
            }
        }
    }

    fn value(&mut self, deep: usize) -> String {
        if deep == 0 {
            return self.atom();
        }
        let less = deep - 1;
        match self.random.below(12) {
            0 | 1 => self.asked(less),
            2 | 3 => {
                let name =
                    self.random.one(&["tostring", "tostring", "tonumber", "math.floor", "math.abs", "math.ceil"]);
                let value = self.value(less);
                let gap = if self.is(20) { " --[[ why ]] " } else { "" };
                let inner = if self.is(5) { "tostring" } else { name };
                format!("{name}({gap}{inner}({value}))")
            }
            4 => {
                let (value, op) = (self.value(less), self.random.one(&["and", "or"]));
                let gap = self.gap();
                if self.is(2) {
                    format!("({value}){gap}{op} ({value})")
                } else {
                    let name = self.name();
                    format!("{name}{gap}{op} {name}")
                }
            }
            5 | 6 => {
                let (cond, yes) = (self.asked(less), self.value(less));
                let no = if self.is(3) { self.value(less) } else { yes.clone() };
                let (before, after) = (self.gap(), self.gap());
                format!("if {cond} then{before}{yes}{after}else {no}")
            }
            7 => format!("({})", self.value(less)),
            8 => format!("see({})", self.value(less)),
            9 => format!("({}) .. ({})", self.value(less), self.value(less)),
            10 => format!("tostring({} .. '')", self.name()),
            _ => self.atom(),
        }
    }

    fn line(&mut self, text: &str) {
        let can_end = ["local v", "local b", "print(", "end"].iter().any(|start| text.starts_with(start));
        let end = match self.random.below(40) {
            0 if can_end => ";",
            1 => " -- so",
            _ => "",
        };
        let _ = writeln!(self.text, "{}{text}{end}", "\t".repeat(self.depth));
    }

    fn block(&mut self, deep: usize, most: usize) {
        let known = self.names.len();
        self.depth += 1;
        for _ in 0..self.random.below(most) + 1 {
            self.stat(deep);
        }
        self.depth -= 1;
        self.names.truncate(known);
    }

    fn leaves(&mut self) {
        let text = match self.random.below(5) {
            0 if self.loops > 0 => "break".into(),
            1 if self.loops > 0 => "continue".into(),
            2 => "return".into(),
            _ => format!("return {}", self.value(2)),
        };
        // Nothing can stand behind it in the same block.
        self.line(&format!("do {text} end"));
    }

    fn stat(&mut self, deep: usize) {
        if deep == 0 {
            return self.small();
        }
        let less = deep - 1;
        match self.random.below(16) {
            0..=2 => {
                let (first, second) = (self.asked(2), self.asked(2));
                let gap = self.gap();
                self.line(&format!("if {first} then{gap}"));
                self.depth += 1;
                if self.is(12) {
                    self.small();
                }
                self.line(&format!("if {second} then"));
                self.block(less, 2);
                let has_else = self.is(10);
                if has_else {
                    self.line("else");
                    self.block(0, 1);
                }
                self.line("end");
                self.depth -= 1;
                if self.is(10) {
                    self.line("else");
                    self.block(0, 1);
                }
                self.line("end");
            }
            3 => {
                let (first, second, name) = (self.asked(1), self.asked(1), self.name());
                self.line(&format!("if {first} then if {second} then {name} = see({name}) end end"));
            }
            4 | 5 => {
                // Often one that does nothing else, or the condition has to stay.
                let cond = |this: &mut Self| if this.is(2) { this.name() } else { this.asked(1) };
                let first = cond(self);
                self.line(&format!("if {first} then"));
                let from = self.text.len();
                self.block(less, 2);
                let same = self.text[from..].to_owned();
                if self.is(2) {
                    let other = cond(self);
                    self.line(&format!("elseif {other} then"));
                    self.text += &same;
                }
                self.line("else");
                if self.is(4) {
                    self.block(0, 1);
                }
                self.text += &same;
                self.line("end");
            }
            6 | 7 => self.answer(),
            8 => {
                self.count += 1;
                self.line(&format!("for i{} = 1, 2 do", self.count));
                self.names.push(format!("i{}", self.count));
                self.loops += 1;
                self.block(less, 3);
                self.loops -= 1;
                self.names.pop();
                self.line("end");
            }
            9 => {
                let cond = self.asked(2);
                self.line(&format!("if {cond} then"));
                self.block(less, 2);
                self.line("end");
            }
            10 => self.leaves(),
            11 => {
                let cond = self.asked(2);
                let name = self.name();
                self.count += 1;
                let turns = format!("n{}", self.count);
                self.line(&format!("local {turns} = 0"));
                self.line(&format!("while {turns} < 3 and ({cond}) do {turns} += 1 {name} = see({turns}) end"));
            }
            _ => self.small(),
        }
    }

    /// A function that gives back whether something is so.
    fn answer(&mut self) {
        self.count += 1;
        let name = format!("f{}", self.count);
        let (cond, more) = (self.asked(2), self.name());
        let first = self.random.one(&["true", "false"]);
        let last = match (self.random.below(12), first) {
            (0, _) => first,
            (1, _) => "nil",
            (_, "true") => "false",
            _ => "true",
        };
        self.line(&format!("local function {name}({more})"));
        self.depth += 1;
        if self.is(3) {
            self.line(&format!("if {cond} then return {first} else return {last} end"));
        } else {
            let gap = self.gap();
            self.line(&format!("if {cond} then{gap}return {first} end"));
            if self.is(15) {
                self.small();
            }
            self.line(&format!("return {last}"));
        }
        self.depth -= 1;
        self.line("end");
        let given = self.atom();
        self.line(&format!("print(show({name}({given})))"));
    }

    fn small(&mut self) {
        match self.random.below(9) {
            0..=2 => {
                self.count += 1;
                let (name, value) = (format!("v{}", self.count), self.value(3));
                self.line(&format!("local {name} = {value}"));
                self.names.push(name);
            }
            3 => {
                // Known to be true or false, and later maybe something else.
                self.count += 1;
                let (name, value) = (format!("b{}", self.count), self.compared(1));
                self.line(&format!("local {name} = {value}"));
                self.names.push(name);
            }
            4 => {
                let (name, value) = (self.name(), self.value(2));
                self.line(&format!("{name} = {value}"));
            }
            5 => {
                let (one, two) = (self.value(3), self.value(2));
                self.line(&format!("print(show({one}, {two}))"));
            }
            6 => {
                let list = format!("{{ {}, {} }}", self.value(2), self.value(2));
                self.line(&format!("print(show(table.unpack({list})))"));
            }
            _ => {
                let value = self.value(3);
                self.line(&format!("print(show({value}))"));
            }
        }
    }

    fn script(mut self) -> String {
        // Somebody can put another function in the place of one that is known.
        if self.is(25) {
            self.text += "local tostring = function(x) return see(x) end\n";
        }
        let is_replaced = self.is(15);
        if is_replaced {
            self.text += "tostring = function(x) return see(x) end\n";
        }
        self.text += "local function work(p, q, r)\n";
        for _ in 0..self.random.below(6) + 2 {
            self.stat(3);
        }
        let last = self.value(2);
        self.line(&format!("return {last}"));
        self.text += "end\nrun(work)\n";
        if is_replaced {
            self.text += "tostring = plain\n";
        }
        self.text
    }
}

fn with(source: &str, edits: &[sharp_luau::game::Edit]) -> String {
    let mut text = source.to_owned();
    for edit in edits.iter().rev() {
        text.replace_range(edit.start..edit.end, &edit.text);
    }
    text
}

/// What it prints. The script stands behind the common start.
fn run(script: &str) -> Vec<u8> {
    let source = format!("{START}{script}");
    let output = Output::default();
    let mut vm = Vm::with_limits(Limits { steps: 3_000_000, ..Limits::default() });
    vm.set_output(output.clone());
    let main = vm.load(source.as_bytes(), "script").unwrap_or_else(|errors| panic!("{errors:?}\n{script}"));
    let ended = vm.call(main, &[]).is_ok();
    vm.flush();
    assert!(ended, "it ended with an error, after {}\n{script}", String::from_utf8_lossy(&output.0.borrow()));
    output.0.take()
}

fn first_difference(a: &[u8], b: &[u8]) -> String {
    let (a, b) = (String::from_utf8_lossy(a), String::from_utf8_lossy(b));
    let pair = a.lines().zip(b.lines()).find(|(a, b)| a != b);
    let (a, b) = pair.unwrap_or(("it is longer or shorter", ""));
    format!("before: {a}\nafter:  {b}")
}

fn number(name: &str, otherwise: u64) -> u64 {
    std::env::var(name).ok().and_then(|text| text.parse().ok()).unwrap_or(otherwise)
}

/// How often there was a new text for each kind, how often only a hint, and the scripts before and after.
type Seen = (BTreeMap<Kind, [usize; 2]>, Vec<(u64, String, String)>);

fn look_at(rounds: impl Iterator<Item = u64>) -> Seen {
    let (mut counts, mut pairs) = Seen::default();
    for round in rounds {
        let first = Writer::new(round).script();
        let before = run(&first);
        for one in find(&first, &parse(first.as_bytes())) {
            let count = counts.entry(one.kind).or_default();
            let Ok(edits) = &one.rewrite else {
                count[1] += 1;
                continue;
            };
            count[0] += 1;
            let after = with(&first, edits);
            let told = |what: &str| {
                let Simpler { kind, message, .. } = &one;
                panic!("SEED={round} ROUNDS=1: {kind:?} is wrong: {message}\n{what}\n--- before\n{first}\n--- after\n{after}")
            };
            // Its own check would have noticed a mistake too. Without that, nobody knows how good it is.
            let own = check(&first, &after, edits);
            let result = run(&after);
            if result != before {
                told(&format!("{}\nits own check says {own:?}", first_difference(&before, &result)));
            }
            if let Err(why) = own {
                told(&format!("its own check refuses it, because {why}"));
            }
        }
        // And all of them, one after the other, as somebody would do it.
        let mut now = first.clone();
        for _ in 0..200 {
            let next = find(&now, &parse(now.as_bytes())).into_iter().find_map(|one| one.rewrite.ok());
            let Some(edits) = next else { break };
            now = with(&now, &edits);
        }
        if now != first {
            let after = run(&now);
            let differs = first_difference(&before, &after);
            assert!(
                after == before,
                "SEED={round} ROUNDS=1: all together\n{differs}\n--- before\n{first}\n--- after\n{now}"
            );
            pairs.push((round, first, now));
        }
    }
    (counts, pairs)
}

/// One script after the other, each in a function of its own.
fn write_down(folder: &str, pairs: &[(u64, String, String)]) {
    let write = |name: &str, pick: fn(&(u64, String, String)) -> &str| {
        let mut all = START.to_owned();
        for pair in pairs {
            let _ = writeln!(all, "print('round {}');\n(function()\n{}end)()", pair.0, pick(pair));
        }
        std::fs::write(std::path::Path::new(folder).join(name), all).expect("a new file");
    };
    write("before.luau", |pair| &pair.1);
    write("after.luau", |pair| &pair.2);
}

#[test]
fn a_script_does_the_same_after_each_rewrite() {
    let (rounds, seed) = (number("ROUNDS", 600), number("SEED", 21_000_000));
    let parts = std::thread::available_parallelism().map_or(1, usize::from);
    let look = |part: usize| move || look_at((seed..seed + rounds).skip(part).step_by(parts));
    let start = |part: usize| std::thread::Builder::new().stack_size(1 << 28).spawn(look(part)).expect("a thread");
    let threads: Vec<_> = (0..parts).map(start).collect();
    let (mut counts, mut pairs) = Seen::default();
    for thread in threads {
        let (more, scripts) = thread.join().unwrap_or_else(|_| panic!("a rewrite is wrong, see above"));
        for (kind, [new, only]) in more {
            let count = counts.entry(kind).or_default();
            *count = [count[0] + new, count[1] + only];
        }
        pairs.extend(scripts);
    }
    pairs.sort();
    if let Ok(folder) = std::env::var("PAIRS") {
        write_down(&folder, &pairs);
    }
    println!("{rounds} scripts from {seed}, {} of them rewritten. New texts and mere hints: {counts:?}", pairs.len());
    if rounds >= 600 {
        for kind in Kind::ALL {
            let count = counts.get(&kind).map_or(0, |count| count[0]);
            assert!(count as u64 >= rounds / 15, "only {count} times {kind:?}");
        }
    }
}
