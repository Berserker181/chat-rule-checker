//! The findings as SARIF 2.1.0, a form that many programs read, such as GitHub's own list of problems.
//! See <https://docs.oasis-open.org/sarif/sarif/v2.1.0/sarif-v2.1.0.html>.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{self, Write};

use super::check::{Checked, Finding, Place};
use super::report::remarks;
use crate::json::{map, Json};

const SCHEMA: &str = "https://docs.oasis-open.org/sarif/sarif/v2.1.0/errata01/os/schemas/sarif-schema-2.1.0.json";
const HOME: &str = "https://github.com/Berserker181/chat-rule-checker";

fn text(words: &str) -> Json {
    map([("text", words.into())])
}

/// How much a finding matters, in the words of SARIF.
fn level(one: &Finding) -> &'static str {
    match (&*one.label, &*one.sure) {
        ("Tidy up", _) | (_, "look") => "note",
        ("Fix this" | "Hackable" | "Hidden code" | "Bug", "sure") => "error",
        _ => "warning",
    }
}

/// A file as it is written in an address. A name can have spaces and signs of any language.
fn address(file: &str) -> String {
    let is_drive = file.as_bytes().get(1) == Some(&b':');
    let mut out = String::from(match (file.starts_with('/'), is_drive) {
        (true, _) => "file://",
        (_, true) => "file:///",
        _ => "",
    });
    for byte in file.bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) || is_drive && byte == b':' {
            out.push(byte.into());
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

/// Where something is. What has no file of its own is in the file of the project.
fn location(place: &Place, game: &str) -> Json {
    let mut physical = vec![(
        "artifactLocation".to_owned(),
        map([("uri", address(place.file.as_deref().unwrap_or(game)).as_str().into())]),
    )];
    if let (Some(line), Some(_)) = (place.line, &place.file) {
        let mut region = vec![("startLine".to_owned(), line.into())];
        region.extend(place.code.as_deref().map(|code| ("snippet".to_owned(), text(code))));
        physical.push(("region".into(), Json::Map(region)));
    }
    let logical = map([("fullyQualifiedName", place.place.as_str().into())]);
    let mut entries = vec![
        ("physicalLocation".to_owned(), Json::Map(physical)),
        ("logicalLocations".to_owned(), Json::List(vec![logical])),
    ];
    entries.extend(place.says.as_deref().map(|says| ("message".to_owned(), text(says))));
    Json::Map(entries)
}

fn result(one: &Finding, rule: usize, checked: &Checked) -> Json {
    let words = [&one.why, one.note.as_ref().unwrap_or(&String::new()), &one.todo].map(|words| words.trim().to_owned());
    let words: Vec<_> = words.into_iter().filter(|words| !words.is_empty()).collect();
    let place = |place: &Place| location(place, &checked.game);
    let mut entries = vec![
        ("ruleId".to_owned(), one.rule.as_str().into()),
        ("ruleIndex".into(), rule.into()),
        ("level".into(), level(one).into()),
        ("message".into(), text(&format!("{}. {}", one.title.trim_end_matches('.'), words.join(" ")))),
        ("locations".into(), Json::List(vec![place(&one.at)])),
        ("partialFingerprints".into(), map([("chatRuleChecker/v1", one.key.as_str().into())])),
    ];
    if checked.is_compared {
        entries.push(("baselineState".into(), if one.is_known { "unchanged" } else { "new" }.into()));
    }
    if !one.steps.is_empty() {
        let step = |one: &Place| map([("location", place(one))]);
        let steps = map([("locations", Json::List(one.steps.iter().map(step).collect()))]);
        entries.push(("codeFlows".into(), Json::List(vec![map([("threadFlows", Json::List(vec![steps]))])])));
    }
    entries
        .push(("properties".into(), map([("label", one.label.as_str().into()), ("sure", one.sure.as_str().into())])));
    Json::Map(entries)
}

pub(super) fn write(checked: &Checked, out: &mut dyn Write) -> io::Result<()> {
    let mut rules: BTreeMap<&str, &Finding> = BTreeMap::new();
    for one in &checked.findings {
        rules.entry(&one.rule).or_insert(one);
    }
    let about = |one: &&Finding| {
        let entries = [
            ("id", one.rule.as_str().into()),
            ("shortDescription", text(&one.title)),
            ("help", text(if one.todo.is_empty() { &one.title } else { &one.todo })),
            ("properties", map([("tags", Json::List(vec![one.label.as_str().into()]))])),
        ];
        map(entries)
    };
    let driver = map([
        ("name", "Chat Rule Checker".into()),
        ("version", env!("CARGO_PKG_VERSION").into()),
        ("informationUri", HOME.into()),
        ("rules", Json::List(rules.values().map(about).collect())),
    ]);
    let notes = remarks(checked);
    let notes = notes.iter().map(|note| map([("level", "note".into()), ("message", text(note))])).collect();
    let run = map([("executionSuccessful", Json::Bool(true)), ("toolExecutionNotifications", Json::List(notes))]);
    writeln!(
        out,
        "{{\"$schema\":\"{SCHEMA}\",\"version\":\"2.1.0\",\"runs\":[{{\"tool\":{},\"invocations\":[{run}],\"columnKind\":\"unicodeCodePoints\",\"results\":[",
        map([("driver", driver)]),
    )?;
    for (at, one) in checked.findings.iter().enumerate() {
        let rule = rules.keys().position(|rule| *rule == one.rule).unwrap_or_default();
        let comma = if at + 1 < checked.findings.len() { "," } else { "" };
        writeln!(out, "{}{comma}", result(one, rule, checked))?;
    }
    writeln!(out, "]}}]}}")
}
