//! Whether a fix does what it should: its problem is gone, and nothing else got worse, in its own script or in another.
//!
//! The problems themselves are compared, not their number: a fix that solves two and causes one isn't good. First each
//! fix is tried on its own script. Only if that script then tells the others something else than before, the whole game
//! is checked with it.

use std::collections::BTreeMap;

use super::checker::Edit;
use super::Finding;
use crate::diag::LineMap;

/// Why a fix isn't good.
#[derive(Clone, PartialEq, Debug)]
pub enum Refused {
    /// The script isn't the one that was checked any more, or there is no fix.
    DoesNotFit,
    /// The problem would still be there.
    Stays,
    /// It would cause another problem, on this line of the game as it is now.
    Causes { rule: &'static str, script: usize, line: u32 },
    /// It is only about simpler code, and that may do something else than the old one. Why, as the end of a sentence.
    NotTheSame(String),
    /// Nobody knows, because looking takes too long.
    TooLong,
}
pub type Verdict = Result<(), Refused>;

/// The script with these edits, or nothing if they don't fit it.
pub(super) fn apply(source: &str, edits: &[Edit]) -> Option<String> {
    let mut edits: Vec<&Edit> = edits.iter().collect();
    edits.sort_by_key(|edit| std::cmp::Reverse(edit.start));
    let mut fixed = source.to_owned();
    for edit in &edits {
        if source.get(edit.start..edit.end)? != edit.old {
            return None; // The script changed since the check.
        }
        fixed.replace_range(edit.start..edit.end, &edit.text);
    }
    (!edits.is_empty()).then_some(fixed)
}

/// Lines of a fixed script that take the place of lines of the old one.
struct Touched {
    /// The first and the last one.
    old: (u32, u32),
    new: (u32, u32),
}

/// Which line of the old script each line of the fixed one was.
#[derive(Default)]
pub(super) struct Moves(Vec<Touched>);

impl Moves {
    pub(super) fn new(source: &str, edits: &[Edit]) -> Self {
        let lines = LineMap::new(source.as_bytes());
        let mut edits: Vec<&Edit> = edits.iter().collect();
        edits.sort_by_key(|edit| edit.start);
        let breaks = |text: &str| text.bytes().filter(|byte| *byte == b'\n').count() as u32;
        let mut all: Vec<Touched> = Vec::new();
        for edit in edits {
            let (first, last) = (lines.line(edit.start as u32), lines.line(edit.end as u32));
            match all.last_mut() {
                // Two edits in one line.
                Some(before) if before.old.1 >= first => {
                    let end = before.new.1 + (last - before.old.1) + breaks(&edit.text) - (last - first);
                    (before.old.1, before.new.1) = (last, end);
                }
                before => {
                    let first_new = before.map_or(first, |before| first - before.old.1 + before.new.1);
                    all.push(Touched { old: (first, last), new: (first_new, first_new + breaks(&edit.text)) });
                }
            }
        }
        Self(all)
    }

