//! Questions about the whole game: see the list at the top of `server.rs`. All of them are about the last check, and
//! nothing in the game changes. If the game changed since, they answer 409.
//!
//! Something in the game is asked about with an `about`:
//!
//! - `{kind: "field", script, path: [name]}`: what a module gives, or what is in there
//! - `{kind: "thing", id}`, or `{kind: "thing", names: [name], twin}` for one that the program wasn't told about
//! - `{kind: "attribute", name, id}`: of one thing, or of any without `id`
//! - `{kind: "tag", name}` and `{kind: "shared", name}`, which is `_G.name`
//! - `{kind: "at", script, line, column}`: whatever stands there. `column` is in bytes, from 1.
//!
//! `/find` with `{text}` answers `{found: [about + {name, where, class, parameters}], more}`. Without a text these are all scripts.
//! `/around` with `{script}` answers `{needs, neededBy, gives, picks}`. `picks` says how many places in the game load
//! something that nobody knows before it runs. They can need this script too.
//! `/uses` with `{about}` answers `{about, name, places, counts: {exact, workedOut, possible, unknown}, elsewhere,
//! unread}`. A place is `{script, text, where, line, code, start, end, does, sure, why, member}`.
//! `/impact` with `{change}` answers `{hits: [place + {fails, says}], follows: [place], unclear: [place], stays, inside,
//! behind, elsewhere, unread, effect: {new, gone}, already}`. `follows` are lines that use a variable which gets its
//! value at one of the hits. `effect` is what a check says about a copy with the change, and `already` are
//! the problems that the same scripts have now. A change is one of
//!
//! - `{kind: "rename", about, to}`, `{kind: "move", about, into: names, id}`, `{kind: "delete", about}`, for a thing
//! - `{kind: "parameters", about, parameters: [name], method}`, `{kind: "remove", about}`, `{kind: "value", about}`, for
//!   what a module gives. "value" is for `shared` too
//! - `{kind: "gives", script, is}`, where `is` is "table", "function" or "other"
//! - `{kind: "rename", about}` for an attribute
//! - `{kind: "side", script, side}`, where `side` is "server" or "client"
//!
//! `/rename` with `{about, to}` answers `{edits: [{script, text, where, edits}], elsewhere}`, or
//! `{why, unclear: [place]}`. `elsewhere` counts the places that take a name which is only known while the game runs. It
//! is only done if no script and nothing in the game has the old name in another way.
//!
//! `/tidy` answers `{empty, unused, plain, picks, unread}`: scripts without code, modules that nothing seems to use, and
//! scripts that still have the name that Studio gave them, if there are several. If `picks` isn't 0, something loads
//! modules that nobody knows, and then none is called unused. None of it is a problem.

use std::sync::Arc;

use super::snapshot::{out_of_step, Otherwise, Scripts};
use super::{edits, refuse, stopped, Answer, Check, Refusal, MISSING};
use crate::budget::Budget;
use crate::diag::LineMap;
use crate::game::session::uses::{end_of, Names};
use crate::game::session::{Item, Question, Session, Stopped, Told};
use crate::game::side::{Runs, Side};
use crate::game::{shorten, Finding};
use crate::json::{map, Json};
use crate::own::facts::{Export, Table};
use crate::possible::FUNCTION;
use crate::uses::change::{self, Change, Kind};
use crate::uses::read::Found;
use crate::uses::{local, About, Sure, Thing, Use};

pub const ALL: [&str; 6] = ["/find", "/around", "/uses", "/impact", "/rename", "/tidy"];

/// Nobody reads more of them, and Studio takes long to show them.
const MOST_PLACES: usize = 500;
const MOST_FOUND: usize = 200;

