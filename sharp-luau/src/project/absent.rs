//! What a script requires or uses, although there is no such module or thing: after a file was renamed or moved, or
//! because of a slip.
//!
//! A project on a disk is never the whole game. Models, packages and what somebody built in Studio can be missing in
//! it, so a name that leads nowhere says little by itself. It says enough if everything else at that place comes from
//! files, and something with that name is somewhere else, or something with nearly that name is right there.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::around::{has_packages, is_for_packages, Around};
use super::packages::{Listed, Lists};
use super::{Thing, Tree};
use crate::diag::LineMap;
use crate::game;
use crate::game::side::{Runs, Side};
use crate::json::Json;
use crate::lint::roblox::{api, closest};
use crate::lookups::{Found, Named, Path, Step};
use crate::ways::Base;

/// Roblox makes these itself when the game starts, if they aren't there.
const OF_ROBLOX: [&str; 4] = ["PlayerModule", "ClientChatModules", "ChatServiceRunner", "ChatScript"];

const FAILS: &str = "failing-line";
const WAITS: &str = "missing-thing";

/// Why a line fails that works in the project itself.
const ONLY_HERE: &str =
    "This only works in your own place. In a game that gets this package with a tool such as Wally, \
                         the package is somewhere else, so the script stops with an error here.";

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
struct Nodes {
    all: Vec<Node>,
    /// It is a folder without a project file. Nobody knows where it is in the game, and what else is there.
    is_part: bool,
    /// It is a package or a plugin and no game. The first thing is only made up, and it is in that.
    is_library: bool,
}

/// Where a way ends.
enum End {
    At(usize),
    /// The thing with this number has nothing that is called like this step.
    Missing(usize, usize),
    Unknown,
}

impl Nodes {
    fn new(tree: &Tree) -> Self {
        let mut all = Self { all: Vec::new(), is_part: tree.is_part, is_library: tree.is_library };
        for thing in &tree.things {
            all.add(thing, None, false);
        }
        all
    }

    fn add(&mut self, thing: &Thing, parent: Option<usize>, is_split: bool) {
        let number = self.all.len();
        let is_package = is_for_packages(&thing.name) || parent.is_some_and(|parent| self.all[parent].is_package);
        let about = Thing {
            name: thing.name.clone(),
            class: thing.class.clone(),
            is_whole: thing.is_whole,
            folder: thing.folder.clone(),
            unread: thing.unread.clone(),
            run: thing.run.clone(),
            enabled: thing.enabled,
            ..Thing::default()
        };
        self.all.push(Node { thing: about, parent, children: Vec::new(), is_package, is_split });
        if let Some(parent) = parent {
            self.all[parent].children.push(number);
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
        std::iter::successors(Some(number), |number| self.all[*number].parent)
    }

    /// The names on the way to a thing, and its own.
    fn names(&self, number: usize) -> Vec<&str> {
        let mut names: Vec<_> = self.around(number).map(|number| &*self.all[number].thing.name).collect();
        names.reverse();
        names
    }

    fn place(&self, number: usize) -> String {
        self.names(number).join(".")
    }

    /// The same for a person. What is around a folder without a project file is only made up.
    fn shown(&self, number: usize) -> String {
        let names = self.names(number);
        let made_up = if self.is_part { 2.min(names.len() - 1) } else { 0 };
        names[made_up..].join(".")
    }

    fn named(&self, inside: usize, name: &str) -> impl Iterator<Item = usize> + Clone + use<'_> {
        let name = name.to_owned();
        self.all[inside].children.iter().copied().filter(move |child| self.all[*child].thing.name == name)
    }

    /// Whether what is around this thing is still the same when the game runs. The contents of some places are copied
    /// to each player one by one.
    fn stays(&self, number: usize) -> bool {
        let names: Vec<_> = self.around(number).map(|number| &*self.all[number].thing.name).collect();
        match names.last() {
            Some(&("StarterGui" | "StarterPack")) => names.len() > 2,
            Some(&"StarterPlayer") => names.len() > 3,
            _ => names.len() > 1,
        }
    }

