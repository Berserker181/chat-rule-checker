//! Whether somebody typed the text that a handler shows. What the scripts of the players send says so: the text of a
//! box is typed, and the name of an object or a text of the script isn't. If nobody can say what is sent, or if no
//! script is known that sends it, the names have to say that it is a text.

use std::sync::Arc;

use super::checker::{Checking, Handler};
use super::facts::{At, Call, Cleaned, Harm, How, OWN};
use super::follow::{Seen, Way};
use super::links;
use super::parse::{Func, Parsed, Range};
use super::trace::{each_param, names_choice, names_text, Known};
use crate::messages::{Given, Message, Writer};
use crate::remotes::Reach;

/// So many parameters are looked at.
const MOST: usize = 12;

/// Names that say nothing about what is in there.
const SAYS_NOTHING: &[&str] =
    &["data", "payload", "value", "args", "arguments", "info", "params", "packet", "body", "content", "request", "..."];

/// Words for what people write to each other. A "name" or a "title" can be the one of a thing, too.
const WRITTEN: &[&str] =
    &["text", "message", "msg", "chat", "nick", "motto", "slogan", "bio", "comment", "caption", "greeting", "note"];

/// For each message that a handler gets, what each of its parameters is, from the first one that isn't Roblox's.
pub type Rows = Vec<Vec<Arc<Given>>>;

fn row(message: &Message) -> Vec<Arc<Given>> {
    let rest = Arc::new(Given { writer: message.rest, ..Given::default() });
    (0..MOST).map(|at| message.given.get(at).unwrap_or(&rest).clone()).collect()
}

fn at(row: &[Arc<Given>], param: At, skip: At) -> Option<&Arc<Given>> {
    row.get(usize::try_from(param - skip - 1).ok()?)
}

/// Adds parts that nobody typed to those that are clean. Gives false if they were clean before.
pub(super) fn without<'a>(cleaned: &mut Option<Cleaned<'a>>, parts: &[&'a str]) -> bool {
    let mut all = cleaned.as_ref().map_or_else(Vec::new, |cleaned| cleaned.to_vec());
    let is_certain =
        |all: &[(&str, How)], part: &str| all.iter().any(|(other, how)| *other == part && matches!(how, How::Certain));
    let new: Vec<&str> = parts.iter().filter(|part| !is_certain(&all, part)).copied().collect();
    all.retain(|(part, _)| !new.contains(part));
    let is_more = !new.is_empty();
    all.extend(new.into_iter().map(|part| (part, How::Certain)));
    *cleaned = Some(Arc::new(all));
    is_more
}

/// `action` and `data.action`: the parameter, counted from 1, and the field.
type Place<'a> = (At, Option<&'a str>);

fn place_of<'a>(p: &Parsed<'a>, func: &Func<'a>, path: Range) -> Option<Place<'a>> {
    let of = |path: Range| {
        let field = match path.last - path.first {
            0 => None,
            2 if p.code(path.first + 1) == "." => Some(p.code(path.last)),
            _ => return None,
        };
        Some((func.has_param(p.name(path.first))?, field))
    };
    // local action = data.action
    let value = || p.assigned.get(p.name(path.first)).copied().filter(|_| path.first == path.last);
    of(path).or_else(|| value().and_then(of))
}

/// The texts that a parameter must be for this place to run: `if action == "Rename" then`
fn wanted<'a>(p: &Parsed<'a>, func: &Func<'a>, index: At) -> Vec<(Place<'a>, Vec<&'a str>)> {
    let mut all = Vec::new();
    for (start, _) in p.conditions(index).into_iter().filter(|(start, is_true)| *is_true && func.holds(*start)) {
        let last = (start..index).find(|at| p.code(*at) == "then").unwrap_or(start);
        let joined = |word: &str| (start..last).filter(|at| p.code(*at) == word).count();
        let mut here: Vec<(Place, Vec<&str>)> = Vec::new();
        for at in (start..last).filter(|at| p.code(*at) == "==") {
            let place = place_of(p, func, Range { first: p.path_start(at - 1), last: at - 1 });
            let (Some(place), Some(text)) = (place, p.text(at + 1)) else { continue };
            match here.iter_mut().find(|(other, _)| *other == place) {
                Some((_, texts)) => texts.push(text),
                None => here.push((place, vec![text])),
            }
        }
        // "if action == "Rename" or isAdmin(player) then" says nothing.
        let is_list = here.len() == 1 && joined("and") == 0 && here[0].1.len() == joined("or") + 1;
        if joined("or") == 0 || is_list {
            all.extend(here);
        }
    }
    all
}

