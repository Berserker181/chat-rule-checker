//! What a recording says: findings with all that is needed to check them, and a summary that can be kept and compared.

use std::collections::BTreeMap;

use super::recording::{Held, Recording, Side};
use super::trend::{judge, Answer, Context, Point, Trend, WARM_UP};
use crate::json::{map, Json};

/// A number that the plugin can read.
pub struct Metric {
    pub name: &'static str,
    pub title: &'static str,
    /// Empty for numbers of things.
    unit: &'static str,
    /// Whether it should come back to where it was, so that growth says something.
    can_grow: bool,
    /// Where Roblox shows more about it.
    tool: &'static str,
}

const MEMORY_TOOL: &str = "Developer Console (F9) > Memory, or Scene Analysis in Studio";
const FRAME_TOOL: &str = "MicroProfiler (Ctrl+F6), which shows what each frame is spent on";
const SCRIPT_TOOL: &str = "Script Profiler in the Developer Console (F9)";
const DRAW_TOOL: &str = "Render Stats (Shift+F2) in Studio";
const NET_TOOL: &str = "Developer Console (F9) > Network";

const fn metric(
    name: &'static str,
    title: &'static str,
    unit: &'static str,
    can_grow: bool,
    tool: &'static str,
) -> Metric {
    Metric { name, title, unit, can_grow, tool }
}

/// The memory of the whole process. In the real Studio it rose by 60 to 110 MB per minute while nothing happened in an
/// empty place, and it is different each time Studio was started. So it is shown, and the person can set a limit for it.
const STUDIO_MEMORY: &str = "memory";

pub const METRICS: &[Metric] = &[
    metric("frame", "time per frame", "ms", false, FRAME_TOOL),
    metric("frame.worst", "longest frame", "ms", false, FRAME_TOOL),
    metric("heartbeat", "time for scripts and physics per frame", "ms", false, FRAME_TOOL),
    metric(STUDIO_MEMORY, "memory of Studio and your game", "MB", true, MEMORY_TOOL),
    metric("memory.scripts", "memory of scripts", "MB", true, MEMORY_TOOL),
    metric("memory.instances", "memory of objects", "MB", true, MEMORY_TOOL),
    metric("memory.signals", "memory of events", "MB", true, MEMORY_TOOL),
    metric("instances", "objects", "", true, MEMORY_TOOL),
    metric("draw.calls", "draw calls", "", false, DRAW_TOOL),
    metric("draw.triangles", "triangles", "", false, DRAW_TOOL),
    metric("effects", "effects and lights", "", false, DRAW_TOOL),
    metric("physics", "time for physics", "ms", false, FRAME_TOOL),
    metric("physics.moving", "moving parts", "", false, FRAME_TOOL),
    metric("physics.contacts", "parts that touch", "", false, FRAME_TOOL),
    metric("net.send", "data sent", "KB/s", false, NET_TOOL),
    metric("net.receive", "data received", "KB/s", false, NET_TOOL),
];
const CLASS: &str = "class.";
const CLASS_METRIC: Metric = metric("", "", "", true, MEMORY_TOOL);

/// What takes this many times as long as usual is slow, if it stays so for this many seconds.
const SLOW: f64 = 2.0;
const SLOW_SECONDS: f64 = 3.0;
/// Roblox's own aim is 60 frames per second. A computer that could do more isn't slow because of that.
const ROBLOX_FRAME: f64 = 1000.0 / 60.0;
/// What is this many times as much as usual rose, too.
const ROSE: f64 = 1.5;
/// Findings of one kind for one side. The others are in the summary.
const MOST_FINDINGS: usize = 5;
/// The plugin keeps summaries, and an older plugin can get one from a newer one.
const FORMAT: usize = 1;
/// Shorter than this says too little to compare, and so does one that is this many times as long.
const SHORTEST: f64 = 80.0;
const LENGTHS_APART: f64 = 4.0;

fn about(name: &str) -> Option<&'static Metric> {
    if name.starts_with(CLASS) {
        return Some(&CLASS_METRIC);
    }
    METRICS.iter().find(|metric| metric.name == name)
}

fn title<'a>(name: &'a str, metric: &Metric) -> &'a str {
    name.strip_prefix(CLASS).unwrap_or_else(|| about(name).map_or(name, |_| metric.title))
}

