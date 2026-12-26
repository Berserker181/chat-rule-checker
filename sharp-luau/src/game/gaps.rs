//! What a check can't look into: code that is only there while the game runs, and modules that can't be found. This is no
//! problem by itself. But somebody who sees an empty list should know what it doesn't cover.

use std::sync::Arc;

use super::facts::{At, Which};
use super::hidden::{is_number_value, is_only_named};
use super::parse::Parsed;
use super::places::Places;
use super::token::Kind as Token;
use crate::picture::{Picture, Root, Why};

/// Why something couldn't be looked at.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Kind {
    /// `loadstring` makes code out of a text.
    Text,
    /// It comes from Roblox's website when the game runs.
    Asset,
    /// Which module it is only turns out while the game runs.
    Picked,
    /// No script of the game is there, or has this name.
    Missing,
    /// Several scripts have the name, and nothing says which one is meant.
    Several,
}

impl Kind {
    pub const ALL: [Self; 5] = [Self::Text, Self::Asset, Self::Picked, Self::Missing, Self::Several];

    pub fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Asset => "asset",
            Self::Picked => "picked",
            Self::Missing => "missing",
            Self::Several => "several",
        }
    }
}

/// What one script says about it. For the rest somebody has to know the other scripts.
#[derive(Clone, PartialEq, Debug)]
enum Said {
    Is(Kind),
    /// A module with this name. If there is none, the reason is the one behind it.
    Named(Arc<str>, Kind),
}

/// Everything in one script that can't be looked into.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Gaps {
    said: Vec<(u32, Said)>,
    /// How many calls there are, and how many of them can lead anywhere as far as the script itself says.
    pub calls: usize,
    pub open_calls: usize,
}

impl Gaps {
    /// Looks through a script that Luau can read.
    pub fn find(p: &Parsed, picture: &Picture) -> Self {
        let mut said = Vec::new();
        for index in 1..=p.size() {
            if p.kind(index) != Some(Token::Name) {
                continue;
            }
            let (previous, next) = (p.code(index - 1), p.code(index + 1));
            let found = match p.code(index) {
                "require" if next == "(" && !matches!(previous, "." | ":" | "function") => module(p, index),
                "loadstring" if !is_only_named(p, index) => Some(Said::Is(Kind::Text)),
                "LoadAsset" | "LoadAssetVersion" | "GetObjects" | "LoadAssetAsync"
                    if previous == ":" && next == "(" =>
                {
                    Some(Said::Is(Kind::Asset))
                }
                _ => None,
            };
            said.extend(found.map(|found| (p.line(index), found)));
        }
        said.dedup();
        let is_open = |root: Root| matches!(root, Root::Unclear(why) if why != Why::Global);
        Self {
            said,
            calls: picture.calls.len(),
            open_calls: picture.calls.iter().filter(|call| is_open(call.root)).count(),
        }
    }

    /// The lines and the reasons, now that it is known which scripts there are.
    pub(super) fn known<'s>(&'s self, places: &'s Places) -> impl Iterator<Item = (u32, Kind)> + use<'s> {
        self.said.iter().filter_map(|(line, said)| {
            let kind = match said {
                Said::Is(kind) => *kind,
                Said::Named(name, otherwise) => match places.count(name) {
                    0 => *otherwise,
                    1 => return None,
                    _ => Kind::Several,
                },
            };
            Some((*line, kind))
        })
    }

    pub fn size(&self) -> usize {
        self.said.len() * size_of::<(u32, Said)>()
    }
}

/// What the "require" at `index` loads, if that isn't one script of the game.
fn module(p: &Parsed, index: At) -> Option<Said> {
    let (target, last) = p.required_at(index);
    if let Some(target) = target {
        match target.which {
            Which::Is(_) => return None,
            Which::Nowhere => return Some(Said::Is(Kind::Missing)),
            Which::ByName => {}
        }
    }
    let first = index + 2;
    let is_number = |index| p.first_value(index, last).is_some_and(|range| is_number_value(p, range));
    let is_variable = first == last && p.is_name(first);
    let value = if is_variable { p.assigned.get(p.name(first)) } else { None };
    if is_number(first) || value.is_some_and(|range| is_number_value(p, *range)) {
        return Some(Said::Is(Kind::Asset));
    }
    // "require(module)" in a loop, or for whatever somebody hands over.
    let is_picked = p.code(last) == "]" && p.text(last - 1).is_none()
        || p.code(last) == ")" && p.is_name(first) && p.code(first + 1) == "("
        || matches!(p.root_at(first), Root::Unclear(why) if why != Why::Global);
    let otherwise = if is_picked { Kind::Picked } else { Kind::Missing };
    Some(match target {
        Some(target) if !(is_picked && p.code(last) == "]") => Said::Named(target.name.into(), otherwise),
        _ => Said::Is(otherwise),
    })
}