/// What the name of something that a script sends says about it: a text, something else, or nothing.
fn says(name: &str) -> Option<bool> {
    let lower = |name: &str| name.to_ascii_lowercase();
    if SAYS_NOTHING.contains(&&*lower(name)) {
        return None;
    }
    if let Some((_, field)) = name.rsplit_once('.') {
        // The "name" of a recipe is in the data of the game.
        let field = lower(field);
        return Some(WRITTEN.iter().any(|word| field.contains(word)));
    }
    Some(calls_it_text(name))
}

/// Whether somebody who calls something this means a text that people write.
pub(super) fn calls_it_text(name: &str) -> bool {
    names_text(name) && !names_choice(name)
}

/// What the names of a thing in its handler say, like [`says`]. `otherwise` is whether it is called a text further on.
fn called<'n>(names: impl Iterator<Item = &'n str>, otherwise: bool) -> Option<bool> {
    let says: Vec<bool> = names.filter_map(says).collect();
    if says.is_empty() {
        return otherwise.then_some(true);
    }
    Some(says.contains(&true))
}

/// Each recipe and each animation has a field with one of these names, too.
fn is_of_things(field: &str) -> bool {
    ["name", "title", "description"].iter().any(|word| word.eq_ignore_ascii_case(field))
}

fn is_whole(fields: &[&str]) -> bool {
    fields.is_empty() || fields.contains(&"*")
}