/// A number for people: 0.53, 7.2, 1,234.
fn written(value: f64) -> String {
    let size = value.abs();
    let digits =
        if size >= 100.0 || size.fract() < 0.05 || size.fract() > 0.95 { 0 } else { 1 + usize::from(size < 1.0) };
    let text = format!("{value:.digits$}");
    let (whole, rest) =
        text.split_once('.').map_or((&*text, String::new()), |(whole, rest)| (whole, format!(".{rest}")));
    let mut grouped = String::new();
    for (index, letter) in whole.chars().enumerate() {
        let left = whole.len() - index;
        if index > 0 && left % 3 == 0 && !grouped.ends_with('-') {
            grouped.push(',');
        }
        grouped.push(letter);
    }
    grouped + &rest
}

fn with_unit(value: f64, unit: &str) -> String {
    if unit.is_empty() {
        written(value)
    } else {
        format!("{} {unit}", written(value))
    }
}

fn lasted(seconds: f64) -> String {
    if seconds < 120.0 {
        format!("{seconds:.0} seconds")
    } else {
        format!("{:.0} minutes", seconds / 60.0)
    }
}

/// The value that this share of the points is below.
fn at_share(points: &[Point], share: f64) -> f64 {
    let mut values: Vec<_> = points.iter().map(|point| point.mean).collect();
    values.sort_by(f64::total_cmp);
    values.get(((values.len() as f64 - 1.0) * share).round() as usize).copied().unwrap_or(0.0)
}

fn after_start(points: &[Point]) -> &[Point] {
    let start = points.first().map_or(0.0, |first| first.at + WARM_UP);
    &points[points.partition_point(|point| point.at < start)..]
}

fn after_each(kind: &str) -> &str {
    match kind {
        "character" => "each new character",
        "leave" => "each player who left",
        _ => "each of your marks",
    }
}

fn name_of(answer: Answer) -> &'static str {
    match answer {
        Answer::Expected => "expected",
        Answer::Short => "short",
        Answer::Steady => "steady",
        Answer::Suspicious => "suspicious",
        Answer::TooLittle => "too little to say",
        Answer::NotMeasured => "not measured",
    }
}

/// One finding, as an event of the playtest. The panel gets its other words from the rule.
struct Finding<'a> {
    rule: &'static str,
    place: String,
    note: String,
    how: String,
    lasted: String,
    expected: String,
    seen: String,
    reasons: &'a [&'a str],
    tool: &'static str,
    /// For what is left behind: the class, and after what.
    about: Option<(&'a str, &'a str)>,
}

impl Finding<'_> {
    /// `name` is the number that it is about, which tells two findings of one rule apart.
    fn write(self, name: &str, at: usize) -> Json {
        let reasons = self.reasons.iter().map(|reason| (*reason).into()).collect();
        let mut measured = vec![
            ("how", self.how.as_str().into()),
            ("lasted", self.lasted.as_str().into()),
            ("expected", self.expected.as_str().into()),
            ("seen", self.seen.as_str().into()),
            ("reasons", Json::List(reasons)),
            ("tool", self.tool.into()),
            ("name", name.into()),
        ];
        if let Some((class, kind)) = self.about {
            measured.extend([("class", class.into()), ("after", kind.into())]);
        }
        map([
            ("rule", self.rule.into()),
            ("where", self.place.as_str().into()),
            ("note", self.note.as_str().into()),
            ("at", at.into()),
            ("measured", Json::Map(measured.into_iter().map(|(name, value)| (name.into(), value)).collect())),
        ])
    }
}

/// What was found, in a few words that stay the same from one playtest to the next.
#[derive(Clone, PartialEq, Debug)]
struct Key {
    rule: String,
    side: String,
    name: String,
    /// What has to happen for it, or empty.
    after: String,
}

impl Key {
    fn title(&self) -> String {
        let name = about(&self.name).map_or(&*self.name, |metric| title(&self.name, metric));
        let what = match &*self.rule {
            "test-left-behind" => format!("{name} left after {}", after_each(&self.after)),
            "test-keeps-growing" => format!("{name} keeps growing"),
            "test-over-limit" => format!("{name} above your limit"),
            _ => "slow frames".to_owned(),
        };
        format!("{what} ({})", self.side)
    }
}

