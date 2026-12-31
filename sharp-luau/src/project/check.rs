//! Hands a game to the same server that the plugin talks to, and sorts out what comes back.

use std::collections::{HashMap, HashSet};

use super::absent::Outline;
use super::rojo::UNKNOWN;
use super::{Thing, Tree};
use crate::game::timings;
use crate::json::Json;
use crate::own::settings::Settings;
use crate::room::Mode;
use crate::server::{Server, PROTOCOL};

/// What a person wants from a check.
#[derive(Default)]
pub struct Wishes {
    /// The text that the plugin exports.
    pub settings: Option<String>,
    pub mode: Mode,
    /// Also what could be tidied up.
    pub hints: bool,
}

/// A place in a script.
#[derive(Clone, Debug)]
pub struct Place {
    /// In the game.
    pub place: String,
    /// On the disk, if it is known.
    pub file: Option<String>,
    pub line: Option<usize>,
    pub code: Option<String>,
    pub says: Option<String>,
}

/// Something that was found.
#[derive(Clone, Debug)]
pub struct Finding {
    pub rule: String,
    pub label: String,
    pub sure: String,
    pub title: String,
    pub why: String,
    pub todo: String,
    pub note: Option<String>,
    pub at: Place,
    /// The lines that lead to it.
    pub steps: Vec<Place>,
    /// Stays the same when lines above it change. Each finding of a game has another one.
    pub key: String,
    /// It was there before, according to an older report.
    pub is_known: bool,
}

/// All that a check says about a game.
#[derive(Default)]
pub struct Checked {
    /// The project file, or the place.
    pub game: String,
    pub scripts: usize,
    /// First what the person wants first, then the labels in their order.
    pub findings: Vec<Finding>,
    /// What the settings hide, and how often.
    pub hidden: Vec<(String, usize)>,
    pub notes: Vec<String>,
    /// The findings say whether an older report has them too.
    pub is_compared: bool,
}

/// The program takes a game in parts like these.
const PART: usize = 2 << 20;

/// Checks a game.
///
/// # Errors
/// If the settings are wrong, or the game is too large. The text says why.
pub fn check(tree: Tree, wishes: &Wishes) -> Result<Checked, String> {
    let settings = match &wishes.settings {
        Some(text) => {
            let read = Settings::read(text);
            let told = |all: Vec<crate::own::read::Problem>| {
                let all: Vec<_> = all.iter().map(ToString::to_string).collect();
                format!("The settings have mistakes, so nothing was checked.\n{}", all.join("\n"))
            };
            Some(read.map_err(told)?)
        }
        None => None,
    };
    let file = tree.file.clone();
    let notes = tree.told();
    let is_missing =
        |note: &String| note.contains(".rbxm") || note.contains("isn't there") && !note.contains("doesn't have to be");
    let has_unseen = notes.iter().any(is_missing);
    let is_whole = !notes.iter().any(|note| note.contains(".rbxm"));
    let is_part = tree.is_part;
    // Without a project, nobody knows how the folders are called in the game.
    let outline = (!is_part).then(|| Outline::new(&tree));
    let (game, sent) = Asked::new(tree, outline)?;
    let texts = |all: &[String]| Json::List(all.iter().map(|one| one.as_str().into()).collect());
    let mut body = vec![
        ("numbers", texts(&sent.numbers)),
        ("items", Json::List(Vec::new())),
        ("interpreter", wishes.mode.name().into()),
        ("hints", Json::Bool(wishes.hints)),
        ("unseen", Json::Bool(has_unseen)),
        ("part", Json::Bool(is_part)),
        ("complete", texts(if is_whole { &sent.complete } else { &[] })),
    ];
    body.extend(wishes.settings.as_deref().map(|text| ("settings", text.into())));
    let answer = game.ask("/check", body)?;
    Ok(Checked { game: file, ..sent.sort_out(&answer, settings.as_ref(), notes) })
}

/// A server that knows a game.
pub(super) struct Asked {
    server: Server,
    check: Json,
}

