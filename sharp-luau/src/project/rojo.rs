//! Reads the folder of a project as Rojo builds a game from it. See <https://rojo.space/docs/v7/sync-details/>.
//!
//! What this doesn't understand is left out and named. Nothing runs, and nothing is written.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Component, Path, PathBuf};

use super::glob::Glob;
use super::{Thing, Tree};
use crate::json::Json;
use crate::lint::roblox::api;

/// Folders inside each other.
const DEEPEST: usize = 100;
/// Larger files are no scripts.
const LARGEST_FILE: u64 = 64 << 20;
/// All texts together: a little more than the check takes.
const LARGEST: usize = 600 << 20;
const MOST_THINGS: usize = 1_000_000;

const USUAL: [&str; 2] = ["default.project.json", "default.project.jsonc"];
const PROJECT: [&str; 2] = [".project.json", ".project.jsonc"];

/// Reads a project from its folder, or from its project file.
///
/// # Errors
/// If there is no project file, or it can't be read.
pub fn read(path: &Path) -> Result<Tree, String> {
    let file = if path.is_dir() { find(path)? } else { path.to_owned() };
    let mut reader = Reader::new(&file);
    let name = file.file_name().and_then(|name| name.to_str()).unwrap_or_default().to_owned();
    let name = PROJECT.iter().find_map(|ending| name.strip_suffix(ending)).unwrap_or(&name).to_owned();
    let project = reader.project_file(&file)?;
    reader.game(&file, &project, &name)
}

/// Reads a folder without a project file as Rojo would do it if somebody put it into ReplicatedStorage.
///
/// # Errors
/// If there is nothing in it.
pub fn read_folder(folder: &Path) -> Result<Tree, String> {
    let project = Json::parse(r#"{"tree": {"$path": "."}}"#).expect("it is written right here");
    let name = folder.file_name().and_then(|name| name.to_str()).unwrap_or("Folder").to_owned();
    // The file isn't there. Its place says which folder the "." means.
    let tree = Reader::new(folder).game(&folder.join(USUAL[0]), &project, &name)?;
    Ok(Tree { is_part: true, ..tree })
}

/// Whether a project file says where the things of a folder go: one in it, in a folder inside, or in one around it.
pub fn has_project(folder: &Path) -> bool {
    fn is_inside(folder: &Path, depth: usize) -> bool {
        let Ok(entries) = std::fs::read_dir(folder) else { return false };
        entries.flatten().any(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => {
                    depth < DEEPEST && !name.starts_with('.') && is_inside(&entry.path(), depth + 1)
                }
                Ok(_) => PROJECT.iter().any(|ending| name.ends_with(ending)),
                Err(_) => false,
            }
        })
    }
    let real = std::fs::canonicalize(folder).unwrap_or_else(|_| folder.to_owned());
    let mut around = real.ancestors().skip(1);
    is_inside(folder, 0) || around.any(|folder| USUAL.iter().any(|name| folder.join(name).is_file()))
}

/// The project file of a folder.
fn find(folder: &Path) -> Result<PathBuf, String> {
    if let Some(usual) = USUAL.iter().map(|name| folder.join(name)).find(|file| file.is_file()) {
        return Ok(usual);
    }
    let entries = std::fs::read_dir(folder).map_err(|e| format!("cannot read {}: {e}", folder.display()))?;
    let is_project = |path: &PathBuf| {
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        PROJECT.iter().any(|ending| name.ends_with(ending)) && path.is_file()
    };
    let mut all: Vec<_> = entries.flatten().map(|entry| entry.path()).filter(is_project).collect();
    all.sort();
    match &all[..] {
        [one] => Ok(one.clone()),
        [] => Err(format!(
            "{} has no Rojo project file, such as default.project.json. \"sharp-luau check\" can look at a folder without one.",
            folder.display()
        )),
        _ => {
            let names: Vec<_> = all.iter().map(|path| path.display().to_string()).collect();
            Err(format!("{} has several project files. Say which one: {}", folder.display(), names.join(", ")))
        }
    }
}