/// Something that somebody can search for.
pub struct Known {
    about: Vec<(&'static str, Json)>,
    name: String,
    lower: String,
    place: String,
    class: String,
}

pub fn answer(check: &mut Check, path: &str, body: &Json, budget: &Arc<Budget>) -> Answer {
    check.snapshot.is_about(body)?;
    if !check.is_checked {
        return out_of_step();
    }
    match path {
        "/find" => find(check, body),
        "/around" => around(check, body, budget),
        "/uses" => uses(check, body, budget),
        "/impact" => impact(check, body, budget),
        "/tidy" => tidy(check, body, budget),
        _ => rename(check, body, budget),
    }
}

fn tidy(check: &mut Check, body: &Json, budget: &Arc<Budget>) -> Answer {
    let names = check.snapshot.all_names(None);
    let modules = check.snapshot.scripts_of("ModuleScript");
    let take = |told| if let Told::Tidy(tidy) = told { Some(tidy) } else { None };
    let tidy = ask(&mut check.session, Question::Tidy(modules), &names, budget, take)?;
    let is_plain = |item: &&Item| matches!(&*item.name, "Script" | "LocalScript" | "ModuleScript");
    let plain: Vec<usize> = check.session.items().iter().filter(is_plain).map(|item| item.number).collect();
    let scripts = check.snapshot.read(body)?;
    Ok(map([
        ("empty", show_scripts(&tidy.empty, &scripts)),
        ("unused", show_scripts(&tidy.unused, &scripts)),
        ("plain", show_scripts(if plain.len() > 1 { &plain } else { &[] }, &scripts)),
        ("picks", tidy.picks.into()),
        ("unread", show_scripts(&tidy.unread, &scripts)),
    ]))
}

/// Asks the session a question, whose answer is always of the same kind.
fn ask<T>(
    session: &mut Session,
    question: Question,
    names: &Names,
    budget: &Arc<Budget>,
    take: impl FnOnce(Told) -> Option<T>,
) -> Result<T, Refusal> {
    let told = session.tell(question, names, budget).or_else(stopped)?;
    take(told).map_or_else(|| stopped(Stopped::Broken), Ok)
}

fn text<'a>(value: &'a Json, name: &str) -> Option<&'a str> {
    value.get(name).and_then(Json::text)
}

fn texts(value: &Json, name: &str) -> Option<Vec<Arc<str>>> {
    value.get(name)?.list()?.iter().map(|one| one.text().map(Arc::from)).collect()
}

fn missing<T>(value: Option<T>) -> Result<T, Refusal> {
    value.map_or_else(|| refuse(400, MISSING), Ok)
}

// What is asked about ----------------------------------------------------------------------------

fn thing(check: &Check, value: &Json) -> Option<Thing> {
    match value.get("id") {
        Some(id) => check.snapshot.thing(id.index()?),
        None => {
            let names = texts(value, "names").filter(|names| !names.is_empty())?;
            let has_twin = matches!(value.get("twin"), Some(Json::Bool(true)));
            Some(Thing { names, has_twin, script: None })
        }
    }
}

fn script(check: &Check, value: &Json) -> Option<usize> {
    let number = value.get("script")?.index()?;
    check.session.items().binary_search_by_key(&number, |item| item.number).ok().map(|_| number)
}

fn source(check: &Check, number: usize) -> Option<Arc<str>> {
    let items = check.session.items();
    let at = items.binary_search_by_key(&number, |item| item.number).ok()?;
    Some(items[at].source.clone())
}

fn about(check: &mut Check, value: &Json, names: &Names, budget: &Arc<Budget>) -> Result<About, Refusal> {
    let name = || text(value, "name").map(Arc::from);
    Ok(match missing(text(value, "kind"))? {
        "field" => {
            let path = texts(value, "path").filter(|path| !path.is_empty());
            About::Field { script: missing(script(check, value))?, path: missing(path)? }
        }
        "thing" => About::Thing(missing(thing(check, value))?),
        "attribute" => {
            let is_any = value.get("id").is_none() && value.get("names").is_none();
            let of = if is_any { None } else { Some(missing(thing(check, value))?) };
            About::Attribute { name: missing(name())?, of }
        }
        "tag" => About::Tag(missing(name())?),
        "shared" => About::Shared(missing(name())?),
        "at" => {
            let number = missing(script(check, value))?;
            let whole = |name| value.get(name).and_then(Json::index).filter(|one| *one > 0);
            let (line, column) = (missing(whole("line"))?, missing(whole("column"))?);
            let source = missing(source(check, number))?;
            let start: usize = source.split_inclusive('\n').take(line - 1).map(str::len).sum();
            let at = (start + column - 1).min(source.len()) as u32;
            let take = |told| if let Told::At(found) = told { Some(found) } else { None };
            let found = ask(&mut check.session, Question::At(number, at), names, budget, take)?;
            let found = match found {
                Some(Found::Variable) => Some(About::Variable { script: number, at }),
                Some(Found::Field(script, path)) => Some(About::Field { script, path }),
                Some(Found::Shared(name)) => Some(About::Shared(name)),
                Some(Found::Attribute(name)) => Some(About::Attribute { name, of: None }),
                Some(Found::Tag(name)) => Some(About::Tag(name)),
                Some(Found::Way(way)) => {
                    let own = names.get(&number).map_or(&[][..], Vec::as_slice);
                    end_of(&way, own).filter(|names| !names.is_empty()).map(|names| {
                        let same = check.snapshot.find(&names).and_then(|id| check.snapshot.thing(id));
                        About::Thing(same.unwrap_or(Thing { names, has_twin: false, script: None }))
                    })
                }
                None => None,
            };
            let Some(found) = found else {
                return refuse(400, "Nobody can say what stands there. Click on a name in the script.");
            };
            found
        }
        _ => return refuse(400, MISSING),
    })
}

