//! Runs the old and the new way in the closed room, with the same values. Equal results are no proof, but a different one
//! is a reason not to touch anything.

use std::rc::Rc;

use super::{Kind, Simpler};
use crate::ast::*;
use crate::effects::Doing;
use crate::parser::{parse, Parsed};
use crate::possible::*;
use crate::room::{Ask, Bounds, Functions, Input, Mode, Outcome, Room, Work};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tried {
    /// It did the same this many times.
    Same(usize),
    /// What went in, and what came out of both.
    Differs(String),
    /// The room doesn't allow it, or it needs something that isn't known.
    NotTried,
}

/// How often each one runs, if there is something to put in.
const TIMES: usize = 60;

/// All that a variable gets, as far as it can have it at that place.
fn inputs(value: Option<&Value>) -> Vec<Input> {
    let numbers = [0.0, -0.0, 1.0, -1.5, 2.0, 1e300, f64::INFINITY, f64::NAN];
    let can = |kind| value.is_none_or(|value| value.can(kind));
    let fits = |number: f64| match value.map(|value| &value.what) {
        Some(What::Numbers(range)) if number.is_nan() => range.nan,
        Some(What::Numbers(range)) => range.lo.total_cmp(&number).is_le() && number.total_cmp(&range.hi).is_le(),
        _ => true,
    };
    let mut all = Vec::new();
    let plain = [(NILS, Input::Nil), (TRUE, Input::Bool(true)), (FALSE, Input::Bool(false))];
    all.extend(plain.into_iter().filter(|(kind, _)| can(*kind)).map(|(_, one)| one));
    if can(NUMBER) {
        all.extend(numbers.into_iter().filter(|number| fits(*number)).map(Input::Number));
    }
    if can(TEXT) {
        match value.map(|value| &value.what) {
            Some(What::Texts(texts)) => all.extend(texts.iter().cloned().map(Input::Text)),
            _ => all.extend(["", "a", "1"].map(|text| Input::Text(text.as_bytes().into()))),
        }
    }
    // What is known about a table isn't written down here in a way that one could be made of.
    if value.is_none() {
        all.push(Input::Table(None, Rc::new(Vec::new())));
    }
    all
}

/// Asks both. `parsed` is the script as it is now.
pub fn tried(parsed: &Parsed, one: &Simpler) -> Tried {
    let Ok([edit]) = one.rewrite.as_deref() else { return Tried::NotTried };
    let is_inside = |at: u32| (edit.start..edit.end).contains(&(at as usize));
    let mut names: Vec<(&str, Option<&Value>)> = Vec::new();
    for local in parsed.ast.locals.iter().filter(|local| !is_inside(local.span.start)) {
        let mut uses = local.reads.iter().chain(&local.writes).filter(|place| is_inside(place.span.start));
        if let Some(first) = uses.next() {
            // Another one with this name would become the same one here.
            if names.iter().any(|(name, _)| *name == &*local.name) || names.len() > 6 {
                return Tried::NotTried;
            }
            names.push((&local.name, parsed.flow().known_at(first.span.start)));
        }
    }
    let list = names.iter().map(|(name, _)| *name).collect::<Vec<_>>().join(", ");
    let write = |code: &str| match one.kind {
        kind if kind.is_statement() => {
            let after = if list.is_empty() { "1" } else { &list };
            format!("return function({list}) if true then {code}\nend return {after} end")
        }
        // Only yes or no counts.
        Kind::NotNot => format!("return function({list}) if {code}\nthen return true end return false end"),
        _ => format!("return function({list}) return {code}\nend"),
    };
    let known = Functions::new(&parsed.ast);
    let (before, after) = (parse(write(&edit.old).as_bytes()), parse(write(&edit.text).as_bytes()));
    let mut sides = Vec::new();
    for side in [&before, &after] {
        if !side.errors.is_empty() {
            return Tried::NotTried;
        }
        let Some(Stat { kind: StatKind::Return(values), .. }) = side.ast.main.body.stats.first() else {
            return Tried::NotTried;
        };
        let Some(Expr { kind: ExprKind::Function(function), .. }) = values.first() else { return Tried::NotTried };
        let mut is_certain = true;
        function.body.each_expr(&mut |expr| {
            if let ExprKind::Global(name) = &expr.kind {
                is_certain &= known.is_builtin(name);
            }
        });
        let Some(piece) = Functions::new(&side.ast).piece(function.id) else { return Tried::NotTried };
        let effects = Doing::new(side).function(function.id);
        sides.push((side, piece, is_certain, effects, Room::with(Bounds::of(Mode::Deep), false)));
    }
    let can_be: Vec<Vec<Input>> = names.iter().map(|(_, value)| inputs(*value)).collect();
    if can_be.iter().any(Vec::is_empty) {
        return Tried::NotTried;
    }
    let ways = can_be.iter().fold(1usize, |all, values| all.saturating_mul(values.len()));
    let mut same = 0;
    for time in 0..ways.min(TIMES) {
        // All of them if they are few, and otherwise some from everywhere.
        let mut left = if ways <= TIMES { time } else { (time * 7919 + time * time * 31) % ways };
        let given: Vec<Vec<Input>> = can_be
            .iter()
            .map(|values| {
                let one = values[left % values.len()].clone();
                left /= values.len();
                vec![one]
            })
            .collect();
        let answers: Vec<Rc<Outcome>> = sides
            .iter_mut()
            .map(|(side, piece, is_certain, effects, room)| {
                room.ask(&Ask {
                    work: Work::Function(piece, &side.ast.locals, Some(&[])),
                    inputs: Some(&given),
                    is_certain: *is_certain,
                    effects: *effects,
                })
            })
            .collect();
        let is_same = match (&*answers[0], &*answers[1]) {
            (Outcome::Known(a), Outcome::Known(b)) => a == b,
            (Outcome::Fails(a), Outcome::Fails(b)) => a.says == b.says,
            (Outcome::Refused(_) | Outcome::Doubted(_), _) | (_, Outcome::Refused(_) | Outcome::Doubted(_)) => continue,
            _ => false,
        };
        if !is_same {
            let what = given.iter().zip(&names).map(|(input, (name, _))| format!("{name} = {:?}", input[0]));
            let what = what.collect::<Vec<_>>().join(", ");
            return Tried::Differs(format!("{what}: {} and {}", answers[0].describe(), answers[1].describe()));
        }
        same += 1;
    }
    if same == 0 {
        Tried::NotTried
    } else {
        Tried::Same(same)
    }
}
