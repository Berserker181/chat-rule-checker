//! A small game that talks to the program as the plugin does.

use std::collections::BTreeMap;

use sharp_luau::json::{map, Json};
use sharp_luau::server::Server;

/// A thing in the game: its place, its class, its text if it is a script, and more fields as JSON.
pub type Thing<'a> = (&'a str, &'a str, Option<&'a str>, &'a str);

pub struct Game {
    pub server: Server,
    check: Json,
    pub ids: BTreeMap<String, usize>,
    /// The places of which everything was sent.
    pub complete: Vec<String>,
}

impl Game {
    pub fn new(things: &[Thing]) -> Self {
        let server = Server::default();
        let body = map([("protocol", 4.into()), ("oldest", 4.into()), ("window", "A".into())]);
        let check = server.answer("/start", &body.to_string(), |_| ()).expect("it starts");
        let check = check.get("check").expect("a name").clone();
        let mut game = Self { server, check, ids: BTreeMap::new(), complete: Vec::new() };
        game.send(things);
        game
    }

    fn id(&mut self, place: &str) -> usize {
        let next = self.ids.len() + 1;
        *self.ids.entry(place.to_owned()).or_insert(next)
    }

    /// Sends these, and all that they are in.
    pub fn send(&mut self, things: &[Thing]) {
        let (mut scripts, mut objects) = (Vec::new(), Vec::new());
        for (number, (place, class, source, more)) in things.iter().enumerate() {
            let parts: Vec<&str> = place.split('.').collect();
            for until in 1..parts.len() {
                let around = parts[..until].join(".");
                if !self.ids.contains_key(&around) && !things.iter().any(|(place, ..)| *place == around) {
                    let folder = if until == 1 { parts[0] } else { "Folder" };
                    let entry = self.entry(&around, folder);
                    objects.push(Json::Map(entry));
                }
            }
            let mut entry = self.entry(place, class);
            if let Json::Map(more) = Json::parse(if more.is_empty() { "{}" } else { more }).expect("more fields") {
                entry.extend(more);
            }
            if let Some(source) = source {
                let text = self.ids.len() * 1000 + number;
                entry.extend([("text".into(), text.into()), ("source".into(), (*source).into())]);
                scripts.push(Json::Map(entry));
            } else {
                objects.push(Json::Map(entry));
            }
        }
        let body = [("scripts", Json::List(scripts)), ("objects", Json::List(objects))];
        self.ask("/scripts", body.into_iter().collect());
    }

    fn entry(&mut self, place: &str, class: &str) -> Vec<(String, Json)> {
        let mut entry = vec![("id".to_owned(), self.id(place).into())];
        let (parent, name) = place.rsplit_once('.').map_or((None, place), |(parent, name)| (Some(parent), name));
        entry.push(("name".into(), name.into()));
        entry.push(("class".into(), class.into()));
        if let Some(parent) = parent {
            entry.push(("parent".into(), self.id(parent).into()));
        }
        entry
    }

    pub fn ask(&self, path: &str, body: Vec<(&str, Json)>) -> Json {
        let mut body: Vec<_> = body.into_iter().map(|(name, value)| (name.to_owned(), value)).collect();
        body.push(("check".into(), self.check.clone()));
        let answer = self.server.answer(path, &Json::Map(body).to_string(), |_| ());
        answer.unwrap_or_else(|(status, why)| panic!("{path}: {status} {why}"))
    }

    pub fn check(&self, settings: Option<&str>) -> Json {
        let complete = self.complete.iter().map(|place| place.as_str().into()).collect();
        let mut body = vec![
            ("numbers", Json::List(Vec::new())),
            ("items", Json::List(Vec::new())),
            ("complete", Json::List(complete)),
        ];
        body.extend(settings.map(|settings| ("settings", settings.into())));
        self.ask("/check", body)
    }

    /// The answer about these settings. They have to be good ones.
    pub fn with(&self, game: &str) -> Json {
        let text = format!("{{\"chatRuleChecker\": 2, \"game\": {game}}}");
        let answer = self.check(Some(&text));
        assert_eq!(texts(&answer, "own", "problems"), [""; 0], "{text}");
        answer
    }

    /// What one rule finds, as "place:line", and what is said about it.
    pub fn rule(&self, rule: &str) -> (Vec<String>, Vec<String>) {
        let answer = self.with(&format!("{{\"own\": [{rule}]}}"));
        (own(&answer), texts(&answer, "own", "notes"))
    }
}

pub fn list<'a>(answer: &'a Json, name: &str) -> &'a [Json] {
    answer.get(name).and_then(Json::list).unwrap_or_else(|| panic!("no {name} in {answer}"))
}

pub fn text<'a>(value: &'a Json, name: &str) -> &'a str {
    value.get(name).and_then(Json::text).unwrap_or_default()
}

pub fn texts(answer: &Json, group: &str, name: &str) -> Vec<String> {
    let group = answer.get(group).unwrap_or_else(|| panic!("no {group}"));
    list(group, name).iter().map(|one| one.text().expect("a text").to_owned()).collect()
}

/// What the person's own rules found.
pub fn own(answer: &Json) -> Vec<String> {
    let mine = list(answer, "findings").iter().filter(|one| text(one, "label") == "Your rule");
    let line = |one: &Json| one.get("line").and_then(Json::index).map_or(String::new(), |line| format!(":{line}"));
    mine.map(|one| format!("{}{}", text(one, "where"), line(one))).collect()
}
