//! One game as it was when the plugin last looked: its scripts, and the things around them that matter for a check.
//!
//! The plugin gives every thing a number that stays the same for as long as Studio is open, whatever happens to its
//! name or place. So two things with the same name in the same folder stay two things. The full name of a script is
//! worked out here: a folder with a new name is one small message, and not every script in it once more.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use super::{refuse, Refusal, MISSING};
use crate::game::session::uses::Names;
use crate::game::session::Item;
use crate::game::side::Runs;
use crate::json::{map, Json};
use crate::own::facts;
use crate::uses;

/// What Studio says about a thing, apart from what only scripts have.
#[derive(Default)]
struct Thing {
    name: String,
    class: String,
    /// The thing it is in. Nothing for the outermost ones, such as Workspace.
    parent: Option<usize>,
    /// What an ObjectValue points to.
    value: Option<usize>,
    tags: Vec<String>,
    /// Names and values. Only plain values: texts, numbers, and yes or no.
    attributes: Vec<(String, Json)>,
    script: Option<Text>,
}

/// What only a script has.
#[derive(Default)]
struct Text {
    /// Shared with the session that checks it.
    source: Arc<str>,
    /// Goes up with each change of the text. A finding names it, so that nobody shows it for a newer text.
    version: usize,
    context: Option<String>,
    enabled: Option<bool>,
    /// From plugins that work out the full name themselves (protocol 3).
    path: Option<String>,
}

/// What a check needs to know about each script, in the order of their numbers.
pub struct Scripts {
    pub items: Vec<Item>,
    /// The version of the text of each.
    versions: Vec<usize>,
}

/// One thing with another name or in another place, or without a place if it is gone. Only for looking what that does.
pub struct Otherwise {
    pub id: usize,
    pub to: Option<(String, Option<usize>)>,
}

impl Scripts {
    /// The full name of a script, and the version of its text.
    pub fn about(&self, number: usize) -> (&str, usize) {
        let at = self.items.binary_search_by_key(&number, |item| item.number).expect("only scripts of this check");
        (&self.items[at].path, self.versions[at])
    }
    pub fn source(&self, number: usize) -> &str {
        let at = self.items.binary_search_by_key(&number, |item| item.number).expect("only scripts of this check");
        &self.items[at].source
    }
}

/// A change that the program and the plugin would understand differently. The plugin then sends everything again.
pub fn out_of_step<T>() -> Result<T, Refusal> {
    refuse(409, "The plugin and the checker program lost track of each other. Check your game again.")
}

#[derive(Default)]
pub struct Snapshot {
    things: BTreeMap<usize, Thing>,
    /// Goes up each time the plugin sends what changed.
    revision: usize,
    scripts: usize,
    /// How many bytes all of it takes, roughly.
    size: usize,
}

impl Snapshot {
    pub fn revision(&self) -> usize {
        self.revision
    }

    pub fn scripts(&self) -> usize {
        self.scripts
    }

    pub fn size(&self) -> usize {
        self.size
    }

    /// Changes what is known. Either everything in the message counts, or nothing.
    pub fn change(&mut self, body: &Json) -> Result<(), Refusal> {
        // Nobody sends one twice at the same time, but a request can be late.
        let revision = number_or(body, "revision", self.revision)?;
        if revision < self.revision {
            return out_of_step();
        }
        let list = |name| match body.get(name) {
            Some(value) => value.list().ok_or(()),
            None => Ok(&[][..]),
        };
        let (Some(scripts), Ok(objects), Ok(gone)) =
            (body.get("scripts").and_then(Json::list), list("objects"), list("remove"))
        else {
            return refuse(400, MISSING);
        };
        let Some(gone) = gone.iter().map(Json::index).collect::<Option<Vec<_>>>() else { return refuse(400, MISSING) };
        let mut new = Vec::with_capacity(scripts.len() + objects.len());
        for (entry, is_script) in scripts.iter().map(|entry| (entry, true)).chain(objects.iter().map(|e| (e, false))) {
            let Some((id, thing)) = read(entry, is_script) else { return refuse(400, MISSING) };
            let has_source = entry.get("source").is_some();
            if is_script && !has_source {
                // The text is the same as before, if this is about the same text.
                let known = self.things.get(&id).and_then(|old| old.script.as_ref());
                let version = thing.script.as_ref().map(|text| text.version);
                if known.map(|text| text.version) != version || gone.contains(&id) {
                    return out_of_step();
                }
            }
            new.push((id, thing, has_source));
        }
        let mut ids: Vec<_> = new.iter().map(|(id, ..)| *id).collect();
        ids.sort_unstable();
        if ids.windows(2).any(|two| two[0] == two[1]) {
            return refuse(400, MISSING);
        }
        self.revision = revision;
        for id in gone {
            self.take(id);
        }
        for (id, mut thing, has_source) in new {
            let old = self.take(id);
            if let (false, Some(text), Some(old)) = (has_source, &mut thing.script, old.and_then(|old| old.script)) {
                text.source = old.source;
            }
            self.size += size(&thing);
            self.scripts += usize::from(thing.script.is_some());
            self.things.insert(id, thing);
        }
        Ok(())
    }

