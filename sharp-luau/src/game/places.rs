//! Where the scripts are in the game, and which of them a way through it leads to.
//!
//! Two scripts can have the same name, so a name alone doesn't say which one is meant. The way does: `script.Parent.Shop`
//! is the Shop next to the script, and if there is none, it isn't the one of another folder either.

use std::borrow::Cow;
use std::sync::Arc;

use super::facts::{Target, Which};
use super::util::Map;
use crate::ways::{Base, Need};

/// Where the scripts of a game are. The tree is only known if their full names begin with one of these: the scripts of
/// a folder on a disk have other names.
const SERVICES: [&str; 17] = [
    "Workspace",
    "ReplicatedStorage",
    "ReplicatedFirst",
    "ServerScriptService",
    "ServerStorage",
    "StarterGui",
    "StarterPack",
    "StarterPlayer",
    "SoundService",
    "Lighting",
    "Teams",
    "TextChatService",
    "Chat",
    "Players",
    "TestService",
    "MaterialService",
    "LocalizationService",
];

/// What is in these places is copied into each player when the game runs: the place, and its name there.
const COPIED: [(&str, &str); 3] =
    [("PlayerScripts", "StarterPlayer.StarterPlayerScripts"), ("PlayerGui", "StarterGui"), ("Backpack", "StarterPack")];

/// These aren't names of what is inside, but lead somewhere else.
const LEAD_AWAY: [&str; 6] = ["Value", "Adornee", "Character", "PrimaryPart", "LocalPlayer", "CurrentCamera"];

/// The scripts of a game, by their full names.
#[derive(Default)]
pub struct Places<'a> {
    names: Map<u32, &'a str>,
    by_path: Map<Box<str>, Vec<u32>>,
    /// By the last part of the full name, each with its full name.
    by_name: Map<Box<str>, Vec<(u32, Box<str>)>>,
    /// Every script has a place in a game, so the whole tree is known.
    has_tree: bool,
}

/// The scripts that a way can lead to, by their numbers.
#[derive(Default, Debug, PartialEq)]
pub struct Meaning {
    pub maybe: Vec<u32>,
    /// It is the only one of these, for certain.
    pub is_certain: bool,
    /// Nothing is there in the game as it is now. `maybe` has those that only have the same name.
    pub is_missing: bool,
}

/// The modules that a script requires, by where the word "require" is.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Aims<'a> {
    /// The number of the script itself.
    pub own: u32,
    requires: Vec<(u32, Target<'a>)>,
    /// Its full name.
    path: Box<str>,
    /// The full names of the folders whose modules it requires in loops. Nothing for one that nobody knows.
    folders: Vec<Option<Box<str>>>,
}

impl<'a> Aims<'a> {
    /// Nothing but its own number is known.
    pub fn nothing(number: usize) -> Self {
        Self { own: number as u32, ..Self::default() }
    }

    /// The folders whose modules it requires in loops.
    pub fn folders(&self) -> &[Option<Box<str>>] {
        &self.folders
    }

    /// The full name of the script itself.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Whether the script is in one of these folders, or could be.
    pub fn is_in<'f>(&self, folders: impl IntoIterator<Item = &'f Option<Box<str>>>) -> bool {
        is_in(&self.path, folders)
    }

    /// Whether the script only gets to the devices of the players, and never runs on the server.
    pub fn is_for_devices(&self) -> bool {
        matches!(root(&self.path), "StarterPlayer" | "StarterGui" | "ReplicatedFirst")
    }

    /// What the "require" at a place in the text leads to. Nothing if only its name is known.
    pub fn at(&self, start: usize) -> Option<Target<'a>> {
        let found = self.requires.binary_search_by_key(&start, |(at, _)| *at as usize).ok()?;
        Some(self.requires[found].1)
    }
}

/// Whether the script with this full name is in one of these folders, or could be.
pub fn is_in<'f>(path: &str, folders: impl IntoIterator<Item = &'f Option<Box<str>>>) -> bool {
    let holds = |folder: &str| path.strip_prefix(folder).is_some_and(|rest| rest.starts_with('.'));
    folders.into_iter().any(|folder| folder.as_deref().is_none_or(holds))
}

/// The first part of a full name.
fn root(path: &str) -> &str {
    path.split_once('.').map_or(path, |(root, _)| root)
}
fn is_service(name: &str) -> bool {
    SERVICES.contains(&name)
}

/// The end of a way that begins somewhere.
struct End {
    path: String,
    /// If nothing is there, that is certain.
    is_known: bool,
}

/// Where the full name of the parent ends. A version has dots as well: the folder "react@17.2.1" is one name.
fn parent(path: &str) -> usize {
    let mut end = path.rfind('.').unwrap_or(0);
    let mut at = end;
    while path[at..].trim_start_matches('.').starts_with(|c: char| c.is_ascii_digit()) {
        let before = path[..at].rfind('.').unwrap_or(0);
        if path[before..at].contains('@') {
            end = before;
            break;
        }
        if before == at {
            break;
        }
        at = before;
    }
    end
}

/// Follows the names from a place. "" is the game itself.
fn follow(mut path: String, steps: &[Arc<str>]) -> Option<String> {
    for step in steps {
        if &**step == "Parent" {
            if path.is_empty() {
                return None;
            }
            path.truncate(parent(&path));
        } else {
            if !path.is_empty() {
                path.push('.');
            }
            path.push_str(step);
        }
    }
    Some(path)
}

