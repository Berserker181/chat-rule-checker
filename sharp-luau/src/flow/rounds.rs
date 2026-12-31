//! Goes through a short loop round by round, if it is certain which rounds there are. Then what comes after it knows
//! exactly what the loop did: how long a list is that it filled, or that a search found nothing.
//!
//! Every other loop is looked at until nothing changes any more, which only tells what holds in all rounds together.

use super::*;
use crate::paths::Loop;

/// Longer loops aren't looked at round by round.
const LONGEST: usize = 64;
/// The same for loops that end by a condition. It isn't known before how often these go around.
const LONGEST_OPEN: usize = 32;
/// How many spots may be looked at for this, each time that a function is gone through.
const EFFORT: usize = 600;
/// The same for a whole script.
pub(super) const ALL_ROUNDS: usize = 40_000;
/// A spot counts once more for each time that this many variables and tables are known there.
const HEAVY: usize = 32;

/// A spot that a loop begins with.
#[derive(Default)]
pub(super) struct Head {
    pub before: State,
    /// Somebody tried to look at it round by round, and that didn't work.
    pub is_open: bool,
    pub is_done: bool,
}

/// What is known at the end of each spot of a function, as far as somebody went through it.
#[derive(Default)]
pub(super) struct Ends {
    pub at: Vec<Option<State>>,
    /// What is known after each way that leads out of a loop which was looked at round by round. That is more than
    /// what follows from the end of its last spot, which has all rounds in it.
    pub exits: HashMap<usize, Option<State>>,
}

/// The numbers of the tables that earlier rounds made at the same places. For each of them, the place is there too.
#[derive(Default)]
pub(super) struct Copies {
    numbers: HashMap<(u32, usize), u32>,
    places: Vec<u32>,
}

impl Copies {
    pub fn number(&mut self, site: u32, count: usize, place: u32) -> u32 {
        let next = self.places.len() as u32;
        let copy = *self.numbers.entry((site, count)).or_insert(next);
        if copy == next {
            self.places.push(place);
        }
        copy | COPY
    }
}

/// All these have both of these, which no other number has.
const COPY: u32 = CALLED | GIVEN;

/// The rounds of a loop.
enum Rounds {
    /// What the variables of the loop have in each of them.
    Known { all: Vec<Vec<(usize, Value)>>, is_ordered: bool, list: Option<(u32, Rc<Shape>)> },
    /// It goes around as long as a condition says so.
    Open,
    /// The list is empty.
    Nothing,
}

/// What one round did.
struct Round {
    ends: Vec<Option<State>>,
    exits: Vec<(usize, Option<State>)>,
    again: Option<State>,
}

fn either(one: Option<State>, other: Option<State>) -> Option<State> {
    match (one, other) {
        (Some(one), Some(other)) => Some(join(&one, &other, false)),
        (one, other) => one.or(other),
    }
}

/// How much is left of [`EFFORT`].
pub(super) struct Effort(usize);

impl Default for Effort {
    fn default() -> Self {
        Self(EFFORT)
    }
}

impl Walk<'_, '_> {
    /// What is known after a way, if a run can go it. The number is the one in [`Paths::ways`].
    pub(super) fn after(&self, number: usize, ends: &Ends, first: u32, function: FunctionId) -> Option<State> {
        if let Some(exit) = ends.exits.get(&number) {
            return exit.clone();
        }
        let way = &self.paths.ways[number];
        self.answer(ends.at[(way.from - first) as usize].as_ref()?, way.when(), function)
    }

    /// Looks at a loop round by round, if nobody does that already with one around it.
    pub(super) fn try_unroll(
        &self,
        number: u32,
        one: &Loop,
        mut entry: State,
        ends: &mut Ends,
        effort: &mut Effort,
    ) -> bool {
        let is_old = |site: u32| {
            let place = (site & COPY == COPY).then(|| self.copies.borrow().places[(site & !COPY) as usize]);
            place.is_some_and(|place| (one.start..one.end).contains(&place))
        };
        let old: Vec<u32> = entry.tables.iter().map(|(site, _)| *site).filter(|site| is_old(*site)).collect();
        leak(&mut entry, &mut { old });
        self.is_in_round.set(true);
        let is_done = self.unroll(number, one, &entry, ends, effort);
        self.is_in_round.set(false);
        self.rounds.borrow_mut().clear();
        is_done
    }