/// Everything about one side that the findings and the summary need.
struct Judged<'a> {
    name: &'a str,
    side: &'a Side,
    trends: BTreeMap<&'a str, (Trend, &'a str)>,
}

fn trend<'a>(
    points: &[Point],
    can_grow: bool,
    quiet: &[(f64, f64)],
    repeats: &'a [(&'a str, Vec<f64>)],
    marks: &[f64],
) -> (Trend, &'a str) {
    let mut trend = judge(points, Context { quiet, repeats: &[], marks });
    if can_grow {
        for (kind, times) in repeats {
            let with = judge(points, Context { quiet, repeats: times, marks });
            if with.per_repeat.is_some() {
                return (with, kind);
            }
        }
    } else if trend.answer == Answer::Suspicious {
        // More to draw is no growth that has to stop.
        trend.answer = Answer::Expected;
    }
    (trend, "")
}

/// The events and the summary of a playtest. `limits` are the ones that the person set, and `past` the summaries of
/// earlier playtests, with the newest at the end.
pub fn report(recording: &Recording, at: usize, limits: Option<&Json>, past: Option<&[Json]>) -> (Vec<Json>, Json) {
    let (quiet, repeats) = (recording.quiet(), recording.repeats());
    let marks: Vec<_> = recording.marks.iter().map(|mark| mark.at).collect();
    let sides: Vec<_> = recording
        .sides
        .iter()
        .map(|(name, side)| {
            let judged = side.series.iter().filter_map(|(name, points)| {
                Some((&**name, trend(points, about(name)?.can_grow, &quiet, &repeats, &marks)))
            });
            Judged { name, side, trends: judged.collect() }
        })
        .collect();
    let (mut events, mut keys) = (Vec::new(), Vec::new());
    for side in &sides {
        let mut tell = |finding: Finding, name: &str, after: &str| {
            // Both sides of a playtest can be in one process, and then its memory is the same number twice.
            let is_told = |key: &Key| key.rule == finding.rule && key.name == name && key.after == after;
            if name.starts_with("memory") && keys.iter().any(is_told) {
                return;
            }
            let key = Key { rule: finding.rule.into(), side: side.name.into(), name: name.into(), after: after.into() };
            keys.push(key);
            events.push(finding.write(name, at));
        };
        growing(side, recording, &mut tell);
        slow(side, &mut tell);
        above(side, limits, &mut tell);
    }
    let kept = kept(recording, &sides, &keys);
    let mut entries = vec![
        ("at", at.into()),
        ("seconds", Json::Number(recording.seconds())),
        ("sides", Json::List(sides.iter().map(shown).collect())),
        ("marks", Json::Map(counts(recording).into_iter().map(|(kind, count)| (kind, count.into())).collect())),
        (
            "slow",
            Json::List(
                recording
                    .slow
                    .iter()
                    .map(|slow| {
                        map([
                            ("script", slow.script.as_str().into()),
                            ("name", slow.name.as_str().into()),
                            ("line", slow.line.into()),
                            ("share", Json::Number(slow.share)),
                        ])
                    })
                    .collect(),
            ),
        ),
    ];
    if let Some(past) = past.filter(|past| !past.is_empty()) {
        entries.push(("comparison", compare(&kept, past)));
    }
    entries.push(("summary", kept.write()));
    (events, Json::Map(entries.into_iter().map(|(name, value)| (name.into(), value)).collect()))
}

fn place(side: &str) -> String {
    format!("Your playtest ({side})")
}

/// What is left behind each time, and what grows while nobody plays.
/// Whether it is the game if this number grows, and not Studio. The objects of a player's side rose by 2 per second in
/// the real Studio while nothing happened, and those of the server stood still.
fn is_of_the_game(side: &str, name: &str) -> bool {
    name != STUDIO_MEMORY && (name != "instances" || side == "server")
}