/// What is asked about, so that somebody can ask again, and how people call it.
fn told_about(about: &About, scripts: &Scripts) -> (Json, String) {
    let list = |names: &[Arc<str>]| Json::List(names.iter().map(|name| (&**name).into()).collect());
    let thing_of = |thing: &Thing| {
        let place = [("names", list(&thing.names)), ("twin", Json::Bool(thing.has_twin))];
        place.into_iter().chain(thing.script.map(|id| ("id", id.into()))).collect::<Vec<_>>()
    };
    let (kind, more, name) = match about {
        About::Variable { script, at } => {
            let source = scripts.source(*script);
            let (line, column) = LineMap::new(source.as_bytes()).position(*at);
            let more = vec![
                ("script", (*script).into()),
                ("line", (line as usize).into()),
                ("column", (column as usize).into()),
            ];
            let name = local::uses(*script, source, *at).map_or(String::new(), |(name, _)| name.to_string());
            ("at", more, name)
        }
        About::Field { script, path } => {
            let more = vec![("script", (*script).into()), ("path", list(path))];
            let module = scripts.about(*script).0.rsplit('.').next().unwrap_or_default();
            ("field", more, format!("{module}.{}", path.join(".")))
        }
        About::Thing(thing) => ("thing", thing_of(thing), thing.names.join(".")),
        About::Attribute { name, of } => {
            let mut more = of.as_ref().map(thing_of).unwrap_or_default();
            more.push(("name", (&**name).into()));
            ("attribute", more, name.to_string())
        }
        About::Tag(name) => ("tag", vec![("name", (&**name).into())], name.to_string()),
        About::Shared(name) => ("shared", vec![("name", (&**name).into())], format!("_G.{name}")),
    };
    let all = std::iter::once(("kind", kind.into())).chain(more);
    (Json::Map(all.map(|(name, value)| (name.to_owned(), value)).collect()), name)
}

// Answers ----------------------------------------------------------------------------------------

fn named(number: usize, scripts: &Scripts) -> Vec<(String, Json)> {
    let (place, version) = scripts.about(number);
    [("script", number.into()), ("text", version.into()), ("where", place.into())]
        .map(|(name, value): (&str, Json)| (name.to_owned(), value))
        .into()
}

fn show(place: &Use, scripts: &Scripts) -> Vec<(String, Json)> {
    let mut entry = named(place.script, scripts);
    let mut add = |name: &str, value: Json| entry.push((name.to_owned(), value));
    let source = scripts.source(place.script);
    add("line", (place.line as usize).into());
    add("code", shorten(LineMap::new(source.as_bytes()).text(source, place.line)).as_str().into());
    add("start", (place.at.start as usize).into());
    add("end", (place.at.end as usize).into());
    add("does", place.does.name().into());
    add("sure", place.sure.name().into());
    if let Some(why) = place.why {
        add("why", why.into());
    }
    if let Some(member) = &place.member {
        add("member", (&**member).into());
    }
    if place.is_careful {
        add("careful", Json::Bool(true));
    }
    entry
}

fn show_all(places: &[Use], scripts: &Scripts) -> Json {
    Json::List(places.iter().take(MOST_PLACES).map(|place| Json::Map(show(place, scripts))).collect())
}

fn show_scripts(numbers: &[usize], scripts: &Scripts) -> Json {
    Json::List(numbers.iter().take(MOST_PLACES).map(|number| Json::Map(named(*number, scripts))).collect())
}