    /// There will be a new table at this place. If somebody still has the one from the round before, that one gets
    /// another number, or nobody knows anything about it any more.
    pub(super) fn make_room(&self, site: u32, place: u32, state: &mut State) {
        if state.table(site).is_none() {
            return;
        }
        let state = Rc::make_mut(state);
        if !state.leads_to(site) {
            state.tables.remove(site);
            return;
        }
        if self.is_in_round.get() {
            for count in 0..LONGEST {
                let copy = self.copies.borrow_mut().number(site, count, place);
                if state.table(copy).is_none() {
                    return state.rename(site, copy);
                }
            }
        }
        state.leak(vec![site]);
    }

    /// Goes through a loop round by round. Writes down in `ends` what comes out, or gives false if that can't be done.
    fn unroll(&self, number: u32, one: &Loop, entry: &State, ends: &mut Ends, effort: &mut Effort) -> bool {
        let route = &self.paths.functions[number as usize];
        let Some(rounds) = self.rounds_of(one, entry).filter(|rounds| !matches!(rounds, Rounds::Nothing)) else {
            return false;
        };
        let mut head = entry.clone();
        self.forget_inner(one, &mut head);
        let entry = head.clone();
        let size = (one.last - one.first) as usize;
        let mut all: Vec<Option<State>> = vec![None; size];
        let mut exits: HashMap<usize, Option<State>> = self.paths.ways_out(one).map(|way| (way, None)).collect();
        // The way that a loop with a certain number of rounds takes at last.
        let goes_on = |way: &usize| {
            let way = &self.paths.ways[*way];
            way.from == one.first && way.to == one.last && way.when().is_none()
        };
        let last = exits.keys().copied().find(goes_on);
        let mut add = |round: Round, all: &mut Vec<Option<State>>| {
            for (end, more) in all.iter_mut().zip(round.ends) {
                *end = either(end.take(), more);
            }
            for (way, more) in round.exits {
                let exit = exits.entry(way).or_default();
                *exit = either(exit.take(), more);
            }
            round.again
        };
        let mut is_finished = true;
        match &rounds {
            Rounds::Known { all: values, is_ordered, list } => {
                // A round that changes the list can change what comes next.
                let is_same_list = |state: &State| {
                    list.as_ref().is_none_or(|(site, shape)| {
                        state.table(*site).is_some_and(|now| Rc::ptr_eq(now, shape) || now == shape)
                    })
                };
                for values in values {
                    let Some(round) = self.round(number, one, &head, values, last, effort) else { return false };
                    let again = add(round, &mut all);
                    if again.as_ref().is_some_and(|again| !is_same_list(again)) {
                        return false;
                    }
                    if *is_ordered {
                        let Some(again) = again else {
                            is_finished = false;
                            break;
                        };
                        head = again;
                    } else {
                        // Nobody knows which one comes first. That doesn't matter if no round changes anything,
                        // except that a condition can tell more about what was there before.
                        match again {
                            Some(again) if !is_same(&join(&again, &entry, false), &entry) => return false,
                            Some(_) => {}
                            None => is_finished = false,
                        }
                    }
                }
                if values.is_empty() {
                    // The code in it is still looked at, because somebody meant it to run. By then, there will be
                    // something else in the tables.
                    let mut other = head.clone();
                    let sites: Vec<u32> = other.tables.iter().map(|(site, _)| *site).collect();
                    leak(&mut other, &mut { sites });
                    let Some(round) = self.round(number, one, &other, &[], last, effort) else { return false };
                    for (end, more) in all.iter_mut().zip(round.ends) {
                        *end = more;
                    }
                }
                if is_finished {
                    all[0] = either(all[0].take(), Some(head.clone()));
                    let Some(last) = last else { return false };
                    add(Round { ends: Vec::new(), exits: vec![(last, Some(head))], again: None }, &mut all);
                }
            }
            Rounds::Nothing => return false,
            Rounds::Open => {
                for count in 0.. {
                    if count == LONGEST_OPEN {
                        return false;
                    }
                    let Some(round) = self.round(number, one, &head, &[], None, effort) else { return false };
                    let can_leave = round.exits.iter().any(|(_, exit)| exit.is_some());
                    let Some(again) = add(round, &mut all) else { break };
                    if can_leave || again == head {
                        return false;
                    }
                    head = again;
                }
            }
        }
        let since = (one.first - route.first) as usize;
        for (end, more) in ends.at[since..since + size].iter_mut().zip(all) {
            *end = more;
        }
        ends.exits.extend(exits);
        true
    }

