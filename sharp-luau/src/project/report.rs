//! What was found in a game, for people and for other programs.
//!
//! Other programs depend on the names in the JSON form, so none of them changes its meaning. [`SCHEMA`] goes up when a
//! field is renamed, removed, or means something else, and not when one is added.

use std::collections::HashSet;
use std::io::{self, Write};

use super::check::{Checked, Finding, Place};
use super::sarif;
use crate::json::{map, Json};

/// The number of the JSON form.
pub const SCHEMA: usize = 1;

/// How the findings are written down.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form {
    Text,
    Json,
    Markdown,
    Sarif,
}

impl Form {
    pub const ALL: [(&'static str, Self); 4] =
        [("text", Self::Text), ("json", Self::Json), ("markdown", Self::Markdown), ("sarif", Self::Sarif)];

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.iter().find(|(known, _)| *known == name).map(|(_, form)| *form)
    }

    /// Writes down one finding after the other.
    ///
    /// # Errors
    /// If nothing can be written there.
    pub fn write(self, checked: &Checked, out: &mut dyn Write) -> io::Result<()> {
        match self {
            Self::Text => write_text(checked, out),
            Self::Json => write_json(checked, out),
            Self::Markdown => write_markdown(checked, out),
            Self::Sarif => sarif::write(checked, out),
        }
    }
}

/// Marks what an older report in the JSON form has already. Says how many of those are gone.
///
/// # Errors
/// If it is no such report.
pub fn compare(checked: &mut Checked, older: &str) -> Result<usize, String> {
    let older = Json::parse(older).map_err(|why| format!("The older report isn't written as JSON: {why}"))?;
    let (Some(schema), Some(findings)) =
        (older.get("schema").and_then(Json::index), older.get("findings").and_then(Json::list))
    else {
        return Err("The older report isn't one that \"--format json\" made".into());
    };
    if schema != SCHEMA {
        return Err(format!(
            "The older report has the form {schema}, and this program knows {SCHEMA}. Make a new one."
        ));
    }
    let known: Option<HashSet<&str>> = findings.iter().map(|one| one.get("key").and_then(Json::text)).collect();
    let known = known.ok_or("The older report isn't complete: a finding has no \"key\"")?;
    checked.is_compared = true;
    let mut stays = 0;
    for one in &mut checked.findings {
        one.is_known = known.contains(&*one.key);
        stays += usize::from(one.is_known);
    }
    Ok(known.len() - stays)
}

fn many(count: usize, what: &str) -> String {
    format!("{count} {what}{}", if count == 1 { "" } else { "s" })
}

/// "3 problems in 20 scripts: 2 Hackable, 1 Bug"
pub fn headline(checked: &Checked) -> String {
    let start = format!("{} in {}", many(checked.findings.len(), "problem"), many(checked.scripts, "script"));
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for one in &checked.findings {
        match counts.iter_mut().find(|(label, _)| *label == one.label) {
            Some((_, count)) => *count += 1,
            None => counts.push((&one.label, 1)),
        }
    }
    let counts: Vec<_> = counts.iter().map(|(label, count)| format!("{count} {label}")).collect();
    if counts.is_empty() {
        start
    } else {
        format!("{start}: {}", counts.join(", "))
    }
}

/// What is hidden, and what wasn't understood.
pub fn remarks(checked: &Checked) -> Vec<String> {
    let hidden = checked.hidden.iter().map(|(what, count)| format!("Hidden by your settings: {what} ({count} now)"));
    hidden.chain(checked.notes.iter().cloned()).collect()
}

/// "src/Shop.luau:12", or its place in the game.
fn spot(place: &Place) -> String {
    let name = place.file.as_ref().unwrap_or(&place.place);
    place.line.map_or_else(|| name.clone(), |line| format!("{name}:{line}"))
}

fn write_text(checked: &Checked, out: &mut dyn Write) -> io::Result<()> {
    for one in &checked.findings {
        let known = if one.is_known { ", known" } else { "" };
        writeln!(out, "{}: {} ({}{known}): {}", spot(&one.at), one.label, one.sure, one.title)?;
        if let Some(code) = &one.at.code {
            writeln!(out, "    | {code}")?;
        }
        for step in &one.steps {
            let says = step.says.as_ref().map_or(String::new(), |says| format!(": {says}"));
            writeln!(out, "    from {}{says}", spot(step))?;
        }
        let note = one.note.iter().map(|note| format!(" {note}")).collect::<String>();
        writeln!(out, "    {}{note}\n    {} [{}]\n", one.why, one.todo, one.rule)?;
    }
    for remark in remarks(checked) {
        writeln!(out, "{remark}")?;
    }
    writeln!(out, "{}", headline(checked))
}

fn json_place(place: &Place) -> Vec<(String, Json)> {
    let mut entries = vec![("where".to_owned(), Json::from(place.place.as_str()))];
    let mut put = |name: &str, value: Option<Json>| entries.extend(value.map(|value| (name.to_owned(), value)));
    put("file", place.file.as_deref().map(Json::from));
    put("line", place.line.map(Json::from));
    put("code", place.code.as_deref().map(Json::from));
    put("says", place.says.as_deref().map(Json::from));
    entries
}

fn json_finding(one: &Finding) -> Json {
    let texts = [
        ("rule", &one.rule),
        ("label", &one.label),
        ("sure", &one.sure),
        ("title", &one.title),
        ("why", &one.why),
        ("todo", &one.todo),
        ("key", &one.key),
    ];
    let mut entries: Vec<(String, Json)> =
        texts.into_iter().map(|(name, text)| (name.to_owned(), text.as_str().into())).collect();
    entries.extend(one.note.as_deref().map(|note| ("note".to_owned(), note.into())));
    entries.push(("known".into(), Json::Bool(one.is_known)));
    entries.extend(json_place(&one.at));
    if !one.steps.is_empty() {
        entries.push(("steps".into(), Json::List(one.steps.iter().map(|step| Json::Map(json_place(step))).collect())));
    }
    Json::Map(entries)
}

fn write_json(checked: &Checked, out: &mut dyn Write) -> io::Result<()> {
    let hidden = checked.hidden.iter();
    let hidden =
        hidden.map(|(what, count)| map([("what", what.as_str().into()), ("count", (*count).into())])).collect();
    let notes = checked.notes.iter().map(|note| note.as_str().into()).collect();
    writeln!(
        out,
        "{{\"schema\":{SCHEMA},\"version\":{},\"game\":{},\"scripts\":{},\"hidden\":{},\"notes\":{},\"findings\":[",
        Json::from(env!("CARGO_PKG_VERSION")),
        Json::from(checked.game.as_str()),
        checked.scripts,
        Json::List(hidden),
        Json::List(notes),
    )?;
    for (at, one) in checked.findings.iter().enumerate() {
        let comma = if at + 1 < checked.findings.len() { "," } else { "" };
        writeln!(out, "{}{comma}", json_finding(one))?;
    }
    writeln!(out, "]}}")
}

/// Text in which nothing means anything in Markdown or HTML.
fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for sign in text.chars() {
        match sign {
            '\n' | '\r' => out.push(' '),
            '&' => out += "&amp;",
            '<' => out += "&lt;",
            '>' => out += "&gt;",
            // "@name" would send somebody a message on GitHub, and "#1" is a link there.
            '@' | '#' => {
                out.push(sign);
                out += "\u{200b}";
            }
            '\\' | '`' | '*' | '_' | '{' | '}' | '[' | ']' | '(' | ')' | '!' | '|' | '~' => out.extend(['\\', sign]),
            _ => out.push(sign),
        }
    }
    out
}

