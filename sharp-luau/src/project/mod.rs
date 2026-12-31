//! A whole game from the disk, for a check without Roblox Studio.
//!
//! [`rojo`] reads the folder of a project as Rojo would build it, and `place_file` (only with the feature "place-files")
//! a file that Studio saved. Both make a [`Tree`]: the same things that the plugin sends. [`check`] hands them to the same
//! server that the plugin talks to, so there is only one kind of check. [`report`] writes down what was found.

pub mod absent;
pub mod around;
pub mod between;
pub mod check;
pub mod glob;
pub mod packages;
#[cfg(feature = "place-files")]
pub mod place_file;
pub mod report;
pub mod rojo;
pub mod sarif;
pub mod uses;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::json::Json;

/// A thing in the game, with everything in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Thing {
    pub name: String,
    pub class: String,
    /// The text of a script.
    pub source: Option<String>,
    /// Its RunContext, if it isn't the usual one.
    pub run: Option<String>,
    pub enabled: Option<bool>,
    pub tags: Vec<String>,
    /// Only plain values: texts, numbers, and yes or no.
    pub attributes: Vec<(String, Json)>,
    /// The file with its text, as somebody in the folder of the project would write it.
    pub file: Option<String>,
    /// Everything that is in it comes from the disk, so nothing else is there.
    pub is_whole: bool,
    /// The folder that it comes from.
    pub folder: Option<PathBuf>,
    /// The names of more things in it that are on the disk or belong there, but weren't read: models, files that the
    /// project leaves out, and packages that aren't installed.
    pub unread: Vec<String>,
    pub children: Vec<Self>,
}

/// A game.
#[derive(Clone, Debug, Default)]
pub struct Tree {
    /// The project file, or the place.
    pub file: String,
    /// The services, such as Workspace.
    pub things: Vec<Thing>,
    /// What wasn't understood, and how often.
    pub notes: BTreeMap<String, usize>,
    /// It's a folder of which nobody said that the whole game is in it.
    pub is_part: bool,
    /// The project isn't a game but one thing for a game, such as a package. It is put into the first of `things`.
    pub is_library: bool,
}

impl Tree {
    pub fn note(&mut self, words: impl Into<String>) {
        *self.notes.entry(words.into()).or_default() += 1;
    }

    /// The first thing with this place, such as "ReplicatedStorage.Signal".
    pub fn find(&self, place: &str) -> Option<&Thing> {
        fn find<'a>(things: &'a [Thing], place: &str) -> Option<&'a Thing> {
            things.iter().find_map(|thing| {
                let rest = place.strip_prefix(&*thing.name)?;
                if rest.is_empty() {
                    return Some(thing);
                }
                find(&thing.children, rest.strip_prefix('.')?)
            })
        }
        find(&self.things, place)
    }

    /// The notes as sentences.
    pub fn told(&self) -> Vec<String> {
        let told = |(words, count): (&String, &usize)| {
            if *count == 1 {
                words.clone()
            } else {
                format!("{words} ({count} times)")
            }
        };
        self.notes.iter().map(told).collect()
    }
}

/// Reads a game: the folder of a Rojo project, its project file, or a place that Studio saved.
///
/// # Errors
/// If nothing can be read there. The text says why.
pub fn read(path: &Path) -> Result<Tree, String> {
    let ending = path.extension().and_then(|ending| ending.to_str()).unwrap_or_default().to_ascii_lowercase();
    if matches!(&*ending, "rbxl" | "rbxlx") && !path.is_dir() {
        #[cfg(feature = "place-files")]
        return place_file::read(path);
        #[cfg(not(feature = "place-files"))]
        return Err(format!(
            "{}: this program can't read places that Studio saved. Give it the folder of a Rojo project.",
            path.display()
        ));
    }
    rojo::read(path)
}
