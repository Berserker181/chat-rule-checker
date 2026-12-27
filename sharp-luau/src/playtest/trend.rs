//! Is a number growing, or is the game only busy?

/// A look at a number, or several looks that were put together.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Point {
    /// In seconds.
    pub at: f64,
    pub low: f64,
    pub mean: f64,
    pub high: f64,
    /// How many looks it stands for.
    pub looks: u32,
}

impl Point {
    #[must_use]
    pub fn one(at: f64, value: f64) -> Self {
        Self { at, low: value, mean: value, high: value, looks: 1 }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    /// It rose and then stopped, as after loading.
    Expected,
    /// It went up for a moment and came back.
    Short,
    Steady,
    /// It went on growing while nothing happened, or with each repeat.
    Suspicious,
    TooLittle,
    NotMeasured,
}

/// What happened in the game, which can explain why a number rises.
#[derive(Default, Clone, Copy)]
pub struct Context<'a> {
    /// The stretches without activity, as start and end in seconds.
    pub quiet: &'a [(f64, f64)],
    /// The moments when the same thing happened again. The game should be back to where it was after each.
    pub repeats: &'a [f64],
    /// Everything that happened, of all kinds, in any order.
    pub marks: &'a [f64],
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Trend {
    pub answer: Answer,
    /// How fast the low points rise, after the start of the game.
    pub per_minute: f64,
    /// How much more there is after each repeat, if that is what grows.
    pub per_repeat: Option<f64>,
}

/// A game loads at the start, whatever it is. This much is left out, in seconds.
pub const WARM_UP: f64 = 20.0;
/// Less than this after the start says nothing, in seconds and in points.
const SHORTEST: f64 = 60.0;
const FEWEST: usize = 20;
/// The lowest point of each part is compared. Between two of them the waste of scripts was collected at least once.
const PART: f64 = 10.0;
const MOST_PARTS: f64 = 24.0;
/// How long nothing has to happen before growth in it says something.
const SHORTEST_QUIET: f64 = 50.0;
const FEWEST_REPEATS: usize = 4;
/// A mark this soon after another one belongs to it.
const SHORTEST_REST: f64 = 4.0;
/// A change is one if it is this many times as large as what the number does anyway, and this share of the number.
const ABOVE_NOISE: f64 = 4.0;
const SHARE: f64 = 0.01;
/// Growth is steady if this share of all pairs of low points rises.
const RISING: f64 = 0.8;
/// And if the end still rises this much as fast as the whole.
const STILL: f64 = 0.6;
/// Growth in a quiet stretch counts if it is at least this much as fast as all of it. What fills up gets slower.
const STILL_QUIET: f64 = 0.25;
/// Growth has to be this many times as large as the largest step back.
const ABOVE_BACK: f64 = 3.0;
/// And at least this share of how far the number swings between two collections. Looks once per second can hit a regular
/// swing a little higher each time, and then the low points seem to rise.
const ABOVE_SWING: f64 = 0.35;

fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

fn middle(mut values: Vec<f64>) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f64::total_cmp);
    let half = values.len() / 2;
    if values.len() % 2 == 1 {
        values[half]
    } else {
        f64::midpoint(values[half - 1], values[half])
    }
}

/// How a few low points go on.
struct Line {
    /// The middle of the slopes between all pairs, which a few odd points can't move (Theil and Sen).
    slope: f64,
    /// How far the points are from the line, in the middle.
    noise: f64,
    /// The share of pairs that rise.
    rising: f64,
    seconds: f64,
}

impl Line {
    fn through(points: &[(f64, f64)]) -> Self {
        let mut slopes = Vec::new();
        for (index, (at, value)) in points.iter().enumerate() {
            slopes.extend(points[..index].iter().map(|(before, old)| (value - old) / (at - before)));
        }
        let rising = slopes.iter().filter(|slope| **slope > 0.0).count() as f64 / slopes.len().max(1) as f64;
        let slope = middle(slopes);
        let base = middle(points.iter().map(|(at, value)| value - slope * at).collect());
        let noise = middle(points.iter().map(|(at, value)| (value - slope * at - base).abs()).collect());
        let seconds = points.last().map_or(0.0, |last| last.0 - points[0].0);
        Self { slope, noise, rising, seconds }
    }