impl Asked {
    pub(super) fn new(tree: Tree, outline: Option<Outline>) -> Result<(Self, Sent), String> {
        let mut game = Self { server: Server::default().with_outline(outline), check: Json::Null };
        let protocol = || Json::from(PROTOCOL);
        let start =
            game.ask("/start", vec![("protocol", protocol()), ("oldest", protocol()), ("window", "disk".into())])?;
        game.check = start.get("check").cloned().unwrap_or(Json::Null);
        let mut sent = Sent::default();
        for thing in tree.things {
            sent.add(thing, None, String::new(), true);
        }
        for (scripts, objects) in std::mem::take(&mut sent.parts) {
            game.ask("/scripts", vec![("scripts", Json::List(scripts)), ("objects", Json::List(objects))])?;
        }
        if sent.scripts == 0 {
            return Err("There are no scripts in this game".into());
        }
        Ok((game, sent))
    }

    pub(super) fn ask(&self, path: &str, body: Vec<(&str, Json)>) -> Result<Json, String> {
        let tell = |line: &str| {
            if timings::is_on() {
                eprintln!("{line}");
            }
        };
        let body = std::iter::once(("check", self.check.clone())).chain(body);
        let body = Json::Map(body.map(|(name, value)| (name.to_owned(), value)).collect());
        self.server.answer(path, &body.to_string(), tell).map_err(|(_, why)| why)
    }
}

#[derive(Default)]
pub(super) struct Sent {
    /// Scripts and objects.
    parts: Vec<(Vec<Json>, Vec<Json>)>,
    size: usize,
    last: usize,
    scripts: usize,
    /// The names of all NumberValues and IntValues.
    numbers: Vec<String>,
    complete: Vec<String>,
    files: HashMap<usize, String>,
    /// How many things have this place. The second one with the same is number 2.
    places: HashMap<String, usize>,
    /// The number of the first thing at each place.
    ids: HashMap<String, usize>,
    twins: HashMap<usize, usize>,
}

impl Sent {
    /// `is_new` if nothing that it is in is complete already.
    fn add(&mut self, thing: Thing, parent: Option<usize>, around: String, is_new: bool) {
        self.last += 1;
        let id = self.last;
        let place = if around.is_empty() { thing.name.clone() } else { format!("{around}.{}", thing.name) };
        let same = self.places.entry(place.clone()).or_default();
        *same += 1;
        self.ids.entry(place.clone()).or_insert(id);
        if *same > 1 {
            self.twins.insert(id, *same);
        }
        if matches!(&*thing.class, "NumberValue" | "IntValue") {
            self.numbers.push(thing.name.clone());
        }
        if thing.is_whole && is_new {
            self.complete.push(place.clone());
        }
        let mut entry: Vec<(String, Json)> = Vec::new();
        let mut put = |name: &str, value: Option<Json>| entry.extend(value.map(|value| (name.to_owned(), value)));
        put("id", Some(id.into()));
        put("name", Some(thing.name.as_str().into()));
        put("class", Some(thing.class.as_str().into()));
        put("parent", parent.map(Json::from));
        let tags = || Json::List(thing.tags.iter().map(|tag| tag.as_str().into()).collect());
        put("tags", (!thing.tags.is_empty()).then(tags));
        put("attributes", (!thing.attributes.is_empty()).then_some(Json::Map(thing.attributes)));
        self.size += 100 + thing.name.len();
        if self.parts.is_empty() || self.size > PART {
            self.parts.push(Default::default());
            self.size = 0;
        }
        let part = self.parts.last_mut().expect("the one above");
        if matches!(&*thing.class, "Script" | "LocalScript" | "ModuleScript") {
            // A project can say that there is a module without saying what is in it.
            let is_open = thing.source.is_none() && &*thing.class == "ModuleScript";
            let source = if is_open { UNKNOWN.into() } else { thing.source.unwrap_or_default() };
            self.size += source.len();
            self.scripts += 1;
            put("text", Some(1.into()));
            put("run", thing.run.as_deref().map(Json::from));
            put("enabled", thing.enabled.map(Json::Bool));
            put("source", Some(Json::Text(source)));
            part.0.push(Json::Map(entry));
        } else {
            part.1.push(Json::Map(entry));
        }
        self.files.extend(thing.file.map(|file| (id, file)));
        for child in thing.children {
            self.add(child, Some(id), place.clone(), is_new && !thing.is_whole);
        }
    }

    pub(super) fn id(&self, place: &str) -> Option<usize> {
        self.ids.get(place).copied()
    }