/// Whether the parents of what is at this place are the same ones while the game runs.
fn is_at_home(path: &str) -> bool {
    let depth = path.split('.').count();
    match root(path) {
        "StarterGui" | "StarterPack" => depth > 1,
        "StarterPlayer" => depth > 2,
        "Players" => false,
        _ => true,
    }
}

impl<'a> Places<'a> {
    /// Each script with its number, its own name and its full name.
    pub fn new<'p>(scripts: impl Iterator<Item = (usize, &'a str, &'p str)>) -> Self {
        let mut all = Self { has_tree: true, ..Self::default() };
        for (number, name, path) in scripts {
            let number = number as u32;
            all.has_tree &= is_service(root(path));
            all.by_path.entry(path.into()).or_default().push(number);
            all.names.insert(number, name);
            all.by_name.entry(path.rsplit('.').next().unwrap_or(path).into()).or_default().push((number, path.into()));
        }
        all
    }

    /// How many scripts have this name.
    pub fn count(&self, name: &str) -> usize {
        self.by_name.get(name).map_or(0, Vec::len)
    }

    fn end(&self, need: &Need, own: Option<&str>) -> Option<End> {
        let leads_away = need.steps.iter().any(|step| LEAD_AWAY.contains(&&**step));
        if need.base == Base::Script {
            let own = own?;
            // "Fiber.new" can be the name of one script. Its number says so.
            let goes_up = need.steps.first().is_some_and(|step| &**step == "Parent");
            let its_name = self.by_path.get(own).and_then(|all| self.names.get(all.first()?)).copied();
            let around = its_name.filter(|name| goes_up && name.contains('.')).and_then(|name| own.strip_suffix(name));
            // Whatever is in the place of its name, the way up is the same one.
            let own = &*around.map_or(Cow::from(own), |around| format!("{around}script").into());
            let up = need.steps.iter().take_while(|step| &***step == "Parent").count();
            let is_known = !leads_away
                // On the way up, too: the parent of StarterGui isn't the one of a player's PlayerGui.
                && (0..=up).all(|up| follow(own.to_owned(), &need.steps[..up]).is_some_and(|at| is_at_home(&at)));
            return Some(End { path: follow(own.to_owned(), &need.steps)?, is_known });
        }
        if let [first, me, place, rest @ ..] = &need.steps[..] {
            if (&**first, &**me) == ("Players", "LocalPlayer") {
                let (_, start) = COPIED.iter().find(|(name, _)| *name == &**place)?;
                return Some(End { path: follow((*start).to_owned(), rest)?, is_known: false });
            }
        }
        let path = follow(String::new(), &need.steps)?;
        let is_known = !leads_away && is_service(root(&path)) && is_at_home(&path);
        Some(End { path, is_known })
    }

    /// Which scripts a way from the script at `own` can lead to.
    pub fn mean(&self, need: &Need, own: Option<&str>) -> Meaning {
        let Some(last) = need.steps.last() else { return Meaning::default() };
        let name = last.rsplit('.').next().unwrap_or(last);
        let same = self.by_name.get(name).map_or(&[][..], Vec::as_slice);
        let all = || same.iter().map(|(number, _)| *number).collect();
        if !matches!(need.base, Base::Unknown | Base::Alias) {
            let end = self.end(need, own);
            let found = end.as_ref().and_then(|end| self.by_path.get(&*end.path));
            if let Some(found) = found {
                return Meaning {
                    maybe: found.clone(),
                    is_certain: need.is_certain && found.len() == 1,
                    is_missing: false,
                };
            }
            return Meaning {
                maybe: all(),
                is_certain: false,
                is_missing: self.has_tree && end.is_some_and(|end| end.is_known),
            };
        }
        let end = need.steps.join(".");
        let is_it = |(_, path): &&(u32, Box<str>)| {
            path.strip_suffix(&*end).is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
        };
        let mut found = same.iter().filter(is_it);
        match (found.next(), found.next()) {
            // The others can't be meant, because their names on the way are different ones.
            // But "tool.Config" can be in a tool that isn't in the game yet, whatever else is called "Config".
            (Some((only, _)), None) => Meaning {
                maybe: vec![*only],
                is_certain: need.is_certain && (need.base == Base::Alias || need.steps.len() > 1),
                is_missing: false,
            },
            // "@tools/src/gate" isn't the module "gate" of another folder.
            (None, _) if need.base == Base::Alias && need.steps.len() > 1 => {
                Meaning { is_missing: self.has_tree, ..Meaning::default() }
            }
            _ => Meaning { maybe: all(), ..Meaning::default() },
        }
    }

    /// What each "require" of the script with this number leads to.
    pub fn aims(&self, needs: &[Need], number: usize, own: Option<&str>) -> Aims<'a> {
        let (mut requires, mut folders) = (Vec::new(), Vec::new());
        for need in needs {
            if need.is_folder {
                let end = if need.base == Base::Unknown { None } else { self.end(need, own) };
                folders.push(end.filter(|end| end.is_known && self.has_tree).map(|end| end.path.into()));
                continue;
            }
            let meaning = self.mean(need, own);
            let target = match meaning.maybe[..] {
                // The script itself says what it is called.
                _ if meaning.is_missing => Target::of("", Which::Nowhere),
                [only] if meaning.is_certain => {
                    Target::of(self.names.get(&only).copied().unwrap_or(""), Which::Is(only))
                }
                _ => continue,
            };
            requires.extend(need.at.iter().map(|at| (*at, target)));
        }
        requires.sort_unstable_by_key(|(at, _)| *at);
        Aims { own: number as u32, requires, path: own.unwrap_or_default().into(), folders }
    }
}