fn growing(side: &Judged, recording: &Recording, tell: &mut impl FnMut(Finding, &str, &str)) {
    let grows = side
        .trends
        .iter()
        .filter(|(name, (trend, _))| trend.answer == Answer::Suspicious && is_of_the_game(side.name, name));
    let (mut classes, others): (Vec<_>, Vec<_>) = grows.partition(|(name, _)| name.starts_with(CLASS));
    // The kinds of objects say more than the number of all objects or the memory, which then grow too.
    let mut chosen = if classes.is_empty() { others } else { std::mem::take(&mut classes) };
    let speed = |trend: &Trend| trend.per_repeat.unwrap_or(0.0).max(trend.per_minute / 60.0);
    chosen.sort_by(|one, other| speed(&other.1 .0).total_cmp(&speed(&one.1 .0)));
    let held = side.side.held_more();
    for (name, (trend, kind)) in chosen.into_iter().take(MOST_FINDINGS) {
        let metric = about(name).expect("only known ones are judged");
        let (what, points) = (title(name, metric), after_start(&side.side.series[*name]));
        let (first, last) = (points[0].low, points[points.len() - 1].low);
        let time = lasted(points[points.len() - 1].at - points[0].at);
        let seen = format!("{} at first, {} at the end", with_unit(first, metric.unit), with_unit(last, metric.unit));
        // Studio can't always tell which script it is.
        let holder = |held: &&Held| Some(&*held.class) == name.strip_prefix(CLASS) && !held.script.starts_with('(');
        let holder = held.iter().find(holder);
        let mut reasons = vec![
            "Something is made each time and never destroyed",
            "A script keeps it in a table, or a connection still uses it",
            "Your game keeps it on purpose, to use it again",
        ];
        if metric.unit == "MB" {
            reasons.push("Studio and its plugins use memory too, and it is counted here");
        }
        let amount = |value: f64| {
            if metric.unit.is_empty() {
                format!("{} more {what}", written(value))
            } else {
                format!("{} more {what}", with_unit(value, metric.unit))
            }
        };
        let place = holder.map_or_else(|| place(side.name), |held| held.script.clone());
        let holds = holder.map_or(String::new(), |held| {
            format!(" {} holds {} more that aren't in the game any more.", held.script, written(held.count))
        });
        if let Some(each) = trend.per_repeat {
            let times = recording.marks.iter().filter(|mark| mark.kind == *kind).count();
            let finding = Finding {
                rule: "test-left-behind",
                place,
                note: format!("{} after {}, {times} times.{holds}", amount(each), after_each(kind)),
                how: format!("The lowest number of {what} after {}, once things had time to go away", after_each(kind)),
                lasted: time,
                expected: format!("As much as before {}", after_each(kind)),
                seen,
                reasons: &reasons,
                tool: metric.tool,
                about: Some((what, kind)),
            };
            tell(finding, name, kind);
        } else {
            let more = if metric.unit.is_empty() {
                written(trend.per_minute)
            } else {
                with_unit(trend.per_minute, metric.unit)
            };
            let finding = Finding {
                rule: "test-keeps-growing",
                place,
                note: format!(
                    "{}{}: {more} per minute more while nobody played.{holds}",
                    what[..1].to_uppercase(),
                    &what[1..]
                ),
                how: format!(
                    "One look per second. The lowest number of {what} in each 10 seconds without input from a player"
                ),
                lasted: time,
                expected: "About the same while nothing happens".into(),
                seen,
                reasons: &reasons,
                tool: metric.tool,
                about: None,
            };
            tell(finding, name, "");
        }
    }
}

