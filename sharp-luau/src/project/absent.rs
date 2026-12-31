//! What a script requires, although there is no such module: after a file was renamed or moved, or because of a slip.
//!
//! A project on a disk is never the whole game. Models, packages and what somebody built in Studio can be missing in
//! it, so a name that leads nowhere says little by itself. It says enough if everything else at that place comes from
//! files, and a module with that name is somewhere else, or one with nearly that name is right there.

use std::collections::{HashMap, HashSet};

use super::around::{has_packages, is_for_packages, Around};
use super::{Thing, Tree};
use crate::diag::LineMap;
use crate::game;
use crate::json::Json;
use crate::lint::roblox::{api, closest};
use crate::lookups::{Found, Named, Path};
use crate::ways::Base;

/// Roblox makes these itself when the game starts, if they aren't there.
const OF_ROBLOX: [&str; 4] = ["PlayerModule", "ClientChatModules", "ChatServiceRunner", "ChatScript"];

const FAILS: &str = "failing-line";
const WAITS: &str = "missing-thing";

struct Node {
    /// Without its text, and without what is in it.
    thing: Thing,
    parent: Option<usize>,
    children: Vec<usize>,
    /// A tool put it there, or it is in something like that.
    is_package: bool,
    /// Something beside it, or beside what it is in, has the same name in other letters: "ui" and "Ui". On Windows
    /// and macOS that is one folder, and only git has two.
    is_split: bool,
}

/// All things of a game, each with a number: its place in the order in which they are sent.
struct Nodes(Vec<Node>);

/// Where a way ends.
enum End {
    At(usize),
    /// The thing with this number has nothing that is called like this step.
    Missing(usize, usize),
    Unknown,
}

impl Nodes {
    fn new(tree: &Tree) -> Self {
        let mut all = Self(Vec::new());
        for thing in &tree.things {
            all.add(thing, None, false);
        }
        all
    }

    fn add(&mut self, thing: &Thing, parent: Option<usize>, is_split: bool) {
        let number = self.0.len();
        let is_package = is_for_packages(&thing.name) || parent.is_some_and(|parent| self.0[parent].is_package);
        let about = Thing {
            name: thing.name.clone(),
            class: thing.class.clone(),
            is_whole: thing.is_whole,
            folder: thing.folder.clone(),
            unread: thing.unread.clone(),
            ..Thing::default()
        };
        self.0.push(Node { thing: about, parent, children: Vec::new(), is_package, is_split });
        if let Some(parent) = parent {
            self.0[parent].children.push(number);
        }
        let mut names: HashMap<String, HashSet<&str>> = HashMap::new();
        for child in &thing.children {
            names.entry(child.name.to_lowercase()).or_default().insert(&child.name);
        }
        for child in &thing.children {
            self.add(child, Some(number), is_split || names[&child.name.to_lowercase()].len() > 1);
        }
    }

    /// The thing itself, and then everything around it.
    fn around(&self, number: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(Some(number), |number| self.0[*number].parent)
    }

    fn place(&self, number: usize) -> String {
        let mut names: Vec<_> = self.around(number).map(|number| &*self.0[number].thing.name).collect();
        names.reverse();
        names.join(".")
    }

    fn named(&self, inside: usize, name: &str) -> impl Iterator<Item = usize> + Clone + use<'_> {
        let name = name.to_owned();
        self.0[inside].children.iter().copied().filter(move |child| self.0[*child].thing.name == name)
    }

    /// Whether what is around this thing is still the same when the game runs. The contents of some places are copied
    /// to each player one by one.
    fn stays(&self, number: usize) -> bool {
        let names: Vec<_> = self.around(number).map(|number| &*self.0[number].thing.name).collect();
        match names.last() {
            Some(&("StarterGui" | "StarterPack")) => names.len() > 2,
            Some(&"StarterPlayer") => names.len() > 3,
            _ => names.len() > 1,
        }
    }

    /// Whether it is a folder with a module that is called like the folder. Some programs mean the module with both.
    fn is_double(&self, number: usize) -> bool {
        self.named(number, &self.0[number].thing.name).any(|child| self.0[child].thing.class == "ModuleScript")
    }

    /// `moved` has what some script gives another parent.
    fn follow(&self, own: usize, path: &Path, moved: &HashSet<usize>) -> End {
        let (mut at, first) = match path.base {
            Base::Script => (own, 0),
            Base::Game => {
                let is_it = |node: &Node| {
                    let name = path.steps.first().map(|step| &*step.name);
                    node.parent.is_none() && Some(&*node.thing.name) == name
                };
                let Some(root) = self.0.iter().position(is_it) else { return End::Unknown };
                (root, 1)
            }
            Base::Alias | Base::Unknown => return End::Unknown,
        };
        for (number, step) in path.steps.iter().enumerate().skip(first) {
            if &*step.name == "Parent" && !step.is_child {
                match self.0[at].parent {
                    Some(parent) if self.stays(at) && !moved.contains(&at) => at = parent,
                    _ => return End::Unknown,
                }
                continue;
            }
            let mut children = self.named(at, &step.name);
            at = match (children.next(), children.next()) {
                (Some(child), None) => child,
                (Some(_), Some(_)) => return End::Unknown,
                (None, _) => {
                    let is_own = !step.is_child && api().member(&self.0[at].thing.class, &step.name).is_some();
                    return if is_own { End::Unknown } else { End::Missing(at, number) };
                }
            };
        }
        End::At(at)
    }

    /// The same for what a "require" loads.
    fn load(&self, own: usize, path: &Path, moved: &HashSet<usize>) -> End {
        let end = self.follow(own, path, moved);
        if !path.is_text || matches!(end, End::At(_)) {
            return end;
        }
        // Other programs look for files. "./Shop" in an "init.luau" is in the folder of the script itself then, and
        // a name can end with "/init".
        let is_file = path.steps.last().is_some_and(|step| &*step.name == "init");
        let is_up = path.base == Base::Script && path.steps.first().is_some_and(|step| &*step.name == "Parent");
        let inside = Path { steps: path.steps.get(1..).unwrap_or_default().to_vec(), ..path.clone() };
        if is_file || is_up && !matches!(self.follow(own, &inside, moved), End::Missing(..)) {
            return End::Unknown;
        }
        end
    }
}

