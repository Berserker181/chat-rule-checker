//! What one playtest measured, in an amount of room that doesn't depend on how long it was.

use std::collections::{BTreeMap, BTreeSet};

use super::trend::Point;
use crate::json::Json;

/// Of one number. Above that, each two of them become one.
const MOST_POINTS: usize = 600;
/// Of one side: about 30 numbers of Studio, and the kinds of objects.
const MOST_SERIES: usize = 120;
/// The server and a few players.
const MOST_SIDES: usize = 9;
const MOST_MARKS: usize = 300;
const MOST_STRETCHES: usize = 200;
const MOST_SNAPSHOTS: usize = 10;
const MOST_PARTS: usize = 200;
const LONGEST_NAME: usize = 200;
/// Looks that are further apart than this have a gap between them, in seconds.
const GAP: f64 = 3.5;

/// Stretches of time, in order.
#[derive(Default, Clone)]
pub struct Stretches(Vec<(f64, f64)>);

impl Stretches {
    fn add(&mut self, at: f64) {
        let is_full = self.0.len() >= MOST_STRETCHES;
        match self.0.last_mut() {
            Some(last) if at >= last.0 && at - last.1 <= GAP => last.1 = last.1.max(at),
            // Too many to tell apart: what is between the last two counts too.
            Some(last) if is_full => last.1 = last.1.max(at),
            _ => self.0.push((at, at)),
        }
    }
}

/// The same thing that can happen again and again.
#[derive(Clone, PartialEq, Debug)]
pub struct Mark {
    pub at: f64,
    /// "character", "join", "leave", or "mark" for one that the person made.
    pub kind: String,
    pub players: usize,
}

/// How many objects of a class a script holds that aren't in the game's tree.
#[derive(Clone, PartialEq, Debug)]
pub struct Held {
    pub script: String,
    pub class: String,
    pub count: f64,
}

/// A function and the share of the time that it took.
#[derive(Clone, PartialEq, Debug)]
pub struct Slow {
    pub script: String,
    pub name: String,
    pub line: usize,
    pub share: f64,
}

/// The server's or a player's copy of the game.
#[derive(Default)]
pub struct Side {
    pub series: BTreeMap<String, Vec<Point>>,
    /// What Studio didn't tell.
    pub missing: BTreeSet<String>,
    /// How long nothing came, in seconds, all in all.
    pub gap: f64,
    /// Whether it says when somebody plays.
    knows_play: bool,
    snapshots: Vec<(f64, Vec<Held>)>,
    last: Option<f64>,
}

#[derive(Default)]
pub struct Recording {
    pub sides: BTreeMap<String, Side>,
    pub marks: Vec<Mark>,
    pub slow: Vec<Slow>,
    busy: Stretches,
    first: Option<f64>,
    last: f64,
}

fn number(value: &Json, name: &str) -> Option<f64> {
    match value.get(name)? {
        Json::Number(number) if number.is_finite() => Some(*number),
        _ => None,
    }
}

fn text(value: &Json, name: &str) -> Option<String> {
    Some(value.get(name)?.text()?.chars().take(LONGEST_NAME).collect())
}

fn list<'a>(value: &'a Json, name: &str) -> &'a [Json] {
    value.get(name).and_then(Json::list).unwrap_or_default()
}

fn add(points: &mut Vec<Point>, point: Point) {
    let place = points.partition_point(|known| known.at <= point.at);
    points.insert(place, point);
    if points.len() <= MOST_POINTS {
        return;
    }
    let both = |pair: &[Point]| {
        let [one, other] = pair else { return pair[0] };
        let looks = one.looks + other.looks;
        let share = f64::from(other.looks) / f64::from(looks);
        Point {
            at: one.at + (other.at - one.at) * share,
            low: one.low.min(other.low),
            mean: one.mean + (other.mean - one.mean) * share,
            high: one.high.max(other.high),
            looks,
        }
    };
    *points = points.chunks(2).map(both).collect();
}

impl Side {
    fn hear(&mut self, point: &Json, at: f64, is_away: bool) {
        if let Some(last) = self.last.filter(|last| at - last > GAP) {
            self.gap += at - last;
        }
        self.last = Some(self.last.unwrap_or(at).max(at));
        let Some(Json::Map(values)) = point.get("v") else { return };
        for (name, value) in values {
            let Json::Number(value) = value else { continue };
            // Studio draws a window that is in the background only now and then.
            let is_nothing = !value.is_finite() || name.len() > LONGEST_NAME || is_away && name.starts_with("frame");
            if is_nothing || !self.series.contains_key(name.as_str()) && self.series.len() >= MOST_SERIES {
                continue;
            }
            add(self.series.entry(name.to_string()).or_default(), Point::one(at, *value));
        }
    }

    /// What each script holds more of in the last snapshot than in the first one.
    pub fn held_more(&self) -> Vec<Held> {
        let [(_, first), .., (_, last)] = &self.snapshots[..] else { return Vec::new() };
        let before = |held: &Held| {
            first
                .iter()
                .filter(|old| old.script == held.script && old.class == held.class)
                .map(|old| old.count)
                .sum::<f64>()
        };
        let more = last.iter().map(|held| Held { count: held.count - before(held), ..held.clone() });
        let mut more: Vec<_> = more.filter(|held| held.count > 0.0).collect();
        more.sort_by(|one, other| other.count.total_cmp(&one.count));
        more
    }
}