    fn rise(&self) -> f64 {
        self.slope * self.seconds
    }
}

/// The lowest point of each part of this length.
fn lows(points: &[Point], part: f64) -> Vec<(f64, f64)> {
    let Some(first) = points.first() else { return Vec::new() };
    let mut lows: Vec<(f64, f64)> = Vec::new();
    let mut last = f64::NAN;
    for point in points {
        let number = ((point.at - first.at) / part).floor();
        if number == last {
            let low = lows.last_mut().expect("a part");
            low.1 = low.1.min(point.low);
        } else {
            last = number;
            lows.push((number * part, point.low));
        }
    }
    // The last part is mostly shorter than the others, and may have no low point yet.
    if lows.len() > 2 && points[points.len() - 1].at - first.at < (last + 0.8) * part {
        lows.pop();
    }
    lows
}

/// How far the number moves within a part, in the middle.
fn usual_swing(points: &[Point]) -> f64 {
    let first = points.first().map_or(0.0, |first| first.at);
    let parts = points.chunk_by(|one, other| ((one.at - first) / PART).floor() == ((other.at - first) / PART).floor());
    let swing = |part: &[Point]| {
        let lowest = part.iter().map(|point| point.low).fold(f64::MAX, f64::min);
        part.iter().map(|point| point.high).fold(f64::MIN, f64::max) - lowest
    };
    middle(parts.map(swing).collect())
}

fn between(points: &[Point], from: f64, to: f64) -> &[Point] {
    let start = points.partition_point(|point| point.at < from);
    let end = points.partition_point(|point| point.at < to);
    &points[start..end.max(start)]
}

/// Whether these low points rise from the first to the last, and by more than the number moves anyway.
fn keeps_rising(points: &[(f64, f64)], least: f64) -> bool {
    let line = Line::through(points);
    let end = Line::through(&points[points.len() / 2..]);
    let back = points.windows(2).map(|pair| pair[0].1 - pair[1].1).fold(0.0, f64::max);
    line.rise() > least.max(ABOVE_NOISE * line.noise).max(ABOVE_BACK * back)
        && line.rising >= RISING
        && end.slope >= STILL * line.slope
}

/// What each repeat leaves, if nearly all of them leave something.
fn left_by_each(points: &[Point], repeats: &[f64], marks: &[f64], least: f64) -> Option<f64> {
    let end = points.last()?.at;
    let mut times: Vec<_> = repeats.iter().copied().filter(|at| *at >= points[0].at && *at < end).collect();
    times.sort_by(f64::total_cmp);
    let lowest = |from, to| between(points, from, to).iter().map(|point| point.low).min_by(f64::total_cmp);
    let (mut after, mut between_them) = (Vec::new(), Vec::new());
    for (index, at) in times.iter().enumerate() {
        let mut next = times.get(index + 1).copied().unwrap_or(end);
        // What something else brings is no part of what this one leaves, such as the next player who joins.
        let is_later = |mark: &&f64| (at + SHORTEST_REST..next).contains(*mark);
        next = marks.iter().filter(is_later).copied().fold(next, f64::min);
        // Cleaning up takes a moment, so only the second half before the next one counts.
        let half = f64::midpoint(*at, next);
        after.extend(lowest(half, next));
        let last_quarter = f64::midpoint(half, next);
        if let (Some(before), Some(later)) = (lowest(half, last_quarter), lowest(last_quarter, next)) {
            // As much as it would be from one repeat to the next.
            between_them.push(4.0 * (later - before));
        }
    }
    if after.len() <= FEWEST_REPEATS {
        return None;
    }
    let steps: Vec<_> = after.windows(2).map(|pair| pair[1] - pair[0]).collect();
    let each = middle(steps.clone());
    let noise = middle(steps.iter().map(|step| (step - each).abs()).collect());
    let share = |steps: &[f64]| steps.iter().filter(|step| **step > 0.0).count() as f64 / steps.len() as f64;
    let in_all = after[after.len() - 1] - after[0];
    let is_growing = each > 0.0
        && in_all > least.max(ABOVE_NOISE * noise)
        && share(&steps) >= RISING
        // What also rises when nothing happens isn't left by what happens.
        && middle(between_them) < 0.5 * each
        && share(&steps[steps.len() / 2..]) >= RISING
        && mean(&steps[steps.len() / 2..]) >= STILL * mean(&steps);
    is_growing.then_some(each)
}

