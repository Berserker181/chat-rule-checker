//! The variables that several functions of a script use, and that can be followed anyway.
//!
//! Usually a variable that an inner function changes can have any of its values at any time, because nobody knows when
//! that function runs. But if every call of it is known, and none of them comes from a function that others call, then
//! the variable only changes where one of these calls is. So it goes into the function like an argument, and comes back
//! out like a result.

use std::collections::BTreeMap;

use crate::acts::{Act, Acts};
use crate::ast::*;

/// Functions that use more variables from outside than this don't get them this way.
const MOST: usize = 24;

/// Each variable from outside that a function uses, or one that it calls, and whether it can change it.
type Uses = BTreeMap<u32, bool>;

#[derive(Default)]
pub(super) struct Shared {
    /// By the number of the function: the variables that go in and out, sorted, and whether they can change there.
    of: Vec<Vec<(u32, bool)>>,
    /// Whether a function other than the one that declares it changes a variable, and that is followed.
    is_changed_inside: Vec<bool>,
}

impl Shared {
    /// `in_place` are the functions that run right where they are written, because they are given to "pcall".
    pub fn new(ast: &Ast, acts: &Acts, in_place: &[bool]) -> Self {
        let count = ast.parents.len();
        let mut uses: Vec<Uses> = vec![Uses::new(); count];
        let is_candidate = |local: &Local| local.captured && !local.is_exported;
        for (id, local) in ast.locals.iter().enumerate().filter(|(_, local)| is_candidate(local)) {
            for place in local.reads.iter().filter(|place| !place.in_type && place.function != local.home) {
                uses[place.function].entry(id as u32).or_insert(false);
            }
            for place in local.writes.iter().filter(|place| place.function != local.home) {
                uses[place.function].insert(id as u32, true);
            }
        }
        if uses.iter().all(Uses::is_empty) {
            return Self::default();
        }
        // Who calls whom.
        let mut callers: Vec<Vec<FunctionId>> = vec![Vec::new(); count];
        for (caller, all) in acts.of.iter().enumerate() {
            for (_, act) in all {
                match act {
                    Act::Call(calling) => {
                        acts.callees(calling.call).iter().for_each(|callee| callers[*callee].push(caller));
                    }
                    Act::Protect(callee, _) if in_place[*callee] => callers[*callee].push(caller),
                    _ => {}
                }
            }
        }
        for all in &mut callers {
            all.sort_unstable();
            all.dedup();
        }
        let mut is_bad = vec![false; ast.locals.len()];
        // What comes from the calls. It only grows, so this ends.
        let mut from_calls: Vec<Uses> = vec![Uses::new(); count];
        let mut news: Vec<FunctionId> = (0..count).collect();
        while let Some(callee) = news.pop() {
            let all = uses[callee].clone();
            for caller in &callers[callee] {
                let mut is_new = false;
                for (id, changes) in all.iter().filter(|(id, _)| ast.locals[**id as usize].home != *caller) {
                    if from_calls[*caller].len() >= MOST && !from_calls[*caller].contains_key(id) {
                        is_bad[*id as usize] = true;
                        continue;
                    }
                    for all in [&mut from_calls[*caller], &mut uses[*caller]] {
                        let before = all.insert(*id, *changes || all.get(id) == Some(&true));
                        is_new |= before != all.get(id).copied();
                    }
                }
                if is_new {
                    news.push(*caller);
                }
            }
        }
        for function in 0..count {
            // Others can call it at any time, also while it waits or somebody else does.
            if !acts.direct[function] && !in_place[function] {
                from_calls[function].keys().for_each(|id| is_bad[*id as usize] = true);
                let changes = uses[function].iter().filter(|(_, changes)| **changes);
                changes.for_each(|(id, _)| is_bad[*id as usize] = true);
            }
        }
        // When a function calls itself, each run has its own variables. A function that was handed on from one run to
        // the next still uses those of the first one.
        let is_param = |id: &LocalId| ast.locals[*id].kind == LocalKind::Parameter;
        let mut is_round: Vec<Option<bool>> = vec![None; count];
        for function in (0..ast.locals.len()).filter(is_param).flat_map(|id| &acts.handed[id]) {
            for id in uses[*function].keys() {
                let home = ast.locals[*id as usize].home;
                is_bad[*id as usize] |= *is_round[home].get_or_insert_with(|| calls_itself(home, &callers));
            }
        }
        // It could be a function from the round before of a loop, which has another variable.
        for (id, callee) in acts.callee.iter().enumerate() {
            if let (Some(callee), true) = (callee, ast.locals[id].assigned()) {
                uses[*callee].keys().for_each(|id| is_bad[*id as usize] = true);
            }
        }
        let mut is_changed_inside = vec![false; ast.locals.len()];
        let mut of = Vec::with_capacity(count);
        for (function, uses) in uses.into_iter().enumerate() {
            let is_known = acts.direct[function] || in_place[function];
            let good = uses.into_iter().filter(|(id, _)| is_known && !is_bad[*id as usize]);
            let good: Vec<(u32, bool)> = good.collect();
            good.iter().filter(|(_, changes)| *changes).for_each(|(id, _)| is_changed_inside[*id as usize] = true);
            of.push(good);
        }
        Self { of, is_changed_inside }
    }

    /// The variables that go into this function and come back out, and whether each of them can change there.
    pub fn of(&self, function: FunctionId) -> &[(u32, bool)] {
        self.of.get(function).map_or(&[], Vec::as_slice)
    }

    pub fn is_changed_inside(&self, variable: u32) -> bool {
        self.is_changed_inside.get(variable as usize).is_some_and(|is| *is)
    }

    /// Whether this function always knows what the variable is, and hears about each change.
    pub fn is_tracked(&self, ast: &Ast, variable: u32, function: FunctionId) -> bool {
        let local = &ast.locals[variable as usize];
        if local.home == function {
            return self.is_changed_inside(variable) || local.writes.iter().all(|place| place.function == function);
        }
        self.of(function).binary_search_by_key(&variable, |(id, _)| *id).is_ok()
    }

    /// Whether a call of this function can change the variable.
    pub fn can_change(&self, function: FunctionId, variable: u32) -> bool {
        self.of(function).iter().any(|(id, changes)| *id == variable && *changes)
    }
}

/// Whether a call of this function can lead to another one before it is over.
fn calls_itself(function: FunctionId, callers: &[Vec<FunctionId>]) -> bool {
    let mut is_seen = vec![false; callers.len()];
    let mut next = vec![function];
    while let Some(one) = next.pop() {
        for caller in &callers[one] {
            if *caller == function {
                return true;
            }
            if !std::mem::replace(&mut is_seen[*caller], true) {
                next.push(*caller);
            }
        }
    }
    false
}