    fn take(&mut self, id: usize) -> Option<Thing> {
        let old = self.things.remove(&id)?;
        self.size -= size(&old);
        self.scripts -= usize::from(old.script.is_some());
        Some(old)
    }

    /// Refuses what is about another state of the game.
    pub fn is_about(&self, body: &Json) -> Result<(), Refusal> {
        let is_same = number_or(body, "revision", self.revision)? == self.revision
            && number_or(body, "count", self.scripts)? == self.scripts;
        if is_same {
            Ok(())
        } else {
            out_of_step()
        }
    }

    /// The scripts, ready for a check. `body` says which state of the game it is about.
    pub fn read(&self, body: &Json) -> Result<Scripts, Refusal> {
        self.is_about(body)?;
        let mut all = self.read_as(None)?;
        if let Some(Json::Bool(true)) = body.get("unseen") {
            all.items.iter_mut().for_each(|item| item.runs.has_unseen = true);
        }
        if let Some(Json::Bool(true)) = body.get("part") {
            all.items.iter_mut().for_each(|item| item.runs.is_part = true);
        }
        Ok(all)
    }

    /// The scripts as they would be if one thing were somewhere else.
    pub fn read_as(&self, other: Option<&Otherwise>) -> Result<Scripts, Refusal> {
        let mut all = Scripts { items: Vec::with_capacity(self.scripts), versions: Vec::with_capacity(self.scripts) };
        for (id, thing) in &self.things {
            let Some(text) = &thing.script else { continue };
            if other.is_some_and(|other| other.to.is_none() && self.is_in(*id, other.id)) {
                continue;
            }
            let Some((path, service)) = self.place(*id, thing, text, other) else { return out_of_step() };
            all.items.push(Item {
                number: *id,
                name: thing.name.as_str().into(),
                runs: Runs::new(&thing.class, text.context.as_deref(), text.enabled, Some(service)).at(&path),
                path: path.into(),
                source: text.source.clone(),
            });
            all.versions.push(text.version);
        }
        Ok(all)
    }