    /// Goes through the spots of a loop once. `values` is what its variables have in this round. The way `last` isn't
    /// taken here.
    fn round(
        &self,
        number: u32,
        one: &Loop,
        head: &State,
        values: &[(usize, Value)],
        last: Option<usize>,
        effort: &mut Effort,
    ) -> Option<Round> {
        let route = &self.paths.functions[number as usize];
        let id = route.id as usize;
        let mut ends = Ends { at: vec![None; (route.last - route.first) as usize], exits: HashMap::default() };
        let at = |spot: u32| (spot - route.first) as usize;
        let ways = self.paths.ways_of(number);
        let base = self.paths.first_way_of(number);
        self.rounds.borrow_mut().extend(values.iter().cloned());
        let mut spot = one.first;
        while spot < one.last {
            let cost = 1 + (head.variables.len() + head.tables.len()) / HEAVY;
            effort.0 = effort.0.checked_sub(cost)?;
            self.effort.set(self.effort.get().checked_sub(cost)?);
            let mut state = if spot == one.first {
                Some(head.clone())
            } else {
                let first = ways.partition_point(|way| way.to < spot);
                let leading = ways[first..].iter().enumerate().take_while(|(_, way)| way.to == spot);
                let leading = leading.filter(|(_, way)| !way.is_back() && !way.is_past());
                leading.fold(None, |state, (more, _)| {
                    either(state, self.after(base + first + more, &ends, route.first, id))
                })
            };
            let inner = self.paths.loop_from(spot, number).filter(|_| spot != one.first);
            if let (Some(state), Some(inner)) = (&state, inner) {
                if !self.unroll(number, inner, state, &mut ends, effort) {
                    return None;
                }
                spot = inner.last;
                continue;
            }
            if let Some(state) = &mut state {
                self.go(number, spot, state, &mut None);
            }
            ends.at[at(spot)] = state;
            spot += 1;
        }
        let mut exits = Vec::new();
        for way in self.paths.ways_out(one).filter(|way| Some(*way) != last) {
            exits.push((way, self.after(way, &ends, route.first, id)));
        }
        let first = ways.partition_point(|way| way.to < one.first);
        let again = ways[first..].iter().enumerate().take_while(|(_, way)| way.to == one.first);
        let again = again.filter(|(_, way)| way.is_back() && way.from < one.last);
        let mut again =
            again.fold(None, |state, (more, _)| either(state, self.after(base + first + more, &ends, route.first, id)));
        if let Some(again) = &mut again {
            self.forget_inner(one, again);
        }
        exits.extend(ends.exits.into_iter().filter(|(way, _)| {
            // Those that also lead out of this loop are in the list already.
            let way = &self.paths.ways[*way];
            (one.first..one.last).contains(&way.to)
        }));
        let ends = ends.at.drain(at(one.first)..at(one.last)).collect();
        Some(Round { ends, exits, again })
    }

    /// The variables of a round are gone after it.
    fn forget_inner(&self, one: &Loop, state: &mut State) {
        let is_inner = |id: u32| (one.start..one.end).contains(&self.ast.locals[id as usize].span.start);
        let gone: Vec<u32> = state.variables.iter().map(|(id, _)| *id).filter(|id| is_inner(*id)).collect();
        if !gone.is_empty() {
            for id in &gone {
                unlink(state, *id);
            }
            let state = Rc::make_mut(state);
            for id in gone {
                state.variables.remove(id);
            }
        }
    }

    /// Whether no run comes into this loop, because there is nothing in its list so far. Whoever writes a loop for it still
    /// means something, so what comes after it doesn't build on that.
    pub(super) fn is_idle(&self, one: &Loop, entry: &State) -> bool {
        matches!(self.rounds_of(one, entry), Some(Rounds::Nothing))
    }

