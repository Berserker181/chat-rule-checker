//! Whether what is said about a change is what then happens. A game is made up and really run in the interpreter. Then
//! the change is made, and it runs again. Each line that now fails, or gives something else, has to be in the answer:
//! as a place that notices the change, or at least as one where nobody can say. Wrong claims are counted too.
//!
//! `ROUNDS=20000 SEED=7 cargo test --release --test uses happens -- --nocapture` tries more games.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;
use std::sync::Arc;

use sharp_luau::game::session::uses::Names;
use sharp_luau::game::session::Item;
use sharp_luau::game::side::Side;
use sharp_luau::uses::change::{self, with_edits, Change, Kind, Outcome};
use sharp_luau::uses::{About, Thing};
use sharp_luau::vm::{Limits, Vm};

use crate::hold::{Output, Random};
use crate::small::{item, names, Small};

const RUNS: &str = include_str!("happens.luau");

/// What a module gives: its name, how many parameters, and whether it is a method. Nothing for values.
#[derive(Clone)]
struct Field {
    name: &'static str,
    call: Option<(usize, bool)>,
    /// The line where it gets its value, from 0.
    line: usize,
}

#[derive(Clone)]
struct Node {
    names: Vec<String>,
    class: &'static str,
    lines: Vec<String>,
    fields: Vec<Field>,
    attributes: Vec<(&'static str, usize)>,
    /// It gives a table of its own, and doesn't only hand on another module.
    is_plain: bool,
}

impl Node {
    fn is_script(&self) -> bool {
        self.class.ends_with("Script")
    }
    fn place(&self) -> String {
        self.names.join(".")
    }
}

#[derive(Clone)]
struct World {
    /// The scripts have their place in this list, plus 1, as their number.
    nodes: Vec<Node>,
}

const FUNCTIONS: [(&str, usize, bool); 5] =
    [("buy", 2, false), ("sell", 1, false), ("open", 0, false), ("add", 1, true), ("count", 2, true)];
const VALUES: [&str; 4] = ["Speed", "Damage", "Stats", "Title"];
const MODULES: [&str; 6] = ["Shop", "Items", "Config", "Tools", "Store", "buy"];
const FOLDERS: [&str; 5] = [
    "ReplicatedStorage",
    "ReplicatedStorage.Core",
    "ReplicatedStorage.Core.More",
    "ServerStorage",
    "ServerStorage.Core",
];
const PARTS: [&str; 5] =
    ["Workspace.Map", "Workspace.Map.Door", "Workspace.Map.Window", "Workspace.Door", "Workspace.Map.Door.Lock"];

/// Writes one script.
struct Writer<'r> {
    random: &'r mut Random,
    number: usize,
    own: Vec<String>,
    lines: Vec<String>,
    /// Variables, and the module that each has.
    has: Vec<(String, usize)>,
    next: usize,
}