/// What is in a game, and what the disk says about more.
pub struct Outline(Nodes);

impl Outline {
    pub fn new(tree: &Tree) -> Self {
        Self(Nodes::new(tree))
    }

    /// What is wrong, as the plugin sends such things: see "items" in `/check`. `found` has what each script does,
    /// by the number that it was sent with, and `source` gives its text.
    pub fn find<'s>(&self, mut found: Vec<(usize, Found)>, source: impl Fn(usize) -> &'s str) -> Vec<Json> {
        found.sort_unstable_by_key(|(number, _)| *number);
        for (number, _) in &mut found {
            // The first thing is sent as number 1.
            *number -= 1;
        }
        find(&self.0, &found, &|number| source(number + 1))
    }
}

fn find<'s>(nodes: &'s Nodes, found: &'s [(usize, Found)], source: &'s dyn Fn(usize) -> &'s str) -> Vec<Json> {
    let nothing = HashSet::new();
    let (mut moved, mut filled) = (HashSet::new(), HashSet::new());
    for (own, found) in found {
        for (what, home) in &found.uses.moved {
            let place = |path: &Option<Path>| match nodes.follow(*own, path.as_ref()?, &nothing) {
                End::At(number) => Some(number),
                _ => None,
            };
            moved.extend(place(what));
            filled.extend(place(home));
        }
    }
    let mut modules: HashMap<&str, Vec<usize>> = HashMap::new();
    for (number, node) in nodes.0.iter().enumerate() {
        if node.thing.class == "ModuleScript" && !node.is_package {
            modules.entry(&node.thing.name).or_default().push(number);
        }
    }
    let mut finder = Finder {
        named: Named::new(found.iter().map(|(_, found)| found)),
        nodes,
        source,
        moved,
        filled,
        modules,
        around: Around::default(),
        is_open: found.iter().any(|(_, found)| found.uses.moved.contains(&(None, None))),
    };
    let mut items = Vec::new();
    for (own, found) in found {
        let node = &nodes.0[*own];
        // "init.legacy" is a file for another program.
        if !node.is_package && !game::is_test(&node.thing.name) && !node.thing.name.starts_with("init.") {
            finder.script(*own, found, &mut items);
        }
    }
    items
}

struct Finder<'t> {
    nodes: &'t Nodes,
    source: &'t dyn Fn(usize) -> &'t str,
    named: Named<'t>,
    /// What scripts give another parent, and what they put something into.
    moved: HashSet<usize>,
    filled: HashSet<usize>,
    modules: HashMap<&'t str, Vec<usize>>,
    around: Around,
    /// Some script gives something another parent, and nobody knows what and where.
    is_open: bool,
}