/// How scripts are made from files.
#[derive(Clone, Copy)]
struct Manner {
    /// "x.client.luau" is a LocalScript, and not a Script that runs on players' computers.
    is_legacy: bool,
}

struct Reader {
    tree: Tree,
    /// The folders and project files that are being read, to notice a link that leads back.
    around: Vec<PathBuf>,
    /// Patterns, and the folder that each is about.
    ignored: Vec<(PathBuf, Glob)>,
    size: usize,
    things: usize,
}

impl Reader {
    fn new(file: &Path) -> Self {
        let tree = Tree { file: shown(file), ..Tree::default() };
        Self { tree, around: Vec::new(), ignored: Vec::new(), size: 0, things: 0 }
    }

    /// Everything that a project file says, as a game.
    fn game(mut self, file: &Path, project: &Json, name: &str) -> Result<Tree, String> {
        let root = self.project(file, project, name, &Manner { is_legacy: true });
        let Some(root) = root else { return Err(format!("{}: there is nothing in this project", file.display())) };
        if root.class == "DataModel" {
            self.tree.things = root.children;
        } else {
            // A library, or a plugin. Its scripts have to be somewhere.
            self.tree.note(format!(
                "This project isn't a game but one {}, so it is checked as if it were in ReplicatedStorage",
                root.class
            ));
            self.tree.is_library = true;
            let class = "ReplicatedStorage".to_owned();
            self.tree.things = vec![Thing { name: class.clone(), class, children: vec![root], ..Thing::default() }];
        }
        Ok(self.tree)
    }

    /// The text of a file. Says why, if there is none.
    fn text(&mut self, path: &Path) -> Option<String> {
        let named = shown(path);
        let size = std::fs::metadata(path).map_or(0, |about| about.len());
        if size > LARGEST_FILE || self.size as u64 + size > LARGEST as u64 {
            self.tree.note(format!("{named} is too large"));
            return None;
        }
        match std::fs::read(path) {
            Ok(bytes) => {
                self.size += bytes.len();
                let text = String::from_utf8(bytes).unwrap_or_else(|wrong| {
                    self.tree.note(format!("{named} has signs in it that are no text"));
                    String::from_utf8_lossy(wrong.as_bytes()).into_owned()
                });
                Some(text.replace("\r\n", "\n"))
            }
            Err(error) => {
                self.tree.note(format!("{named} can't be read: {error}"));
                None
            }
        }
    }

    fn json(&mut self, path: &Path) -> Option<Json> {
        let text = self.text(path)?;
        match Json::parse(&plain(&text)) {
            Ok(json) => Some(json),
            Err(why) => {
                let named = shown(path);
                self.tree.note(format!("{named} isn't written as JSON: {why}"));
                None
            }
        }
    }

    fn project_file(&mut self, path: &Path) -> Result<Json, String> {
        let text = std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        let json = Json::parse(&plain(&String::from_utf8_lossy(&text)));
        let json = json.map_err(|why| format!("{} isn't written as JSON: {why}", path.display()))?;
        if matches!(json.get("tree"), Some(Json::Map(_))) {
            Ok(json)
        } else {
            Err(format!("{} has no \"tree\", so it is no Rojo project file", path.display()))
        }
    }

    /// Does something inside a folder or project file, unless that is what is being read already.
    fn within<T>(&mut self, path: &Path, work: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        let real = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
        if self.around.contains(&real) {
            let named = shown(path);
            self.tree.note(format!("{named} leads back to itself"));
            return None;
        }
        if self.around.len() >= DEEPEST {
            self.tree.note(format!("More than {DEEPEST} folders inside each other"));
            return None;
        }
        self.around.push(real);
        let done = work(self);
        self.around.pop();
        done
    }

