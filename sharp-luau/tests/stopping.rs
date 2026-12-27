//! How long a check goes on after nobody needs it any more. This is a program of its own, so that no other test uses
//! the computer at the same time.

use std::sync::Arc;
use std::time::{Duration, Instant};

use sharp_luau::budget::Budget;
use sharp_luau::game::session::{Item, Session, Stopped};

fn item(number: usize, source: &str) -> Item {
    let name = format!("M{number}");
    Item { number, name: name.as_str().into(), path: name.into(), source: source.into(), runs: Default::default() }
}

#[test]
fn a_newer_change_stops_a_long_check_quickly() {
    let handler = |n| format!("r{n}.OnServerEvent:Connect(function(p, a)\n\tfirst.send(p, a)\n\tt[a](p)\nend)\n");
    let long: String = (0..6000).map(handler).collect();
    let module = "local M = {}\nfunction M.add(a, b)\n\treturn a + b\nend\nreturn M";
    let mut items: Vec<Item> = (1..2000).map(|number| item(number, if number == 1 { &long } else { module })).collect();
    // The quickest of some, because the first one often takes longer.
    let whole = (0..3).map(|_| {
        let started = Instant::now();
        Session::default().check(items.clone(), Vec::new(), Arc::default()).expect("nobody stopped it");
        started.elapsed()
    });
    let mut whole = whole.min().expect("three of them");
    let mut session = Session::default();
    // In the middle of reading, of learning, and of the checks, however quick this computer is.
    for percent in [1, 10, 20, 30, 40, 50, 60] {
        // Up to a tenth of a second, a person doesn't notice that something still went on. A quick computer has to do
        // better, so that this also finds a change for the worse there.
        let limit = (whole / 10).clamp(Duration::from_millis(50), Duration::from_millis(100));
        // One quick stop is enough. What the check itself still does takes as long every time, so if that is too much,
        // all of them are slow. But a busy computer can also stop this program for a while, and nobody is to blame.
        let mut tries = Vec::new();
        for round in 0..10 {
            let wait = whole * percent / 100;
            let budget = Arc::new(Budget::default());
            let stop = budget.clone();
            let clock = std::thread::spawn(move || {
                std::thread::sleep(wait);
                stop.cancel();
                Instant::now()
            });
            items[0].source = format!("{long}--{percent} {round}").into();
            let started = Instant::now();
            let answer = session.check(items.clone(), Vec::new(), budget);
            let all = started.elapsed();
            let took = clock.join().expect("a time").elapsed();
            if matches!(answer, Err(Stopped::Cancelled)) {
                tries.push(took);
                if took < limit {
                    break;
                }
            } else {
                // The computer was busy when the whole check was measured, and now it was done before the stop.
                whole = whole.min(all);
            }
        }
        assert!(!tries.is_empty(), "at {percent}% of {whole:?}, it was never stopped");
        let quickest = tries.iter().min().expect("one of them");
        assert!(*quickest < limit, "at {percent}% of {whole:?}, it went on for {tries:?}, and {limit:?} are allowed");
        println!("at {percent}% of {whole:?}, it went on for {tries:?}, and {limit:?} are allowed");
    }
    // What was stopped is done the next time.
    items[0].source = "while true do end".into();
    let answer = session.check(items, Vec::new(), Arc::default()).expect("nobody stopped it");
    let found: Vec<_> = answer.findings.iter().map(|finding| (finding.place.script, finding.rule.name)).collect();
    assert_eq!(found, [(1, "freezing-loop")]);
    assert_eq!(answer.unfinished, [0; 0]);
}