/// Code between so many backticks that none in it ends it.
fn code(text: &str) -> String {
    let text = text.replace(['\n', '\r'], " ");
    let longest = text.split(|sign| sign != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest + 1);
    let space = if text.starts_with('`') || text.ends_with('`') || text.trim() != text { " " } else { "" };
    format!("{fence}{space}{text}{space}{fence}")
}

fn write_markdown(checked: &Checked, out: &mut dyn Write) -> io::Result<()> {
    writeln!(out, "# Game check\n\n{}\n", escaped(&headline(checked)))?;
    for remark in remarks(checked) {
        writeln!(out, "- {}", escaped(&remark))?;
    }
    let mut before: Option<&Finding> = None;
    for one in &checked.findings {
        if before.is_none_or(|before| before.label != one.label) {
            writeln!(out, "\n## {}", escaped(&one.label))?;
            before = None;
        }
        if before.is_none_or(|before| (&before.title, &before.why, &before.todo) != (&one.title, &one.why, &one.todo)) {
            writeln!(
                out,
                "\n**{}** ({})  \n{} {}\n",
                escaped(&one.title),
                escaped(&one.sure),
                escaped(&one.why),
                escaped(&one.todo)
            )?;
        }
        let known = if one.is_known { " (known)" } else { "" };
        write!(out, "- {}{known}", code(&spot(&one.at)))?;
        if let Some(line) = one.at.code.as_ref().filter(|line| !line.is_empty()) {
            write!(out, ": {}", code(line))?;
        }
        if let Some(note) = &one.note {
            write!(out, " {}", escaped(note))?;
        }
        writeln!(out)?;
        for step in &one.steps {
            let says = step.says.as_ref().map_or(String::new(), |says| format!(": {}", escaped(says)));
            writeln!(out, "  - from {}{says}", code(&spot(step)))?;
        }
        before = Some(one);
    }
    Ok(())
}
