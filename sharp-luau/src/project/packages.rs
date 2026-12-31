//! What a list of packages says: "wally.toml", "pesde.toml" and "rotriever.toml". A tool gets what is listed, and puts
//! it where only packages are: into a folder such as "Packages", or beside a package that needs it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// Folders around a folder that are looked at.
const MOST_AROUND: usize = 30;

const PESDE: &str = "pesde.toml";
const LISTS: [&str; 3] = ["wally.toml", PESDE, "rotriever.toml"];

/// The packages that the lists of one folder name.
#[derive(Default)]
pub struct Listed {
    folder: PathBuf,
    /// It is about a package that a tool can get, and not only about a game.
    is_public: bool,
    all: Vec<Entry>,
}

struct Entry {
    /// "wally.toml"
    file: &'static str,
    /// The name that the scripts use for it.
    name: String,
    /// Whoever gets the package gets this too. Others are only there to work on it.
    is_needed: bool,
}

impl Listed {
    /// Reads `[dependencies]`, `[server-dependencies]` and `[dependencies.Shop]`. It needs no more than that.
    fn read(&mut self, file: &'static str, text: &str) {
        let (mut is_inside, mut is_needed, mut is_about, mut is_private) = (false, true, file == PESDE, false);
        let entry = |name: &str, is_needed: bool| {
            let name = name.trim().trim_matches(['"', '\'']).to_owned();
            Entry { file, name, is_needed }
        };
        for line in text.lines() {
            let line = line.trim();
            if let Some(section) = line.strip_prefix('[') {
                let section = section.trim_start_matches('[').split(']').next().unwrap_or_default();
                let (kind, name) = section.split_once('.').map_or((section, None), |(kind, name)| (kind, Some(name)));
                let is_list = kind.trim().ends_with("dependencies");
                is_needed = !kind.contains("dev");
                self.all.extend(name.filter(|_| is_list).map(|name| entry(name, is_needed)));
                is_inside = is_list && name.is_none();
                is_about = section.trim() == "package";
            } else if let Some((name, _)) = line.split_once('=').filter(|_| is_inside && !line.starts_with('#')) {
                self.all.push(entry(name, is_needed));
            } else if let Some((name, value)) = line.split_once('=').filter(|_| is_about) {
                self.is_public |= name.trim() == "name";
                is_private |= name.trim() == "private" && value.trim().starts_with("true");
            }
        }
        self.is_public &= !is_private;
    }

    /// The file that lists a package with this name.
    pub fn file_with(&self, name: &str) -> Option<&'static str> {
        self.all.iter().find(|one| one.name == name).map(|one| one.file)
    }

    /// The same, but only if this package can't do without it.
    pub fn needs(&self, name: &str) -> Option<&'static str> {
        self.all.iter().find(|one| one.name == name && one.is_needed).map(|one| one.file)
    }

    /// Whether this is about everything in a folder, not only about a part of it.
    pub fn is_for(&self, folder: &Path) -> bool {
        std::fs::canonicalize(folder).is_ok_and(|folder| folder.starts_with(&self.folder))
    }

    /// Whether what is in this folder is the package itself. `is_inside` allows the list to be beside its folder.
    pub fn is_of_package(&self, folder: &Path, is_inside: bool) -> bool {
        self.is_public
            && std::fs::canonicalize(folder)
                .is_ok_and(|folder| folder == self.folder || is_inside && folder.parent() == Some(&self.folder))
    }

    pub fn has(&self, name: &str) -> bool {
        self.file_with(name).is_some()
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.all.iter().map(|one| one.name.as_str())
    }
}

/// Reads each file only once.
#[derive(Default)]
pub struct Lists(HashMap<PathBuf, Option<Rc<Listed>>>);

impl Lists {
    /// What is listed in the nearest folder that has a list, which can be this folder or one around it.
    pub fn around(&mut self, folder: &Path) -> Option<Rc<Listed>> {
        let folder = std::fs::canonicalize(folder).unwrap_or_else(|_| folder.to_owned());
        for around in folder.ancestors().take(MOST_AROUND) {
            let listed = self.0.entry(around.to_owned()).or_insert_with(|| {
                let mut listed = None;
                for file in LISTS {
                    if let Ok(text) = std::fs::read_to_string(around.join(file)) {
                        let empty = || Listed { folder: around.to_owned(), ..Listed::default() };
                        listed.get_or_insert_with(empty).read(file, &text);
                    }
                }
                listed.map(Rc::new)
            });
            if listed.is_some() {
                return listed.clone();
            }
            if around.join(".git").exists() {
                break;
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::Listed;

    #[test]
    fn a_list_names_its_packages() {
        let wally =
            "[package]\nname = \"a/shop\"\n\n[dependencies]\nSignal = \"b/signal@1\" # fast\n# Old = \"b/old@1\"\n\
                     \"t\" = \"c/t@3\"\n[server-dependencies]\nStore=\"b/store@1\"\n[place]\nshared-packages = \"x\"";
        let mut listed = Listed::default();
        listed.read("wally.toml", wally);
        assert_eq!(listed.names().collect::<Vec<_>>(), ["Signal", "t", "Store"]);
        let pesde = "[target]\nlib = \"src\"\n[dependencies]\nvide = { name = \"b/vide\", version = \"1\" }\n[dependencies.React]\nname = \"react\"";
        listed.read("pesde.toml", pesde);
        assert_eq!(listed.names().skip(3).collect::<Vec<_>>(), ["vide", "React"]);
        assert_eq!((listed.file_with("Store"), listed.file_with("vide")), (Some("wally.toml"), Some("pesde.toml")));
        assert!(!listed.has("shared-packages"));
        listed.read("wally.toml", "[dev-dependencies]\nJest = \"a/jest@1\"");
        assert!(listed.has("Jest") && listed.needs("Jest").is_none() && listed.needs("Store").is_some());
    }
}
