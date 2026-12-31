//! What is wrong between the scripts of a folder that no Rojo project file is about: a function that another script
//! doesn't have, or modules that wait for each other. "check" looks at each script by itself, so it can't see that.
//!
//! The scripts find each other by the names of the folders, as they would in a game: `script.Parent.Shop` is the
//! "Shop.luau" next to the script.

use std::path::Path;

use super::check::{check, Finding, Wishes};
use super::rojo::{has_project, read_folder};
use super::Thing;
use crate::room::Mode;

/// A line that stops with an error because of what is in other scripts.
#[derive(Debug)]
pub struct Between {
    /// As [`super::rojo::shown`] writes it.
    pub file: String,
    pub line: u32,
    /// One of [`crate::lint::RULES`].
    pub rule: &'static str,
    pub message: String,
}

/// Larger scripts are made by programs, or hold data. Looking at all of a folder with them takes minutes.
const LARGE: usize = 200_000;
/// The same for all scripts of a folder together.
const MOST: usize = 2_000_000;

/// Nothing for a folder with a project file: "sharp-luau game" knows more about it.
pub fn between(folder: &Path, mode: Mode) -> Vec<Between> {
    if has_project(folder) {
        return Vec::new();
    }
    // Without a script in it, there is nothing between them.
    let Ok(mut tree) = read_folder(folder) else { return Vec::new() };
    let mut left: Vec<&mut Thing> = tree.things.iter_mut().collect();
    let (mut is_game, mut is_linked, mut size) = (false, false, 0);
    while let Some(thing) = left.pop() {
        // What a module without a text gives is unknown.
        thing.source.take_if(|source| source.len() > LARGE);
        if let Some(source) = &thing.source {
            is_game |= is_of_roblox(source);
            is_linked |= loads_another(source);
            size += source.len();
        }
        left.extend(&mut thing.children);
    }
    // Other programs load their scripts in other ways. And where no script loads another, there is nothing between them.
    if !is_game || !is_linked || size > MOST {
        return Vec::new();
    }
    let checked = check(tree, &Wishes { mode, ..Wishes::default() });
    checked.map_or_else(|_| Vec::new(), |checked| checked.findings.iter().filter_map(as_one).collect())
}

/// Whether a script finds others through the objects of a game.
fn is_of_roblox(source: &str) -> bool {
    let is_word =
        |at: usize| !source[..at].ends_with(|before: char| before.is_alphanumeric() || "_.:".contains(before));
    ["script.", "script:", "game:GetService"].iter().any(|word| source.match_indices(word).any(|(at, _)| is_word(at)))
}

/// Whether a script loads a module by its place, not by the number of an asset.
fn loads_another(source: &str) -> bool {
    source.match_indices("require").any(|(at, word)| {
        let after = source[at + word.len()..].trim_start();
        let named = after.strip_prefix('(').unwrap_or(after).trim_start();
        named.starts_with(|first: char| first.is_alphabetic() || "_\"'".contains(first))
    })
}

fn as_one(finding: &Finding) -> Option<Between> {
    let rule = match &*finding.rule {
        "missing-function" => "UnknownMember",
        "wrong-call" => "MethodCall",
        "failing-line" => "TypeMismatch",
        "load-loop" => "InfiniteLoop",
        _ => return None,
    };
    let name = |place: &str| place.rsplit('.').next().unwrap_or_default().to_owned();
    let message = match &finding.note {
        Some(note) => note.clone(),
        None if rule == "InfiniteLoop" => {
            let path: Vec<_> = finding.steps.iter().map(|step| name(&step.place)).collect();
            format!("These modules wait for each other, so none of them ever loads: {}", path.join(", "))
        }
        None => finding.why.clone(),
    };
    let message = if finding.todo.starts_with("Did you mean") || rule == "MethodCall" {
        format!("{message} {}", finding.todo)
    } else {
        message
    };
    Some(Between { file: finding.at.file.clone()?, line: u32::try_from(finding.at.line?).ok()?, rule, message })
}