    fn project(&mut self, file: &Path, project: &Json, name: &str, manner: &Manner) -> Option<Thing> {
        let folder = file.parent().unwrap_or(Path::new("")).to_owned();
        let is_legacy = project.get("emitLegacyScripts").and_then(yes_or_no).unwrap_or(manner.is_legacy);
        let named = shown(file);
        if project.get("syncRules").and_then(Json::list).is_some_and(|rules| !rules.is_empty()) {
            self.tree.note(format!("{named}: \"syncRules\" isn't understood, so files go by Rojo's usual rules"));
        }
        let before = self.ignored.len();
        for pattern in project.get("globIgnorePaths").and_then(Json::list).unwrap_or_default() {
            let Some(pattern) = pattern.text() else { continue };
            match Glob::new(pattern) {
                Some(glob) => self.ignored.push((folder.clone(), glob)),
                None => self.tree.note(format!(
                    "{named}: the pattern \"{pattern}\" isn't understood, so nothing is left out for it"
                )),
            }
        }
        let name = project.get("name").and_then(Json::text).unwrap_or(name);
        let tree = project.get("tree")?;
        let thing = self.within(file, |reader| reader.node(&folder, tree, name, None, &Manner { is_legacy }, 0));
        self.ignored.truncate(before);
        thing
    }

    /// One entry of the tree in a project file.
    fn node(
        &mut self,
        folder: &Path,
        node: &Json,
        name: &str,
        parent: Option<&str>,
        manner: &Manner,
        depth: usize,
    ) -> Option<Thing> {
        let Json::Map(entries) = node else {
            self.tree.note(format!("The entry \"{name}\" of the project file isn't understood"));
            return None;
        };
        let written = node.get("$path");
        let optional = written.and_then(|path| path.get("optional")).and_then(Json::text);
        let path = written.and_then(Json::text).or(optional);
        let found = path.and_then(|path| self.look(&folder.join(path.replace('\\', "/")), None, manner));
        if let (Some(path), None) = (path, &found) {
            // Such as "Packages", before somebody downloaded them.
            let optional = if optional.is_some() { ", and doesn't have to be" } else { "" };
            self.tree.note(format!("\"{path}\" from the project file isn't there or isn't understood{optional}"));
        }
        let is_found = found.is_some();
        let mut thing = found.unwrap_or_default();
        if path.is_some() && !is_found {
            // Whatever belongs there can be a module.
            thing.unread.push("init".into());
        }
        thing.name = clean(name);
        let class = node.get("$className").and_then(Json::text);
        if thing.class.is_empty() || thing.class == "Folder" {
            thing.class = match class.or_else(|| usual_class(name, parent)) {
                Some(class) => class.into(),
                // What the project file itself puts into it is there all the same.
                None if path.is_some() && !is_found && !entries.iter().any(|(name, _)| !name.starts_with('$')) => {
                    return None;
                }
                None => {
                    if !is_found && path.is_none() {
                        self.tree.note(format!("The entry \"{name}\" of the project file doesn't say what it is"));
                    }
                    "Folder".into()
                }
            };
        }
        // Without "$path" Studio's own things stay there too.
        thing.is_whole &= !matches!(node.get("$ignoreUnknownInstances"), Some(Json::Bool(true)));
        set_properties(&mut thing, node.get("$properties"));
        set_attributes(&mut thing, node.get("$attributes"));
        for (child, node) in entries.iter().filter(|(name, _)| !name.starts_with('$')) {
            if depth >= DEEPEST {
                self.tree.note(format!("More than {DEEPEST} entries inside each other"));
                break;
            }
            let class = thing.class.clone();
            match self.node(folder, node, child, Some(&class), manner, depth + 1) {
                Some(child) => thing.children.push(child),
                None => thing.unread.push(clean(child)),
            }
        }
        self.count(1);
        Some(thing)
    }

    fn count(&mut self, more: usize) -> bool {
        self.things += more;
        if self.things == MOST_THINGS + 1 {
            self.tree.note(format!("There are more than {MOST_THINGS} things, and the others are left out"));
        }
        self.things <= MOST_THINGS
    }