impl Finder<'_> {
    fn script(&mut self, own: usize, found: &Found, items: &mut Vec<Json>) {
        let source = (self.source)(own);
        let lines = LineMap::new(source.as_bytes());
        let place = self.nodes.place(own);
        let mut told = HashSet::new();
        let mut tell = |rule: &str, line: u32, about: (usize, &str), note: String| {
            // The same mistake is worth one problem for each script.
            if told.insert((about.0, about.1.to_owned())) {
                let entries = [
                    ("rule", rule.into()),
                    ("where", place.as_str().into()),
                    ("script", (own + 1).into()),
                    ("text", 1.into()),
                    ("line", (line as usize).into()),
                    ("code", game::shorten(lines.text(source, line)).as_str().into()),
                    ("note", note.as_str().into()),
                ];
                items.push(Json::Map(entries.map(|(name, value)| (name.to_owned(), value)).into()));
            }
        };
        let loaded: Vec<(&Path, End)> =
            found.uses.loaded.iter().map(|path| (path, self.nodes.load(own, path, &self.moved))).collect();
        let ends: HashSet<usize> =
            loaded.iter().filter_map(|(_, end)| if let End::At(number) = end { Some(*number) } else { None }).collect();
        // if module:IsA("ModuleScript") then require(module) end
        let calls: Vec<_> = found
            .uses
            .asked
            .iter()
            .filter_map(|(path, name)| {
                let End::At(number) = self.nodes.follow(own, path, &self.moved) else { return None };
                Some((path, name, number))
            })
            .collect();
        let asked: HashSet<usize> =
            calls.iter().filter(|(_, name, _)| &***name == "IsA").map(|(.., number)| *number).collect();
        for (path, end) in &loaded {
            match *end {
                End::At(number) if number != own && !asked.contains(&number) => {
                    if let Some(note) = self.no_module(number, found) {
                        tell(FAILS, path.line, (number, ""), note);
                    }
                }
                End::Missing(at, step) => {
                    if let Some(note) = self.missing(own, path, at, step, &ends) {
                        let step = &path.steps[step];
                        let rule = if step.is_child { WAITS } else { FAILS };
                        tell(rule, lines.line(step.at), (at, &step.name), note);
                    }
                }
                _ => {}
            }
        }
        for (path, name, number) in calls {
            if let Some(note) = self.not_loaded(own, number, name) {
                tell(FAILS, path.line, (number, name), note);
            }
        }
    }

    /// `require(Shared.Shpo)`
    fn missing(&mut self, own: usize, path: &Path, at: usize, step: usize, loaded: &HashSet<usize>) -> Option<String> {
        let (nodes, place) = (self.nodes, &self.nodes.0[at]);
        let name = &*path.steps[step].name;
        let is_unread = |other: &String| other.eq_ignore_ascii_case(name);
        let is_empty = place.children.is_empty() && place.thing.unread.is_empty();
        if !place.thing.is_whole
            || place.is_package
            || place.is_split
            || is_empty
            || nodes.is_double(at)
            || self.filled.contains(&at)
            || self.named.has(name)
            || OF_ROBLOX.contains(&name)
            || path.steps[step..].iter().any(|step| is_for_packages(&step.name))
            || place.thing.unread.iter().any(is_unread)
            || place
                .thing
                .folder
                .as_deref()
                .is_some_and(|folder| has_packages(folder) || self.around.may_have(folder, name, false))
        {
            return None;
        }
        let begin = format!("{} has no \"{name}\".", nodes.place(at));
        let is_last = step + 1 == path.steps.len();
        // What is there instead: a module, or a folder with something in it.
        let fits = |number: &usize| {
            let node = &nodes.0[*number];
            if is_last {
                node.thing.class == "ModuleScript"
            } else {
                !node.children.is_empty()
            }
        };
        let beside: Vec<_> = place.children.iter().copied().filter(fits).collect();
        // Somebody who requires both of them knows both names. And "Level3" is no slip for "Level2".
        let is_slip = |near: &&str| {
            let is_loaded = || nodes.named(at, near).any(|number| loaded.contains(&number));
            let letters = |name: &str| name.chars().filter(|sign| !sign.is_ascii_digit()).collect::<String>();
            near.eq_ignore_ascii_case(name) || !is_loaded() && letters(near) != letters(name)
        };
        let names = || beside.iter().map(|number| &*nodes.0[*number].thing.name);
        let meant = |near: &str| Some(format!("{begin} Did you mean \"{near}\"?"));
        if let Some(near) = closest(name, names()).filter(is_slip) {
            return meant(near);
        }
        // What a script waits for can be put there by another one.
        if path.steps[step].is_child && self.is_open {
            return None;
        }
        let last = &*path.steps.last()?.name;
        let others = self.modules.get(last).into_iter().flatten().copied().filter(|number| *number != own);
        let others: Vec<usize> = others.collect();
        // One that some script moves is where it belongs until then.
        if others.iter().any(|other| nodes.around(*other).any(|number| self.moved.contains(&number))) {
            return None;
        }
        let Some(first) = others.first() else {
            let likely = names().filter(is_slip).filter(|other| is_part(name, other));
            return meant(likely.min_by_key(|other| other.len().abs_diff(name.len()))?);
        };
        let home = nodes.place(nodes.0[*first].parent?);
        let one = if is_last { "one".to_owned() } else { format!("a \"{last}\"") };
        Some(match others.len() {
            1 => format!("{begin} There is {one} in {home}."),
            _ => format!("{begin} There is {one} in other places, such as {home}."),
        })
    }

    /// `require(Shared)`, where that is a folder.
    fn no_module(&mut self, number: usize, found: &Found) -> Option<String> {
        let (nodes, node) = (self.nodes, &self.nodes.0[number]);
        let class = &*node.thing.class;
        // The check of the scripts already knows about those that are no modules.
        if matches!(class, "ModuleScript" | "Script" | "LocalScript" | "") || node.is_package {
            return None;
        }
        // A folder would be a module with an "init.luau", which can be missing in what is there now.
        let is_init = |name: &String| name == "init" || name.starts_with("init.");
        if class == "Folder"
            && (node.children.is_empty()
                || node.is_split
                || nodes.is_double(number)
                || Named::new(std::iter::once(found)).has(&node.thing.name)
                || node.thing.unread.iter().any(is_init)
                || node.thing.folder.as_deref().is_some_and(|folder| self.around.may_have(folder, "init", false)))
        {
            return None;
        }
        let article = if class.starts_with(['A', 'E', 'I', 'O', 'U']) { "an" } else { "a" };
        Some(format!("{} is {article} {class}. Only a ModuleScript can be required.", nodes.place(number)))
    }

    /// `script.Shop.open()`, where nobody loaded the module.
    fn not_loaded(&mut self, own: usize, number: usize, name: &str) -> Option<String> {
        let node = &self.nodes.0[number];
        let is_it = number != own
            && node.thing.class == "ModuleScript"
            && api().member("ModuleScript", name).is_none()
            && self.nodes.named(number, name).next().is_none()
            && !node.thing.unread.iter().any(|other| other.eq_ignore_ascii_case(name))
            && !node.thing.folder.as_deref().is_some_and(|folder| self.around.may_have(folder, name, false))
            && gives((self.source)(number), name);
        let place = self.nodes.place(number);
        is_it.then(|| format!("\"{name}\" is in what the module {place} gives, not in the module itself. First load it with \"require\"."))
    }
}