    /// The first and the last line that it can have been.
    fn old(&self, line: u32) -> (u32, u32) {
        let before = self.0.partition_point(|touched| touched.new.0 <= line);
        let Some(touched) = before.checked_sub(1).map(|at| &self.0[at]) else { return (line, line) };
        if line <= touched.new.1 {
            return touched.old;
        }
        let same = line - touched.new.1 + touched.old.1;
        (same, same)
    }
}

/// The first of `after` that has no counterpart in `before`, with the line that it is about in the old script. Both
/// are names of rules with a line.
pub(super) fn first_new<'r>(
    before: &[(&'r str, u32)],
    after: &[(&'r str, u32)],
    moves: &Moves,
) -> Option<(&'r str, u32)> {
    let mut left = before.to_vec();
    let mut all: Vec<_> = after.iter().map(|(name, line)| (*name, moves.old(*line))).collect();
    // Those that can only be one line choose first.
    all.sort_by_key(|(_, (first, last))| last - first);
    all.into_iter().find_map(|(name, (first, last))| {
        let is_it = |(other, line): &(&str, u32)| *other == name && (first..=last).contains(line);
        match left.iter().position(is_it) {
            Some(at) => {
                left.swap_remove(at);
                None
            }
            None => Some((name, first)),
        }
    })
}

/// A fix that is good for its own script, but may matter to others.
pub(super) struct Trial {
    /// Its place in the list that was asked about.
    pub index: usize,
    pub script: usize,
    pub fixed: String,
    pub moves: Moves,
}

/// Everything that a check of the whole game found. Both are by the number of the script.
pub(super) struct Found {
    pub findings: Vec<Finding>,
    pub unfinished: Vec<usize>,
}

/// Tries these fixes on the whole game. `check` checks the game with the new texts of some scripts, each only once.
/// Fixes that are good are kept while the rest is tried, because all of them may be made together.
pub(super) fn try_all<E>(
    trials: Vec<Trial>,
    verdicts: &mut [Verdict],
    mut check: impl FnMut(&[&Trial]) -> Result<Found, E>,
) -> Result<(), E> {
    if trials.is_empty() {
        return Ok(());
    }
    let before = check(&[])?;
    let mut rest = trials;
    while !rest.is_empty() {
        // One script can only have one new text at a time.
        let (mut round, mut later): (Vec<Trial>, Vec<Trial>) = Default::default();
        for trial in rest {
            let is_there = round.iter().any(|other| other.script == trial.script);
            if is_there { &mut later } else { &mut round }.push(trial);
        }
        rest = later;
        let mut good: Vec<&Trial> = Vec::new();
        // Usually all of them are good. If not, halves find the bad ones quickly.
        let mut waiting: Vec<&[Trial]> = vec![&round];
        while let Some(some) = waiting.pop() {
            let together: Vec<&Trial> = good.iter().copied().chain(some).collect();
            match compare(&before, &check(&together)?, &together) {
                Ok(()) => good = together,
                Err(why) if some.len() == 1 => verdicts[some[0].index] = Err(why),
                Err(_) => {
                    let (first, second) = some.split_at(some.len() / 2);
                    waiting.extend([second, first]);
                }
            }
        }
    }
    Ok(())
}

fn compare(before: &Found, after: &Found, trials: &[&Trial]) -> Verdict {
    if after.unfinished.iter().any(|script| !before.unfinished.contains(script)) {
        return Err(Refused::TooLong);
    }
    let none = Moves::default();
    let by_script = |found: &Found| {
        let mut all: BTreeMap<usize, Vec<(&'static str, u32)>> = BTreeMap::new();
        for one in &found.findings {
            all.entry(one.place.script).or_default().push((one.rule.name, one.place.line));
        }
        all
    };
    let (old, new) = (by_script(before), by_script(after));
    for (script, mut found) in new {
        let was = old.get(&script).map_or(&[][..], Vec::as_slice);
        let moves = trials.iter().find(|trial| trial.script == script).map(|trial| &trial.moves);
        if let Some(moves) = moves {
            // What fails on a line isn't told as long as something else is. That the fix causes no such mistake was
            // seen when it was tried on its own script.
            found.retain(|(name, line)| {
                let (first, last) = moves.old(*line);
                *name != "failing-line" || !was.iter().any(|(_, line)| (first..=last).contains(line))
            });
        }
        if let Some((name, line)) = first_new(was, &found, moves.unwrap_or(&none)) {
            return Err(Refused::Causes { rule: name, script, line });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(source: &str, old: &str, text: &str) -> Edit {
        let start = source.find(old).expect("it is there");
        Edit { start, end: start + old.len(), text: text.into(), line: 0, old: old.into() }
    }

    #[test]
    fn each_line_of_a_fixed_script_was_a_line_of_the_old_one() {
        let source = "a\nb\nc\nd\ne\nf";
        // Another order, two edits in one line, one that takes a line away and one that adds two.
        let edits = [edit(source, "e\nf", "E"), edit(source, "b", "1\n2\nb"), edit(source, "a", "A")];
        assert_eq!(apply(source, &edits).as_deref(), Some("A\n1\n2\nb\nc\nd\nE"));
        let moves = Moves::new(source, &edits);
        let old: Vec<_> = (1..=7).map(|line| moves.old(line)).collect();
        assert_eq!(old, [(1, 1), (2, 2), (2, 2), (2, 2), (3, 3), (4, 4), (5, 6)]);
        let edits = [edit(source, "b", "x\n"), edit(source, "\nc", "y\nz"), edit(source, "e", "\n\n")];
        assert_eq!(apply(source, &edits).as_deref(), Some("a\nx\ny\nz\nd\n\n\n\nf"));
        let moves = Moves::new(source, &edits);
        let old: Vec<_> = (1..=9).map(|line| moves.old(line)).collect();
        assert_eq!(old, [(1, 1), (2, 3), (2, 3), (2, 3), (4, 4), (5, 5), (5, 5), (5, 5), (6, 6)]);
    }

    #[test]
    fn equal_problems_are_counted() {
        let none = Moves::default();
        assert_eq!(first_new(&[("a", 1), ("a", 1)], &[("a", 1), ("a", 1)], &none), None);
        assert_eq!(first_new(&[("a", 1)], &[("a", 1), ("a", 1)], &none), Some(("a", 1)));
        assert_eq!(first_new(&[("a", 1), ("b", 2)], &[("a", 2)], &none), Some(("a", 2)));
    }
}