/// Says what one number did. The points can be in any order, with gaps, and twice.
#[must_use]
pub fn judge(points: &[Point], context: Context) -> Trend {
    let says = |answer, per_minute| Trend { answer, per_minute, per_repeat: None };
    let is_number = |point: &&Point| point.at.is_finite() && point.low.is_finite() && point.high.is_finite();
    let mut points: Vec<Point> = points.iter().filter(is_number).copied().collect();
    points.sort_by(|one, other| one.at.total_cmp(&other.at));
    points.dedup_by(|one, before| one.at == before.at);
    let Some(first) = points.first().copied() else { return says(Answer::NotMeasured, 0.0) };
    points.retain(|point| point.at - first.at >= WARM_UP);
    let seconds = points.last().map_or(0.0, |last| last.at - points[0].at);
    let looks: usize = points.iter().map(|point| point.looks as usize).sum();
    if seconds < SHORTEST || looks < FEWEST {
        return says(Answer::TooLittle, 0.0);
    }

    let parts = lows(&points, PART.max(seconds / MOST_PARTS));
    let level = middle(parts.iter().map(|part| part.1.abs()).collect());
    let least = SHARE * level;
    let swing = ABOVE_SWING * usual_swing(&points);
    let line = Line::through(&parts);
    let per_minute = line.slope * 60.0;

    if let Some(each) = left_by_each(&points, context.repeats, context.marks, least) {
        return Trend { answer: Answer::Suspicious, per_minute, per_repeat: Some(each) };
    }
    let mut was_quiet = false;
    for (from, to) in context.quiet {
        // What was started before can still end.
        let quiet = lows(between(&points, from + PART, *to), PART);
        if quiet.last().is_some_and(|last| last.0 >= SHORTEST_QUIET) {
            was_quiet = true;
            let slope = Line::through(&quiet).slope;
            if slope >= STILL_QUIET * line.slope && keeps_rising(&quiet, least.max(swing)) {
                return says(Answer::Suspicious, slope * 60.0);
            }
        }
    }

    let start = middle(parts[..parts.len().div_ceil(4)].iter().map(|part| part.1).collect());
    let end = parts[parts.len() - 1].1;
    let highest = parts.iter().map(|part| part.1).fold(f64::MIN, f64::max);
    let change = least.max(ABOVE_NOISE * line.noise.min(level * SHARE));
    if parts.len() > 3 && end - parts[0].1 > change && end >= start {
        if highest - end > 0.5 * (highest - parts[0].1) {
            return says(Answer::Short, per_minute);
        }
        // It rises as long as somebody plays. Nobody can say whether it would ever stop.
        let is_open = keeps_rising(&parts, least) && !was_quiet;
        return says(if is_open { Answer::TooLittle } else { Answer::Expected }, per_minute);
    }
    // Peaks are often shorter than a part, so the low points don't show them.
    let mut highs: Vec<_> = points.iter().map(|point| point.high).collect();
    highs.sort_by(f64::total_cmp);
    let usual = highs[highs.len() * 3 / 4];
    let lowest = parts.iter().map(|part| part.1).fold(f64::MAX, f64::min);
    let swing = (usual - lowest).max(change);
    let is_peak = highs[highs.len() - 1] - usual > 2.0 * swing || highest - end.max(parts[0].1) > 2.0 * change;
    says(if is_peak { Answer::Short } else { Answer::Steady }, per_minute)
}