/// Whether a module makes something with this name: `function Shop.open()`, `Shop.open = ...`, `{ open = ... }`.
fn gives(source: &str, name: &str) -> bool {
    source.match_indices(name).any(|(at, _)| {
        let before = source[..at].trim_end().chars().last();
        let after = source[at + name.len()..].trim_start().chars().next();
        matches!(before, Some('.' | ':' | ',' | '{')) && matches!(after, Some('(' | '='))
    })
}

/// Whether one name is the other one with more words in front or in between: "Network" and "ClientNetwork",
/// "LevelManager" and "LevelSystemManager".
fn is_part(name: &str, other: &str) -> bool {
    let (name, other) = (words(name), words(other));
    let is_in = |some: &[String], all: &[String]| some.iter().all(|word| all.contains(word));
    name.last() == other.last() && !name.is_empty() && (is_in(&name, &other) || is_in(&other, &name))
}

/// "XMLReader2" has the words "xml", "reader" and "2".
fn words(name: &str) -> Vec<String> {
    let signs: Vec<char> = name.chars().collect();
    let mut words = vec![String::new()];
    for (at, sign) in signs.iter().enumerate() {
        let before = at.checked_sub(1).map(|at| signs[at]);
        let is_new = before.is_some_and(|before| {
            before.is_lowercase() && sign.is_uppercase()
                || before.is_numeric() != sign.is_numeric()
                || before.is_uppercase()
                    && sign.is_uppercase()
                    && signs.get(at + 1).is_some_and(|next| next.is_lowercase())
        });
        if is_new || !sign.is_alphanumeric() {
            words.push(String::new());
        }
        if sign.is_alphanumeric() {
            words.last_mut().expect("the one above").extend(sign.to_lowercase());
        }
    }
    words.retain(|word| !word.is_empty());
    words
}

#[cfg(test)]
mod tests {
    use super::{is_part, words};

    #[test]
    fn a_name_has_words() {
        assert_eq!(words("XMLReader2"), ["xml", "reader", "2"]);
        assert_eq!(words("level_system-Manager"), ["level", "system", "manager"]);
        for (name, other) in
            [("ClientNetwork", "Network"), ("LevelManager", "LevelSystemManager"), ("Context", "RouterContext")]
        {
            assert!(is_part(name, other) && is_part(other, name), "{name}");
        }
        for (name, other) in
            [("ClientNetwork", "Client"), ("ShopData", "ItemData"), ("Zip", "ZipWith"), ("Shop", "Workshop")]
        {
            assert!(!is_part(name, other), "{name}");
        }
    }
}
