//! `sharp-luau uses`: where something is used in a project on the disk, and what a change would do. It only reads.

use std::fmt::Write as _;

use super::check::{Asked, Place, Sent};
use super::Tree;
use crate::json::{map, Json};

/// What somebody wants to know.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    Uses,
    Rename(String),
    Remove,
    /// The place that it gets into.
    Move(String),
    Parameters(Vec<String>),
}

/// Reads what is asked about: `ReplicatedStorage.Shop`, `ReplicatedStorage.Shop:buy`, `@Open`, `#Door` or `_G.Coins`.
fn about(what: &str, sent: &Sent) -> Result<Json, String> {
    let named = |kind: &str, name: &str| Ok(map([("kind", kind.into()), ("name", name.into())]));
    if let Some(name) = what.strip_prefix('@') {
        return named("attribute", name);
    }
    if let Some(name) = what.strip_prefix('#') {
        return named("tag", name);
    }
    if let Some(name) = what.strip_prefix("_G.") {
        return named("shared", name);
    }
    let (place, path) = what.split_once(':').map_or((what, None), |(place, path)| (place, Some(path)));
    let id = sent.id(place).ok_or(format!("nothing in this project is {place}"))?;
    Ok(match path {
        Some(path) => {
            let path = path.split('.').map(Json::from).collect();
            map([("kind", "field".into()), ("script", id.into()), ("path", Json::List(path))])
        }
        None => map([("kind", "thing".into()), ("id", id.into())]),
    })
}

fn list<'a>(answer: &'a Json, name: &str) -> &'a [Json] {
    answer.get(name).and_then(Json::list).unwrap_or_default()
}

fn text<'a>(answer: &'a Json, name: &str) -> &'a str {
    answer.get(name).and_then(Json::text).unwrap_or_default()
}

fn number(answer: &Json, name: &str) -> usize {
    answer.get(name).and_then(Json::index).unwrap_or(0)
}

/// The file and the line, or the place in the game if it has no file.
fn line(sent: &Sent, one: &Json) -> String {
    let Place { place, file, line, code, .. } = sent.place(one);
    let line = line.map_or(String::new(), |line| format!(":{line}"));
    let code = code.map_or(String::new(), |code| format!("  {code}"));
    format!("{}{line}{code}", file.unwrap_or(place))
}

/// Answers for a person to read.
///
/// # Errors
/// If there is no such thing, or it can't be changed like this. The text says why.
pub fn answer(tree: Tree, what: &str, wish: &Wish) -> Result<String, String> {
    let (game, sent) = Asked::new(tree, None)?;
    game.ask("/check", vec![("numbers", Json::List(Vec::new())), ("items", Json::List(Vec::new()))])?;
    let about = about(what, &sent)?;
    let kind = text(&about, "kind").to_owned();
    let mut out = String::new();
    let change = match wish {
        Wish::Uses => {
            uses(&game.ask("/uses", vec![("about", about)])?, &sent, &mut out);
            return Ok(out);
        }
        Wish::Rename(to) => {
            let answer = game.ask("/rename", vec![("about", about.clone()), ("to", to.as_str().into())]);
            // An attribute can't get another name from here, but what that would do can be said.
            if kind != "attribute" {
                let answer = answer?;
                match text(&answer, "why") {
                    "" => {
                        let all = list(&answer, "edits");
                        let count: usize = all.iter().map(|one| list(one, "edits").len()).sum();
                        let _ =
                            writeln!(out, "It can be renamed: {count} places in {} scripts have the name.", all.len());
                        for one in all {
                            for edit in list(one, "edits") {
                                let _ = writeln!(out, "  {}:{}", line(&sent, one), number(edit, "line"));
                            }
                        }
                    }
                    why => {
                        let _ = writeln!(out, "It can't be renamed for sure. {why}");
                        places("In the way", list(&answer, "unclear"), &sent, &mut out);
                    }
                }
                if kind != "thing" {
                    return Ok(out);
                }
                out.push('\n');
            }
            map([("kind", "rename".into()), ("about", about), ("to", to.as_str().into())])
        }
        Wish::Remove => {
            let kind = if kind == "field" { "remove" } else { "delete" };
            map([("kind", kind.into()), ("about", about)])
        }
        Wish::Move(into) => {
            let id = sent.id(into).ok_or(format!("nothing in this project is {into}"))?;
            let names = Json::List(into.split('.').map(Json::from).collect());
            map([("kind", "move".into()), ("about", about), ("into", names), ("id", id.into())])
        }
        Wish::Parameters(all) => {
            let is_method = what.split_once(':').is_some_and(|_| all.first().is_some_and(|first| first == "self"));
            let all = Json::List(all.iter().skip(usize::from(is_method)).map(|one| one.as_str().into()).collect());
            map([
                ("kind", "parameters".into()),
                ("about", about),
                ("parameters", all),
                ("method", Json::Bool(is_method)),
            ])
        }
    };
    impact(&game.ask("/impact", vec![("change", change)])?, &sent, &mut out);
    Ok(out)
}