/// Frames that took much longer than usual, and what else there was more of in the same seconds.
fn slow(side: &Judged, tell: &mut impl FnMut(Finding, &str, &str)) {
    let Some(points) = side.side.series.get("frame").map(|points| after_start(points)) else { return };
    let usual = at_share(points, 0.25);
    let is_slow = |point: &&Point| point.mean >= SLOW * usual && point.mean > ROBLOX_FRAME;
    let mut stretches: Vec<(f64, f64, f64)> = Vec::new();
    for (index, point) in points.iter().enumerate().filter(|(_, point)| is_slow(point)) {
        match stretches.last_mut() {
            Some(last) if index > 0 && points[index - 1].at == last.1 => {
                (last.1, last.2) = (point.at, last.2.max(point.mean))
            }
            _ => stretches.push((point.at, point.at, point.mean)),
        }
    }
    stretches.retain(|(from, to, _)| to - from >= SLOW_SECONDS - 1.0);
    let Some(worst) = stretches.iter().map(|stretch| stretch.2).max_by(f64::total_cmp) else { return };
    let was_slow = |at: f64| stretches.iter().any(|(from, to, _)| (from - 0.5..=to + 0.5).contains(&at));
    let seconds: f64 = stretches.iter().map(|(from, to, _)| to - from + 1.0).sum();
    let mut rose = Vec::new();
    for (name, points) in
        side.side.series.iter().filter(|(name, _)| !name.starts_with("frame") && !name.starts_with(CLASS))
    {
        let Some(metric) = about(name).filter(|metric| metric.unit != "ms" || metric.name == "physics") else {
            continue;
        };
        let (during, else_): (Vec<_>, Vec<_>) = after_start(points).iter().partition(|point| was_slow(point.at));
        let (during, before) = (at_share(&during, 0.5), at_share(&else_, 0.5));
        if during > 0.0 && during >= ROSE * before {
            rose.push(format!(
                "{} ({} instead of {})",
                metric.title,
                with_unit(during, metric.unit),
                with_unit(before, metric.unit)
            ));
        }
    }
    let rose = if rose.is_empty() {
        "Nothing else that was measured rose at the same time.".to_owned()
    } else {
        format!("At the same time there was more: {}.", rose.join(", "))
    };
    let finding = Finding {
        rule: "test-slow-frames",
        place: place(side.name),
        note: format!("Up to {} per frame for {}, usually {}. {rose}", with_unit(worst, "ms"), lasted(seconds), with_unit(usual, "ms")),
        how: "The middle time between frames in each second, without the start and without the time when Studio was in the background".into(),
        lasted: lasted(seconds),
        expected: format!("About {}, as in the quick quarter of this playtest", with_unit(usual, "ms")),
        seen: format!("Up to {}", with_unit(worst, "ms")),
        reasons: &[
            "A script does a lot of work in these seconds",
            "Much is made, drawn or moved at once",
            "Something else on this computer was busy",
        ],
        tool: if rose.contains("draw") { DRAW_TOOL } else if rose.starts_with("At") { FRAME_TOOL } else { SCRIPT_TOOL },
        about: None,
    };
    tell(finding, "frame", "");
}

/// What was above a number that the person set. Nothing else is called too much.
fn above(side: &Judged, limits: Option<&Json>, tell: &mut impl FnMut(Finding, &str, &str)) {
    let Some(Json::Map(limits)) = limits else { return };
    for (name, limit) in limits {
        let (Some(metric), Json::Number(limit)) = (METRICS.iter().find(|metric| metric.name == &**name), limit) else {
            continue;
        };
        let Some(points) = side.side.series.get(metric.name).map(|points| after_start(points)) else { continue };
        let over: Vec<_> = points.iter().filter(|point| point.mean > *limit).collect();
        let seconds: u32 = over.iter().map(|point| point.looks).sum();
        if f64::from(seconds) < SLOW_SECONDS {
            continue;
        }
        let most = over.iter().map(|point| point.high).fold(f64::MIN, f64::max);
        let what = metric.title;
        let finding = Finding {
            rule: "test-over-limit",
            place: place(side.name),
            note: format!(
                "{}{}: up to {}, and your limit is {}.",
                what[..1].to_uppercase(),
                &what[1..],
                with_unit(most, metric.unit),
                with_unit(*limit, metric.unit)
            ),
            how: "One look per second, without the start".into(),
            lasted: lasted(f64::from(seconds)),
            expected: format!("At most {}, the limit that you set", with_unit(*limit, metric.unit)),
            seen: format!("Up to {}", with_unit(most, metric.unit)),
            reasons: &["Your game needs more than you planned", "The limit is too low for this computer or this place"],
            tool: metric.tool,
            about: None,
        };
        tell(finding, metric.name, "");
    }
}

