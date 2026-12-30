//! A fix solves its problem and touches nothing else, in its own script or in any other one.

use std::sync::Arc;

use sharp_luau::budget::Budget;
use sharp_luau::game::session::{Item, Session};
use sharp_luau::game::side::Runs;
use sharp_luau::game::{check, check_fixes, Edit, Finding, Refused, Script, Verdict};

const LOOP: &str = "while true do\n\tprint(1)\nend\n";

/// The findings of a game, and what the two ways of trying fixes say about them after `change` did something to them.
fn tried(game: &[(&str, &str)], change: impl Fn(&mut Vec<Finding>)) -> Vec<Verdict> {
    let scripts: Vec<Script> = game
        .iter()
        .map(|(name, source)| Script { name: Some(name), path: Some(name), source, ..Script::default() })
        .collect();
    let mut found = check(&scripts, &[]);
    change(&mut found);
    let once = check_fixes(&scripts, &[], &found.iter().collect::<Vec<_>>());

    let item = |(number, (name, source)): (usize, &(&str, &str))| Item {
        number,
        name: (*name).into(),
        path: (*name).into(),
        source: (*source).into(),
        runs: Runs::default(),
    };
    let items: Vec<Item> = game.iter().enumerate().map(item).collect();
    let mut session = Session::default();
    let before = session.check(items.clone(), Vec::new(), Arc::default()).expect("nobody stopped it").findings;
    let kept = session.check_fixes(found, Arc::default()).expect("nobody stopped it");
    assert_eq!(once, kept, "with a session, and without one");
    // Trying a fix changes nothing.
    let after = session.check(items, Vec::new(), Arc::default()).expect("nobody stopped it");
    let short = |found: &[Finding]| -> Vec<_> {
        found.iter().map(|one| (one.rule.name, one.place.clone(), one.why.clone())).collect()
    };
    assert_eq!(short(&before), short(&after.findings));
    once
}

fn insert(source: &str, before: &str, text: &str) -> Edit {
    let start = source.rfind(before).expect("it is there");
    let line = source[..start].matches('\n').count() as u32 + 1;
    Edit { start, end: start, text: text.into(), line, old: String::new() }
}

#[test]
fn a_fix_that_solves_two_problems_and_causes_one_is_refused() {
    let source = format!("{LOOP}{LOOP}");
    let good = tried(&[("Main", &source)], |found| {
        assert_eq!(found.len(), 2);
        found.truncate(1);
        found[0].edits.push(insert(&source, "\tprint", "\ttask.wait() require(1234567890)\n"));
    });
    assert_eq!(good, [Err(Refused::Causes { rule: "hidden-code", script: 0, line: 5 })]);
}

#[test]
fn a_fix_that_solves_two_problems_and_causes_none_is_fine() {
    let source = format!("{LOOP}{LOOP}");
    let good = tried(&[("Main", &source)], |found| {
        found.truncate(1);
        found[0].edits.push(insert(&source, "\tprint", "\ttask.wait()\n"));
    });
    assert_eq!(good, [Ok(())]);
}

#[test]
fn a_fix_that_breaks_a_caller_in_another_script_is_refused() {
    let module = "local M = { count = 0 }\nfunction M.start()\n\twhile true do\n\t\tM.count += 1\n\tend\nend\nreturn M";
    let game = [("Main", "local Spin = require(script.Parent.Spin)\nSpin.start()"), ("Spin", module)];
    assert_eq!(tried(&game, |found| assert_eq!(found.len(), 1)), [Ok(())]);
    let good = tried(&game, |found| found[0].edits.push(insert(module, "start()", "re")));
    assert_eq!(good, [Err(Refused::Causes { rule: "missing-function", script: 0, line: 2 })]);
}

#[test]
fn of_many_fixes_only_the_bad_ones_are_refused() {
    let module = |name: &str| {
        format!(
            "local M = {{ count = 0 }}\nfunction M.{name}()\n\twhile true do\n\t\tM.count += 1\n\tend\nend\nreturn M"
        )
    };
    let names: Vec<String> = (0..9).map(|number| format!("Spin{number}")).collect();
    let sources: Vec<String> = names.iter().map(|name| module(name)).collect();
    let main: String =
        names.iter().map(|name| format!("local {name} = require(script.Parent.{name})\n{name}.{name}()\n")).collect();
    let mut game = vec![("Main", main.as_str())];
    game.extend(names.iter().zip(&sources).map(|(name, source)| (name.as_str(), source.as_str())));
    let good = tried(&game, |found| {
        assert_eq!(found.len(), 9);
        for bad in [3, 4, 8] {
            found[bad].edits.push(insert(&sources[bad], "Spin", "re"));
        }
        // The same script once more, as it was.
        found.push(found[0].clone());
    });
    let bad: Vec<usize> = (0..10).filter(|at| good[*at].is_err()).collect();
    assert_eq!(bad, [3, 4, 8], "{good:?}");
    assert_eq!(good[4], Err(Refused::Causes { rule: "missing-function", script: 0, line: 10 }));
}

#[test]
fn a_fix_that_changes_nothing_that_matters_is_refused() {
    let good = tried(&[("Main", LOOP)], |found| found[0].edits[0].text = " print(2)".into());
    assert_eq!(good, [Err(Refused::Stays)]);
}

#[test]
fn a_session_that_was_stopped_while_it_tried_a_fix_goes_on_with_the_real_game() {
    let module = "local M = { count = 0 }\nfunction M.start()\n\twhile true do\n\t\tM.count += 1\n\tend\nend\nreturn M";
    let source = |text: &str| text.into();
    let item = |number, name: &str, text| Item {
        number,
        name: name.into(),
        path: name.into(),
        source: source(text),
        runs: Runs::default(),
    };
    let items = vec![item(1, "Main", "require(script.Parent.Spin).start()"), item(2, "Spin", module)];
    let mut session = Session::default();
    let found = session.check(items.clone(), Vec::new(), Arc::default()).expect("nobody stopped it").findings;
    for steps in 0..200 {
        // Stops after a while, each time a little later.
        let budget: Arc<Budget> = Arc::default();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(std::time::Duration::from_micros(steps * 10));
                budget.cancel();
            });
            if let Ok(verdicts) = session.check_fixes(found.clone(), budget.clone()) {
                assert!(verdicts.iter().all(Result::is_ok), "{verdicts:?}");
            }
        });
        assert_eq!(session.check_fixes(found.clone(), Arc::default()), Ok(vec![Ok(())]), "after {steps}");
    }
}

/// A simpler way to write something is only good if it is the one that the checker would make itself.
#[test]
fn a_simpler_way_that_does_something_else_is_refused() {
    let source = format!("local a, b = ...\nif a or b then\n\tif b == 1 then print(1) end\nend\n{LOOP}");
    let hint = sharp_luau::hints::read(&source).pop().expect("one hint");
    let tidy = |edit: &dyn Fn(&mut Edit)| {
        tried(&[("Main", &source)], |found| {
            found[0].rule = sharp_luau::game::rules::rule(hint.rule);
            found[0].edits = hint.edits.clone();
            edit(&mut found[0].edits[0]);
        })
    };
    assert_eq!(tidy(&|_| ()), [Ok(())]);
    let wrong = tidy(&|edit| edit.text = edit.text.replace("(a or b)", "a or b"));
    assert!(matches!(wrong[..], [Err(Refused::NotTheSame(_))]), "{wrong:?}");
}
