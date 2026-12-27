//! Whether a number of a playtest keeps growing, on made-up series whose answer is known.
//!
//! The kinds were tuned with the seeds below 1,000. `unseen_series_get_the_right_answer` uses others: `CRC_SEED` sets where they start.

use sharp_luau::playtest::trend::{judge, Answer, Context, Point, Trend};

/// The same numbers for the same seed.
struct Chance(u64);

impl Chance {
    /// From 0 to 1.
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((mixed ^ (mixed >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
    fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.next()
    }
}

#[derive(Default)]
struct Series {
    values: Vec<f64>,
    quiet: Vec<(f64, f64)>,
    repeats: Vec<f64>,
    /// What else happened.
    marks: Vec<f64>,
}

/// One value per second. The level is in megabytes or objects: the answer may not depend on which.
fn series(kind: &str, seed: u64) -> Series {
    let chance = &mut Chance(seed);
    let level = 10f64.powf(chance.between(1.5, 4.5));
    let seconds = chance.between(150.0, 600.0).floor();
    let noise = level * chance.between(0.0, 0.004);
    // How much it changes in all, if it does.
    let much = level * chance.between(0.15, 1.0);
    let half = seconds / 2.0;
    let gap = chance.between(12.0, 25.0);
    let mut one = Series::default();
    let rounds: Vec<f64> =
        (0..).map(|round| 25.0 + gap * f64::from(round)).take_while(|at| at + gap < seconds).collect();
    let (tooth, tall) = (chance.between(4.0, 9.0), chance.between(0.05, 0.3));
    let peaks: Vec<f64> = (0..4).map(|_| chance.between(40.0, seconds - 30.0)).collect();
    let fills = chance.between(0.15, 0.35) * seconds;
    let shape = |at: f64| -> f64 {
        let part = at / seconds;
        let since = rounds.iter().rev().find(|round| **round <= at).map_or(f64::MAX, |round| at - round);
        let count = rounds.iter().filter(|round| **round <= at).count() as f64;
        match kind {
            "steady" => 0.0,
            "loading" => much * (at / 12.0).min(1.0),
            "slow loading" | "pool" => much * (at / fills).min(1.0),
            "store that fills up" => much * (1.0 - (-6.0 * part).exp()),
            "saw teeth" => level * tall * (at % tooth) / tooth,
            "peaks" => {
                if peaks.iter().any(|peak| (0.0..6.0).contains(&(at - peak))) {
                    much
                } else {
                    0.0
                }
            }
            "late clean-up" => {
                if part < 0.8 {
                    much * part
                } else {
                    0.0
                }
            }
            "grows only while playing" => much * (at / half).min(1.0),
            "comes back when quiet" => {
                if at < half {
                    much * at / half
                } else {
                    much * (1.0 - (at - half) / 20.0).max(0.0)
                }
            }
            "falls" => -0.5 * much * part,
            "rounds, clean" => {
                if since < 6.0 {
                    much
                } else {
                    0.0
                }
            }
            "rounds, pool" => much * (count / 3.0).min(1.0),
            "grows, no telling why" | "grows" => much * part,
            "grows faster and faster" => much * part * part,
            "saw teeth that rise" => much * part + level * tall * (at % tooth) / tooth,
            "rounds, one left behind" => much * count / rounds.len() as f64 + if since < 5.0 { much } else { 0.0 },
            _ => panic!("{kind}?"),
        }
    };
    one.values = (0..seconds as usize).map(|at| level + shape(at as f64)).collect();
    for value in &mut one.values {
        *value += noise * (chance.next() + chance.next() - 1.0);
    }
    if kind.starts_with("rounds") {
        one.repeats = rounds;
    } else if kind != "grows, no telling why" {
        one.quiet = vec![(half, seconds)];
    }
    one
}

const HARMLESS: &[(&str, &[Answer])] = &[
    ("steady", &[Answer::Steady]),
    ("loading", &[Answer::Steady]),
    ("slow loading", &[Answer::Expected, Answer::Steady]),
    ("pool", &[Answer::Expected, Answer::Steady]),
    ("store that fills up", &[Answer::Expected]),
    ("saw teeth", &[Answer::Steady]),
    ("peaks", &[Answer::Short]),
    ("late clean-up", &[Answer::Short]),
    ("grows only while playing", &[Answer::Expected]),
    ("comes back when quiet", &[Answer::Short]),
    ("falls", &[Answer::Steady]),
    ("rounds, clean", &[Answer::Short, Answer::Steady]),
    ("rounds, pool", &[Answer::Expected, Answer::Steady]),
    // It rises all the time, but so does what the players do. That can be either.
    ("grows, no telling why", &[Answer::TooLittle]),
];
const GROWING: &[&str] = &["grows", "grows faster and faster", "saw teeth that rise", "rounds, one left behind"];

fn answer(one: &Series, change: impl FnOnce(&mut Vec<Point>)) -> Trend {
    let mut points: Vec<_> = one.values.iter().enumerate().map(|(at, value)| Point::one(at as f64, *value)).collect();
    change(&mut points);
    judge(&points, Context { quiet: &one.quiet, repeats: &one.repeats, marks: &one.marks })
}

/// The share that is right, and between which shares the real one is with 95% certainty (Wilson).
fn share(right: usize, all: usize) -> String {
    let (n, p, z) = (all as f64, right as f64 / all as f64, 1.96);
    let middle = (p + z * z / (2.0 * n)) / (1.0 + z * z / n);
    let wide = z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt() / (1.0 + z * z / n);
    format!("{right} of {all}, {:.1} to {:.1}%", 100.0 * (middle - wide).max(0.0), 100.0 * (middle + wide).min(1.0))
}

/// Prints how often each kind gets its answer, and returns how many false alarms and misses there are.
fn table(seeds: std::ops::Range<u64>) -> (usize, usize) {
    let count = (seeds.end - seeds.start) as usize;
    let (mut alarms, mut missed) = (0, 0);
    for (kind, wanted) in HARMLESS {
        let answers: Vec<_> = seeds.clone().map(|seed| (seed, answer(&series(kind, seed), |_| ()).answer)).collect();
        let wrong: Vec<_> = answers.iter().filter(|(_, answer)| !wanted.contains(answer)).collect();
        let false_ones = answers.iter().filter(|(_, answer)| *answer == Answer::Suspicious).count();
        alarms += false_ones;
        println!(
            "{kind}: right {}; false alarms {false_ones}; other {:?}",
            share(count - wrong.len(), count),
            wrong.iter().take(4).collect::<Vec<_>>()
        );
    }
    for kind in GROWING {
        let wrong: Vec<_> = seeds
            .clone()
            .map(|seed| (seed, answer(&series(kind, seed), |_| ()).answer))
            .filter(|(_, answer)| *answer != Answer::Suspicious)
            .collect();
        missed += wrong.len();
        println!(
            "{kind}: found {}; missed as {:?}",
            share(count - wrong.len(), count),
            wrong.iter().take(4).collect::<Vec<_>>()
        );
    }
    (alarms, missed)
}

#[test]
fn harmless_series_are_never_called_suspicious() {
    let (alarms, missed) = table(0..1000);
    assert_eq!(alarms, 0);
    assert!(missed <= 80, "{missed} of 4,000 missed");
}

/// With other seeds than the ones it was tuned with. The numbers asked for are far below what it reaches.
#[test]
fn unseen_series_get_the_right_answer() {
    let first = std::env::var("CRC_SEED").map_or(3_000_000, |seed| seed.parse().expect("CRC_SEED: a number"));
    let (alarms, missed) = table(first..first + 1000);
    assert!(alarms <= 14, "{alarms} false alarms in {}", 1000 * HARMLESS.len());
    assert!(missed <= 200, "{missed} missed in {}", 1000 * GROWING.len());
}

#[test]
fn each_kind_gets_the_right_words() {
    for (kind, wanted) in HARMLESS {
        let right = (0..200).filter(|seed| wanted.contains(&answer(&series(kind, *seed), |_| ()).answer)).count();
        assert!(right >= 180, "{kind}: {right} of 200");
    }
}

#[test]
fn order_gaps_and_doubled_points_change_nothing() {
    for (kind, seed) in GROWING.iter().chain(HARMLESS.iter().map(|(kind, _)| kind)).zip(0..) {
        let one = series(kind, seed);
        let plain = answer(&one, |_| ());
        let chance = &mut Chance(seed + 77);
        let mixed = answer(&one, |points| {
            for index in (1..points.len()).rev() {
                points.swap(index, (chance.next() * (index + 1) as f64) as usize);
            }
            let again: Vec<_> = points.iter().step_by(7).copied().collect();
            points.extend(again);
        });
        assert_eq!(plain, mixed, "{kind}: order and doubled points");
        let gaps =
            answer(&one, |points| points.retain(|point| !(60.0..75.0).contains(&point.at) && chance.next() < 0.8));
        let is_growing = |trend: Trend| trend.answer == Answer::Suspicious;
        assert_eq!(is_growing(plain), is_growing(gaps), "{kind}: gaps");
    }
}

#[test]
fn says_when_there_is_too_little_or_nothing() {
    let nothing = |values: Vec<f64>| answer(&Series { values, ..Series::default() }, |_| ()).answer;
    assert_eq!(nothing(vec![]), Answer::NotMeasured);
    assert_eq!(nothing(vec![f64::NAN; 300]), Answer::NotMeasured);
    assert_eq!(nothing((0..40).map(f64::from).collect()), Answer::TooLittle);
    assert_eq!(nothing(vec![0.0; 300]), Answer::Steady, "0 is a number like others");
}

#[test]
fn says_how_much_it_grows() {
    let values = (0..400).map(|at| 1000.0 + f64::from(at)).collect();
    let trend = answer(&Series { values, quiet: vec![(100.0, 400.0)], ..Series::default() }, |_| ());
    assert!((trend.per_minute - 60.0).abs() < 1.0, "{trend:?}");
    let values = (0..400).map(|at| 1000.0 + 5.0 * f64::from((at - 30i32).max(0) / 30)).collect();
    let repeats: Vec<_> = (1..13).map(|round| 30.0 * f64::from(round)).collect();
    let trend = answer(&Series { values, repeats, ..Series::default() }, |_| ());
    assert_eq!((trend.answer, trend.per_repeat), (Answer::Suspicious, Some(5.0)), "{trend:?}");
}

/// A player joins some time after the last one left, and gets a thing that should go with them.
#[test]
fn what_is_made_at_the_next_join_is_blamed_on_who_left_it() {
    for seed in 0..500 {
        let chance = &mut Chance(seed);
        let (gap, joins) = (chance.between(15.0, 40.0), chance.between(0.3, 0.8));
        let leaves: Vec<_> = (1..12).map(|round| gap * f64::from(round)).collect();
        let marks: Vec<_> = leaves.iter().map(|at| at + gap * joins).collect();
        let things = |stays: bool| -> Vec<f64> {
            let count = |times: &[f64], at: f64| times.iter().filter(|time| **time <= at).count() as f64;
            let at = (0..(gap * 12.0) as usize).map(|at| at as f64);
            at.map(|at| 8.0 + count(&marks, at) - if stays { 0.0 } else { count(&leaves[1..], at) }).collect()
        };
        let trend = |stays| {
            let one = Series { values: things(stays), repeats: leaves.clone(), marks: marks.clone(), quiet: vec![] };
            answer(&one, |_| ())
        };
        assert_eq!((trend(true).answer, trend(true).per_repeat), (Answer::Suspicious, Some(1.0)), "{seed}");
        assert_ne!(trend(false).answer, Answer::Suspicious, "{seed}");
    }
}

#[test]
fn growth_that_goes_on_between_repeats_is_not_blamed_on_them() {
    for seed in 0..200 {
        let grows = Series { repeats: series("rounds, clean", seed).repeats, ..series("grows", seed) };
        let trend = answer(&grows, |_| ());
        assert_eq!((trend.answer, trend.per_repeat), (Answer::Suspicious, None), "{seed}");
        let without = answer(&Series { quiet: vec![], ..grows }, |_| ());
        assert_eq!(without.answer, Answer::TooLittle, "{seed}");
    }
}