impl Writer<'_> {
    fn new_name(&mut self, wish: &str) -> String {
        self.next += 1;
        // Often the same as something else, because that is where one goes wrong.
        if self.random.below(3) == 0 {
            wish.to_owned()
        } else {
            format!("{wish}{}", self.next)
        }
    }

    fn watched(&self, what: &str) -> String {
        format!("T(\"{}:{}\", function() {what} end)", self.number, self.lines.len() + 1)
    }

    fn watch(&mut self, what: &str) {
        let line = self.watched(what);
        self.lines.push(line);
    }

    /// Goes to a place from "game" or from the script.
    fn way(&mut self, to: &[String]) -> String {
        let same = to.iter().zip(&self.own).take_while(|(one, other)| one == other).count();
        let mut way = String::new();
        let mut rest = to;
        if same > 0 && self.random.below(2) == 0 {
            way += "script";
            for _ in 0..self.own.len() - same {
                way += ".Parent";
            }
            rest = &to[same..];
        } else {
            match self.random.below(3) {
                0 => _ = write!(way, "game:GetService(\"{}\")", to[0]),
                1 if to[0] == "Workspace" => way += "workspace",
                _ => _ = write!(way, "game.{}", to[0]),
            }
            rest = &rest[1..];
        }
        for (at, name) in rest.iter().enumerate() {
            match self.random.below(6) {
                0 => _ = write!(way, ":WaitForChild(\"{name}\")"),
                1 => _ = write!(way, ":FindFirstChild(\"{name}\")"),
                2 => _ = write!(way, "[\"{name}\"]"),
                3 if at + 1 < rest.len() => {
                    let folder = self.new_name("folder");
                    self.lines.push(format!("local {folder} = {way}.{name}"));
                    way = folder;
                }
                _ => _ = write!(way, ".{name}"),
            }
        }
        way
    }

    /// `"./Shop"` and `"../Items/Shop"`, if both are in the same service.
    fn text_way(&self, to: &[String]) -> Option<String> {
        let around = &self.own[..self.own.len() - 1];
        let same = to.iter().zip(around).take_while(|(one, other)| one == other).count();
        if same == 0 || same == to.len() {
            return None;
        }
        let ups = around.len() - same;
        let start = if ups == 0 { "./".to_owned() } else { "../".repeat(ups) };
        Some(format!("\"{start}{}\"", to[same..].join("/")))
    }

    fn load(&mut self, nodes: &[Node], module: usize) -> String {
        let to = nodes[module].names.clone();
        let text = if self.random.below(4) == 0 { self.text_way(&to) } else { None };
        let way = text.unwrap_or_else(|| self.way(&to));
        let name = self.new_name(nodes[module].names.last().expect("a name").as_str());
        self.lines.push(format!("local {name} = require({way})"));
        self.has.push((name.clone(), module));
        name
    }

    fn values(&mut self, count: usize) -> String {
        (0..count).map(|_| self.random.below(9).to_string()).collect::<Vec<_>>().join(", ")
    }

    /// A line that does something with a module.
    fn does(&mut self, nodes: &[Node], variable: &str, module: usize) {
        let fields = nodes[module].fields.clone();
        if fields.is_empty() {
            return;
        }
        if fields.iter().any(|field| field.name == "new") && self.random.below(3) == 0 {
            // An object of the class.
            let made = self.new_name("made");
            self.lines.push(format!("local {made} = {variable}.new()"));
            for field in fields.iter().filter(|field| field.name != "new") {
                match field.call {
                    Some((count, true)) => {
                        let given = self.values(count);
                        self.watch(&format!("return {made}:{}({given})", field.name));
                    }
                    None if field.name != "Stats" => self.watch(&format!("return {made}.{}", field.name)),
                    _ => {}
                }
            }
            return;
        }
        let field = &fields[self.random.below(fields.len())];
        let name = field.name;
        if self.random.below(4) == 0 {
            self.hands_on(&nodes[module], variable, field);
            return;
        }
        let at = match self.random.below(4) {
            0 => format!("{variable}[\"{name}\"]"),
            _ => format!("{variable}.{name}"),
        };
        let Some((count, is_method)) = field.call else {
            let inner = if name == "Stats" { ".Damage" } else { "" };
            match self.random.below(9) {
                0 | 1 => self.watch(&format!("return {at}{inner}")),
                2 => {
                    let one = self.new_name("value");
                    self.lines.push(format!("local {one} = {at}"));
                    self.watch(&format!("return {one}{inner}"));
                }
                3 => self.watch(&format!("local found = 0 for name, value in {variable} do if name == \"{name}\" then found = value end end return type(found) == \"table\" and found.Damage or found")),
                4 => {
                    let key = self.new_name("key");
                    self.lines.push(format!("local {key} = {{ \"{name}\" }}"));
                    self.watch(&format!("return {variable}[{key}[1]]{inner}"));
                }
                5 if inner.is_empty() => self.watch(&format!("{at} = {at} return {at}")),
                6 => {
                    let part = self.random.below(name.len() - 1) + 1;
                    let (first, second) = name.split_at(part);
                    self.watch(&format!("return {variable}[\"{first}\" .. \"{second}\"]{inner}"));
                }
                // It only looks the same.
                7 => self.watch(&format!("local {variable} = {{ {name} = {{ Damage = 1 }} }} return {variable}.{name}.Damage")),
                _ => self.watch(&format!("if {variable}.{name} then return {at}{inner} end return \"nothing\"")),
            }
            return;
        };
        let given = self.values(count);
        let call = if is_method {
            if self.random.below(4) == 0 {
                let rest = if given.is_empty() { String::new() } else { format!(", {given}") };
                format!("{variable}.{name}({variable}{rest})")
            } else {
                format!("{variable}:{name}({given})")
            }
        } else {
            format!("{at}({given})")
        };
        let direct = if is_method {
            format!("{variable}{}{given}", if given.is_empty() { "" } else { ", " })
        } else {
            given.clone()
        };
        match self.random.below(9) {
            0..=2 => self.watch(&format!("return {call}")),
            3 => {
                let one = self.new_name(name);
                self.lines.push(format!("local {one} = {at}"));
                self.watch(&format!("return {one}({direct})"));
            }
            4 => {
                let helper = self.new_name("use");
                let thing = self.new_name("thing");
                let line = self.watched(&format!(
                    "return {}",
                    call.replacen(variable, &thing, 1).replace(&format!("({variable}"), &format!("({thing}"))
                ));
                self.lines.push(format!("local function {helper}({thing}) return {line} end"));
                self.watch(&format!("return {helper}({variable})"));
            }
            5 => self.watch(&format!("if {at} then return {call} end return \"nothing\"")),
            6 => self.watch(&format!(
                "local {variable} = {{ {name} = function() return 5 end }} return {variable}.{name}()"
            )),
            7 => {
                let list = self.new_name("list");
                self.lines.push(format!("local {list} = {{ go = {at} }}"));
                self.watch(&format!("return {list}.go({direct})"));
            }
            _ => self.watch(&format!("return \"{variable}.{name}\" .. type({call})")),
        }
    }

    /// How big games are built: something goes over lists, tables and functions until nobody can follow it.
    fn hands_on(&mut self, node: &Node, variable: &str, field: &Field) {
        let name = field.name;
        let use_of = |one: &str, at: String| match field.call {
            Some((_, true)) => format!("{at}({one}, 3)"),
            Some((_, false)) => format!("type({at}(3))"),
            None if name == "Stats" => format!("{at}.Damage"),
            None => at,
        };
        // A module can't load itself.
        let ways = if node.names == self.own { 3 } else { 6 };
        match self.random.below(ways) {
            0 => {
                let list = self.new_name("list");
                self.lines.push(format!("local {list} = {{ {variable} }}"));
                self.watch(&format!("for _, one in {list} do return {} end", use_of("one", format!("one.{name}"))));
            }
            1 => {
                let made = self.new_name("box");
                self.lines.push(format!("local {made} = {{ inner = {{ {name}Of = {variable} }} }}"));
                let one = format!("{made}.inner.{name}Of");
                self.watch(&format!("return {}", use_of(&one, format!("{one}.{name}"))));
            }
            2 => {
                let go = self.new_name("go");
                let line = self.watched(&format!("return {}", use_of("one", "one[what]".into())));
                self.lines.push(format!("local function {go}(one, what) return {line} end"));
                self.watch(&format!("return {go}({variable}, \"{name}\")"));
            }
            // Every module of a folder is loaded.
            step @ 3..=4 => {
                let (last, around) = node.names.split_last().expect("a name");
                let around = self.way(around);
                let load = if step == 3 { "(require :: any)(module)" } else { "select(2, pcall(require, module))" };
                self.watch(&format!(
                    "for _, module in {around}:GetChildren() do if module.Name == \"{last}\" then local one = {load} return {} end end return \"nothing\"",
                    use_of("one", format!("one.{name}"))
                ));
            }
            _ => {
                let all = self.new_name("all");
                let way = self.way(&node.names);
                self.lines.push(format!("local {all} = {{}}; {all}[\"{name}\" .. 1] = require({way})"));
                let one = format!("{all}.{name}1");
                self.watch(&format!("return {}", use_of(&one, format!("{one}.{name}"))));
            }
        }
    }

    /// A line that does something with a thing in the game.
    fn part(&mut self, parts: &[Node]) {
        let part = &parts[self.random.below(parts.len())];
        let (to, last) = (part.names.clone(), part.names.last().expect("a name").clone());
        let way = self.way(&to);
        match self.random.below(8) {
            0 => self.watch(&format!("return {way}.Size")),
            1 => self.watch(&format!("{way}.Size = 5 return {way}.Size")),
            2 => {
                let one = self.new_name("part");
                self.lines.push(format!("local {one} = {way}"));
                self.watch(&format!("return {one}.Size"));
                self.watch(&format!("return {one}:GetAttribute(\"Open\")"));
            }
            3 => self.watch(&format!("return {way}:GetAttribute(\"Open\")")),
            4 => self.watch(&format!("{way}:SetAttribute(\"Speed\", 3) return {way}:GetAttribute(\"Speed\")")),
            5 => {
                let around = self.way(&to[..to.len() - 1]);
                self.watch(&format!(
                    "for _, one in {around}:GetChildren() do if one.Name == \"{last}\" then return 1 end end return 0"
                ));
            }
            6 => {
                let around = self.way(&to[..to.len() - 1]);
                let line = self.watched(&format!("return around.{last}.Size"));
                self.lines.push(format!("local function see{}(around) return {line} end", self.next));
                self.watch(&format!("return see{}({around})", self.next));
            }
            _ => {
                let around = self.way(&to[..to.len() - 1]);
                self.watch(&format!("local name = \"{last}\" return {around}:FindFirstChild(name).Size"));
            }
        }
    }

    fn shared(&mut self) {
        let name = self.random.one(&["Coins", "Level"]);
        match self.random.below(3) {
            0 => {
                let value = self.random.below(9);
                self.watch(&format!("_G.{name} = {value} return 1"));
            }
            1 => self.watch(&format!("return _G.{name}")),
            _ => self.watch(&format!("return (_G[\"{name}\"] or 0) + 1")),
        }
    }
}