    /// What Rojo makes from a file or folder. Nothing for what is no part of the game.
    fn look(&mut self, path: &Path, siblings: Option<&[String]>, manner: &Manner) -> Option<Thing> {
        if self.is_ignored(path) || !self.count(1) {
            return None;
        }
        let about = std::fs::metadata(path).ok()?;
        if about.is_dir() {
            return self.folder(path, manner);
        }
        let name = path.file_name()?.to_str()?.to_owned();
        self.file(path, &name, siblings, manner)
    }

    fn is_ignored(&self, path: &Path) -> bool {
        self.ignored.iter().any(|(folder, glob)| {
            let Ok(path) = path.strip_prefix(folder) else { return false };
            let parts: Vec<_> = path.components().map(|part| part.as_os_str().to_string_lossy()).collect();
            glob.fits(&parts.join("/"))
        })
    }

    fn folder(&mut self, path: &Path, manner: &Manner) -> Option<Thing> {
        // "." and ".." have no name of their own.
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("Folder").to_owned();
        self.within(path, |reader| {
            if let Some(file) = USUAL.iter().map(|name| path.join(name)).find(|file| file.is_file()) {
                return match reader.project_file(&file) {
                    Ok(project) => reader.project(&file, &project, &name, manner),
                    Err(why) => {
                        reader.tree.note(why);
                        None
                    }
                };
            }
            let entries = match std::fs::read_dir(path) {
                Ok(entries) => entries,
                Err(error) => {
                    let named = shown(path);
                    reader.tree.note(format!("{named} can't be read: {error}"));
                    return None;
                }
            };
            let mut names: Vec<String> = Vec::new();
            for entry in entries.flatten() {
                match entry.file_name().into_string() {
                    Ok(name) => names.push(name),
                    Err(name) => reader.tree.note(format!("The name of {} is no text", name.to_string_lossy())),
                }
            }
            names.sort_unstable();
            let mut init: Vec<_> = names.iter().filter(|name| init_place(name).is_some()).cloned().collect();
            init.sort_by_key(|name| init_place(name));
            if init.len() > 1 {
                let named = shown(path);
                reader.tree.note(format!("{named} has both {} and {}, and only the first is used", init[0], init[1]));
            }
            let mut thing = match init.first() {
                Some(file) => reader.file(&path.join(file), file, None, manner).unwrap_or_default(),
                None => Thing { class: "Folder".into(), ..Thing::default() },
            };
            thing.name = clean(&name);
            thing.is_whole = true;
            thing.folder = Some(path.to_owned());
            for name in names.iter().filter(|name| init_place(name).is_none() && !name.starts_with('.')) {
                match reader.look(&path.join(name), Some(&names), manner) {
                    Some(child) => thing.children.push(child),
                    None => thing.unread.push(clean(stem(name))),
                }
            }
            for meta in ["init.meta.json", "init.meta.jsonc", ".data.json"] {
                if names.iter().any(|name| name == meta) {
                    reader.meta(&path.join(meta), &mut thing);
                }
            }
            Some(thing)
        })
    }

    /// More about a thing, in a file next to it or in it.
    fn meta(&mut self, path: &Path, thing: &mut Thing) {
        let Some(meta) = self.json(path) else { return };
        if let (Some(class), "Folder") = (meta.get("className").and_then(Json::text), &*thing.class) {
            thing.class = class.into();
        }
        let is_kept = |name| matches!(meta.get(name), Some(Json::Bool(true)));
        thing.is_whole &= !is_kept("ignoreUnknownInstances") && !is_kept("keepUnknowns");
        set_properties(thing, meta.get("properties"));
        set_attributes(thing, meta.get("attributes"));
    }

