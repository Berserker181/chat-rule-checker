//! What the files around a folder say about what is missing in it: whether git ignores it, or a tool puts it there.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::glob::Glob;

/// Folders that a tool fills with packages: Wally, Rotriever, pesde and npm.
const PACKAGES: [&str; 9] = [
    "packages",
    "serverpackages",
    "devpackages",
    "sharedpackages",
    "robloxpackages",
    "robloxserverpackages",
    "luaupackages",
    "nodemodules",
    "wallypackages",
];

/// Folders around a folder that are looked at.
const MOST_AROUND: usize = 30;

/// Whether a tool puts packages into a folder with this name.
pub fn is_for_packages(name: &str) -> bool {
    let plain: String = name.chars().filter(|sign| !matches!(sign, '_' | '-' | ' ')).collect();
    PACKAGES.contains(&&*plain.to_ascii_lowercase())
}

/// Whether the folders in this one are packages that are made here. A tool then puts what they need beside them.
pub fn has_packages(folder: &Path) -> bool {
    const LISTS: [&str; 3] = ["wally.toml", "rotriever.toml", "pesde.toml"];
    let Ok(inside) = std::fs::read_dir(folder) else { return false };
    inside.flatten().any(|one| LISTS.iter().any(|list| one.path().join(list).is_file()))
}

/// A line of a ".gitignore".
struct Ignored {
    glob: Glob,
    /// It begins with "!": git keeps it all the same.
    is_kept: bool,
    is_folder: bool,
    /// It says only how the name of a file ends.
    is_ending: bool,
}

/// What git doesn't have in a folder.
#[derive(Default)]
struct Apart {
    ignored: Vec<Ignored>,
    /// The folders with other repositories in them.
    others: Vec<PathBuf>,
}

/// Reads each file only once.
#[derive(Default)]
pub struct Around(HashMap<PathBuf, Apart>);

impl Around {
    /// Whether something with this name can be in the folder on the computer of whoever makes the game, although it
    /// isn't there now.
    pub fn may_have(&mut self, folder: &Path, name: &str, is_empty: bool) -> bool {
        let folder = std::fs::canonicalize(folder).unwrap_or_else(|_| folder.to_owned());
        let whole = folder.join(name);
        let mut is_ignored = false;
        // What is said nearer to it counts more.
        let around: Vec<_> = folder.ancestors().take(MOST_AROUND).collect();
        let last = around.iter().position(|folder| folder.join(".git").exists()).map_or(around.len(), |at| at + 1);
        for around in around[..last].iter().rev() {
            let apart = self.0.entry((*around).to_owned()).or_insert_with(|| Apart::read(around));
            // Git doesn't store a folder without files, but it keeps the place of another repository.
            if apart.others.iter().any(|other| other.starts_with(&whole) || is_empty && folder.starts_with(other)) {
                return true;
            }
            let Ok(inner) = whole.strip_prefix(around) else { continue };
            let inner: Vec<_> = inner.components().map(|part| part.as_os_str().to_string_lossy()).collect();
            let inner = inner.join("/");
            for one in &apart.ignored {
                if one.fits(&inner) {
                    is_ignored = !one.is_kept;
                }
            }
        }
        is_ignored
    }
}

impl Ignored {
    fn read(line: &str) -> Option<Self> {
        let line = line.trim_end();
        let (is_kept, line) = line.strip_prefix('!').map_or((false, line), |rest| (true, rest));
        if line.is_empty() || line.starts_with('#') {
            return None;
        }
        let (is_folder, line) = line.strip_suffix('/').map_or((false, line), |rest| (true, rest));
        let is_ending = line.strip_prefix("*.").is_some_and(|rest| !rest.contains(['*', '/']));
        let whole = match line.strip_prefix('/') {
            Some(line) => line.to_owned(),
            None if line.contains('/') => line.to_owned(),
            None => format!("**/{line}"),
        };
        Some(Self { glob: Glob::new(&whole)?, is_kept, is_folder, is_ending })
    }

    /// Whether a module or folder with this place is meant.
    fn fits(&self, place: &str) -> bool {
        const FILES: [&str; 8] =
            [".lua", ".luau", ".json", ".rbxm", ".rbxmx", ".server.lua", ".client.lua", "/init.lua"];
        let is_file = || !self.is_ending && FILES.iter().any(|ending| self.glob.fits(&format!("{place}{ending}")));
        self.glob.fits(place) || !self.is_folder && is_file()
    }
}

impl Apart {
    fn read(folder: &Path) -> Self {
        let read = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap_or_default();
        let ignored = read(".gitignore").lines().filter_map(Ignored::read).collect();
        let other = |line: &str| {
            let (name, path) = line.split_once('=')?;
            (name.trim() == "path").then(|| folder.join(path.trim()))
        };
        Self { ignored, others: read(".gitmodules").lines().filter_map(other).collect() }
    }
}