impl Recording {
    /// Takes one message of the plugin. What doesn't make sense is left out: a player of the game could send it too.
    pub fn hear(&mut self, look: &Json) {
        let Some(name) = text(look, "side") else { return };
        if !self.sides.contains_key(&name) && self.sides.len() >= MOST_SIDES {
            return;
        }
        let side = self.sides.entry(name).or_default();
        for point in list(look, "points") {
            let Some(at) = number(point, "t") else { continue };
            // The first look says when it started, and nothing lasts for a week.
            let first = *self.first.get_or_insert(at);
            if !(-60.0..604_800.0).contains(&(at - first)) {
                continue;
            }
            self.last = self.last.max(at);
            side.hear(point, at, matches!(point.get("away"), Some(Json::Bool(true))));
            if let Some(Json::Bool(is_busy)) = point.get("busy") {
                side.knows_play = true;
                if *is_busy {
                    self.busy.add(at);
                }
            }
        }
        let missing = list(look, "missing").iter().filter_map(Json::text);
        side.missing.extend(missing.take(MOST_SERIES).map(|name| name.chars().take(LONGEST_NAME).collect::<String>()));
        for snapshot in list(look, "held") {
            let Some(at) = number(snapshot, "t") else { continue };
            let part = |part: &Json| {
                Some(Held { script: text(part, "script")?, class: text(part, "class")?, count: number(part, "count")? })
            };
            if side.snapshots.len() >= MOST_SNAPSHOTS {
                // The first one is what the others are compared with.
                side.snapshots.remove(1);
            }
            side.snapshots.push((at, list(snapshot, "parts").iter().filter_map(part).take(MOST_PARTS).collect()));
        }
        for mark in list(look, "marks") {
            let (Some(at), Some(kind)) = (number(mark, "t"), text(mark, "kind")) else { continue };
            if self.marks.len() < MOST_MARKS {
                let players = mark.get("players").and_then(Json::index).unwrap_or(0);
                self.marks.push(Mark { at, kind, players });
            }
        }
        for slow in list(look, "slow").iter().take(MOST_PARTS) {
            if let (Some(script), Some(share)) = (text(slow, "script"), number(slow, "share")) {
                let line = slow.get("line").and_then(Json::index).unwrap_or(0);
                self.slow.push(Slow { script, name: text(slow, "name").unwrap_or_default(), line, share });
            }
        }
        self.slow.truncate(MOST_PARTS);
    }

    pub fn is_empty(&self) -> bool {
        self.sides.values().all(|side| side.series.is_empty() && side.snapshots.is_empty()) && self.slow.is_empty()
    }

    pub fn seconds(&self) -> f64 {
        self.first.map_or(0.0, |first| self.last - first)
    }

    /// When nobody played, as far as anyone can tell.
    pub fn quiet(&self) -> Vec<(f64, f64)> {
        let Some(first) = self.first.filter(|_| self.sides.values().any(|side| side.knows_play)) else {
            return Vec::new();
        };
        let mut busy = self.busy.0.clone();
        busy.extend(self.marks.iter().map(|mark| (mark.at, mark.at)));
        busy.sort_by(|one, other| one.0.total_cmp(&other.0));
        let (mut quiet, mut from) = (Vec::new(), first);
        for (start, end) in busy {
            if start > from {
                quiet.push((from, start));
            }
            from = from.max(end);
        }
        quiet.push((from, self.last));
        quiet
    }

    /// When the same thing happened again, for each kind. With more players in the game there is more of everything, so
    /// only the times with the usual number of players count.
    pub fn repeats(&self) -> Vec<(&str, Vec<f64>)> {
        let mut kinds: BTreeMap<&str, BTreeMap<usize, Vec<f64>>> = BTreeMap::new();
        // Somebody who joins brings something along that stays as long as they do.
        for mark in self.marks.iter().filter(|mark| mark.kind != "join") {
            kinds.entry(&mark.kind).or_default().entry(mark.players).or_default().push(mark.at);
        }
        let most = |by_players: BTreeMap<usize, Vec<f64>>| by_players.into_values().max_by_key(Vec::len);
        kinds.into_iter().filter_map(|(kind, by_players)| Some((kind, most(by_players)?))).collect()
    }

    /// Roughly how many bytes it takes.
    pub fn size(&self) -> usize {
        let points =
            |side: &Side| side.series.values().map(|points| 64 + points.capacity() * size_of::<Point>()).sum::<usize>();
        let held = |side: &Side| side.snapshots.iter().map(|(_, parts)| parts.len() * 128).sum::<usize>();
        let sides = self.sides.values().map(|side| points(side) + held(side) + side.missing.len() * 64).sum::<usize>();
        sides + self.marks.len() * 64 + self.slow.len() * 128 + self.busy.0.len() * 16
    }
}