fn show_findings(all: &[Finding], scripts: &Scripts) -> Json {
    let show = |one: &Finding| {
        let mut entry = named(one.place.script, scripts);
        let mut add = |name: &str, value: Json| entry.push((name.to_owned(), value));
        add("line", (one.place.line as usize).into());
        add("code", one.place.code.as_str().into());
        add("rule", one.rule.name.into());
        add("label", one.rule.label.name().into());
        add("title", one.rule.title.into());
        if let Some(note) = &one.note {
            add("note", note.as_str().into());
        }
        Json::Map(entry)
    };
    Json::List(all.iter().take(MOST_FOUND).map(show).collect())
}

fn uses(check: &mut Check, body: &Json, budget: &Arc<Budget>) -> Answer {
    let names = check.snapshot.all_names(None);
    let about = about(check, missing(body.get("about"))?, &names, budget)?;
    let take = |told| if let Told::Uses(uses) = told { Some(uses) } else { None };
    let uses = ask(&mut check.session, Question::Uses(about.clone()), &names, budget, take)?;
    let scripts = check.snapshot.read(body)?;
    let (about, name) = told_about(&about, &scripts);
    let count = |sure| uses.count(sure).into();
    let counts = map([
        ("exact", count(Sure::Exact)),
        ("workedOut", count(Sure::WorkedOut)),
        ("possible", count(Sure::Possible)),
        ("unknown", count(Sure::Unknown)),
    ]);
    Ok(map([
        ("about", about),
        ("name", name.as_str().into()),
        ("places", show_all(&uses.places, &scripts)),
        ("counts", counts),
        ("elsewhere", uses.elsewhere.into()),
        ("unread", show_scripts(&uses.unread, &scripts)),
    ]))
}

fn around(check: &mut Check, body: &Json, budget: &Arc<Budget>) -> Answer {
    let number = missing(script(check, body))?;
    let names = check.snapshot.all_names(None);
    let take = |told| if let Told::Around(around) = told { Some(around) } else { None };
    let around = ask(&mut check.session, Question::Around(number), &names, budget, take)?;
    let scripts = check.snapshot.read(body)?;
    let show = |all: &[(usize, u32, bool)]| {
        let one = |(number, line, is_sure): &(usize, u32, bool)| {
            let mut entry = named(*number, &scripts);
            entry.push(("line".into(), (*line as usize).into()));
            entry.push(("sure".into(), if *is_sure { Sure::Exact } else { Sure::Possible }.name().into()));
            Json::Map(entry)
        };
        Json::List(all.iter().take(MOST_PLACES).map(one).collect())
    };
    let facts = check.session.facts().unwrap_or_default();
    let gives = facts.into_iter().find(|one| one.number == number).map(|one| one.gives).unwrap_or_default();
    let field = |one: &Export| {
        let mut entry = vec![("name".to_owned(), one.name.as_str().into())];
        entry.extend(one.line.map(|line| ("line".to_owned(), (line as usize).into())));
        entry.push(("function".into(), Json::Bool(one.kinds == FUNCTION)));
        entry.extend(parameters(one).map(|all| ("parameters".to_owned(), all)));
        Json::Map(entry)
    };
    Ok(map([
        ("needs", show(&around.needs)),
        ("neededBy", show(&around.needed_by)),
        ("gives", Json::List(gives.fields.iter().take(MOST_PLACES).map(field).collect())),
        ("picks", around.picks.into()),
    ]))
}

// Searching --------------------------------------------------------------------------------------

fn parameters(one: &Export) -> Option<Json> {
    one.params.as_ref().map(|all| Json::List(all.iter().map(|one| one.as_str().into()).collect()))
}

/// The names that stand in quotes after a word such as `SetAttribute(`, or behind `_G.`.
fn names_after<'s>(source: &'s str, word: &str) -> Vec<&'s str> {
    let is_name = |sign: char| sign.is_ascii_alphanumeric() || sign == '_';
    let after = |(at, _): (usize, &str)| {
        let rest = &source[at + word.len()..];
        let rest = if word.ends_with('.') { rest } else { rest.strip_prefix(['"', '\''])? };
        let end = rest.find(|sign| !is_name(sign)).unwrap_or(rest.len());
        Some(&rest[..end]).filter(|name| !name.is_empty())
    };
    source.match_indices(word).filter_map(after).collect()
}