impl World {
    fn new(random: &mut Random) -> Self {
        let mut nodes: Vec<Node> = Vec::new();
        let split = |place: &str| place.split('.').map(str::to_owned).collect::<Vec<_>>();
        let mut names_of: Vec<(Vec<String>, &'static str)> = Vec::new();
        let count = 2 + random.below(5);
        for _ in 0..count {
            let mut place = split(random.one(&FOLDERS));
            // Sometimes in another module.
            if let (0, Some((other, _))) = (random.below(4), names_of.last()) {
                place = other.clone();
            }
            place.push(random.one(&MODULES).to_owned());
            if !names_of.iter().any(|(other, _)| *other == place) {
                names_of.push((place, "ModuleScript"));
            }
        }
        for at in 0..1 + random.below(3) {
            names_of.push((vec!["ServerScriptService".into(), format!("Main{at}")], "Script"));
        }
        let parts: Vec<Node> = PARTS
            .iter()
            .map(|place| Node {
                names: split(place),
                class: "Part",
                lines: Vec::new(),
                fields: Vec::new(),
                attributes: vec![("Open", random.below(9))],
                is_plain: true,
            })
            .collect();
        for (at, (own, class)) in names_of.into_iter().enumerate() {
            let is_module = class == "ModuleScript";
            let mut writer = Writer {
                random: &mut *random,
                number: at + 1,
                own: own.clone(),
                lines: Vec::new(),
                has: Vec::new(),
                next: 0,
            };
            // Only those that are there already, so nothing goes round in a circle.
            let modules: Vec<usize> = (0..nodes.len()).filter(|one| nodes[*one].class == "ModuleScript").collect();
            let mut fields: Vec<Field> = Vec::new();
            let mut is_plain = true;
            if is_module && !modules.is_empty() && writer.random.below(6) == 0 {
                // Only another name for one, or a list of them.
                let other = modules[writer.random.below(modules.len())];
                let way = writer.way(&nodes[other].names.clone());
                writer.lines.push(format!("return require({way})"));
                fields.clone_from(&nodes[other].fields);
                is_plain = false;
            } else {
                for _ in 0..if is_module { writer.random.below(3) } else { 1 + writer.random.below(4) } {
                    if !modules.is_empty() {
                        let other = modules[writer.random.below(modules.len())];
                        writer.load(&nodes, other);
                    }
                }
                if is_module {
                    writer.lines.push("local Me = {}".into());
                    if writer.random.below(4) == 0 {
                        let line = writer.lines.len() + 1;
                        writer.lines.push("Me.__index = Me".into());
                        let object = if writer.random.below(2) == 0 {
                            "return setmetatable({}, Me)"
                        } else {
                            "local self = setmetatable({ items = 1 }, Me) return self"
                        };
                        writer.lines.push(format!("function Me.new() {object} end"));
                        fields.push(Field { name: "new", call: Some((0, false)), line });
                    }
                    for (name, count, is_method) in FUNCTIONS {
                        if writer.random.below(2) == 0 {
                            continue;
                        }
                        let params = ["a", "b"][..count].join(", ");
                        let sum = ["(a or 0)", "(b or 0)"][..count].join(" + ");
                        let sum = if sum.is_empty() { "4".into() } else { sum };
                        let line = writer.lines.len();
                        let has = writer.has.clone();
                        // Some do it with another module.
                        let mut body = format!("return {sum}");
                        if !has.is_empty() && writer.random.below(2) == 0 {
                            let (variable, module) = &has[writer.random.below(has.len())];
                            let is_seen = !variable.starts_with("Me") && !["a", "b"].contains(&&**variable);
                            let call = nodes[*module]
                                .fields
                                .iter()
                                .find_map(|field| field.call.map(|call| (field.name, call)));
                            if let (true, Some((other, (count, is_method)))) = (is_seen, call) {
                                let sign = if is_method { ":" } else { "." };
                                let given = writer.values(count);
                                body = format!(
                                    "return {}",
                                    writer.watched(&format!("return {variable}{sign}{other}({given})"))
                                );
                            }
                        }
                        let sign = if is_method { ":" } else { "." };
                        let text = match writer.random.below(3) {
                            0 if !is_method => format!("Me.{name} = function({params}) {body} end"),
                            _ => format!("function Me{sign}{name}({params}) {body} end"),
                        };
                        writer.lines.push(text);
                        fields.push(Field { name, call: Some((count, is_method)), line });
                    }
                    for name in VALUES {
                        if writer.random.below(2) == 0 {
                            continue;
                        }
                        let line = writer.lines.len();
                        let value = 1 + writer.random.below(9);
                        let value = if name == "Stats" {
                            format!("{{ Damage = {value}, Range = 5 }}")
                        } else {
                            value.to_string()
                        };
                        writer.lines.push(format!("Me.{name} = {value}"));
                        fields.push(Field { name, call: None, line });
                    }
                    // It uses itself, too.
                    let me = Node {
                        names: own.clone(),
                        class,
                        lines: Vec::new(),
                        fields: fields.clone(),
                        attributes: Vec::new(),
                        is_plain,
                    };
                    let mut all = nodes.clone();
                    all.push(me);
                    if writer.random.below(2) == 0 {
                        writer.does(&all, "Me", all.len() - 1);
                    }
                }
                for _ in 0..writer.random.below(if is_module { 3 } else { 9 }) {
                    match writer.random.below(8) {
                        0 | 1 => writer.part(&parts),
                        2 => writer.shared(),
                        _ if !writer.has.is_empty() => {
                            let (variable, module) = writer.has[writer.random.below(writer.has.len())].clone();
                            // Another variable can have this name by now.
                            let last =
                                writer.lines.iter().rposition(|line| line.starts_with(&format!("local {variable} =")));
                            let is_same = last.is_some_and(|at| writer.lines[at].contains("= require("));
                            let is_last = writer
                                .has
                                .iter()
                                .rev()
                                .find(|(name, _)| *name == variable)
                                .is_some_and(|(_, one)| *one == module);
                            let is_function = writer
                                .lines
                                .iter()
                                .any(|line| line.starts_with(&format!("local function {variable}(")));
                            if is_same && is_last && !is_function {
                                writer.does(&nodes, &variable, module);
                            }
                        }
                        _ => {}
                    }
                }
                if is_module {
                    writer.lines.push("return Me".into());
                }
            }
            let lines = writer.lines;
            nodes.push(Node { names: own, class, lines, fields, attributes: Vec::new(), is_plain });
        }
        nodes.extend(parts);
        let mut folders: Vec<Vec<String>> = Vec::new();
        for names in nodes.iter().flat_map(|node| (1..node.names.len()).map(|until| node.names[..until].to_vec())) {
            if !nodes.iter().any(|node| node.names == names) && !folders.contains(&names) {
                folders.push(names);
            }
        }
        let folder =
            |names| Node { names, class: "Folder", lines: vec![], fields: vec![], attributes: vec![], is_plain: true };
        nodes.extend(folders.into_iter().map(folder));
        Self { nodes }
    }

    fn scripts(&self) -> impl Iterator<Item = (usize, &Node)> {
        self.nodes.iter().enumerate().filter(|(_, node)| node.is_script()).map(|(at, node)| (at + 1, node))
    }

    fn items(&self) -> Vec<Item> {
        self.scripts()
            .map(|(number, node)| item(number, &node.place(), node.class, &(node.lines.join("\n") + "\n")))
            .collect()
    }

    fn names(&self) -> Names {
        self.scripts().map(|(number, node)| (number, names(&node.place()))).collect::<HashMap<_, _>>().into()
    }

    /// Runs the game. Each watched line has what it gave each time. The second is where the scripts begin in the text.
    fn run(&self) -> Ran {
        let mut text = String::from("local NODES, SCRIPTS, MAINS = {}, {}, {}\n");
        let mut folders: BTreeSet<Vec<String>> = BTreeSet::new();
        for node in &self.nodes {
            for until in 1..node.names.len() {
                let around = node.names[..until].to_vec();
                if !self.nodes.iter().any(|other| other.names == around) {
                    folders.insert(around);
                }
            }
        }
        let list = |names: &[String]| names.iter().map(|name| format!("\"{name}\"")).collect::<Vec<_>>().join(", ");
        let mut order: Vec<(Vec<String>, String)> =
            folders.iter().map(|names| (names.clone(), format!("{{ {{ {} }} }}", list(names)))).collect();
        for (at, node) in self.nodes.iter().enumerate() {
            let script = if node.is_script() { (at + 1).to_string() } else { "nil".into() };
            let attributes: Vec<String> =
                node.attributes.iter().map(|(name, value)| format!("{name} = {value}")).collect();
            order.push((
                node.names.clone(),
                format!("{{ {{ {} }}, {script}, {{ {} }} }}", list(&node.names), attributes.join(", ")),
            ));
        }
        order.sort_by_key(|(names, _)| names.len());
        for (_, one) in order {
            let _ = writeln!(text, "table.insert(NODES, {one})");
        }
        let mut starts = BTreeMap::new();
        let mut line = text.matches('\n').count();
        for (number, node) in self.scripts() {
            let _ = writeln!(text, "SCRIPTS[{number}] = function(script, game, workspace, require, _G)");
            line += 1;
            starts.insert(line, number);
            for one in &node.lines {
                let _ = writeln!(text, "{one}");
            }
            text += "end\n";
            line += node.lines.len() + 1;
            if node.class == "Script" {
                let _ = writeln!(text, "table.insert(MAINS, {number})");
                line += 1;
            }
        }
        text += RUNS;
        let output = Output::default();
        let mut vm = Vm::with_limits(Limits { steps: 5_000_000, memory: 256 << 20, ..Limits::default() });
        vm.set_output(output.clone());
        let main = vm.load(text.as_bytes(), "main").unwrap_or_else(|errors| {
            panic!("{errors:?}\n{}", text.split("-- A small game").next().unwrap_or_default())
        });
        if let Err(error) = vm.call(main, &[]) {
            let why = String::from_utf8_lossy(&vm.to_bytes(error.value).unwrap_or_default()).into_owned();
            panic!("{why}\n{}", text.split("-- A small game").next().unwrap_or_default());
        }
        vm.flush();
        let output = String::from_utf8(output.0.borrow().clone()).expect("text");
        let mut ran = Ran::default();
        for told in output.lines() {
            let mut parts = told.split('\t');
            let (at, gave, inner) = (parts.next(), parts.next().expect("what it gave"), parts.next());
            // Where it failed, as a line of a script.
            let gave = match gave.strip_prefix("failed ") {
                Some(whole) => {
                    let whole: usize = whole.parse().expect("a line");
                    let (start, number) = starts.range(..whole).next_back().unwrap_or_else(|| panic!("{told}\n{text}"));
                    Gave::Failed(*number, whole - start)
                }
                None => Gave::Value(gave.to_owned()),
            };
            let place = |at: &str| {
                let (number, line) = at.split_once(':').expect("a line");
                (number.parse().expect("a number"), line.parse().expect("a line"))
            };
            let at = at.expect("a place");
            let at =
                at.strip_prefix("main ").map_or_else(|| place(at), |number| (number.parse().expect("a number"), 0));
            let inner = inner.unwrap_or_default().split_whitespace().map(place).collect();
            ran.0.entry(at).or_default().push((gave, inner));
        }
        ran
    }
}

type Line = (usize, usize);

#[derive(Clone, PartialEq, Debug)]
enum Gave {
    Value(String),
    /// In which line.
    Failed(usize, usize),
}

#[derive(Default, PartialEq, Debug)]
struct Ran(BTreeMap<Line, Vec<(Gave, Vec<Line>)>>);

impl Ran {
    /// The lines where something is different. If another watched line in them is different, that is the one.
    fn different(&self, after: &Self) -> BTreeSet<Line> {
        let mut own = BTreeSet::new();
        let is_other = |line: &Line| self.0.get(line) != after.0.get(line);
        for (line, now) in &after.0 {
            let before = self.0.get(line);
            for (at, (gave, inner)) in now.iter().enumerate() {
                let old = before.and_then(|before| before.get(at));
                if old.is_some_and(|(old, _)| old == gave) || inner.iter().any(is_other) {
                    continue;
                }
                match gave {
                    Gave::Failed(script, line) => _ = own.insert((*script, *line)),
                    // Without an old one, something before it is different already.
                    Gave::Value(_) if old.is_some() => _ = own.insert(*line),
                    Gave::Value(_) => {}
                }
            }
        }
        own
    }
}

/// What came out, for each kind of change.
#[derive(Default, Clone)]
struct Count {
    tried: usize,
    /// Lines where something else happens then.
    different: usize,
    said: usize,
    unclear: usize,
    missed: usize,
    /// It was said to fail, and a run came there, but nothing was different.
    wrong: usize,
    claims: usize,
}

struct Tried {
    kind: &'static str,
    change: Change,
    after: World,
    copy: Option<Vec<Item>>,
    /// The lines that were changed by hand.
    own: Vec<Line>,
}

/// A change of each kind, if there is something for it in this game.
fn changes(world: &World, random: &mut Random) -> Vec<Tried> {
    let mut all = Vec::new();
    let mut add = |kind, change, after: World, own: Vec<Line>, is_copy: bool| {
        let copy = is_copy.then(|| after.items());
        all.push(Tried { kind, change, after, copy, own });
    };
    let modules: Vec<(usize, &Node)> = world.scripts().filter(|(_, node)| node.class == "ModuleScript").collect();
    let thing = |place: &[String], script| Thing {
        names: place.iter().map(|name| Arc::from(&**name)).collect(),
        has_twin: false,
        script,
    };
    let arcs = |place: &[String]| -> Vec<Arc<str>> { place.iter().map(|name| Arc::from(&**name)).collect() };
    let moved = |from: &[String], to: &[String]| {
        let mut after = world.clone();
        for node in &mut after.nodes {
            if node.names.starts_with(from) {
                node.names = to.iter().chain(&node.names[from.len()..]).cloned().collect();
            }
        }
        after
    };
    let (number, module) = modules[random.below(modules.len())];
    let mut to = module.names.clone();
    *to.last_mut().expect("a name") = "Another".into();
    add(
        "rename a ModuleScript",
        Change::Move { thing: thing(&module.names, Some(number)), to: arcs(&to) },
        moved(&module.names, &to),
        vec![],
        true,
    );
    let folder = module.names[..module.names.len() - 1].to_vec();
    if folder.len() > 1 {
        let to = vec!["ServerStorage".into(), "Elsewhere".into()];
        let script = world.scripts().find(|(_, node)| node.names == folder).map(|(number, _)| number);
        add(
            "move a folder",
            Change::Move { thing: thing(&folder, script), to: arcs(&to) },
            moved(&folder, &to),
            vec![],
            true,
        );
    }
    let parts: Vec<&Node> = world.nodes.iter().filter(|node| node.class == "Part").collect();
    let part = parts[random.below(parts.len())];
    let mut without = world.clone();
    let gone = if random.below(2) == 0 { &part.names } else { &module.names };
    for node in &mut without.nodes {
        if node.names.starts_with(gone) {
            // Numbers are places in the list, so it stays there as something that nobody can find.
            node.names = vec!["Gone".into(), node.names.join("_")];
            node.lines.clear();
        }
    }
    let script = (gone == &module.names).then_some(number);
    let copy: Vec<Item> = without.items().into_iter().filter(|item| !item.path.starts_with("Gone")).collect();
    add("delete a thing", Change::Delete(thing(gone, script)), without, vec![], false);
    all_last(&mut all).copy = Some(copy);
    let mut add = |kind, change, after: World, own: Vec<Line>, is_copy: bool| {
        let copy = is_copy.then(|| after.items());
        all.push(Tried { kind, change, after, copy, own });
    };
    let mut to = part.names.clone();
    *to.last_mut().expect("a name") = "Another".into();
    add(
        "rename an object",
        Change::Move { thing: thing(&part.names, None), to: arcs(&to) },
        moved(&part.names, &to),
        vec![],
        true,
    );
    let plain: Vec<(usize, &Node)> =
        modules.iter().copied().filter(|(_, node)| node.is_plain && !node.fields.is_empty()).collect();
    if !plain.is_empty() {
        let (number, module) = plain[random.below(plain.len())];
        let field = &module.fields[random.below(module.fields.len())];
        let path: Vec<Arc<str>> = vec![field.name.into()];
        let line = (number, field.line + 1);
        let with_line = |from: &str, to: &str| {
            let mut after = world.clone();
            let text = &mut after.nodes[number - 1].lines[field.line];
            assert!(text.contains(from), "{text} {from}");
            *text = text.replacen(from, to, 1);
            after
        };
        let from = module.lines[field.line]
            .find(field.name)
            .map(|at| &module.lines[field.line][at - 1..at + field.name.len()])
            .expect("the name");
        let gone = with_line(from, &format!("{from}_IsGone"));
        add(
            "remove what a module gives",
            Change::Remove { script: number, path: path.clone() },
            gone,
            vec![line],
            false,
        );
        match field.call {
            Some((count, is_method)) => {
                let new = (count + 1 + random.below(2)) % 3;
                let params: Vec<String> = ["a", "b"][..new].iter().map(|name| (*name).to_owned()).collect();
                let mut after = world.clone();
                let counts = format!("; Me.{0} = COUNT(Me.{0}, {new}, {is_method}, Me)", field.name);
                after.nodes[number - 1].lines[field.line] += &counts;
                add(
                    "other parameters",
                    Change::Parameters { script: number, path, params, is_method },
                    after,
                    vec![],
                    false,
                );
            }
            None => {
                let value = module.lines[field.line].split_once(" = ").expect("a value").1;
                let new = if field.name == "Stats" { "{ Damage = 77, Range = 5 }" } else { "77" };
                add(
                    "another value in a table",
                    Change::Value { script: number, path },
                    with_line(value, new),
                    vec![line],
                    false,
                );
            }
        }
        let mut after = world.clone();
        let lines = &mut after.nodes[number - 1].lines;
        *lines.last_mut().expect("return") = "return function() end".into();
        let last = lines.len();
        add(
            "a module gives something else",
            Change::Gives { script: number, kind: Kind::Function },
            after,
            vec![(number, last)],
            false,
        );
    }
    let sets = |line: &String| line.find("_G.Coins = ").map(|at| at + "_G.Coins = ".len());
    let setter = world
        .scripts()
        .find_map(|(number, node)| Some((number, node.lines.iter().position(|line| sets(line).is_some())?)));
    if let Some((number, line)) = setter {
        let mut after = world.clone();
        let text = &mut after.nodes[number - 1].lines[line];
        let at = sets(text).expect("it");
        text.replace_range(at..=at, "77");
        add("another shared value", Change::Shared("Coins".into()), after, vec![(number, line + 1)], false);
    }
    let mut after = world.clone();
    for node in &mut after.nodes {
        node.attributes.iter_mut().filter(|(name, _)| *name == "Open").for_each(|(name, _)| *name = "IsOpen");
    }
    add("rename an attribute", Change::Attribute { name: "Open".into(), of: None }, after, vec![], false);
    all
}

fn all_last(all: &mut [Tried]) -> &mut Tried {
    all.last_mut().expect("one")
}

fn lines_of(outcome: &Outcome) -> (HashSet<Line>, HashSet<Line>, Vec<Line>) {
    let line = |place: &sharp_luau::uses::Use| (place.script, place.line as usize);
    let hits = outcome.hits.iter().map(|hit| line(&hit.place)).chain(outcome.follows.iter().map(line)).collect();
    let unclear = outcome.unclear.iter().map(line).collect();
    (hits, unclear, outcome.hits.iter().filter(|hit| hit.fails).map(|hit| line(&hit.place)).collect())
}

fn show(world: &World) -> String {
    let mut out = String::new();
    for (number, node) in world.scripts() {
        let _ = writeln!(out, "== {} ({}) number {number}", node.place(), node.class);
        for (line, text) in (1..).zip(&node.lines) {
            let _ = writeln!(out, "{line:3} {text}");
        }
    }
    out
}

fn setting(name: &str, usual: u64) -> u64 {
    std::env::var(name).ok().and_then(|value| value.parse().ok()).unwrap_or(usual)
}

/// Gives the numbers for each kind of change.
fn compare(
    rounds: u64,
    seed: u64,
    mut spoil: impl FnMut(&mut Outcome),
) -> (BTreeMap<&'static str, Count>, Vec<String>) {
    let mut counts: BTreeMap<&'static str, Count> = BTreeMap::new();
    let mut missed = Vec::new();
    for round in 0..rounds {
        let mut random = Random((seed + round).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let world = World::new(&mut random);
        let before = world.run();
        let mut small = Small::of(world.items());
        for one in changes(&world, &mut random) {
            let after = one.after.run();
            let mut different = before.different(&after);
            // What stands in the thing that is gone doesn't run any more.
            different.retain(|line| !one.own.contains(line) && line.1 > 0);
            // A script that fails early doesn't set what others read later. That is no use of the thing itself.
            let sets = |line: &Line| world.nodes[line.0 - 1].lines[line.1 - 1].contains("_G");
            different.retain(|line| one.kind == "another shared value" || !sets(line));
            let mut outcome = small.change(&one.change, one.copy.clone());
            spoil(&mut outcome);
            let (hits, mut unclear, claims) = lines_of(&outcome);
            // These are only counted: "one[what]" can be anything.
            if outcome.elsewhere > 0 {
                let is_open = |line: &&Line| world.nodes[line.0 - 1].lines[line.1 - 1].contains("one[what]");
                unclear.extend(different.iter().filter(is_open).copied());
            }
            // "see(workspace.Map)" was said to hand over nothing. What then fails in "see" follows from that line.
            let handed = |line: &Line| {
                after
                    .0
                    .iter()
                    .any(|(outer, all)| hits.contains(outer) && all.iter().any(|(_, inner)| inner.contains(line)))
            };
            different.retain(|line| hits.contains(line) || unclear.contains(line) || !handed(line));
            let count = counts.entry(one.kind).or_default();
            count.tried += 1;
            count.different += different.len();
            count.said += different.iter().filter(|line| hits.contains(line)).count();
            count.unclear += different.iter().filter(|line| !hits.contains(line) && unclear.contains(line)).count();
            for line in different.iter().filter(|line| !hits.contains(line) && !unclear.contains(line)) {
                count.missed += 1;
                missed.push(format!(
                    "round {}, {}: {line:?} is missing\n{:?}\n{hits:?} {unclear:?}\n{}",
                    seed + round,
                    one.kind,
                    one.change,
                    show(&world)
                ));
            }
            // Only of lines that ran before, and that are watched. The others can fail without anybody seeing it.
            for line in claims {
                let Some(old) = before.0.get(&line) else { continue };
                let Some(new) = after.0.get(&line) else { continue };
                count.claims += 1;
                if old == new {
                    count.wrong += 1;
                    if std::env::var("WRONG").is_ok() {
                        println!(
                            "round {}, {}: {line:?} is wrong\n{:?}\n{}",
                            seed + round,
                            one.kind,
                            one.change,
                            show(&world)
                        );
                    }
                }
            }
        }
    }
    (counts, missed)
}

#[test]
fn what_is_said_is_what_happens() {
    let (rounds, seed) = (setting("ROUNDS", 300), setting("SEED", 800_000));
    let (counts, missed) = compare(rounds, seed, |_| ());
    println!(
        "{:32}{:>8}{:>11}{:>8}{:>9}{:>8}{:>8}{:>7}",
        "change", "tried", "different", "said", "unclear", "missed", "claims", "wrong"
    );
    for (kind, one) in &counts {
        println!(
            "{kind:32}{:>8}{:>11}{:>8}{:>9}{:>8}{:>8}{:>7}",
            one.tried, one.different, one.said, one.unclear, one.missed, one.claims, one.wrong
        );
    }
    println!("{rounds} made-up games from {seed}: {} lines were different after a change, and {} of them weren't in the answer", counts.values().map(|one| one.different).sum::<usize>(), missed.len());
    assert!(
        missed.is_empty(),
        "{} missed, such as\n{}",
        missed.len(),
        missed.iter().take(6).cloned().collect::<String>()
    );
    let wrong: usize = counts.values().map(|one| one.wrong).sum();
    let claims: usize = counts.values().map(|one| one.claims).sum();
    assert!(wrong * 50 <= claims, "{wrong} of {claims} claims were wrong");
}

/// The comparison has to notice an answer that leaves something out.
#[test]
fn a_mistake_is_noticed() {
    let (_, missed) = compare(60, 1, |outcome| _ = outcome.hits.pop());
    assert!(!missed.is_empty());
}

/// After a new name, everything does what it did before.
#[test]
fn a_new_name_happens_to_change_nothing() {
    let (rounds, seed) = (setting("ROUNDS", 300), setting("SEED", 800_000));
    let (mut done, mut refused) = (0, BTreeMap::<String, usize>::new());
    for round in 0..rounds {
        let mut random = Random((seed + round).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let world = World::new(&mut random);
        let before = world.run();
        let mut small = Small::of(world.items());
        let modules: Vec<(usize, &Node)> = world.scripts().filter(|(_, node)| node.class == "ModuleScript").collect();
        for (number, module) in modules {
            let mut asks: Vec<(About, World)> = Vec::new();
            if let Some(field) = module.fields.first().filter(|_| module.is_plain) {
                asks.push((About::Field { script: number, path: vec![field.name.into()] }, world.clone()));
            }
            let mut moved = world.clone();
            for node in &mut moved.nodes {
                if node.names.starts_with(&module.names) {
                    node.names[module.names.len() - 1] = "Another".into();
                }
            }
            let thing = Thing { names: names(&module.place()), has_twin: false, script: Some(number) };
            asks.push((About::Thing(thing), moved));
            for (about, mut after) in asks {
                let (now, later) = (world.names(), after.names());
                let places: HashMap<usize, Item> = after.items().into_iter().map(|item| (item.number, item)).collect();
                let copy = |items: Vec<Item>| {
                    items.into_iter().map(|item| Item { source: item.source, ..places[&item.number].clone() }).collect()
                };
                let plan = change::rename(
                    &mut small.session,
                    &small.findings,
                    &about,
                    "Another",
                    copy,
                    (&now, &later),
                    &Arc::default(),
                )
                .expect("an answer");
                if let Some(why) = plan.why_not {
                    *refused
                        .entry(why.trim_start_matches(|sign: char| sign.is_ascii_digit()).to_owned())
                        .or_default() += 1;
                    continue;
                }
                done += 1;
                for (number, edits) in &plan.edits {
                    let lines = &mut after.nodes[number - 1].lines;
                    let new = with_edits(&(lines.join("\n") + "\n"), edits).expect("they fit");
                    *lines = new.lines().map(str::to_owned).collect();
                }
                let after = after.run();
                assert!(
                    before == after,
                    "round {}: {about:?}\n{:?}\n{}",
                    seed + round,
                    before.different(&after),
                    show(&world)
                );
            }
        }
    }
    println!("{done} new names changed nothing in {rounds} made-up games from {seed}. Not done: {refused:#?}");
    assert!(done > 0);
}

/// A script on the other side: what fails there is known from the list alone, so this only needs a small game.
#[test]
fn a_script_on_the_other_side_fails_where_it_was_said() {
    let lines = [
        "T(\"1:1\", function() return game.Players.LocalPlayer.Name end)",
        "T(\"1:2\", function() return game.Players.Name end)",
    ];
    let node = |place: &str, class, lines: &[&str]| Node {
        names: place.split('.').map(str::to_owned).collect(),
        class,
        lines: lines.iter().map(|line| (*line).to_owned()).collect(),
        fields: Vec::new(),
        attributes: Vec::new(),
        is_plain: true,
    };
    let world = World { nodes: vec![node("StarterPlayer.Main", "Script", &lines), node("Players", "Players", &[])] };
    let ran = world.run();
    assert_eq!(ran.0[&(1, 1)][0].0, Gave::Failed(1, 1));
    assert_eq!(ran.0[&(1, 2)][0].0, Gave::Value("gave Players".into()));
    let mut small = Small::of(world.items());
    let outcome = small.change(&Change::Side { script: 1, side: Side::Server }, None);
    assert_eq!(lines_of(&outcome).2, [(1, 1)]);
}