    /// The full name of a script, and what the outermost thing around it is. Nothing if a part of the way is missing.
    fn place<'a>(
        &'a self,
        id: usize,
        thing: &'a Thing,
        text: &'a Text,
        other: Option<&'a Otherwise>,
    ) -> Option<(String, &'a str)> {
        if let Some(path) = &text.path {
            return Some((path.clone(), path.split('.').next().unwrap_or_default()));
        }
        let (names, outermost) = self.way(id, other)?;
        let names: Vec<&str> = names.into_iter().map(shown).collect();
        // The class, because a service can have another name.
        Some((names.join("."), if names.len() == 1 { &thing.class } else { outermost }))
    }

    /// The names on the way to a thing, and the class of the outermost one.
    fn way<'a>(&'a self, id: usize, other: Option<&'a Otherwise>) -> Option<(Vec<&'a str>, &'a str)> {
        let (mut id, mut names) = (id, Vec::new());
        loop {
            let thing = self.things.get(&id)?;
            let moved = other.filter(|other| other.id == id).and_then(|other| other.to.as_ref());
            let (name, parent) = moved.map_or((&thing.name, thing.parent), |(name, parent)| (name, *parent));
            names.push(name.as_str());
            match parent {
                Some(parent) => id = parent,
                None => {
                    names.reverse();
                    return Some((names, &thing.class));
                }
            }
            if names.len() > self.things.len() {
                return None; // It goes round in a circle.
            }
        }
    }

    /// Whether a thing is this one, or in it.
    pub fn is_in(&self, id: usize, around: usize) -> bool {
        let (mut now, mut left) = (Some(id), self.things.len());
        while let Some(id) = now.filter(|_| left > 0) {
            if id == around {
                return true;
            }
            now = self.things.get(&id).and_then(|thing| thing.parent);
            left -= 1;
        }
        false
    }

    /// The names on the way to a thing, as a script would write them. A service is found by its class.
    pub fn names(&self, id: usize, other: Option<&Otherwise>) -> Option<Vec<Arc<str>>> {
        let path = self.things.get(&id)?.script.as_ref().and_then(|text| text.path.as_deref());
        if let Some(path) = path {
            return Some(path.split('.').map(Arc::from).collect());
        }
        let (names, class) = self.way(id, other)?;
        let mut names: Vec<Arc<str>> = names.into_iter().map(Arc::from).collect();
        if names.len() > 1 && !class.is_empty() && class != "Folder" {
            names[0] = class.into();
        }
        Some(names)
    }

    /// The names on the way to each script.
    pub fn all_names(&self, other: Option<&Otherwise>) -> Names {
        let scripts = self.things.iter().filter(|(_, thing)| thing.script.is_some());
        let is_there = |id: usize| !other.is_some_and(|other| other.to.is_none() && self.is_in(id, other.id));
        let scripts = scripts.filter(|(id, _)| is_there(**id));
        Arc::new(scripts.filter_map(|(id, _)| Some((*id, self.names(*id, other)?))).collect())
    }

    /// A thing, as somebody can ask about it.
    pub fn thing(&self, id: usize) -> Option<uses::Thing> {
        let names = self.names(id, None)?;
        let (mut now, mut has_twin, mut left) = (id, false, self.things.len());
        while let Some(thing) = self.things.get(&now).filter(|_| left > 0) {
            has_twin |=
                self.things.iter().any(|(id, one)| *id != now && one.parent == thing.parent && one.name == thing.name);
            let Some(parent) = thing.parent else { break };
            now = parent;
            left -= 1;
        }
        let script = self.things.get(&id)?.script.is_some().then_some(id);
        Some(uses::Thing { names, has_twin, script })
    }

    /// The number of the thing with these names on the way, from the service on.
    pub fn find(&self, names: &[Arc<str>]) -> Option<usize> {
        let (first, rest) = names.split_first()?;
        let is_it = |thing: &Thing| thing.parent.is_none() && (thing.class == **first || thing.name == **first);
        let mut now = self.things.iter().find(|(_, thing)| is_it(thing)).map(|(id, _)| *id)?;
        for name in rest {
            now = self.child(Some(now), name)?;
        }
        Some(now)
    }

    /// The name and the parent of a thing.
    pub fn place_of(&self, id: usize) -> Option<(&str, Option<usize>)> {
        self.things.get(&id).map(|thing| (thing.name.as_str(), thing.parent))
    }

    /// The thing with this name that is right in another one.
    pub fn child(&self, parent: Option<usize>, name: &str) -> Option<usize> {
        self.things.iter().find(|(_, thing)| thing.parent == parent && thing.name == name).map(|(id, _)| *id)
    }

    pub fn scripts_of(&self, class: &str) -> HashSet<usize> {
        self.things.iter().filter(|(_, thing)| *thing.class == *class).map(|(id, _)| *id).collect()
    }

    pub fn is_called(&self, name: &str) -> bool {
        self.things.values().any(|thing| thing.name.eq_ignore_ascii_case(name))
    }

    /// Everything that is known, for the rules of a person. In the order of their places.
    pub fn things(&self) -> Vec<facts::Thing> {
        let thing = |(id, thing): (&usize, &Thing)| {
            let nothing = Text::default();
            let text = thing.script.as_ref();
            let (path, _) = self.place(*id, thing, text.unwrap_or(&nothing), None)?;
            Some(facts::Thing {
                id: *id,
                class: thing.class.clone(),
                name: thing.name.clone(),
                path,
                parent: thing.parent,
                tags: thing.tags.clone(),
                attributes: thing.attributes.clone(),
                kind: text.and_then(|text| facts::Kind::of(&thing.class, text.context.as_deref())),
            })
        };
        let mut all: Vec<_> = self.things.iter().filter_map(thing).collect();
        all.sort_by(|one, other| (&one.path, one.id).cmp(&(&other.path, other.id)));
        all
    }

    /// Everything that is known, apart from the texts. For tests, and for looking what went wrong.
    pub fn show(&self) -> Json {
        let (mut scripts, mut objects) = (Vec::new(), Vec::new());
        for (id, thing) in &self.things {
            let mut entry: Vec<(String, Json)> = Vec::new();
            let mut add = |name: &str, value: Option<Json>| entry.extend(value.map(|value| (name.to_owned(), value)));
            let tags: Vec<_> = thing.tags.iter().map(|tag| tag.as_str().into()).collect();
            add("id", Some((*id).into()));
            add("name", Some(thing.name.as_str().into()));
            add("class", Some(thing.class.as_str().into()));
            add("parent", thing.parent.map(Json::from));
            add("value", thing.value.map(Json::from));
            add("tags", (!tags.is_empty()).then_some(Json::List(tags)));
            add("attributes", (!thing.attributes.is_empty()).then(|| Json::Map(thing.attributes.clone())));
            if let Some(text) = &thing.script {
                add("text", Some(text.version.into()));
                add("run", text.context.as_deref().map(Json::from));
                add("enabled", text.enabled.map(Json::Bool));
                add("path", self.place(*id, thing, text, None).map(|(path, _)| path.as_str().into()));
            }
            if thing.script.is_some() { &mut scripts } else { &mut objects }.push(Json::Map(entry));
        }
        let lists = [("scripts", Json::List(scripts)), ("objects", Json::List(objects))];
        let [scripts, objects] = lists;
        map([("revision", self.revision.into()), scripts, objects])
    }
}