fn known(check: &mut Check) -> Vec<Known> {
    let mut all: Vec<Known> = Vec::new();
    let mut add = |about: Vec<(&'static str, Json)>, name: &str, place: &str, class: &str| {
        let lower = name.to_lowercase();
        all.push(Known { about, name: name.to_owned(), lower, place: place.to_owned(), class: class.to_owned() });
    };
    let things = check.snapshot.things();
    let (mut attributes, mut tags, mut shared) = (Vec::new(), Vec::new(), Vec::new());
    for thing in &things {
        let mut about = vec![("kind", "thing".into()), ("id", thing.id.into())];
        if thing.kind.is_some() {
            about.push(("script", thing.id.into()));
        }
        add(about, &thing.name, &thing.path, &thing.class);
        attributes.extend(thing.attributes.iter().map(|(name, _)| name.clone()));
        tags.extend(thing.tags.iter().cloned());
    }
    for one in check.session.facts().unwrap_or_default() {
        let Ok(at) = check.session.items().binary_search_by_key(&one.number, |item| item.number) else { continue };
        let place = check.session.items()[at].path.clone();
        let mut fields = |table: &Table, path: &[Json]| {
            for field in &table.fields {
                let path: Vec<Json> = path.iter().cloned().chain([field.name.as_str().into()]).collect();
                let mut about =
                    vec![("kind", "field".into()), ("script", one.number.into()), ("path", Json::List(path))];
                about.extend(parameters(field).map(|all| ("parameters", all)));
                add(about, &field.name, &place, if field.kinds == FUNCTION { "function" } else { "value" });
            }
        };
        fields(&one.gives, &[]);
        for field in &one.gives.fields {
            if let Some(inside) = &field.inside {
                fields(inside, &[field.name.as_str().into()]);
            }
        }
    }
    for item in check.session.items() {
        let take = |words: &[&str], names: &mut Vec<String>| {
            for word in words {
                names.extend(names_after(&item.source, word).into_iter().map(str::to_owned));
            }
        };
        take(&["Attribute(", "AttributeChangedSignal("], &mut attributes);
        take(&["GetTagged(", ":HasTag(", "InstanceAddedSignal(", "InstanceRemovedSignal("], &mut tags);
        take(&["_G.", "shared."], &mut shared);
    }
    for (kind, mut names) in [("attribute", attributes), ("tag", tags), ("shared", shared)] {
        names.sort_unstable();
        names.dedup();
        names.iter().for_each(|name| add(vec![("kind", kind.into()), ("name", name.as_str().into())], name, "", kind));
    }
    all
}

fn find(check: &mut Check, body: &Json) -> Answer {
    if check.known.is_empty() {
        check.known = known(check);
    }
    let text = text(body, "text").unwrap_or_default().trim().to_lowercase();
    // "Shop.buy" is the buy of Shop.
    let (around, name) = text.rsplit_once('.').unwrap_or(("", &text));
    let fits = |one: &&Known| {
        if text.is_empty() {
            return one.about.iter().any(|(name, _)| *name == "script") && one.class.ends_with("Script");
        }
        one.lower.contains(name) && (around.is_empty() || one.place.to_lowercase().contains(around))
            || one.lower.contains(&*text)
    };
    // First those that are called like this, then those that begin like this.
    let order = |one: &Known| (one.lower != name, !one.lower.starts_with(name), one.lower.len());
    let mut found: Vec<&Known> = check.known.iter().filter(fits).collect();
    if !text.is_empty() {
        found.sort_by_key(|one| order(one));
    }
    let more = found.len().saturating_sub(MOST_FOUND);
    let show = |one: &&Known| {
        let words = [("name", one.name.as_str()), ("where", &one.place), ("class", &one.class)];
        let words = words.map(|(name, value)| (name, value.into()));
        let all = one.about.iter().cloned().chain(words);
        // The name of an attribute is in what is asked about already.
        let mut entry: Vec<(String, Json)> = Vec::new();
        for (name, value) in all {
            if !entry.iter().any(|(other, _)| other == name) {
                entry.push((name.to_owned(), value));
            }
        }
        Json::Map(entry)
    };
    Ok(map([("found", Json::List(found.iter().take(MOST_FOUND).map(show).collect())), ("more", more.into())]))
}

