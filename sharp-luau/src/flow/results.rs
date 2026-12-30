//! What a function returns, and which of its results belong together.
//!
//! After `local ok, data = load(id)`, a yes to `ok` can say what `data` is. So the results of a few "return" are kept
//! apart as [`Case`]s, and a [`Link`] remembers which variables got them. A condition about one of these variables
//! leaves out the cases that don't fit, and the others can only have what is in the cases that are left.

use std::collections::BTreeSet;
use std::rc::Rc;

use super::{State, RESULTS};
use crate::possible::*;

/// More cases than this are put together, those with a yes as the first result apart from those with a no.
const CASES: usize = 6;

/// The first results of one or more "return".
pub(crate) type Case = [Value; RESULTS];

/// What a function returns: the first results, and all the others.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Returns {
    pub first: Case,
    pub rest: Value,
    /// Every run gives one of these. Nothing in it means that nobody knows what belongs together.
    pub cases: Rc<[Case]>,
    /// What else is different afterwards. Nothing if it never came back so far.
    pub leaves: Option<Leaves>,
    /// If the first result is a table, it is always the one that this parameter got: `return self`.
    pub same: Option<u32>,
}

/// What a function does to the variables and tables that somebody else has too.
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct Leaves {
    /// What each variable is that goes in and out, in the order of [`super::shared::Shared::of`]. Without one, it can be
    /// anything.
    pub variables: Vec<Value>,
    /// What is in the table that each parameter got. Nothing if others have it now.
    pub tables: Vec<Option<Changed>>,
}

/// What is in a table afterwards, and what of it is different.
pub(crate) type Changed = (Rc<Shape>, Touched);

/// The fields of a table that get another value.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Touched {
    Some(BTreeSet<Key>),
    All,
}

impl Default for Touched {
    fn default() -> Self {
        Self::Some(BTreeSet::new())
    }
}

impl Touched {
    pub fn add(&mut self, key: Option<&Key>) {
        match (&mut *self, key) {
            (Self::Some(keys), Some(key)) if keys.len() < FIELDS => _ = keys.insert(key.clone()),
            _ => *self = Self::All,
        }
    }
    pub fn join(&mut self, other: &Self) {
        match other {
            Self::Some(keys) => keys.iter().for_each(|key| self.add(Some(key))),
            Self::All => *self = Self::All,
        }
    }
}

impl Leaves {
    /// Whoever called has the table of this parameter in a way that nobody follows.
    pub fn lose(&mut self, param: Option<u32>) {
        if let Some(table) = param.and_then(|param| self.tables.get_mut(param as usize)) {
            *table = None;
        }
    }

    pub fn with(&self, other: &Self, wide: bool) -> Self {
        let mut lost = Vec::new();
        let table = |(one, other): (&Option<Changed>, &Option<Changed>)| {
            let ((shape, touched), (next, more)) = (one.as_ref()?, other.as_ref()?);
            let mut touched = touched.clone();
            touched.join(more);
            let shape = if shape == next {
                shape.clone()
            } else if wide {
                shape.widen(next, &mut lost).into()
            } else {
                shape.join(next, &mut lost).into()
            };
            Some((shape, touched))
        };
        Self {
            tables: self.tables.iter().zip(&other.tables).map(table).collect(),
            variables: self.variables.iter().zip(&other.variables).map(|(a, b)| both(a, b, wide)).collect(),
        }
    }
}

impl Returns {
    pub fn all(value: Value) -> Self {
        let leaves = (!value.is_none()).then(Leaves::default);
        Self { first: std::array::from_fn(|_| value.clone()), rest: value, cases: [].into(), leaves, same: None }
    }
    /// One "return" with these results.
    pub fn one(first: Case, rest: Value) -> Self {
        // Whoever should give one of the values never did so far. Then this one doesn't happen yet.
        let cases = if first.iter().any(Value::is_none) { [].into() } else { [first.clone()].into() };
        Self { first, rest, cases, leaves: None, same: None }
    }
    /// From here on, somebody gave them.
    pub fn given(self) -> Self {
        let given = |case: Case| case.map(Value::given);
        let cases = self.cases.iter().cloned().map(given).collect();
        Self { first: given(self.first), rest: self.rest.given(), cases, leaves: None, same: self.same }
    }
    pub fn get(&self, number: usize) -> &Value {
        self.first.get(number).unwrap_or(&self.rest)
    }
    pub fn is_none(&self) -> bool {
        self.first[0].is_none()
    }

    pub fn with(&self, other: &Self, wide: bool) -> Self {
        let both = |a: &Value, b: &Value| both(a, b, wide);
        let same = self.same_with(other);
        let mut leaves = match (&self.leaves, &other.leaves) {
            (Some(one), Some(other)) => Some(one.with(other, wide)),
            (one, other) => one.clone().or_else(|| other.clone()),
        };
        for one in [self.same, other.same].into_iter().filter(|one| *one != same) {
            leaves.iter_mut().for_each(|leaves| leaves.lose(one));
        }
        Self {
            first: std::array::from_fn(|at| both(&self.first[at], &other.first[at])),
            rest: both(&self.rest, &other.rest),
            cases: self.cases_with(other, wide),
            leaves,
            same,
        }
    }

    /// See [`Self::same`]. Where no table comes out, there is no other one.
    fn same_with(&self, other: &Self) -> Option<u32> {
        match (self.first[0].can(TABLE), other.first[0].can(TABLE)) {
            (false, _) => other.same,
            (_, false) => self.same,
            _ => self.same.filter(|_| self.same == other.same),
        }
    }