/// The same words as in src/Paths.luau, because an ignored problem is kept by its place.
fn shown(name: &str) -> &str {
    let is_blank = name.bytes().all(|byte| byte == b' ' || (b'\t'..=b'\r').contains(&byte));
    if is_blank {
        "(blank name)"
    } else {
        name
    }
}

fn size(thing: &Thing) -> usize {
    let value = |value: &Json| value.text().map_or(8, str::len);
    let texts = thing.script.as_ref().map_or(0, |text| text.source.len() + text.path.as_ref().map_or(0, String::len));
    let attributes = thing.attributes.iter().map(|(name, it)| name.len() + value(it)).sum::<usize>();
    let tags = thing.tags.iter().map(String::len).sum::<usize>();
    size_of::<Thing>() + thing.name.len() + thing.class.len() + texts + attributes + tags
}

/// A number that can be left out.
fn number_or(body: &Json, name: &str, usual: usize) -> Result<usize, Refusal> {
    match body.get(name) {
        Some(value) => value.index().map_or_else(|| refuse(400, MISSING), Ok),
        None => Ok(usual),
    }
}

/// A value that can be left out, but must not be something else. The outer `None` is for a wrong one.
fn maybe<'a, T>(entry: &'a Json, name: &str, read: impl Fn(&'a Json) -> Option<T>) -> Option<Option<T>> {
    match entry.get(name) {
        Some(value) => read(value).map(Some),
        None => Some(None),
    }
}

fn read(entry: &Json, is_script: bool) -> Option<(usize, Thing)> {
    let text = |value: &Json| value.text().map(str::to_owned);
    let plain = |(name, value): &(String, Json)| match value {
        Json::Text(_) | Json::Number(_) | Json::Bool(_) => Some((name.clone(), value.clone())),
        _ => None,
    };
    let path = maybe(entry, "path", text)?;
    let script = if is_script {
        let source = maybe(entry, "source", text)?;
        if source.is_none() && path.is_some() {
            return None; // Protocol 3 always has both.
        }
        Some(Text {
            source: source.unwrap_or_default().into(),
            version: maybe(entry, "text", Json::index)?.unwrap_or(0),
            context: maybe(entry, "run", text)?,
            enabled: maybe(entry, "enabled", |value| match value {
                Json::Bool(is_on) => Some(*is_on),
                _ => None,
            })?,
            path,
        })
    } else {
        None
    };
    let is_old = script.as_ref().is_some_and(|text| text.path.is_some());
    let class = maybe(entry, "class", text)?;
    if class.is_none() && !is_old {
        return None;
    }
    let tags = maybe(entry, "tags", |tags| tags.list()?.iter().map(text).collect::<Option<Vec<_>>>())?;
    let attributes = maybe(entry, "attributes", |all| match all {
        Json::Map(all) => all.iter().map(plain).collect::<Option<Vec<_>>>(),
        // An empty table in Luau can be either.
        Json::List(all) if all.is_empty() => Some(Vec::new()),
        _ => None,
    })?;
    let thing = Thing {
        name: text(entry.get("name")?)?,
        class: class.unwrap_or_default(),
        parent: maybe(entry, "parent", Json::index)?,
        value: maybe(entry, "value", Json::index)?,
        tags: tags.unwrap_or_default(),
        attributes: attributes.unwrap_or_default(),
        script,
    };
    Some((entry.get("id")?.index()?, thing))
}