// Changes ----------------------------------------------------------------------------------------

/// The number of a thing, if the program was told about it. Folders have one too.
fn id_of(check: &Check, value: &Json, thing: &Thing) -> Option<usize> {
    let id = value.get("id").and_then(Json::index).or(thing.script);
    id.or_else(|| check.snapshot.find(&thing.names).filter(|_| !thing.has_twin))
}

fn impact(check: &mut Check, body: &Json, budget: &Arc<Budget>) -> Answer {
    let value = missing(body.get("change"))?;
    let names = check.snapshot.all_names(None);
    let kind = missing(text(value, "kind"))?.to_owned();
    let mut otherwise: Option<Otherwise> = None;
    let mut copy: Option<Vec<Item>> = None;
    let about = match value.get("about") {
        Some(one) => Some(about(check, one, &names, budget)?),
        None => None,
    };
    let to = text(value, "to").filter(|to| !to.is_empty());
    let change = match (&*kind, about) {
        ("rename", Some(About::Attribute { name, of })) => Change::Attribute { name, of },
        ("rename" | "move" | "delete", Some(About::Thing(thing))) => {
            let about = missing(value.get("about"))?;
            let id = id_of(check, about, &thing);
            let old = thing.names.last().cloned().unwrap_or_else(|| "".into());
            let mut place = thing.names.clone();
            let known = id.and_then(|id| check.snapshot.place_of(id));
            let parent = known.and_then(|(_, parent)| parent);
            let (change, new) = match &*kind {
                "rename" => {
                    let to = missing(to)?;
                    place.pop();
                    place.push(to.into());
                    (Change::Move { thing, to: place }, Some((to.to_owned(), parent)))
                }
                "move" => {
                    let mut into = missing(texts(value, "into"))?;
                    into.push(old.clone());
                    let parent = value.get("id").and_then(Json::index);
                    (Change::Move { thing, to: into }, Some((old.to_string(), parent)))
                }
                _ => (Change::Delete(thing), None),
            };
            otherwise = id.map(|id| Otherwise { id, to: new });
            change
        }
        ("parameters", Some(About::Field { script, path })) => {
            let params = missing(texts(value, "parameters"))?.iter().map(ToString::to_string).collect();
            let is_method = matches!(value.get("method"), Some(Json::Bool(true)));
            Change::Parameters { script, path, params, is_method }
        }
        ("remove", Some(About::Field { script, path })) => Change::Remove { script, path },
        ("value", Some(About::Field { script, path })) => Change::Value { script, path },
        ("value", Some(About::Shared(name))) => Change::Shared(name),
        ("gives", _) => {
            let kind = match text(value, "is") {
                Some("table") => Kind::Table,
                Some("function") => Kind::Function,
                Some("other") => Kind::Other,
                _ => return refuse(400, MISSING),
            };
            Change::Gives { script: missing(script(check, value))?, kind }
        }
        ("side", _) => {
            let number = missing(script(check, value))?;
            let side = match text(value, "side") {
                Some("server") => Side::Server,
                Some("client") => Side::Client,
                _ => return refuse(400, MISSING),
            };
            let mut items = check.session.items().to_vec();
            for item in items.iter_mut().filter(|item| item.number == number) {
                item.runs = Runs { side, ..item.runs };
            }
            copy = Some(items);
            Change::Side { script: number, side }
        }
        _ => return refuse(400, MISSING),
    };
    if let Some(otherwise) = &otherwise {
        if let Some((_, Some(parent))) = &otherwise.to {
            if check.snapshot.is_in(*parent, otherwise.id) {
                return refuse(400, "A thing can't be put into itself.");
            }
        }
        copy = Some(check.snapshot.read_as(Some(otherwise))?.items);
    }
    let is_nothing = copy.is_none() && matches!(change, Change::Move { .. } | Change::Delete(_));
    let mut outcome =
        change::change(&mut check.session, &check.findings, &change, copy, &names, budget).or_else(stopped)?;
    if is_nothing {
        // No script is in there, so a check says the same as before.
        outcome.effect = Some(change::Effect::default());
    }
    let scripts = check.snapshot.read(body)?;
    let hits = outcome.hits.iter().take(MOST_PLACES).map(|hit| {
        let mut entry = show(&hit.place, &scripts);
        entry.push(("fails".into(), Json::Bool(hit.fails)));
        entry.push(("says".into(), hit.says.as_str().into()));
        Json::Map(entry)
    });
    let behind = outcome.behind.iter().take(MOST_PLACES).map(|(number, over)| {
        let mut entry = named(*number, &scripts);
        entry.push(("over".into(), scripts.about(*over).0.into()));
        Json::Map(entry)
    });
    let is_hit = |one: &&Finding| outcome.hits.iter().any(|hit| hit.place.script == one.place.script);
    let already: Vec<Finding> = check.findings.iter().filter(is_hit).take(MOST_FOUND).cloned().collect();
    let count = |fails| outcome.hits.iter().filter(|hit| hit.fails == fails).count().into();
    let counts = map([
        ("fails", count(true)),
        ("other", count(false)),
        ("unclear", outcome.unclear.len().into()),
        ("behind", outcome.behind.len().into()),
    ]);
    let mut answer = vec![
        ("hits", Json::List(hits.collect())),
        ("counts", counts),
        ("follows", show_all(&outcome.follows, &scripts)),
        ("unclear", show_all(&outcome.unclear, &scripts)),
        ("stays", outcome.stays.into()),
        ("inside", show_scripts(&outcome.inside, &scripts)),
        ("behind", Json::List(behind.collect())),
        ("elsewhere", outcome.elsewhere.into()),
        ("unread", show_scripts(&outcome.unread, &scripts)),
        ("already", show_findings(&already, &scripts)),
    ];
    if let Some(effect) = &outcome.effect {
        let effect = [("new", &effect.new), ("gone", &effect.gone)];
        answer.push(("effect", map(effect.map(|(name, all)| (name, show_findings(all, &scripts))))));
    }
    Ok(Json::Map(answer.into_iter().map(|(name, value)| (name.to_owned(), value)).collect()))
}