impl<'a> Checking<'_, 'a> {
    /// What the scripts of the game send to the remote whose event stands at `event`. Nothing if nobody knows that, as
    /// with a remote that another script only hands on to a function. An empty list means that no other script uses it.
    fn rows_of(&self, event: At) -> Option<Rows> {
        let (p, game) = (self.p, self.game?);
        let mut names: Vec<&str> = Vec::new();
        if links::is_known(p, event - 2) {
            names = links::names_at(p, event - 2);
        } else {
            let (_, reaches) = p.remotes.heard.iter().find(|(at, _)| p.index_of(*at) == Some(event))?;
            for reach in reaches {
                let Reach::Named(name) = reach else { return None };
                names.push(name);
            }
        }
        let mut all: Vec<&Arc<Message>> = Vec::new();
        for name in &names {
            for message in game.sent(name) {
                if !all.iter().any(|other| Arc::ptr_eq(other, message)) {
                    all.push(message);
                }
            }
        }
        if all.is_empty() && names.iter().any(|name| game.is_mentioned_twice(name)) {
            return None;
        }
        Some(all.into_iter().map(|message| row(message)).collect())
    }

    /// Notes what each of these handlers gets, if all events that it hears are known.
    pub(super) fn note_rows(&mut self, event: Option<At>, handlers: &[Handler]) {
        let rows = event.and_then(|event| self.rows_of(event));
        for handler in handlers {
            let key = match handler {
                Handler::Here(func) => (true, *func as At),
                Handler::Elsewhere(at) => (false, *at),
            };
            let all = self.rows.entry(key).or_insert_with(|| Some(Vec::new()));
            match (all.as_mut(), &rows) {
                (Some(all), Some(rows)) => all.extend(rows.iter().cloned()),
                _ => *all = None,
            }
        }
    }

    /// The same for the function `other` of a table, if the function `number` calls it as "handlers[action](player,
    /// data)" with the "[" at `open`.
    pub(super) fn note_rows_of_table(&mut self, (number, skip): (usize, At), open: At, (other, others): (usize, At)) {
        let (p, func) = (self.p, &self.p.functions[number]);
        let Some(Some(rows)) = self.rows.get(&(true, number as At)) else { return };
        // Somebody can ask whether there is one first: if not handlers[action] then return end
        let (table, key) = (p.name(open - 1), p.name(open + 1));
        let bracket_of = |open: At| {
            let (start, after) = (p.chain_start(open - 1), p.end_of(open) + 1);
            match (p.code(after), p.code(start - 1)) {
                ("(", _) => Some(after),
                // pcall(handlers[action], player, data)
                (",", "(") => Some(start - 1),
                // local handler = handlers[action] ... handler(player, data)
                (_, "=") if p.is_name(start - 2) => (after..=func.last).find_map(|at| {
                    let is_it = p.name(at) == p.name(start - 2) && !p.is_part(at);
                    match (p.code(at + 1), p.code(at - 1)) {
                        ("(", _) if is_it => Some(at + 1),
                        (",", "(") if is_it => Some(at - 1),
                        _ => None,
                    }
                }),
                _ => None,
            }
        };
        let is_same = |at: &At| p.code(*at) == "[" && p.name(at - 1) == table && p.name(at + 1) == key;
        let Some(bracket) = (func.first..=func.last).filter(is_same).find_map(bracket_of) else { return };
        let is_first = !matches!(p.code(bracket - 1), "pcall" | "xpcall" | "spawn" | "defer");
        let arguments = p.arguments(bracket).into_iter().skip(usize::from(!is_first));
        let Some(key) = place_of(p, func, Range { first: open + 1, last: p.end_of(open) - 1 }) else { return };
        let name = p.functions[other].name.unwrap_or_default();
        let part = |row: &[Arc<Given>], (param, field): Place| {
            let given = at(row, param, skip)?;
            Some(field.map_or_else(|| given.clone(), |field| Arc::new(given.part(field))))
        };
        let is_meant = |row: &&Vec<Arc<Given>>| {
            let text = part(row, key).and_then(|given| given.text.clone());
            text.is_none_or(|text| *text == *name)
        };
        let unknown = Arc::new(Given { writer: Writer::Unknown, ..Given::default() });
        let rest = func.params.iter().position(|param| *param == "...").map(|at| at as At + 1);
        let arguments: Vec<Range> = arguments.collect();
        let new = rows.iter().filter(is_meant).map(|row| {
            let mut new = Vec::new();
            for range in &arguments {
                match rest.filter(|_| p.code(range.last) == "...") {
                    Some(rest) => new.extend((rest..).map_while(|param| at(row, param, skip)).cloned()),
                    None => new
                        .push(place_of(p, func, *range).and_then(|place| part(row, place)).unwrap_or(unknown.clone())),
                }
            }
            new
        });
        let new = new.map(|row| row.into_iter().skip(usize::try_from(others).unwrap_or(0)).collect()).collect();
        self.rows.entry((true, other as At)).or_insert(Some(new));
    }

    /// What the messages say about the parts `fields` of a value from the player that is used at `index`. Nothing if no
    /// script sends one.
    fn who_wrote(&self, number: usize, skip: At, known: &Known<'a>, fields: &[&'a str], index: At) -> Option<Given> {
        let (p, func) = (self.p, &self.p.functions[number]);
        let rows = self.rows.get(&(true, number as At))?.as_ref()?;
        let wanted = wanted(p, func, index);
        let is_meant = |row: &&Vec<Arc<Given>>| {
            wanted.iter().all(|((param, field), texts)| {
                let Some(given) = at(row, *param, skip) else { return true };
                let text = field.map_or_else(|| given.text.clone(), |field| given.part(field).text);
                text.is_none_or(|text| texts.contains(&&*text))
            })
        };
        let given = rows.iter().filter(is_meant).flat_map(|row| {
            each_param(known.params).filter_map(|param| at(row, param, skip)).map(|given| parts(given, fields))
        });
        given.reduce(Given::or)
    }

    /// Whether somebody typed what is shown: the parts `fields` of what a handler gets. `otherwise` is whether it is
    /// called a text further on.
    pub(super) fn is_typed(
        &self,
        number: usize,
        skip: At,
        known: &Known<'a>,
        fields: &[&'a str],
        index: At,
        otherwise: bool,
    ) -> bool {
        let given = self.who_wrote(number, skip, known, fields, index);
        let func = &self.p.functions[number];
        let params = each_param(known.params).map(|param| func.param(param));
        let called = if is_whole(fields) {
            called(params, otherwise)
        } else {
            called(fields.iter().copied().filter(|field| !is_of_things(field)), otherwise)
        };
        let is_unused = matches!(self.rows.get(&(true, number as At)), Some(Some(rows)) if rows.is_empty());
        is_unused || self.is_text_for(given.as_ref(), called, fields)
    }

    fn is_text_for(&self, given: Option<&Given>, called: Option<bool>, fields: &[&str]) -> bool {
        match given {
            Some(Given { writer: Writer::Player, .. }) => true,
            // A script that always sends the same text tries out what somebody will type later.
            Some(Given { writer: Writer::Game, text, .. }) => text.is_some() && called == Some(true),
            Some(Given { names, .. }) => {
                let says: Vec<bool> = names.iter().filter_map(|name| says(name)).collect();
                if says.is_empty() {
                    called == Some(true)
                } else {
                    // The names can be those of the other fields: { title = title, day = day }
                    says.contains(&true) && (is_whole(fields) || called != Some(false))
                }
            }
            None => called == Some(true) || !self.game.is_some_and(|game| game.has_senders()),
        }
    }

    /// Whether one of the things that this handler gets can be a text that somebody typed.
    pub(super) fn can_be_text(&self, number: usize, skip: At) -> bool {
        let Some(Some(rows)) = self.rows.get(&(true, number as At)) else { return true };
        let func = &self.p.functions[number];
        let params = skip + 1..=(func.params.len() as At).max(skip + 1);
        rows.is_empty()
            || params.into_iter().any(|param| {
                let given = rows.iter().filter_map(|row| at(row, param, skip)).map(|given| (**given).clone());
                let called = called(std::iter::once(func.param(param)), false);
                given.reduce(Given::or).is_none_or(|given| {
                    let is_unclear = given.writer == Writer::Unknown && (given.names.is_empty() || given.is_table);
                    is_unclear && self.takes_text(func, param) || self.is_text_for(Some(&given), called, &[])
                })
            })
    }

    /// Whether a function calls this parameter a text, or something that it takes out of it: data.message
    fn takes_text(&self, func: &Func<'a>, param: At) -> bool {
        let (p, name) = (self.p, func.param(param));
        let is_text = |field: &str| calls_it_text(field) || is_of_things(field);
        calls_it_text(name)
            || (func.first..=func.last)
                .any(|at| p.code(at) == name && !p.is_part(at) && p.code(at + 1) == "." && is_text(p.code(at + 2)))
    }

    /// The way of a text to others through the function of another script at `index`, which handles a message.
    pub(super) fn text_elsewhere(&self, index: At, call: &Call<'a>, argument: At) -> Way {
        let rows = self.rows.get(&(false, index)).and_then(Option::as_ref);
        let mut cleaned = None;
        loop {
            let mut seen = Seen::new(false, cleaned.clone());
            let way = self.world().reaches(call, argument, Harm::Text, OWN, &mut seen)?;
            let given = rows.into_iter().flatten().filter_map(|row| at(row, argument, 1));
            let given = given.map(|given| parts(given, &seen.fields)).reduce(Given::or);
            let world = self.world();
            let found = world.candidates(call, OWN);
            let params = found.iter().map(|id| {
                let params = &world.record(*id).params;
                usize::try_from(argument - 1).ok().and_then(|at| params.get(at)).copied().unwrap_or_default()
            });
            let is_part = !is_whole(&seen.fields);
            let called = if is_part {
                called(seen.fields.iter().copied().filter(|field| !is_of_things(field)), seen.says)
            } else {
                called(params, seen.says)
            };
            if rows.is_some_and(Vec::is_empty) || self.is_text_for(given.as_ref(), called, &seen.fields) {
                return Some(way);
            }
            if !is_part || !without(&mut cleaned, &seen.fields) {
                return None;
            }
        }
    }
}

fn parts(given: &Given, fields: &[&str]) -> Given {
    if is_whole(fields) {
        return given.clone();
    }
    fields.iter().map(|field| given.part(field)).reduce(Given::or).unwrap_or_default()
}