    /// Which rounds a loop has when it begins like this, or nothing if that isn't certain.
    fn rounds_of(&self, one: &Loop, state: &State) -> Option<Rounds> {
        if state.is_waiting {
            return None;
        }
        let at = self.paths.spots[one.first as usize].at;
        let changes = &self.paths.changes;
        let first = changes.partition_point(|change| change.end < at);
        let of_loop = changes[first..].iter().enumerate().take_while(|(_, change)| change.end == at);
        let of_loop = of_loop.filter(|(_, change)| change.start == one.start && change.function == one.function);
        let of_loop: Vec<usize> = of_loop.map(|(more, _)| first + more).collect();
        let Some(number) = of_loop.first() else { return Some(Rounds::Open) };
        if of_loop.iter().any(|number| self.borrowed[changes[*number].variable as usize]) {
            // What another script says can be something else tomorrow.
            return None;
        }
        match self.code.given[*number] {
            Given::Counted(from, to, step) => {
                let number_of = |expr: &Expr| self.value(expr, state, &mut Vec::new()).single_number();
                let (from, to) = (number_of(from)?, number_of(to)?);
                let step = step.map_or(Some(1.0), number_of)?;
                if from.fract() != 0.0 || step.fract() != 0.0 || step == 0.0 || !to.is_finite() {
                    return None;
                }
                let count = (((to - from) / step).floor() + 1.0).max(0.0);
                if count > LONGEST as f64 {
                    return None;
                }
                let value = |round: u32| vec![(*number, Value::number(from + f64::from(round) * step))];
                Some(Rounds::Known { all: (0..count as u32).map(value).collect(), is_ordered: true, list: None })
            }
            Given::Looped(Some(list), _) => self.items_of(list, &of_loop, state),
            _ => None,
        }
    }

    /// What a loop through a table gives.
    fn items_of(&self, list: &Expr, changes: &[usize], state: &State) -> Option<Rounds> {
        let (list, is_list) = match &list.kind {
            ExprKind::Call(call) => match &call.args[..] {
                [table] if call.method.is_none() && self.is_builtin(&call.func, "ipairs") => (table, true),
                [table] if call.method.is_none() && self.is_builtin(&call.func, "pairs") => (table, false),
                _ => return None,
            },
            _ => (list, false),
        };
        let mut lost = Vec::new();
        let value = self.value(list, state, &mut lost);
        let shape: Rc<Shape> = match (&list.ungrouped().kind, &value.what) {
            (ExprKind::Table(items), _) => self.shape_of(items, &mut state.clone(), &mut lost).into(),
            _ if !value.is(TABLE) => return None,
            (_, What::Site(site)) => state.table(*site)?.clone(),
            (_, What::Fixed(shape)) => shape.clone(),
            _ => return None,
        };
        if !shape.is_whole() {
            return None;
        }
        let mut items: Vec<(Value, Value)> = Vec::new();
        for (key, value) in &shape.fields {
            if value.is(NILS) {
                continue;
            }
            if value.can(NILS) {
                return None;
            }
            match key {
                Key::Number(bits) => items.push((Value::number(f64::from_bits(*bits)), value.clone())),
                Key::Text(_) if is_list => {}
                Key::Text(name) => items.push((Value::text(name.clone()), value.clone())),
            }
        }
        let length = shape.length();
        if items.is_empty() && shape.class.is_none() {
            return Some(Rounds::Nothing);
        } else if is_list && length != Some(items.len()) || items.is_empty() || items.len() > LONGEST {
            return None;
        }
        let is_ordered = length == Some(items.len());
        let (is_written, is_fixed) =
            (matches!(list.ungrouped().kind, ExprKind::Table(_)), matches!(value.what, What::Fixed(_)));
        let all = items.into_iter().map(|(key, value)| {
            // A table that is written down in the loop itself has no place where somebody could follow it.
            let value =
                if is_written || is_fixed && matches!(value.what, What::Site(_)) { outside(value) } else { value };
            let values = [key, value].into_iter();
            changes.iter().copied().zip(values).collect()
        });
        let list = value.site().map(|site| (site, shape.clone()));
        Some(Rounds::Known { all: all.collect(), is_ordered, list })
    }
}

/// Whether a round changed nothing that anybody can still see.
fn is_same(after: &State, before: &State) -> bool {
    after.variables == before.variables
        && after.gone == before.gone
        && after.is_waiting == before.is_waiting
        && after.is_doubtful == before.is_doubtful
        && after.judged == before.judged
        && before
            .tables
            .iter()
            .all(|(site, Kept(shape))| after.table(*site).is_some_and(|now| Rc::ptr_eq(now, shape) || now == shape))
}