fn rename(check: &mut Check, body: &Json, budget: &Arc<Budget>) -> Answer {
    let names = check.snapshot.all_names(None);
    let value = missing(body.get("about"))?;
    let about = about(check, value, &names, budget)?;
    let to = missing(text(body, "to"))?.trim();
    let plan = if let About::Variable { script, at } = &about {
        let source = missing(source(check, *script))?;
        match local::rename(*script, &source, *at, to) {
            Ok(edits) => change::Plan { edits: vec![(*script, edits)], ..change::Plan::default() },
            Err(why) => change::Plan { why_not: Some(why), ..change::Plan::default() },
        }
    } else {
        let id = if let About::Thing(thing) = &about { id_of(check, value, thing) } else { None };
        let other = id.map(|id| {
            let parent = check.snapshot.place_of(id).and_then(|(_, parent)| parent);
            Otherwise { id, to: Some((to.to_owned(), parent)) }
        });
        if let Some((_, parent)) = other.as_ref().and_then(|other| other.to.as_ref()) {
            if check.snapshot.child(*parent, to).is_some() {
                return Ok(map([("why", "Another thing there has this name already.".into())]));
            }
        }
        let later = check.snapshot.all_names(other.as_ref());
        let moved = check.snapshot.read_as(other.as_ref())?.items;
        let copy = |new: Vec<Item>| {
            let mut moved = moved;
            for (item, new) in moved.iter_mut().zip(new) {
                item.source = new.source;
            }
            moved
        };
        change::rename(&mut check.session, &check.findings, &about, to, copy, (&names, &later), budget)
            .or_else(stopped)?
    };
    let mut plan = plan;
    let is_called = |name: &Arc<str>| check.snapshot.is_called(name);
    if plan.elsewhere > 0 && matches!(&about, About::Field { path, .. } if path.last().is_some_and(is_called)) {
        plan.why_not =
            Some("Something in the game has this name too, and places take names while the game runs.".into());
    }
    let scripts = check.snapshot.read(body)?;
    if let Some(why) = plan.why_not {
        return Ok(map([("why", why.as_str().into()), ("unclear", show_all(&plan.unclear, &scripts))]));
    }
    let of_script = |(number, all): &(usize, Vec<_>)| {
        let mut entry = named(*number, &scripts);
        entry.extend(edits(all));
        Json::Map(entry)
    };
    let edits = Json::List(plan.edits.iter().map(of_script).collect());
    Ok(map([("edits", edits), ("elsewhere", plan.elsewhere.into())]))
}