    fn cases_with(&self, other: &Self, wide: bool) -> Rc<[Case]> {
        // One of them never returned so far.
        match (self.is_none(), other.is_none()) {
            (true, _) => return other.cases.clone(),
            (_, true) => return self.cases.clone(),
            _ if self.cases.is_empty() || other.cases.is_empty() => return [].into(),
            _ => {}
        }
        let new = |case: &&Case| !self.cases.contains(case);
        let mut all: Vec<Case> = self.cases.to_vec();
        all.extend(other.cases.iter().filter(new).cloned());
        if all.len() == self.cases.len() {
            return self.cases.clone();
        }
        if all.len() > CASES || wide {
            let mut few: Vec<Case> = Vec::new();
            for case in all {
                match few.iter_mut().find(|other| other[0].holds() == case[0].holds()) {
                    Some(other) => *other = std::array::from_fn(|at| both(&other[at], &case[at], wide)),
                    None => few.push(case),
                }
            }
            all = few;
        }
        all.into()
    }

    /// The same with something in front of the results, as "pcall" gives it.
    pub fn after(&self, first: &Value) -> Self {
        let shift =
            |case: &Case| std::array::from_fn(|at| if at == 0 { first.clone() } else { outside(case[at - 1].clone()) });
        let first = shift(&self.first);
        // If nobody knows what belongs together, it is one case with everything.
        let cases = if self.cases.is_empty() { [first.clone()].into() } else { self.cases.iter().map(shift).collect() };
        Self { first, rest: Value::ALL, cases, leaves: None, same: None }
    }

    /// Only the cases whose first result counts as true, as "assert" lets them through.
    pub fn that_hold(&self) -> Self {
        let first = |case: &Case| {
            let mut case = case.clone();
            case[0] = case[0].clone().only(!NO);
            case
        };
        let cases: Vec<Case> = self.cases.iter().map(first).filter(|case| !case[0].is_none()).collect();
        let mut all = first(&self.first);
        if !cases.is_empty() {
            for (at, value) in all.iter_mut().enumerate().skip(1) {
                *value = may_be(&cases, u8::MAX, at);
            }
        }
        Self { first: all, rest: self.rest.clone(), cases: cases.into(), leaves: None, same: self.same }
    }
}

pub(super) fn both(a: &Value, b: &Value, wide: bool) -> Value {
    let mut lost = Vec::new();
    match a.kinds {
        0 => b.clone(),
        _ if wide => a.widen(b, &mut lost),
        _ => a.join(b, &mut lost),
    }
}

/// All that one of the results can be, in the cases that are left.
fn may_be(cases: &[Case], left: u8, number: usize) -> Value {
    let those = cases.iter().enumerate().filter(|(at, _)| left & 1 << at != 0);
    those.fold(Value::NONE, |all, (_, case)| both(&all, &outside(case[number].clone()), false))
}

/// Variables that got the results of the same call.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Link {
    cases: Rc<[Case]>,
    /// One bit for each case that is still possible.
    left: u8,
    /// Each variable, with the number of its result.
    variables: Vec<(u32, u8)>,
}

impl Link {
    pub fn new(returns: &Returns, variables: Vec<(u32, u8)>) -> Option<Self> {
        let count = returns.cases.len();
        let left = (1u8 << count.min(7)) - 1;
        (count > 1 && variables.len() > 1).then(|| Self { cases: returns.cases.clone(), left, variables })
    }

    /// What is known after either of two paths. Nothing if one of them doesn't know it.
    fn join(&self, others: &[Self]) -> Option<Self> {
        let is_it = |other: &&Self| {
            other.variables == self.variables && (Rc::ptr_eq(&other.cases, &self.cases) || other.cases == self.cases)
        };
        others.iter().find(is_it).map(|other| Self { left: self.left | other.left, ..self.clone() })
    }

    /// One of the variables can only be this from here on. Tells what the others can be.
    fn learn(&mut self, variable: u32, value: &Value) -> Vec<(u32, Value)> {
        let Some((_, number)) = self.variables.iter().find(|(id, _)| *id == variable) else { return Vec::new() };
        let value = value.clone().given();
        let fits = |case: &Case| !case[*number as usize].clone().given().meet(&value).is_none();
        let kept = self.cases.iter().enumerate().filter(|(at, case)| self.left & 1 << at != 0 && fits(case));
        let left = kept.fold(0, |left, (at, _)| left | 1 << at);
        // None of them at all: somebody was wrong about something, so better to claim nothing.
        if left == 0 || left == self.left {
            return Vec::new();
        }
        self.left = left;
        let others = self.variables.iter().filter(|(id, _)| *id != variable);
        others.map(|(id, number)| (*id, may_be(&self.cases, left, *number as usize))).collect()
    }
}

pub(super) fn join_links(one: &[Link], other: &[Link]) -> Vec<Link> {
    one.iter().filter_map(|link| link.join(other)).collect()
}

/// This variable gets another value, which has nothing to do with the results from before.
pub(super) fn unlink(state: &mut State, variable: u32) {
    if state.links.iter().any(|link| link.variables.iter().any(|(id, _)| *id == variable)) {
        let links = &mut Rc::make_mut(state).links;
        links.iter_mut().for_each(|link| link.variables.retain(|(id, _)| *id != variable));
        links.retain(|link| link.variables.len() > 1);
    }
}

/// Tells what follows for the other variables, now that this one can only be `value`.
pub(super) fn follow_links(state: &mut State, variable: u32, value: &Value) -> Vec<(u32, Value)> {
    if state.links.is_empty() {
        return Vec::new();
    }
    let links = &mut Rc::make_mut(state).links;
    links.iter_mut().flat_map(|link| link.learn(variable, value)).collect()
}