    /// Whether a script does its work right there, and not only after something brought it to another place.
    fn runs_there(&self, number: usize) -> bool {
        let thing = &self.all[number].thing;
        let service = self.around(number).last().map(|number| &*self.all[number].thing.name);
        let runs = Runs::new(&thing.class, thing.run.as_deref(), thing.enabled, service);
        // Those that say on which side they run do that in more places.
        let runs_here = match service {
            Some("Workspace") => runs.side == Side::Server,
            Some("ReplicatedStorage") => thing.run.as_deref().is_some_and(|run| matches!(run, "Server" | "Client")),
            _ => runs.is_in_place,
        };
        thing.class == "ModuleScript" || runs_here && !runs.is_off
    }

    /// Whether these steps lead on from a thing, as far as anybody can know it.
    fn leads_on(&self, mut at: usize, steps: &[Step]) -> bool {
        for step in steps {
            let node = &self.all[at];
            if let Some(child) = self.named(at, &step.name).next() {
                at = child;
                continue;
            }
            return !node.thing.is_whole
                || node.thing.unread.iter().any(|name| *name == *step.name)
                || !step.is_child && api().member(&node.thing.class, &step.name).is_some();
        }
        true
    }

    /// Whether it is a folder with a module that is called like the folder. Some programs mean the module with both.
    fn is_double(&self, number: usize) -> bool {
        self.named(number, &self.all[number].thing.name).any(|child| self.all[child].thing.class == "ModuleScript")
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
                let Some(root) = self.all.iter().position(is_it) else { return End::Unknown };
                (root, 1)
            }
            Base::Alias | Base::Unknown => return End::Unknown,
        };
        for (number, step) in path.steps.iter().enumerate().skip(first) {
            if &*step.name == "Parent" && !step.is_child {
                match self.all[at].parent {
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
                    let is_own = !step.is_child && api().member(&self.all[at].thing.class, &step.name).is_some();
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
    let mut things: HashMap<&str, Vec<usize>> = HashMap::new();
    let mut unread: HashMap<&str, Vec<usize>> = HashMap::new();
    for (number, node) in nodes.all.iter().enumerate().filter(|(_, node)| !node.is_package) {
        things.entry(&node.thing.name).or_default().push(number);
        for name in &node.thing.unread {
            unread.entry(name).or_default().push(number);
        }
    }
    let mut finder = Finder {
        named: Named::new(found.iter().map(|(_, found)| found)),
        given: found.iter().flat_map(|(_, found)| &found.uses.names).map(|name| &**name).collect(),
        nodes,
        source,
        moved,
        filled,
        things,
        unread,
        around: Around::default(),
        lists: Lists::default(),
        is_open: found.iter().any(|(_, found)| found.uses.moved.contains(&(None, None))),
        is_of_rojo: !nodes.all.iter().any(|node| is_of_another_program(&node.thing)),
    };
    let mut items = Vec::new();
    if nodes.is_part && !is_like_the_game(nodes, found) {
        return items;
    }
    for (own, found) in found {
        let node = &nodes.all[*own];
        // "init.legacy" is a file for another program.
        if !node.is_package && !game::is_test(&node.thing.name) && !node.thing.name.starts_with("init.") {
            finder.script(*own, found, &mut items);
        }
    }
    items
}

/// Whether a folder without a project file has its things where they are in the game. Many only keep single scripts in
/// it, or give the files other names. Then nearly no `require` leads anywhere.
fn is_like_the_game(nodes: &Nodes, found: &[(usize, Found)]) -> bool {
    let nothing = HashSet::new();
    let ways = found.iter().flat_map(|(own, found)| found.uses.loaded.iter().map(move |path| (*own, path)));
    let (mut right, mut lost) = (0, 0);
    for (own, path) in ways.filter(|(_, path)| path.base == Base::Script) {
        match nodes.load(own, path, &nothing) {
            End::At(number) if number != own && nodes.all[number].thing.class == "ModuleScript" => right += 1,
            End::Missing(..) => lost += 1,
            _ => {}
        }
    }
    right >= 10 * lost
}

struct Finder<'t> {
    nodes: &'t Nodes,
    source: &'t dyn Fn(usize) -> &'t str,
    named: Named<'t>,
    /// Names that some script gives to a thing, or only looks for.
    given: HashSet<&'t str>,
    /// What scripts give another parent, and what they put something into.
    moved: HashSet<usize>,
    filled: HashSet<usize>,
    /// All things with a name.
    things: HashMap<&'t str, Vec<usize>>,
    /// In what the things are that have a name but couldn't be read.
    unread: HashMap<&'t str, Vec<usize>>,
    around: Around,
    lists: Lists,
    /// Some script gives something another parent, and nobody knows what and where.
    is_open: bool,
    /// Rojo takes away what isn't in the files. Other programs leave it where it is.
    is_of_rojo: bool,
}

impl Finder<'_> {
    fn script(&mut self, own: usize, found: &Found, items: &mut Vec<Json>) {
        let source = (self.source)(own);
        let lines = LineMap::new(source.as_bytes());
        let place = self.nodes.place(own);
        let mut told = HashSet::new();
        let mut tell = |rule: &str, line: u32, about: (usize, &str), note: String, is_only_here: bool| {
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
                let why = is_only_here.then(|| ("why", ONLY_HERE.into()));
                let entries = entries.into_iter().chain(why);
                items.push(Json::Map(entries.map(|(name, value)| (name.to_owned(), value)).collect()));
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
        let is_part = self.nodes.is_part;
        let is_far = loaded.iter().any(|(path, _)| path.base == Base::Game && !path.is_text);
        let package = if is_far { self.package_of(own) } else { None };
        for (path, end) in &loaded {
            if let Some((package, list)) = &package {
                if let Some((way, note)) = self.only_here(own, path, end, *package, list) {
                    tell(FAILS, path.line, (*package, &way), note, true);
                    continue;
                }
            }
            match *end {
                End::At(number) if !is_part && number != own && !asked.contains(&number) => {
                    if let Some(note) = self.no_module(number, found) {
                        tell(FAILS, path.line, (number, ""), note, false);
                    }
                }
                End::Missing(at, step) if !is_part || path.base == Base::Script => {
                    if let Some(note) = self.missing(own, path, at, step, &ends) {
                        let step = &path.steps[step];
                        let rule = if step.is_child { WAITS } else { FAILS };
                        tell(rule, lines.line(step.at), (at, &step.name), note, false);
                    }
                }
                _ => {}
            }
        }
        // Without a project file, "Shop.luau" can also belong to the folder "Shop" beside it, and a folder that is a
        // module in the game can have its script somewhere else.
        if is_part {
            return;
        }
        for (path, name, number) in calls {
            if let Some(note) = self.not_loaded(own, number, name) {
                tell(FAILS, path.line, (number, name), note, false);
            }
        }
        if !self.is_of_rojo {
            return;
        }
        let missing = |end: &End| if let End::Missing(at, step) = *end { Some((at, step)) } else { None };
        // More was asked about these.
        let modules: HashSet<(usize, &str)> = loaded
            .iter()
            .filter_map(|(path, end)| missing(end).map(|(at, step)| (at, &*path.steps[step].name)))
            .collect();
        for path in &found.paths {
            let Some((at, step)) = missing(&self.nodes.follow(own, path, &self.moved)) else { continue };
            let one = &path.steps[step];
            if modules.contains(&(at, &*one.name)) {
                continue;
            }
            if let Some(note) = self.no_thing(own, path, at, step, found) {
                let rule = if one.is_child { WAITS } else { FAILS };
                tell(rule, lines.line(one.at), (at, &one.name), note, false);
            }
        }
    }

    /// The package that a module belongs to, if a tool can put it into other games, and its list.
    fn package_of(&mut self, own: usize) -> Option<(usize, Rc<Listed>)> {
        let nodes = self.nodes;
        if nodes.is_part || nodes.all[own].thing.class != "ModuleScript" {
            return None;
        }
        let list = self.list_of(own)?;
        let is_it = |number: &usize| {
            let (thing, is_first) = (&nodes.all[*number].thing, nodes.all[*number].parent == Some(0));
            thing.class == "ModuleScript"
                && thing
                    .folder
                    .as_deref()
                    .is_some_and(|folder| list.is_of_package(folder, nodes.is_library && is_first))
        };
        let package = nodes.around(own).find(is_it)?;
        let is_sample = |number: usize| words(&nodes.all[number].thing.name).iter().any(|word| is_for_trying(word));
        let mut inside = nodes.around(own).take_while(|number| *number != package);
        (!inside.any(is_sample)).then_some((package, list))
    }

    /// `require(ReplicatedStorage.Shop.Prices)` in the package "Shop" itself, or `require(ReplicatedStorage.Packages.Signal)`
    /// for a package that it needs. In other games these are somewhere else. Gives the wrong way and what to say.
    fn only_here(&self, own: usize, path: &Path, end: &End, package: usize, list: &Listed) -> Option<(String, String)> {
        let nodes = self.nodes;
        if path.base != Base::Game || path.is_text || path.steps.iter().any(|step| step.is_child) {
            return None;
        }
        let names: Vec<&str> = path.steps.iter().map(|step| &*step.name).collect();
        let ups = nodes.around(own).take_while(|number| *number != package).count();
        // So many names stay behind, and this is there instead.
        let (known, right, note) = match *end {
            End::At(number) if nodes.around(number).any(|around| around == package) => {
                let known = nodes.names(package).len();
                (known, [vec!["Parent"; ups], names.get(known..)?.to_vec()].concat(), "is only in this project")
            }
            _ => match *names {
                [_, home, name, _, ..] if is_for_packages(home) && name == nodes.all[package].thing.name => {
                    let right = [vec!["Parent"; ups], names[3..].to_vec()].concat();
                    (3, right, "only leads to the package and has nothing in it")
                }
                [_, home, name] if is_for_packages(home) && list.needs(name) == Some("wally.toml") => {
                    (3, [vec!["Parent"; ups + 1], vec![name]].concat(), "is only there if the game asks for it itself")
                }
                _ => return None,
            },
        };
        // Who looks for it first knows that it can be somewhere else.
        if names.contains(&"Parent") || self.given.contains(names[known - 1]) {
            return None;
        }
        let way = names[..known].join(".");
        let right = std::iter::once("script").chain(right).collect::<Vec<_>>().join(".");
        let note = format!("{way} {note}. Write {right}.");
        Some((way, note))
    }

    /// Whether something with the name of this step can be there all the same, or gets there while the game runs.
    fn may_be_there(&mut self, path: &Path, at: usize, step: usize, is_module: bool) -> bool {
        self.has_more(at) || self.may_get(path, at, step, is_module)
    }

    /// Whether the files may not say everything that is in this thing.
    fn has_more(&self, at: usize) -> bool {
        let place = &self.nodes.all[at];
        !place.thing.is_whole || place.children.is_empty() && place.thing.unread.is_empty()
    }

    /// Whether something says that this name can be there, or a script can put it there.
    fn may_get(&mut self, path: &Path, at: usize, step: usize, is_module: bool) -> bool {
        let place = &self.nodes.all[at];
        let name = &*path.steps[step].name;
        let is_unread = |other: &String| other.eq_ignore_ascii_case(name);
        place.is_package
            || place.is_split
            || self.nodes.is_double(at)
            || self.filled.contains(&at)
            // No script can write a module. So a text is only its name if a copy of another one gets it.
            || if is_module { self.given.contains(name) } else { self.named.has(name) }
            || OF_ROBLOX.contains(&name)
            || path.steps[step..].iter().any(|step| is_for_packages(&step.name))
            || place.thing.unread.iter().any(is_unread)
            || place
                .thing
                .folder
                .as_deref()
                .is_some_and(|folder| has_packages(folder) || self.around.may_have(folder, name, false))
    }

    /// Whether a script moves it, or what it is in. It is where it belongs until then.
    fn is_moved(&self, number: usize) -> bool {
        self.nodes.around(number).any(|number| self.moved.contains(&number))
    }

    /// `require(Shared.Shpo)`
    fn missing(&mut self, own: usize, path: &Path, at: usize, step: usize, loaded: &HashSet<usize>) -> Option<String> {
        let is_last = step + 1 == path.steps.len();
        let list = self.list_of(own);
        if let Some(note) = self.other_name(path, at, step, list.as_deref()) {
            return Some(note);
        }
        if self.may_get(path, at, step, is_last) {
            return None;
        }
        let (nodes, place) = (self.nodes, &self.nodes.all[at]);
        let name = &*path.steps[step].name;
        let begin = format!("{} has no \"{name}\".", nodes.shown(at));
        let is_listed = list.as_ref().is_some_and(|list| list.has(name));
        // Rojo makes a script with nothing in it from a single file.
        let is_file = || self.is_of_rojo && place.thing.is_whole && place.thing.folder.is_none() && is_script(place);
        if self.has_more(at) && !(is_file() && is_listed) {
            let is_clear =
                !nodes.is_part && !path.is_text && !(path.steps[step].is_child && self.is_open) && !is_listed;
            let is_known = is_file() || !place.thing.is_whole;
            let other = if is_clear && is_known { self.clearly(own, path, at, step, list.as_deref()) } else { None };
            let home = nodes.shown(nodes.all[other?].parent?);
            return Some(format!("{begin} {}", elsewhere(&path.steps.last()?.name, is_last, 1, &home)));
        }
        // What is there instead: a module, or a folder with something in it.
        let fits = |number: &usize| {
            let node = &nodes.all[*number];
            if is_last {
                node.thing.class == "ModuleScript"
            } else {
                !node.children.is_empty()
            }
        };
        let beside: Vec<_> = place.children.iter().copied().filter(fits).collect();
        let is_slip = |near: &&str| is_slip(name, near, || nodes.named(at, near).any(|one| loaded.contains(&one)));
        let names = || beside.iter().map(|number| &*nodes.all[*number].thing.name);
        // A module that is called almost like the script itself isn't there, but nobody means the script by that.
        let is_itself = |near: &str| at == nodes.all[own].parent.unwrap_or(own) && *nodes.all[own].thing.name == *near;
        let meant = |near: &str| {
            Some(if is_itself(near) { begin.clone() } else { format!("{begin} Did you mean \"{near}\"?") })
        };
        if let Some(near) = closest(name, names()).filter(is_slip) {
            return meant(near);
        }
        let last = &*path.steps.last()?.name;
        let is_module = |number: &usize| *number != own && nodes.all[*number].thing.class == "ModuleScript";
        let others: Vec<usize> = self.things.get(last).into_iter().flatten().copied().filter(is_module).collect();
        let needed = list.as_ref().and_then(|list| list.needs(name));
        // One of several packages in a repository: "bank/src/init.luau", with its list in "bank". A tool puts what the
        // package needs beside the module "src".
        let is_package = |inside: usize| {
            let (module, folder) = (&nodes.all[inside].thing, place.thing.folder.as_ref());
            module.class == "ModuleScript"
                && module.folder.is_some()
                && folder.is_some_and(|folder| list.as_ref().is_some_and(|list| list.is_of_package(folder, false)))
        };
        let inside = nodes.around(own).find(|number| nodes.all[*number].parent == Some(at));
        if is_last && needed.is_some() && inside.is_some_and(is_package) {
            return None;
        }
        if let Some(file) = needed.filter(|_| is_last && others.is_empty() && !nodes.is_part) {
            let homes = self.homes_of_packages(list.as_deref()?)?;
            return Some(format!("{begin} It is a package from \"{file}\", and those are {homes}."));
        }
        // What a script waits for can be put there by another one.
        if path.steps[step].is_child && self.is_open {
            return None;
        }
        // Without a project file, an "init.luau" can be meant for another program, which doesn't make one thing of it
        // and its folder. And an example can be meant for a place that has more than this folder.
        if nodes.is_part && (!is_last || nodes.all[own].thing.folder.is_some()) {
            return None;
        }
        if others.iter().any(|other| self.is_moved(*other)) {
            return None;
        }
        let Some(first) = others.first() else {
            let likely = names().filter(is_slip).filter(|other| is_part(name, other) && !is_itself(other));
            return meant(likely.min_by_key(|other| other.len().abs_diff(name.len()))?);
        };
        let home = nodes.shown(nodes.all[*first].parent?);
        Some(format!("{begin} {}", elsewhere(last, is_last, others.len(), &home)))
    }

    /// The list with the packages of a script.
    fn list_of(&mut self, own: usize) -> Option<Rc<Listed>> {
        let folder = self.nodes.around(own).find_map(|number| self.nodes.all[number].thing.folder.as_deref())?;
        self.lists.around(folder)
    }

    /// Where the packages of a game are, or those that a package needs. A sentence goes on with it.
    fn homes_of_packages(&self, list: &Listed) -> Option<String> {
        let nodes = self.nodes;
        if nodes.is_library {
            // A part with its own list has them somewhere else.
            let package = *nodes.all[0].children.first()?;
            let is_its_list = nodes.all[package].thing.folder.as_deref().is_some_and(|folder| list.is_for(folder));
            return is_its_list.then(|| format!("beside {}", nodes.shown(package)));
        }
        let is_home = |number: &usize| is_for_packages(&nodes.all[*number].thing.name);
        let is_first = |number: &usize| nodes.all[*number].parent.is_none_or(|parent| !nodes.all[parent].is_package);
        let there = (0..nodes.all.len()).find(|number| is_home(number) && is_first(number));
        // Nobody got them yet.
        let unread = || {
            nodes.all.iter().enumerate().find_map(|(number, node)| {
                let name = node.thing.unread.iter().find(|name| is_for_packages(name))?;
                Some(format!("{}.{name}", nodes.shown(number)))
            })
        };
        there.map(|number| nodes.shown(number)).or_else(unread).map(|place| format!("in {place}"))
    }

    /// `require(Packages.janitor)`, where the package is called "Janitor".
    fn other_name(&self, path: &Path, at: usize, step: usize, list: Option<&Listed>) -> Option<String> {
        let nodes = self.nodes;
        // The way ends in the folder with the packages, or in front of it if nobody got them yet.
        let is_home = is_for_packages(&nodes.all[at].thing.name);
        if nodes.is_part || !is_home && !is_for_packages(&path.steps[step].name) {
            return None;
        }
        let (home, step) = if is_home {
            (nodes.shown(at), step)
        } else {
            (format!("{}.{}", nodes.shown(at), path.steps[step].name), step + 1)
        };
        let name = &*path.steps.get(step)?.name;
        let plain = |name: &str| name.replace(['-', '_'], "").to_lowercase();
        let is_it = |other: &&str| plain(other) == plain(name);
        if list.is_some_and(|list| list.has(name)) {
            return None;
        }
        let begin = format!("{home} has no \"{name}\".");
        if let Some((file, other)) = list.and_then(|list| list.names().find(is_it).map(|it| (list.file_with(it), it))) {
            return Some(format!("{begin} \"{}\" calls it \"{other}\".", file.unwrap_or_default()));
        }
        let there = nodes.all[at].children.iter().map(|number| &nodes.all[*number].thing);
        let mut there = there.filter(|thing| thing.class == "ModuleScript").map(|thing| &*thing.name);
        let other = there.find(is_it).filter(|_| is_home)?;
        Some(format!("{begin} Did you mean \"{other}\"?"))
    }

    /// The module that a script means which looks where more can be than the files say, such as right in a service, if
    /// that is clear all the same.
    fn clearly(&self, own: usize, path: &Path, at: usize, step: usize, list: Option<&Listed>) -> Option<usize> {
        let nodes = self.nodes;
        let is_it = |number: &usize| {
            let node = &nodes.all[*number];
            *number != own && node.thing.class == "ModuleScript" && !node.is_package && !self.is_moved(*number)
        };
        // One "Parent" too many or too few.
        let ups = path.steps.iter().take_while(|step| &*step.name == "Parent" && !step.is_child).count();
        let with = |ups: usize| {
            let up = Step { name: "Parent".into(), is_child: false, ..path.steps[0].clone() };
            let steps = std::iter::repeat_n(up, ups).chain(path.steps[step..].iter().cloned());
            match nodes.follow(own, &Path { steps: steps.collect(), ..path.clone() }, &self.moved) {
                End::At(number) => Some(number).filter(is_it),
                _ => None,
            }
        };
        if path.base == Base::Script && ups == step {
            if let Some(other) = ups.checked_sub(1).and_then(with).or_else(|| with(ups + 1)) {
                return Some(other);
            }
        }
        // Only what a package lists is beside it, and in a game the whole rest of a way says enough.
        let is_beside = nodes.is_library && at == 0 && path.base == Base::Script && list.is_some();
        let names: Vec<&str> = path.steps[step..].iter().map(|step| &*step.name).collect();
        if !is_beside && (nodes.is_library || names.len() < 2) {
            return None;
        }
        let is_same = |number: &usize| is_beside || nodes.names(*number).ends_with(&names);
        let all = self.things.get(names.last()?).into_iter().flatten().copied();
        let mut others = all.filter(|number| is_it(number) && is_same(number));
        others.next().filter(|_| others.next().is_none())
    }

    /// `Assets.WeaponSounds.Fire:Clone()`, which can be about any thing.
    fn no_thing(&mut self, own: usize, path: &Path, at: usize, step: usize, found: &Found) -> Option<String> {
        let nodes = self.nodes;
        let goes_up = path.base == Base::Script && path.steps.first().is_some_and(|step| &*step.name == "Parent");
        if goes_up && !nodes.runs_there(own) || self.may_be_there(path, at, step, false) {
            return None;
        }
        let place = &nodes.all[at];
        let (name, rest) = (&*path.steps[step].name, &path.steps[step + 1..]);
        let begin = format!("{} has no \"{name}\".", nodes.shown(at));
        // Nobody means the script itself.
        let beside = place.children.iter().filter(|number| **number != own && nodes.leads_on(**number, rest));
        let beside = beside.map(|number| &*nodes.all[*number].thing.name);
        let beside: Vec<&str> = beside.chain(place.thing.unread.iter().map(|name| &**name)).collect();
        let is_used = |near: &str| found.paths.iter().any(|path| path.steps.iter().any(|step| &*step.name == near));
        let is_slip = |near: &&str| is_slip(name, near, || is_used(near));
        let near = closest(name, beside.iter().copied()).filter(is_slip);
        let likely = || beside.iter().copied().filter(is_slip).filter(|other| is_part(name, other));
        if let Some(near) = near.or_else(|| likely().min_by_key(|other| other.len().abs_diff(name.len()))) {
            return Some(format!("{begin} Did you mean \"{near}\"?"));
        }
        // What a script waits for can be put there by another one.
        if path.steps[step].is_child && self.is_open {
            return None;
        }
        (step..path.steps.len()).rev().find_map(|last| {
            let (home, count) = self.home(own, path, at, step..last)?;
            Some(format!("{begin} {}", elsewhere(&path.steps[last].name, last == step, count, &home)))
        })
    }

    /// Where the thing is that `path` leads to with the step after `before`, if it is clear enough that this one is
    /// meant. Also how many there are.
    fn home(&self, own: usize, path: &Path, at: usize, before: std::ops::Range<usize>) -> Option<(String, usize)> {
        let nodes = self.nodes;
        let (last, rest) = path.steps[before.end..].split_first()?;
        let before = &path.steps[before];
        let is_from_script = path.base == Base::Script;
        let is_other = |number: &usize| {
            (is_from_script || nodes.around(*number).all(|number| number != own)) && nodes.leads_on(*number, rest)
        };
        let all: Vec<usize> = self.things.get(&*last.name).into_iter().flatten().copied().filter(is_other).collect();
        if all.iter().any(|number| self.is_moved(*number)) {
            return None;
        }
        // How many of the names in front of the last one are right.
        let fits = |number: usize| {
            let names = nodes.around(number).skip(1).map(|number| &*nodes.all[number].thing.name);
            names.zip(before.iter().skip(1).rev()).take_while(|(name, step)| *name == &*step.name).count()
        };
        let most = all.iter().map(|number| fits(*number)).max().unwrap_or(0);
        if most > 0 {
            let best: Vec<usize> = all.into_iter().filter(|number| fits(*number) == most).collect();
            return Some((nodes.shown(nodes.all[best[0]].parent?), best.len()));
        }
        // One "Parent" too many or too few, or a folder left out.
        let is_script = |number: usize| is_script(&nodes.all[number]);
        let is_folder = |number: usize| nodes.all[number].thing.class == "Folder";
        let is_close = |number: &&usize| {
            let Some(home) = nodes.all[**number].parent else { return false };
            is_from_script && nodes.around(own).any(|number| number == home)
                || !is_folder(**number) && (nodes.all[home].parent == Some(at) || nodes.all[at].parent == Some(home))
        };
        if let Some(close) = all.iter().find(is_close).filter(|_| before.is_empty()) {
            return Some((nodes.shown(nodes.all[*close].parent?), 1));
        }
        let models =
            self.unread.get(&*last.name).into_iter().flatten().filter(|home| self.has_model(**home, &last.name));
        let homes: Vec<usize> =
            all.iter().filter_map(|number| nodes.all[*number].parent).chain(models.copied()).collect();
        // Folders in different places are often called the same, and git doesn't have those that are empty.
        let is_clear = homes.len() == 1 && !all.iter().any(|number| is_script(*number) || is_folder(*number));
        is_clear.then(|| (nodes.shown(homes[0]), 1))
    }

    /// Whether there is a file with a model of this name, which couldn't be read.
    fn has_model(&self, home: usize, name: &str) -> bool {
        let folder = self.nodes.all[home].thing.folder.as_deref();
        folder.is_some_and(|folder| ["rbxm", "rbxmx"].iter().any(|end| folder.join(format!("{name}.{end}")).is_file()))
    }

    /// `require(Shared)`, where that is a folder.
    fn no_module(&mut self, number: usize, found: &Found) -> Option<String> {
        let (nodes, node) = (self.nodes, &self.nodes.all[number]);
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
        Some(format!("{} is {article} {class}. Only a ModuleScript can be required.", nodes.shown(number)))
    }

    /// `script.Shop.open()`, where nobody loaded the module.
    fn not_loaded(&mut self, own: usize, number: usize, name: &str) -> Option<String> {
        let node = &self.nodes.all[number];
        let is_it = number != own
            && node.thing.class == "ModuleScript"
            && api().member("ModuleScript", name).is_none()
            && self.nodes.named(number, name).next().is_none()
            && !node.thing.unread.iter().any(|other| other.eq_ignore_ascii_case(name))
            && !node.thing.folder.as_deref().is_some_and(|folder| self.around.may_have(folder, name, false))
            && gives((self.source)(number), name);
        let place = self.nodes.shown(number);
        is_it.then(|| format!("\"{name}\" is in what the module {place} gives, not in the module itself. First load it with \"require\"."))
    }
}

fn is_script(node: &Node) -> bool {
    matches!(&*node.thing.class, "ModuleScript" | "Script" | "LocalScript")
}

/// Whether a file is named as only other programs name them: "Shop.local.luau", "Shop.legacy.luau", "init.model.json".
fn is_of_another_program(thing: &Thing) -> bool {
    match &*thing.class {
        "ModuleScript" => [".local", ".legacy"].iter().any(|end| thing.name.ends_with(end)),
        _ => thing.name == "init",
    }
}

/// Whether `near` can be meant where `name` is written. Somebody who uses both of them knows both names. And "Level3" is
/// no slip for "Level2".
fn is_slip(name: &str, near: &str, is_used: impl FnOnce() -> bool) -> bool {
    let letters = |name: &str| name.chars().filter(|sign| !sign.is_ascii_digit()).collect::<String>();
    near.eq_ignore_ascii_case(name) || letters(near) != letters(name) && !is_used()
}

/// Where a thing with the last name of a way is.
fn elsewhere(last: &str, is_last: bool, count: usize, home: &str) -> String {
    match (is_last, count) {
        (true, 1) => format!("There is one in {home}."),
        (true, _) => format!("There is one in other places, such as {home}."),
        (false, 1) => format!("\"{last}\" is in {home}."),
        (false, _) => format!("\"{last}\" is in other places, such as {home}."),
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

/// Whether a word in a name says that this is only there to try something in the project.
fn is_for_trying(word: &str) -> bool {
    const ALL: [&str; 9] = ["test", "spec", "example", "sample", "demo", "story", "stories", "benchmark", "dev"];
    ALL.contains(&word.strip_suffix('s').unwrap_or(word)) || ALL.contains(&word)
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