    fn file(&mut self, path: &Path, name: &str, siblings: Option<&[String]>, manner: &Manner) -> Option<Thing> {
        let ends = |endings: &[&str]| endings.iter().find_map(|ending| name.strip_suffix(ending));
        let mut thing = Thing { is_whole: true, ..Thing::default() };
        let script = |class: &str, run: Option<&str>| Thing {
            class: class.into(),
            run: run.map(Into::into),
            is_whole: true,
            file: Some(shown(path)),
            ..Thing::default()
        };
        let mut is_script = true;
        let stem = if let Some(stem) = ends(&[".server.luau", ".server.lua"]) {
            thing = script("Script", (!manner.is_legacy).then_some("Server"));
            stem
        } else if let Some(stem) = ends(&[".client.luau", ".client.lua"]) {
            thing = if manner.is_legacy { script("LocalScript", None) } else { script("Script", Some("Client")) };
            stem
        } else if let Some(stem) = ends(&[".plugin.luau", ".plugin.lua"]) {
            thing = script("Script", Some("Plugin"));
            stem
        } else if let Some(stem) = ends(&[".luau", ".lua"]) {
            thing = script("ModuleScript", None);
            stem
        } else {
            is_script = false;
            if ends(&[".meta.json", ".meta.jsonc"]).is_some() {
                return None;
            } else if let Some(stem) = ends(&PROJECT) {
                return match self.project_file(path) {
                    Ok(project) => self.project(path, &project, stem, manner),
                    Err(why) => {
                        self.tree.note(why);
                        None
                    }
                };
            } else if let Some(stem) = ends(&[".model.json", ".model.jsonc"]) {
                let model = self.json(path)?;
                thing = self.model(&model, 0)?;
                stem
            } else if let Some(stem) = ends(&[".json", ".jsonc"]) {
                thing.class = "ModuleScript".into();
                let mut source = String::from(UNKNOWN);
                if let Some(json) = self.json(path) {
                    source = "return ".into();
                    write_value(&json, &mut source);
                }
                thing.source = Some(source);
                thing.file = Some(shown(path));
                stem
            } else if let Some(stem) = ends(&[".toml", ".yaml", ".yml"]) {
                thing.class = "ModuleScript".into();
                thing.source = Some(UNKNOWN.into());
                thing.file = Some(shown(path));
                self.tree.note("The values in .toml and .yaml files aren't read, only that there is a module");
                stem
            } else if let Some(stem) = ends(&[".csv"]) {
                thing.class = "LocalizationTable".into();
                stem
            } else if let Some(stem) = ends(&[".txt"]) {
                thing.class = "StringValue".into();
                stem
            } else {
                if ends(&[".rbxm", ".rbxmx"]).is_some() {
                    self.tree.note("Models in .rbxm and .rbxmx files aren't read, so scripts in them aren't checked");
                }
                return None;
            }
        };
        if is_script {
            thing.source = Some(self.text(path)?);
        }
        thing.name = clean(stem);
        for ending in [".meta.json", ".meta.jsonc"] {
            let meta = format!("{stem}{ending}");
            if stem != "init" && siblings.is_some_and(|all| all.contains(&meta)) {
                self.meta(&path.with_file_name(meta), &mut thing);
            }
        }
        Some(thing)
    }

    /// A thing that is written as JSON, in a ".model.json".
    fn model(&mut self, model: &Json, depth: usize) -> Option<Thing> {
        let one = |small: &str, large: &str| model.get(small).or_else(|| model.get(large));
        let class = one("className", "ClassName").and_then(Json::text);
        if class.is_none() || depth > DEEPEST || !self.count(1) {
            self.tree.note("A part of a .model.json file isn't understood");
            return None;
        }
        let name = one("name", "Name").and_then(Json::text).or(class);
        let mut thing = Thing {
            name: clean(name.unwrap_or_default()),
            class: class.unwrap_or_default().into(),
            is_whole: true,
            ..Thing::default()
        };
        set_properties(&mut thing, one("properties", "Properties"));
        set_attributes(&mut thing, one("attributes", "Attributes"));
        for child in one("children", "Children").and_then(Json::list).unwrap_or_default() {
            thing.children.extend(self.model(child, depth + 1));
        }
        Some(thing)
    }
}

/// What a thing would be called that Rojo makes from a file with this name.
fn stem(name: &str) -> &str {
    let is_known = |ending: &&&str| name.ends_with(**ending);
    match ENDINGS.iter().filter(is_known).max_by_key(|ending| ending.len()) {
        Some(ending) => &name[..name.len() - ending.len()],
        None => name.rsplit_once('.').map_or(name, |(stem, _)| stem),
    }
}