    pub(super) fn place(&self, value: &Json) -> Place {
        let text = |name| value.get(name).and_then(Json::text).map(str::to_owned);
        let file = value.get("script").and_then(Json::index).and_then(|id| self.files.get(&id));
        Place {
            place: text("where").unwrap_or_default(),
            file: file.cloned(),
            line: value.get("line").and_then(Json::index),
            code: text("code"),
            says: text("says"),
        }
    }

    fn sort_out(&self, answer: &Json, settings: Option<&Settings>, mut notes: Vec<String>) -> Checked {
        let list = |value: &Json, name: &str| value.get(name).and_then(Json::list).unwrap_or_default().to_vec();
        let mut hidden: Vec<(String, usize)> = Vec::new();
        if let Some(own) = answer.get("own") {
            for one in list(own, "hidden") {
                let what = one.get("what").and_then(Json::text).unwrap_or_default().to_owned();
                hidden.push((what, one.get("count").and_then(Json::index).unwrap_or(0)));
            }
            notes.extend(list(own, "notes").iter().filter_map(Json::text).map(str::to_owned));
        }
        let ignored: HashSet<&str> = settings.map_or(&[][..], Settings::ignored).iter().map(String::as_str).collect();
        let off: HashSet<&str> = settings.map_or(&[][..], Settings::off).iter().map(String::as_str).collect();
        let (mut in_ignored, mut in_off) = (0, 0);
        let mut findings = Vec::new();
        for one in list(answer, "findings") {
            let text = |name| one.get(name).and_then(Json::text).map(str::to_owned);
            let at = self.place(&one);
            let rule = text("rule").unwrap_or_default();
            let mut key = format!("{rule}|{}|{}", at.place, at.code.as_deref().unwrap_or_default());
            let id = one.get("script").or_else(|| one.get("thing")).and_then(Json::index);
            if let Some(twin) = id.and_then(|id| self.twins.get(&id)) {
                key += &format!("|#{twin}");
            }
            if off.contains(&*rule) {
                in_off += 1;
                continue;
            }
            if ignored.contains(&*code(&key)) {
                in_ignored += 1;
                continue;
            }
            let order = match one.get("order").and_then(Json::text) {
                Some("first") => 0,
                Some(_) => 2,
                None => 1,
            };
            let finding = Finding {
                rule,
                label: text("label").unwrap_or_default(),
                sure: text("sure").unwrap_or_default(),
                title: text("title").unwrap_or_default(),
                why: text("why").unwrap_or_default(),
                todo: text("todo").unwrap_or_default(),
                note: text("note"),
                steps: list(&one, "path").iter().map(|step| self.place(step)).collect(),
                at,
                key,
                is_known: false,
            };
            findings.push((order, finding));
        }
        let more = [("Problems that you ignored", in_ignored), ("Rules that you turned off everywhere", in_off)];
        hidden.extend(more.into_iter().filter(|(_, count)| *count > 0).map(|(what, count)| (what.to_owned(), count)));
        let labels = crate::own::apply::labels();
        let position = |label: &str| labels.iter().position(|one| *one == label).unwrap_or(labels.len());
        findings.sort_by(|(order, one), (other_order, other)| {
            let sort = |order: u8, one: &Finding| (order, position(&one.label));
            let place = |one: &Finding| (one.at.place.clone(), one.at.line);
            sort(*order, one).cmp(&sort(*other_order, other)).then_with(|| place(one).cmp(&place(other)))
        });
        let mut findings: Vec<_> = findings.into_iter().map(|(_, one)| one).collect();
        // Two equal lines in one script are number 1 and number 2, from top to bottom.
        let mut count: HashMap<String, usize> = HashMap::new();
        for one in &mut findings {
            let number = count.entry(one.key.clone()).or_default();
            *number += 1;
            one.key = format!("{}|={number}", one.key);
        }
        Checked { scripts: self.scripts, findings, hidden, notes, ..Checked::default() }
    }
}

/// The same as `Settings.code` in the plugin.
fn code(text: &str) -> String {
    let (mut first, mut second) = (7_u32, 11_u32);
    for byte in text.bytes() {
        first = first.wrapping_mul(31).wrapping_add(byte.into());
        second = second.wrapping_mul(131).wrapping_add(byte.into());
    }
    format!("{first:08x}{second:08x}")
}