/// What could be tidied up, for a person to read.
///
/// # Errors
/// If the project has no scripts.
pub fn tidy(tree: Tree) -> Result<String, String> {
    let (game, sent) = Asked::new(tree, None)?;
    game.ask("/check", vec![("numbers", Json::List(Vec::new())), ("items", Json::List(Vec::new()))])?;
    let answer = game.ask("/tidy", Vec::new())?;
    let mut out = String::new();
    places("Scripts without code", list(&answer, "empty"), &sent, &mut out);
    places("Modules that nothing we can see uses", list(&answer, "unused"), &sent, &mut out);
    places("Scripts that still have their first name", list(&answer, "plain"), &sent, &mut out);
    let picks = number(&answer, "picks");
    if picks > 0 {
        let _ = writeln!(out, "Nobody can say which modules aren't used: {picks} times, any module can be loaded.");
    } else if out.is_empty() {
        out.push_str("There is nothing to tidy up.\n");
    }
    unread(&answer, &sent, &mut out);
    Ok(out)
}

fn places(title: &str, all: &[Json], sent: &Sent, out: &mut String) {
    if all.is_empty() {
        return;
    }
    let _ = writeln!(out, "{title}:");
    for one in all {
        let _ = writeln!(out, "  {}", line(sent, one));
        for name in ["says", "why"] {
            if let Some(says) = one.get(name).and_then(Json::text) {
                let _ = writeln!(out, "      {says}");
            }
        }
    }
}

fn unread(answer: &Json, sent: &Sent, out: &mut String) {
    places("These scripts can't be read, so nobody knows what they use", list(answer, "unread"), sent, out);
}

fn uses(answer: &Json, sent: &Sent, out: &mut String) {
    let all = list(answer, "places");
    if all.is_empty() {
        out.push_str("Nothing that can be seen uses it.\n");
    }
    let titles = [
        ("exact", "Exact"),
        ("worked out", "Worked out from other lines"),
        ("possible", "Possible"),
        ("can't be followed", "Can't be followed"),
    ];
    for (sure, title) in titles {
        let some: Vec<Json> = all.iter().filter(|one| text(one, "sure") == sure).cloned().collect();
        places(title, &some, sent, out);
    }
    let elsewhere = number(answer, "elsewhere");
    if elsewhere > 0 {
        let _ = writeln!(out, "{elsewhere} places look something up by a name that is only known while the game runs.");
    }
    unread(answer, sent, out);
}

fn impact(answer: &Json, sent: &Sent, out: &mut String) {
    let hits = list(answer, "hits");
    let some = |fails: bool| -> Vec<Json> {
        hits.iter().filter(|one| one.get("fails").is_some_and(|it| *it == Json::Bool(fails))).cloned().collect()
    };
    if hits.is_empty() {
        out.push_str("Nothing is known to break.\n");
    }
    places("This would fail", &some(true), sent, out);
    places("This would get something else", &some(false), sent, out);
    places("These lines use what the ones above get", list(answer, "follows"), sent, out);
    places("Nobody can say what happens here", list(answer, "unclear"), sent, out);
    if let Some(effect) = answer.get("effect") {
        places("New problems in a check of the copy", list(effect, "new"), sent, out);
    }
    let behind = list(answer, "behind").len();
    if behind > 0 {
        let _ = writeln!(out, "{behind} more scripts need one of these scripts.");
    }
    unread(answer, sent, out);
}