/// A side for the panel. The kinds of objects only count if there is something to say about them.
fn shown(side: &Judged) -> Json {
    let series =
        side.trends.iter().filter(|(name, (trend, _))| !name.starts_with(CLASS) || trend.answer == Answer::Suspicious);
    let mut list: Vec<_> = series
        .map(|(name, (trend, _))| {
            let (metric, points) =
                (about(name).expect("only known ones are judged"), after_start(&side.side.series[*name]));
            let points = if points.is_empty() { &side.side.series[*name][..] } else { points };
            map([
                ("name", (*name).into()),
                ("title", title(name, metric).into()),
                ("unit", metric.unit.into()),
                ("answer", name_of(trend.answer).into()),
                ("usual", Json::Number(at_share(points, 0.5))),
                ("high", Json::Number(points.iter().map(|point| point.high).fold(f64::MIN, f64::max))),
            ])
        })
        .collect();
    // A number that is there now and then was measured.
    for name in side.side.missing.iter().filter(|name| !side.side.series.contains_key(*name)) {
        if let Some(metric) = METRICS.iter().find(|metric| metric.name == name) {
            list.push(map([
                ("name", metric.name.into()),
                ("title", metric.title.into()),
                ("answer", name_of(Answer::NotMeasured).into()),
            ]));
        }
    }
    map([("name", side.name.into()), ("gap", Json::Number(side.side.gap)), ("series", Json::List(list))])
}

fn counts(recording: &Recording) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for mark in &recording.marks {
        *counts.entry(mark.kind.clone()).or_default() += 1;
    }
    counts
}

/// A usual value, and how far most looks are from it.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Usual {
    value: f64,
    spread: f64,
}

/// What stays of a playtest: numbers and names of classes, but nothing from chat, no names of players, no code.
#[derive(Clone, PartialEq, Debug)]
struct Kept {
    seconds: f64,
    marks: BTreeMap<String, usize>,
    sides: BTreeMap<String, BTreeMap<String, Usual>>,
    found: Vec<Key>,
}

fn kept(recording: &Recording, sides: &[Judged], found: &[Key]) -> Kept {
    // What was only seen at the start says nothing about how it usually is.
    let usual = |points: &[Point]| {
        let points = after_start(points);
        let spread = (at_share(points, 0.9) - at_share(points, 0.1)) / 2.0;
        (!points.is_empty()).then(|| Usual { value: at_share(points, 0.5), spread })
    };
    let side = |side: &Judged| {
        let known = METRICS
            .iter()
            .filter_map(|metric| Some((metric.name.to_owned(), usual(side.side.series.get(metric.name)?)?)));
        (side.name.to_owned(), known.collect())
    };
    Kept {
        seconds: recording.seconds(),
        marks: counts(recording),
        sides: sides.iter().map(side).collect(),
        found: found.to_vec(),
    }
}

fn entries(value: &Json) -> Option<&[(String, Json)]> {
    match value {
        Json::Map(entries) => Some(entries),
        _ => None,
    }
}

impl Kept {
    fn write(&self) -> Json {
        let usual = |usual: &Usual| Json::List(vec![Json::Number(usual.value), Json::Number(usual.spread)]);
        let side = |side: &BTreeMap<String, Usual>| {
            Json::Map(side.iter().map(|(name, value)| (name.clone(), usual(value))).collect())
        };
        let found = |key: &Key| {
            let parts = [&key.rule, &key.side, &key.name, &key.after];
            Json::List(parts.into_iter().map(|part| part.as_str().into()).collect())
        };
        map([
            ("format", FORMAT.into()),
            ("seconds", Json::Number(self.seconds.round())),
            ("marks", Json::Map(self.marks.iter().map(|(kind, count)| (kind.clone(), (*count).into())).collect())),
            ("sides", Json::Map(self.sides.iter().map(|(name, values)| (name.clone(), side(values))).collect())),
            ("found", Json::List(self.found.iter().map(found).collect())),
        ])
    }