/// The name of a file as somebody would write it: "src/a.luau" and not "./lib/../src/a.luau".
pub fn shown(path: &Path) -> String {
    let mut parts: Vec<String> = Vec::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir if parts.last().is_some_and(|last| last != "..") && parts != [""] => _ = parts.pop(),
            Component::RootDir => parts.push(String::new()),
            _ => parts.push(part.as_os_str().to_string_lossy().into_owned()),
        }
    }
    parts.join("/")
}

/// The scripts that a folder becomes: "init.luau", and ".src.luau" or once ".source.luau" in Argon. What stands behind
/// them is in the order in which Rojo looks for it.
const INIT: [&str; 3] = ["init", ".src", ".source"];
const INIT_ENDINGS: [&str; 8] = [
    ".luau",
    ".lua",
    ".server.luau",
    ".server.lua",
    ".client.luau",
    ".client.lua",
    ".plugin.luau",
    ".plugin.lua",
];

/// How early such a file is looked for. Nothing for every other file.
fn init_place(name: &str) -> Option<(usize, usize)> {
    INIT.iter().enumerate().find_map(|(place, init)| {
        let ending = name.strip_prefix(init)?;
        Some((place, INIT_ENDINGS.iter().position(|one| *one == ending)?))
    })
}

/// What Rojo takes away from the name of a file.
const ENDINGS: [&str; 22] = [
    ".server.luau",
    ".server.lua",
    ".client.luau",
    ".client.lua",
    ".plugin.luau",
    ".plugin.lua",
    ".luau",
    ".lua",
    ".meta.json",
    ".meta.jsonc",
    ".model.json",
    ".model.jsonc",
    ".project.json",
    ".project.jsonc",
    ".json",
    ".jsonc",
    ".rbxmx",
    ".rbxm",
    ".toml",
    ".yaml",
    ".csv",
    ".txt",
];

/// A module that gives something, and nobody knows what.
pub(super) const UNKNOWN: &str = "return game:GetService(\"HttpService\"):JSONDecode(...)";

/// What the plugin can't send as text is left out there too.
fn clean(name: &str) -> String {
    name.replace('\0', "")
}

fn yes_or_no(value: &Json) -> Option<bool> {
    if let Json::Bool(is_on) = value {
        Some(*is_on)
    } else {
        None
    }
}

/// The class of an entry that doesn't say it, because of its name.
fn usual_class<'a>(name: &'a str, parent: Option<&str>) -> Option<&'a str> {
    let is_known = match parent {
        None | Some("DataModel") => api().types.get(name).is_some_and(|ty| ty.service),
        Some("StarterPlayer") => matches!(name, "StarterPlayerScripts" | "StarterCharacterScripts"),
        Some("Workspace") => name == "Terrain",
        _ => false,
    };
    is_known.then_some(name)
}

/// The value itself, also where its kind is written around it: `{"String": "x"}`.
fn unwrapped<'a>(value: &'a Json, kinds: &[&str]) -> &'a Json {
    match value {
        Json::Map(entries) => match &entries[..] {
            [(kind, inner)] if kinds.contains(&kind.as_str()) => inner,
            _ => value,
        },
        _ => value,
    }
}

const PLAIN_KINDS: [&str; 6] = ["String", "Bool", "Float32", "Float64", "Int32", "Int64"];

fn set_attributes(thing: &mut Thing, attributes: Option<&Json>) {
    let Some(Json::Map(all)) = attributes else { return };
    for (name, value) in all {
        let value = unwrapped(value, &PLAIN_KINDS);
        if matches!(value, Json::Text(_) | Json::Number(_) | Json::Bool(_)) {
            thing.attributes.retain(|(known, _)| known != name);
            thing.attributes.push((name.clone(), value.clone()));
        }
    }
}

