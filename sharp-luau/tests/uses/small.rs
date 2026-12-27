//! A small game that is written down as one text, with labels at the lines that an answer has to name.
//!
//! `== ReplicatedStorage.Shop` starts a script. It is a ModuleScript, or what stands in brackets behind it. `--!` at the
//! end of a line says which places are there, such as `--! exact calls`. Several have a comma between them. Every place
//! that has no label is wrong, and every label without a place was missed.

use std::collections::HashMap;
use std::sync::Arc;

use sharp_luau::game::session::uses::Names;
use sharp_luau::game::session::{Answer, Item, Question, Session, Told};
use sharp_luau::game::side::Runs;
use sharp_luau::game::Finding;
use sharp_luau::uses::change::{self, Change, Outcome, Plan};
use sharp_luau::uses::{About, Thing, Use, Uses};

pub struct Small {
    pub items: Vec<Item>,
    pub session: Session,
    pub findings: Vec<Finding>,
    pub names: Names,
}

pub fn names(place: &str) -> Vec<Arc<str>> {
    place.split('.').map(Arc::from).collect()
}

pub fn item(number: usize, place: &str, class: &str, source: &str) -> Item {
    let service = place.split('.').next();
    let name = place.rsplit('.').next().unwrap_or(place);
    let runs = Runs::new(class, None, None, service);
    Item { number, name: name.into(), path: place.into(), source: source.into(), runs }
}

pub fn read(text: &str) -> Vec<Item> {
    let mut items = Vec::new();
    for part in text.split("\n== ").skip(1) {
        let (head, source) = part.split_once('\n').unwrap_or((part, ""));
        let (place, class) = head.split_once(" (").unwrap_or((head, "ModuleScript)"));
        items.push(item(items.len() + 1, place.trim(), class.trim_end_matches(')'), source));
    }
    assert!(!items.is_empty(), "no script in {text}");
    items
}

impl Small {
    pub fn new(text: &str) -> Self {
        Self::of(read(text))
    }

    pub fn of(items: Vec<Item>) -> Self {
        let mut session = Session::default();
        let Answer { findings, unfinished, .. } =
            session.check(items.clone(), Vec::new(), Arc::default()).expect("nobody stopped it");
        assert!(unfinished.is_empty());
        let names = items.iter().map(|item| (item.number, names(&item.path))).collect::<HashMap<_, _>>().into();
        Self { items, session, findings, names }
    }

    pub fn number(&self, place: &str) -> usize {
        self.items.iter().find(|item| &*item.path == place).unwrap_or_else(|| panic!("no {place}")).number
    }

    pub fn thing(&self, place: &str) -> Thing {
        let same = self.items.iter().filter(|item| &*item.path == place).count();
        let script = self.items.iter().find(|item| &*item.path == place).map(|item| item.number);
        Thing { names: names(place), has_twin: same > 1, script }
    }

    /// `field ReplicatedStorage.Shop buy`, `thing Workspace.Door`, `attribute Open`, `tag Door`, `shared Coins`, or
    /// `variable ReplicatedStorage.Shop:2 name`.
    pub fn about(&self, words: &str) -> About {
        let words: Vec<&str> = words.split(' ').collect();
        match words[..] {
            ["field", script, path] => About::Field { script: self.number(script), path: names(path) },
            ["thing", place] => About::Thing(self.thing(place)),
            ["attribute", name] => About::Attribute { name: name.into(), of: None },
            ["attribute", name, "of", place] => About::Attribute { name: name.into(), of: Some(self.thing(place)) },
            ["tag", name] => About::Tag(name.into()),
            ["shared", name] => About::Shared(name.into()),
            ["variable", place, name] => {
                let (script, line) = place.split_once(':').expect("a line");
                let (script, line) = (self.number(script), line.parse::<usize>().expect("a line"));
                let source = &self.items.iter().find(|item| item.number == script).expect("it").source;
                let start: usize = source.split_inclusive('\n').take(line - 1).map(str::len).sum();
                About::Variable { script, at: (start + source[start..].find(name).expect("the name")) as u32 }
            }
            _ => panic!("nobody can ask {words:?}"),
        }
    }

    pub fn ask(&mut self, about: &About) -> Uses {
        match self.session.tell(Question::Uses(about.clone()), &self.names, &Arc::default()) {
            Ok(Told::Uses(uses)) => uses,
            other => panic!("{other:?}"),
        }
    }

    pub fn change(&mut self, change: &Change, copy: Option<Vec<Item>>) -> Outcome {
        change::change(&mut self.session, &self.findings, change, copy, &self.names, &Arc::default())
            .expect("an answer")
    }

    /// A new name for something in a script.
    pub fn rename(&mut self, about: &About, to: &str) -> Plan {
        let names = self.names.clone();
        let copy = |items| items;
        change::rename(&mut self.session, &self.findings, about, to, copy, (&names, &names), &Arc::default())
            .expect("an answer")
    }

    pub fn place(&self, place: &Use) -> String {
        let item = self.items.iter().find(|item| item.number == place.script).expect("a script of the game");
        format!("{}:{} {} {}", item.path, place.line, place.sure.name(), place.does.name())
    }

    /// What the labels say.
    pub fn labels(&self) -> Vec<String> {
        let mut all = Vec::new();
        for item in &self.items {
            for (line, text) in (1..).zip(item.source.lines()) {
                let Some((_, labels)) = text.split_once("--!") else { continue };
                all.extend(labels.split(',').map(|label| format!("{}:{line} {}", item.path, label.trim())));
            }
        }
        all.sort();
        all
    }

    pub fn holds(&mut self, about: &str) {
        let uses = self.ask(&self.about(about));
        assert!(uses.unread.is_empty(), "{:?}", uses.unread);
        let mut found: Vec<String> = uses.places.iter().map(|place| self.place(place)).collect();
        found.sort();
        let labels = self.labels();
        let only = |some: &[String], other: &[String]| -> String {
            let mut left = other.to_vec();
            some.iter()
                .filter(|one| left.iter().position(|other| other == *one).map(|at| left.remove(at)).is_none())
                .map(|one| format!("\n  {one}"))
                .collect()
        };
        assert!(found == labels, "{about}\nwrong:{}\nmissed:{}", only(&found, &labels), only(&labels, &found));
    }
}

pub fn holds(about: &str, game: &str) {
    Small::new(game).holds(about);
}
