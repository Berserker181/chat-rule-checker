//! What isn't wrong, but could be tidied up: code that nothing uses or reaches, old functions, and lines that say
//! something odd. `sharp-luau check` always shows these. The plugin only does if somebody wants it.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::budget::{self, Budget, Over};
use crate::diag::LineMap;
use crate::game::Edit;
use crate::game::{on_all_cores, STACK};
use crate::lint;
use crate::parser::parse;

/// The rule for people behind each rule of [`lint`]. The others are errors, are told anyway, or are mostly fine.
const RULES: [(&str, &[&str]); 4] = [
    ("unused-code", &["LocalUnused", "FunctionUnused", "ImportUnused"]),
    ("unreachable-code", &["UnreachableCode"]),
    ("old-function", &["DeprecatedGlobal", "DeprecatedApi"]),
    (
        "odd-code",
        &[
            "UninitializedLocal",
            "AlwaysTrue",
            "MisspelledField",
            "AskedInVain",
            "ComparisonPrecedence",
            "MisleadingAndOr",
            "DuplicateCondition",
            "DuplicateFunction",
            "DuplicateLocal",
            "TableLiteral",
            "ForRange",
            "UnbalancedAssignment",
            "SelfAssignment",
            "UnusedResult",
            "ArgumentCount",
        ],
    ),
];

/// The only one of these that comes with a new text.
pub const SIMPLER: &str = "simpler-code";

#[derive(Clone, PartialEq, Debug)]
pub struct Hint {
    /// One of [`crate::game::rules::RULES`].
    pub rule: &'static str,
    pub line: u32,
    pub message: String,
    /// Only there if it can be written in a simpler way that does the same.
    pub edits: Vec<Edit>,
}

/// Reads one script. One with a mistake that stops it has no hints: that comes first.
pub fn read(source: &str) -> Vec<Hint> {
    let lines = LineMap::new(source.as_bytes());
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    let parsed = parse(source.as_bytes());
    for one in lint::check_parsed(source.as_bytes(), &parsed) {
        let rule = RULES.iter().find(|(_, all)| all.contains(&one.rule));
        let line = lines.line(one.span.start);
        // "local a, b, c" can have three of them. One entry for a line is enough.
        if let Some((rule, _)) = rule.filter(|(rule, _)| seen.insert((*rule, line))) {
            // "'x' is never used; name it '_x' to silence" is advice for who uses the command line.
            let message = one.message.split("; name it").next().unwrap_or_default().to_owned();
            found.push(Hint { rule, line, message, edits: Vec::new() });
        }
    }
    budget::between();
    for one in lint::simpler(source, &parsed) {
        let line = lines.line(one.span.start);
        if seen.insert((SIMPLER, line)) {
            found.push(Hint { rule: SIMPLER, line, message: one.message, edits: one.rewrite.unwrap_or_default() });
        }
    }
    found.sort_by_key(|hint| hint.line);
    found
}

/// What is known about each script, so that only those that changed are read again.
#[derive(Default)]
pub struct Hints {
    known: HashMap<usize, (Arc<str>, Arc<[Hint]>)>,
}

impl Hints {
    /// The hints for these scripts. Each script has a number, and its text.
    pub fn ask(&mut self, scripts: &[(usize, Arc<str>)], budget: &Arc<Budget>) -> Vec<(usize, Arc<[Hint]>)> {
        let mut before = std::mem::take(&mut self.known);
        let mut new = Vec::new();
        for (number, source) in scripts {
            match before.remove(number) {
                Some((text, found)) if text == *source => _ = self.known.insert(*number, (text, found)),
                _ => new.push((*number, source.clone())),
            }
        }
        // Deeply nested code needs a deep stack, on this thread too.
        let work = || on_all_cores(new, |(number, source)| (number, budget::within(budget, || read(&source)), source));
        let all = std::thread::scope(|scope| {
            let thread = std::thread::Builder::new().stack_size(STACK).spawn_scoped(scope, work);
            thread.ok().and_then(|thread| thread.join().ok())
        });
        for (number, found, source) in all.into_iter().flatten() {
            // One that takes too long has none. If the whole check was stopped, the next one reads it again.
            let source = if matches!(found, Err(Over::Cancelled | Over::Time)) { "".into() } else { source };
            self.known.insert(number, (source, found.unwrap_or_default().into()));
        }
        scripts.iter().filter_map(|(number, _)| Some((*number, self.known.get(number)?.1.clone()))).collect()
    }
}