/// Only those that matter for a check.
fn set_properties(thing: &mut Thing, properties: Option<&Json>) {
    let Some(Json::Map(all)) = properties else { return };
    let is_script = matches!(&*thing.class, "Script" | "LocalScript" | "ModuleScript");
    for (name, value) in all {
        let value = unwrapped(value, &PLAIN_KINDS);
        match (&**name, value) {
            ("Tags", _) => {
                let tags = unwrapped(value, &["Tags"]).list().unwrap_or_default();
                thing.tags.extend(tags.iter().filter_map(Json::text).map(clean));
                thing.tags.sort();
                thing.tags.dedup();
            }
            ("Attributes", _) => set_attributes(thing, Some(unwrapped(value, &["Attributes"]))),
            ("Source", Json::Text(text)) if is_script => thing.source = Some(text.clone()),
            ("Disabled", Json::Bool(is_off)) => thing.enabled = Some(!is_off),
            ("Enabled", Json::Bool(is_on)) if is_script => thing.enabled = Some(*is_on),
            ("RunContext", Json::Text(run)) if is_script => thing.run = Some(run.clone()),
            ("RunContext", _) if is_script => {
                let run = unwrapped(value, &["Enum"]).index();
                let run = run.and_then(|run| ["Legacy", "Server", "Client", "Plugin"].get(run));
                thing.run = run.map(|run| (*run).into()).or(thing.run.take());
            }
            _ => {}
        }
    }
}

fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for sign in text.chars() {
        match sign {
            '"' | '\\' => out.extend(['\\', sign]),
            '\n' => out += "\\n",
            _ if sign.is_control() => out += &format!("\\u{{{:x}}}", sign as u32),
            _ => out.push(sign),
        }
    }
    out.push('"');
    out
}

/// JSON as a value in Luau, as Rojo does it.
fn write_value(json: &Json, out: &mut String) {
    match json {
        Json::Null => out.push_str("nil"),
        Json::Bool(is) => _ = write!(out, "{is}"),
        Json::Number(number) => _ = write!(out, "{number:?}"),
        Json::Text(text) => *out += &quoted(text),
        Json::List(all) => {
            out.push('{');
            for one in all {
                write_value(one, out);
                out.push_str(", ");
            }
            out.push('}');
        }
        Json::Map(all) => {
            out.push('{');
            // The same name twice is one field.
            let all: BTreeMap<_, _> = all.iter().map(|(name, value)| (name, value)).collect();
            for (name, value) in all {
                *out += &format!("[{}] = ", quoted(name));
                write_value(value, out);
                out.push_str(", ");
            }
            out.push('}');
        }
    }
}

/// JSON without the notes and the commas at the end that many people write. Every line stays where it is.
pub fn plain(text: &str) -> String {
    let text = text.trim_start_matches('\u{feff}');
    let mut out = String::with_capacity(text.len());
    let mut signs = text.char_indices().peekable();
    // Where a comma stands that could be the last one.
    let mut comma = None;
    while let Some((at, sign)) = signs.next() {
        match sign {
            '"' => {
                comma = None;
                out.push(sign);
                while let Some((_, sign)) = signs.next() {
                    out.push(sign);
                    match sign {
                        '"' => break,
                        '\\' => out.extend(signs.next().map(|(_, sign)| sign)),
                        _ => {}
                    }
                }
            }
            '/' if text[at..].starts_with("//") => {
                while signs.peek().is_some_and(|(_, sign)| *sign != '\n') {
                    signs.next();
                }
            }
            '/' if text[at..].starts_with("/*") => {
                let end = text[at + 2..].find("*/").map_or(text.len(), |end| at + 2 + end + 2);
                while let Some((_, sign)) = signs.next_if(|(at, _)| *at < end) {
                    out.extend((sign == '\n').then_some('\n'));
                }
            }
            ',' => {
                comma = Some(out.len());
                out.push(sign);
            }
            '}' | ']' => {
                if let Some(at) = comma.take() {
                    out.replace_range(at..=at, " ");
                }
                out.push(sign);
            }
            _ => {
                if !sign.is_whitespace() {
                    comma = None;
                }
                out.push(sign);
            }
        }
    }
    out
}