    /// Reads what the plugin kept, or says why it can't.
    fn read(value: &Json) -> Result<Self, &'static str> {
        const DAMAGED: &str = "What was kept of the playtest before is damaged.";
        match value.get("format").and_then(Json::index) {
            Some(FORMAT) => {}
            Some(format) if format > FORMAT => return Err("The playtest before was kept by a newer version."),
            _ => return Err(DAMAGED),
        }
        let read = || {
            let Some(Json::Number(seconds)) = value.get("seconds") else { return None };
            let marks = entries(value.get("marks")?)?.iter().map(|(kind, count)| Some((kind.clone(), count.index()?)));
            let usual = |pair: &Json| match pair.list()? {
                [Json::Number(value), Json::Number(spread)] => Some(Usual { value: *value, spread: *spread }),
                _ => None,
            };
            let side = |side: &Json| {
                entries(side)?
                    .iter()
                    .map(|(name, pair)| Some((name.clone(), usual(pair)?)))
                    .collect::<Option<BTreeMap<_, _>>>()
            };
            let sides = entries(value.get("sides")?)?.iter().map(|(name, values)| Some((name.clone(), side(values)?)));
            let key = |key: &Json| {
                let [rule, side, name, after] = key.list()? else { return None };
                let word = |word: &Json| word.text().map(str::to_owned);
                Some(Key { rule: word(rule)?, side: word(side)?, name: word(name)?, after: word(after)? })
            };
            let found = value.get("found")?.list()?.iter().map(key);
            Some(Self {
                seconds: *seconds,
                marks: marks.collect::<Option<_>>()?,
                sides: sides.collect::<Option<_>>()?,
                found: found.collect::<Option<_>>()?,
            })
        };
        read().ok_or(DAMAGED)
    }

    /// Why these two say nothing about each other.
    fn differs(&self, other: &Self) -> Option<&'static str> {
        let (short, long) = (self.seconds.min(other.seconds), self.seconds.max(other.seconds));
        if short < SHORTEST {
            Some("One of the two playtests was too short. A few minutes are best.")
        } else if long > LENGTHS_APART * short {
            Some("One of the two playtests was much longer than the other.")
        } else if self.marks.keys().ne(other.marks.keys()) {
            Some("In the two playtests different things happened, such as new characters or marks.")
        } else if !self.sides.keys().any(|side| other.sides.contains_key(side)) {
            Some("One of the two was measured for the server only, and the other one for a player.")
        } else {
            None
        }
    }
}

/// Puts a playtest next to the last one. How far the ones before were apart says which difference is nothing.
fn compare(now: &Kept, past: &[Json]) -> Json {
    let answer = |why: Option<&str>, new: Vec<String>, solved: Vec<String>, changed: Vec<String>| {
        let lines = |lines: Vec<String>| Json::List(lines.iter().map(|line| line.as_str().into()).collect());
        let mut entries = vec![("new", lines(new)), ("solved", lines(solved)), ("changed", lines(changed))];
        entries.extend(why.map(|why| ("why", why.into())));
        Json::Map(entries.into_iter().map(|(name, value)| (name.into(), value)).collect())
    };
    let last = match past.last().map(Kept::read) {
        Some(Ok(last)) => last,
        Some(Err(why)) => return answer(Some(why), vec![], vec![], vec![]),
        None => return answer(None, vec![], vec![], vec![]),
    };
    if let Some(why) = now.differs(&last) {
        return answer(Some(why), vec![], vec![], vec![]);
    }
    let only = |here: &Kept, there: &Kept| {
        // A side that wasn't there can't have solved anything.
        let is_new = |key: &&Key| !there.found.contains(key) && there.sides.contains_key(&key.side);
        here.found.iter().filter(is_new).map(Key::title).collect::<Vec<_>>()
    };
    let alike: Vec<_> =
        past.iter().filter_map(|past| Kept::read(past).ok()).filter(|past| now.differs(past).is_none()).collect();
    let mut changed = Vec::new();
    for (side, values) in &now.sides {
        for (name, value) in values.iter().filter(|(name, _)| *name != STUDIO_MEMORY) {
            let (Some(metric), Some(old)) = (about(name), last.sides.get(side).and_then(|side| side.get(name))) else {
                continue;
            };
            let before: Vec<_> =
                alike.iter().filter_map(|past| past.sides.get(side)?.get(name)).map(|usual| usual.value).collect();
            let apart =
                before.iter().copied().fold(f64::MIN, f64::max) - before.iter().copied().fold(f64::MAX, f64::min);
            // Without earlier ones, a tenth is taken for chance.
            let nothing = apart.max(value.spread + old.spread).max(0.1 * old.value.abs());
            if (value.value - old.value).abs() > nothing {
                let title = metric.title;
                let word = if value.value < old.value { "less" } else { "more" };
                let of = if side == "server" { "the server".to_owned() } else { side.clone() };
                changed.push(format!(
                    "{}{} of {of}: {word}, {} instead of {}",
                    title[..1].to_uppercase(),
                    &title[1..],
                    with_unit(value.value, metric.unit),
                    with_unit(old.value, metric.unit)
                ));
            }
        }
    }
    answer(None, only(now, &last), only(&last, now), changed)
}
