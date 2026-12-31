//! What a local variable can be at each place, and so which places a run can really come to.
//!
//! This goes along the paths ([`crate::paths`]) with what each condition tells ([`crate::told`]), and what the script
//! does with its tables ([`crate::acts`]). Nothing runs: a [`Value`] is everything that something can be, and a variable
//! that somebody else can change is anything.
//!
//! The functions of a script take turns until nothing changes any more: what one returns, others work with. Whatever
//! takes too many rounds is anything from then on, so this always comes to an end.

use crate::quick::{Map as HashMap, Set as HashSet};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Arc;

use crate::acts::{is_own_call, Act, Acts, Calling, Edit, Put};
use crate::ast::*;
use crate::budget::{self, Steps};
use crate::calc::Calc;
use crate::diag::Span;
use crate::effects::{self, Doing, Effects};
use crate::gives::{Class, Field, Gift, Imports, Name, Results};
use crate::lint::roblox::api;
use crate::paths::{Change, Code, Given, Paths};
use crate::possible::*;
use crate::room::{
    allowed, Ask, Counts, Evaluation, Failure, Foreign, Functions, Input, Mode, Operator, Outcome, Piece, Room, Same,
    Work,
};
use crate::told::{tells, Fact};

mod results;
mod rounds;
mod shared;
mod sorted;

pub(crate) use results::Returns;
use results::{both, follow_links, join_links, unlink, Case, Leaves, Link, Touched};
use rounds::{Copies, Effort, Ends, Head, ALL_ROUNDS};
use shared::Shared;
use sorted::Sorted;

/// What is known at one place.
#[derive(Clone, Debug, Default, PartialEq)]
struct Known {
    /// The variables that can't be anything, in the order of their numbers.
    variables: Sorted<Value, 4>,
    /// The last table that was made at each place, if everybody who has it is known. Every other table that comes from
    /// the same place is [`What::Open`].
    tables: Sorted<Kept, 9>,
    /// Which variables got their values together.
    links: Vec<Link>,
    /// One bit for each parameter whose table others may have by now.
    gone: u32,
    /// A run only comes here after a function that never came back so far. So nothing here counts yet.
    is_waiting: bool,
    /// A run only comes here if a module gives something else than it does now. Then what modules give doesn't count.
    is_doubtful: bool,
    /// The variables that a function nobody knows has looked at, with the number of the test and the answer that led
    /// here. If it only says yes to something else, a run never comes here, so they can be anything.
    judged: Vec<(u32, u32, bool)>,
}

type State = Rc<Known>;

/// A table that is quick to compare, because most of the time it is the very same one.
#[derive(Clone, Debug)]
struct Kept(Rc<Shape>);

impl PartialEq for Kept {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0) || self.0 == other.0
    }
}

impl Known {
    fn get(&self, variable: u32) -> Option<&Value> {
        self.variables.get(variable)
    }
    fn is_judged(&self, variable: u32) -> bool {
        self.judged.iter().any(|(judged, ..)| *judged == variable)
    }
    fn table(&self, site: u32) -> Option<&Rc<Shape>> {
        self.tables.get(site).map(|kept| &kept.0)
    }
    fn put(&mut self, site: u32, shape: Rc<Shape>) {
        self.tables.put(site, Kept(shape));
    }
    /// From here on, nobody knows what is in these tables, nor in those that they lead to.
    fn leak(&mut self, mut sites: Vec<u32>) {
        let mut gone = HashSet::default();
        while let Some(site) = sites.pop() {
            if let Some(param) = param_of(site) {
                self.gone |= 1 << param;
            }
            let Some(Kept(shape)) = self.tables.remove(site) else { continue };
            sites.extend(shape.values().filter_map(Value::site));
            gone.insert(site);
        }
        if !gone.is_empty() {
            self.forget(&gone);
        }
    }
    fn leads_to(&self, site: u32) -> bool {
        let is_it = |value: &Value| value.site() == Some(site);
        self.variables.iter().any(|(_, value)| is_it(value)) || self.is_in_table(site)
    }
    fn is_in_table(&self, site: u32) -> bool {
        let is_it = |value: &Value| value.site() == Some(site);
        self.tables.iter().any(|(_, Kept(shape))| shape.values().any(is_it))
    }
    /// Whether it is in a table, but not twice.
    fn is_in_one_table(&self, site: u32) -> bool {
        let places = self.tables.iter().flat_map(|(_, Kept(shape))| shape.values());
        places.filter(|value| value.site() == Some(site)).take(2).count() == 1
    }
    /// A table gets another number.
    fn rename(&mut self, site: u32, new: u32) {
        let Some(kept) = self.tables.remove(site) else { return };
        self.tables.put(new, kept);
        let is_it = |value: &Value| value.site() == Some(site);
        let change = |value: &mut Value| {
            if is_it(value) {
                value.what = What::Site(new);
            }
        };
        self.variables.change(is_it, change);
        self.tables.change(
            |Kept(shape)| shape.values().any(is_it),
            |Kept(shape)| {
                let shape = Rc::make_mut(shape);
                shape.fields.iter_mut().for_each(|(_, value)| change(value));
                change(&mut shape.rest);
            },
        );
    }
    /// Whoever has one of these tables has any table now.
    fn forget(&mut self, sites: &HashSet<u32>) {
        let is_it = |value: &Value| value.site().is_some_and(|site| sites.contains(&site));
        let change = |value: &mut Value| {
            if is_it(value) {
                value.what = What::Open;
            }
        };
        self.variables.change(is_it, change);
        self.tables.change(
            |Kept(shape)| shape.fields.iter().any(|(_, value)| is_it(value)) || is_it(&shape.rest),
            |Kept(shape)| {
                let shape = Rc::make_mut(shape);
                shape.fields.iter_mut().for_each(|(_, value)| change(value));
                change(&mut shape.rest);
            },
        );
    }
}

/// What a loop goes through: `list` in "for _, item in pairs(list) do".
fn looped_list(expr: &Expr) -> &Expr {
    match &expr.kind {
        ExprKind::Call(call) if call.method.is_none() && call.args.len() == 1 => &call.args[0],
        _ => expr,
    }
}

/// The tables that these lead to, and they themselves.
fn reach_from(mut next: Vec<u32>, state: &State, sites: &mut HashSet<u32>) {
    while let Some(site) = next.pop() {
        if let (true, Some(shape)) = (sites.insert(site), state.table(site)) {
            next.extend(shape.values().filter_map(Value::site));
        }
    }
}

/// A table as somebody sees it who doesn't know the tables in it.
fn alone(shape: &Rc<Shape>) -> Rc<Shape> {
    if !shape.values().any(|value| value.can(TABLE)) {
        return shape.clone();
    }
    let fields = shape.fields.iter().map(|(key, value)| (key.clone(), outside(value.clone())));
    Shape { fields: fields.collect(), rest: outside(shape.rest.clone()), ..(**shape).clone() }.into()
}

/// A table as a function sees it that never changes what is in the tables in it.
fn frozen(shape: &Rc<Shape>, state: &State, seen: &mut Vec<u32>) -> Rc<Shape> {
    if !shape.values().any(|value| value.can(TABLE)) {
        return shape.clone();
    }
    let mut one = |value: &Value| {
        let inner = value.site().filter(|site| seen.len() < FIELDS && !seen.contains(site));
        match inner.and_then(|site| Some((site, state.table(site)?))) {
            Some((site, inner)) => {
                seen.push(site);
                Value { what: What::Fresh(frozen(inner, state, seen)), ..value.clone() }
            }
            None => outside(value.clone()),
        }
    };
    let fields = shape.fields.iter().map(|(key, value)| (key.clone(), one(value))).collect();
    Shape { fields, rest: outside(shape.rest.clone()), ..(**shape).clone() }.into()
}

/// The same as [`alone`], but a table in it that nothing else in this state leads to comes along, down to this depth.
fn with_inner(shape: &Rc<Shape>, state: &State, depth: usize) -> Rc<Shape> {
    if depth == 0 || !shape.values().any(|value| value.can(TABLE)) {
        return alone(shape);
    }
    let one = |value: &Value| {
        let inner = match &value.what {
            What::Site(site) if param_of(*site).is_none() && state.is_in_one_table(*site) => state.table(*site),
            What::Fresh(shape) => Some(shape),
            _ => None,
        };
        match inner {
            Some(inner) => Value { what: What::Fresh(with_inner(inner, state, depth - 1)), ..value.clone() },
            None => outside(value.clone()),
        }
    };
    let fields = shape.fields.iter().map(|(key, value)| (key.clone(), one(value)));
    Shape { fields: fields.collect(), rest: outside(shape.rest.clone()), ..(**shape).clone() }.into()
}

/// The parameter that got the table of this number from outside.
fn param_of(site: u32) -> Option<u32> {
    (site & (CALLED | GIVEN) == GIVEN).then_some(site & !GIVEN)
}

/// The first result is the table of this parameter, which nobody else has, with this in it now.
fn hand_back(returns: &mut Returns, param: u32, shape: Option<Rc<Shape>>) {
    if returns.same != Some(param) {
        return;
    }
    returns.same = None;
    if let (Some(mut shape), true) = (shape, returns.first[0].can(TABLE)) {
        Rc::make_mut(&mut shape).is_changed();
        returns.first[0].what = What::Fresh(shape);
    }
}

fn set(state: &mut State, variable: u32, value: Value) {
    match (state.get(variable), value.is_any()) {
        (Some(_), true) => _ = Rc::make_mut(state).variables.remove(variable),
        (Some(before), false) if *before == value => {}
        (_, false) => Rc::make_mut(state).variables.put(variable, value),
        (None, true) => {}
    }
}

fn leak(state: &mut State, sites: &mut Vec<u32>) {
    sites.retain(|site| state.table(*site).is_some());
    if !sites.is_empty() {
        Rc::make_mut(state).leak(std::mem::take(sites));
    }
}

/// What is possible after either of two paths. In a loop that doesn't come to an end by itself, it gets `wide`.
fn join(one: &State, other: &State, wide: bool) -> State {
    if Rc::ptr_eq(one, other) || one == other {
        return one.clone();
    }
    match (one.is_waiting, other.is_waiting) {
        (true, false) => return other.clone(),
        (false, true) => return one.clone(),
        _ => {}
    }
    // The way that isn't taken as the switches of the other scripts are now says nothing about what comes after it.
    match (one.is_doubtful, other.is_doubtful) {
        (true, false) => return other.clone(),
        (false, true) => return one.clone(),
        _ => {}
    }
    let mut lost = Vec::new();
    let mut both = Known {
        is_doubtful: one.is_doubtful,
        gone: one.gone | other.gone,
        is_waiting: one.is_waiting,
        ..Known::default()
    };
    both.variables = one.variables.join(&other.variables, |a, b| {
        let (Some(a), Some(b)) = (a, b) else {
            lost.extend(a.or(b).and_then(Value::site));
            return None;
        };
        Some(if wide { a.widen(b, &mut lost) } else { a.join(b, &mut lost) }).filter(|value| !value.is_any())
    });
    // Where a table wasn't made yet, nothing leads to it.
    both.tables = one.tables.join(&other.tables, |a, b| {
        Some(match (a, b) {
            (Some(Kept(a)), Some(Kept(b))) if !Rc::ptr_eq(a, b) => {
                Kept(if wide { a.widen(b, &mut lost) } else { a.join(b, &mut lost) }.into())
            }
            (a, b) => a.or(b)?.clone(),
        })
    });
    both.links = join_links(&one.links, &other.links);
    // After both answers, everything is as it was before.
    both.judged = one.judged.iter().filter(|one| other.judged.contains(one)).copied().collect();
    let mut both = Rc::new(both);
    leak(&mut both, &mut lost);
    both
}

/// With more spots times variables than this, nothing is said either: every spot has a list of the variables.
const MOST: usize = 4_000_000;

/// Nobody writes loops that need more rounds than this. If one does, nothing is said about its function.
const ROUNDS: usize = 20;
/// After this many rounds of a loop, what still grows gets no limit.
const PATIENCE: usize = 3;
/// How often what a function gets or returns can change before it is anything. The limits go before that.
const CHANGES: u8 = 8;
/// How often the functions of a script may be looked at, for each one of them. After that, every function gets and
/// returns anything.
const TURNS: usize = 8;

/// The number of a table that comes out of a call, which stands where a table could begin as well.
const CALLED: u32 = 1 << 31;
/// The number of the result, if a table is a further one of a call. No script is that long.
const SECOND: u32 = 3 << 28;
/// The number of a table that is in the table that comes out of a call, from this bit on. In longer scripts, those
/// aren't followed.
const WITHIN: u32 = 20;
/// Tables in tables that a function gives, further than this.
pub(crate) const INNER: usize = 3;
/// The table that a parameter got, with the number of the parameter.
const GIVEN: u32 = 1 << 30;
/// Tables that further parameters get aren't followed.
const PARAMS: usize = 32;

pub struct Flow {
    /// The paths that are left once the values of the variables are known.
    pub paths: Arc<Paths>,
    /// Whether a run could come to each spot if every condition had both answers.
    reached_by_form: Vec<bool>,
    /// For each place where a variable is read that can't be anything there.
    reads: HashMap<u32, Value>,
    /// Where a variable is read that a function nobody knows has [judged](Known::judged).
    judged: HashSet<u32>,
    /// What fields are, by where they end, if they can't be anything.
    fields: HashMap<u32, Value>,
    /// The variables whose declaration writes down what they are, and which nobody changes.
    fixed: Vec<bool>,
    callee: Rc<[Option<FunctionId>]>,
    /// Calls that always stop with an error, by the interpreter.
    failures: Vec<(Span, Failure)>,
    /// Where calls end whose results the interpreter worked out.
    worked_out: HashSet<u32>,
    /// What the interpreter did for this.
    counts: Counts,
    /// What a module gives, by the places of the expressions.
    gives: HashMap<Span, Value>,
    /// What each variable can be at any time. Only for a module.
    always: Vec<Value>,
    /// The variables that can have something from another script.
    borrowed: Vec<bool>,
    /// The built-in names that the script gives something else.
    replaced: HashSet<Box<str>>,
    /// What a variable is after each of [`Paths::changes`], if it can't be anything.
    changes: Vec<(u32, Value)>,
    /// Which kinds the results of each function have.
    results: Vec<[Kinds; RESULTS]>,
    /// All that they are.
    returns: Vec<Returns>,
    help: Help,
}

/// How the interpreter helps with a script.
#[derive(Clone, Debug, Default)]
struct Help {
    mode: Mode,
    /// What each function does besides giving back a value. Only once it is known, functions can run.
    effects: Option<Rc<[Effects]>>,
    /// What the modules give that the script requires. Nothing if it isn't in a game.
    imports: Option<Rc<Imports>>,
    /// The tables and functions of these, once somebody needs them.
    imported: Rc<RefCell<HashMap<u64, Value>>>,
}

impl Flow {
    pub fn new(ast: &Ast) -> Self {
        Self::with(ast, Calc::default())
    }

    /// The same, but calculating is up to somebody else.
    pub fn with(ast: &Ast, calc: Calc) -> Self {
        Self::helped(ast, calc, Help { mode: budget::mode(), ..Help::default() })
    }

    /// The same for a script of a game.
    pub fn in_game(ast: &Ast, imports: Imports) -> Self {
        let mode = budget::mode();
        let imports = (mode >= Mode::Balanced).then(|| imports.into());
        Self::helped(ast, Calc::default(), Help { mode, imports, ..Help::default() })
    }

    fn helped(ast: &Ast, calc: Calc, help: Help) -> Self {
        budget::between();
        let (paths, code) = Paths::with_code(ast);
        budget::between();
        let mut walk = Walk::new(ast, &paths, code, calc, help);
        budget::between();
        let done = walk.all();
        budget::between();
        if !walk.wants_functions.get() {
            return Self::made(&paths, &walk, done);
        }
        // What the functions do can only be said now, and then some of them can run.
        let first = Self::made(&paths, &walk, done);
        walk.help.effects = Some(first.effects(ast));
        let before = first.counts;
        walk.again();
        budget::between();
        let done = walk.all();
        budget::between();
        let mut last = Self::made(&paths, &walk, done);
        last.counts.add(&before);
        last
    }

    /// What the interpreter did to work all of this out.
    pub fn counts(&self) -> Counts {
        self.counts
    }

    fn effects(&self, ast: &Ast) -> Rc<[Effects]> {
        let doing = Doing::with(ast, self);
        (0..ast.parents.len()).map(|function| doing.function(function)).collect()
    }

    fn made(paths: &Paths, walk: &Walk, done: Vec<Option<Found>>) -> Self {
        let (mut failures, mut worked_out) = (Vec::new(), HashSet::default());
        let mut reached = vec![false; paths.spots.len()];
        let mut open = vec![false; paths.ways.len()];
        let mut changes = Vec::new();
        let (mut reads, mut fields, mut gives) = (HashMap::default(), HashMap::default(), HashMap::default());
        let mut judged = HashSet::default();
        for (function, found) in (0..).zip(done) {
            let Some(found) = found else { continue };
            let first = paths.functions[function as usize].first as usize;
            reached[first..first + found.reached.len()].copy_from_slice(&found.reached);
            for ((way, _), is_open) in paths.numbered_ways(function).zip(found.open) {
                open[way] = is_open;
            }
            reads.extend(found.reads);
            judged.extend(found.judged);
            fields.extend(found.fields);
            gives.extend(found.gives);
            changes.extend(found.changes);
            failures.extend(found.failures);
            worked_out.extend(found.worked_out);
        }
        let mut room = walk.room.borrow_mut();
        let counts = room.take_counts();
        budget::note(&counts);
        // "if x == nil" asks whether there is a value, so it doesn't matter that there is none yet.
        for (at, value) in reads.iter_mut().filter(|(_, value)| value.kinds == UNSET) {
            if paths.tests.iter().any(|test| test.start <= *at && *at < test.end) {
                value.kinds = NIL;
            }
        }
        let reached_by_form = paths.reached.clone();
        let (fixed, callee, help) = (walk.written.clone(), walk.acts.callee.as_slice().into(), walk.help.clone());
        let borrowed = walk.borrowed.clone();
        let replaced = walk.acts.replaced.iter().map(|name| (*name).into()).collect();
        let always = if help.imports.is_some() { walk.fixed.clone() } else { Vec::new() };
        // A function that never comes back gives nothing, and what comes after it stays in the picture.
        let kinds = |value: &Value| if value.is_none() { ANY } else { value.clone().given().kinds };
        let returns = walk.turns.borrow().iter().map(|turn| turn.returns.clone().given()).collect();
        let results = walk.turns.borrow().iter().map(|turn| turn.returns.first.each_ref().map(kinds)).collect();
        let paths = Arc::new(Paths { reached, open, ..paths.clone() });
        Self {
            paths,
            reached_by_form,
            reads,
            judged,
            fields,
            fixed,
            callee,
            failures,
            worked_out,
            counts,
            gives,
            always,
            borrowed,
            replaced,
            changes,
            results,
            returns,
            help,
        }
    }

    /// The same with everything that is only needed to explain a value. Nobody needs that for most scripts.
    pub(crate) fn details<'t>(&self, ast: &'t Ast) -> Details<'t> {
        let (paths, code) = Paths::with_code(ast);
        let walk = Walk::new(ast, &paths, code, Calc::default(), self.help.clone());
        let changes = self.changes.iter().cloned().collect();
        let Walk { code: Code { given, said, returns, .. }, acts, .. } = walk;
        Details { changes, given, said, returns, callee: acts.callee, handed: acts.handed, direct: acts.direct }
    }

    /// Everything that somebody asked a closed room about, from top to bottom, also if nothing ran. This looks at the
    /// functions of the script in any case.
    pub fn evaluations(&self, ast: &Ast) -> Vec<Evaluation> {
        let (paths, code) = Paths::with_code(ast);
        let help = Help { effects: Some(self.effects(ast)), ..self.help.clone() };
        let mut walk = Walk::new(ast, &paths, code, Calc::default(), help);
        walk.is_detailed = true;
        // The first look left out the functions that never run.
        walk.pieces.take();
        walk.all();
        let mut all: Vec<_> = walk.asks.take().into_values().collect();
        all.sort_by_key(|one| (one.span.start, one.span.end));
        all
    }

    /// The calls that always stop with an error, and what Luau says about it.
    pub fn failures(&self) -> &[(Span, Failure)] {
        &self.failures
    }

    /// What a module gives here.
    pub(crate) fn gives(&self, expr: &Expr) -> Option<&Value> {
        self.gives.get(&expr.span)
    }

    /// Whether this is one of Luau's own functions, such as `print` or `math.floor`.
    pub(crate) fn is_builtin_function(&self, expr: &Expr) -> bool {
        is_builtin_function(expr, |name| self.replaced.contains(name))
    }

    /// What a variable can be at any time, if it can't be anything.
    pub(crate) fn always(&self, variable: LocalId) -> Option<&Value> {
        self.always.get(variable).filter(|value| !value.is_any())
    }

    /// Whether this variable can have something from another script.
    pub(crate) fn is_borrowed(&self, variable: LocalId) -> bool {
        self.borrowed.get(variable).is_some_and(|is| *is)
    }

    /// Which kinds the first results of a function of the script have.
    pub fn results(&self, function: FunctionId) -> [Kinds; RESULTS] {
        self.results.get(function).copied().unwrap_or([ANY; RESULTS])
    }

    pub(crate) fn returns(&self, function: FunctionId) -> Option<&Returns> {
        self.returns.get(function)
    }

    /// Whether the interpreter worked out what this call gives.
    pub fn is_worked_out(&self, call: &Expr) -> bool {
        self.worked_out.contains(&call.span.end)
    }

    /// Lets the interpreter try an operation on two values, if both are known. Gives Luau's message if it fails, and
    /// nothing in it if it works.
    #[allow(clippy::option_option)]
    pub fn try_out(&self, op: BinOp, a: &Expr, b: &Expr) -> Option<Option<String>> {
        if self.help.mode == Mode::Off {
            return None;
        }
        let input = |expr: &Expr| {
            let value = match &expr.ungrouped().kind {
                ExprKind::Nil => Value::kinds(NIL),
                ExprKind::Bool(is) => Value::bool(*is),
                ExprKind::Number(number) => Value::number(*number),
                ExprKind::Str(text) => Value::text(text.clone()),
                _ => self.value(expr)?.clone().given(),
            };
            Input::plain(&value).map(|input| vec![input])
        };
        let inputs = [input(a)?, input(b)?];
        let ask = Ask { work: Work::Operator(Operator::Two(op)), inputs: Some(&inputs), is_certain: true, effects: 0 };
        let mut room = Room::new(self.help.mode, false);
        let outcome = room.ask(&ask);
        budget::note(&room.take_counts());
        match &*outcome {
            Outcome::Fails(failure) => Some(Some(failure.says.clone())),
            Outcome::Known(_) => Some(None),
            _ => None,
        }
    }

    /// What the variable that is read at this place can be, if it can't be anything.
    pub fn known_at(&self, at: u32) -> Option<&Value> {
        self.reads.get(&at)
    }

    /// Where the variables and fields end that can only be text where they are read, with a yes, and those that can't be
    /// text or have one in them, with a no.
    pub fn texts(&self, ast: &Ast) -> Vec<(u32, bool)> {
        let is_text = |value: &Value| match value.kinds {
            TEXT => Some(true),
            kinds if kinds != 0 && kinds & (TEXT | TABLE) == 0 => Some(false),
            _ => None,
        };
        let reads = ast.locals.iter().flat_map(|local| &local.reads).filter_map(|place| {
            let value = self.reads.get(&place.span.start)?;
            Some((place.span.end, is_text(value)?))
        });
        let fields = self.fields.iter().filter_map(|(end, value)| Some((*end, is_text(value)?)));
        let mut all: Vec<(u32, bool)> = reads.chain(fields).collect();
        all.sort_unstable();
        all
    }

    /// Whether the variable that is read at this place is certainly nil.
    pub fn is_nil(&self, at: u32) -> bool {
        self.reads.get(&at).is_some_and(|value| value.is(NILS))
    }

    /// Whether the variable that is read here is one that nobody gave a value to yet.
    pub fn is_unset(&self, at: u32) -> bool {
        self.reads.get(&at).is_some_and(|value| value.kinds == UNSET)
    }

    /// Whether a function nobody knows was asked about the variable that is read here, and the code only runs after one
    /// of its answers. In "if isThere(door) then", `door` is there, also if it never was so far.
    pub fn is_judged(&self, at: u32) -> bool {
        self.judged.contains(&at)
    }

    /// What a variable or a field can be where it is read, if it can't be anything.
    pub fn value(&self, expr: &Expr) -> Option<&Value> {
        match &expr.kind {
            ExprKind::Local(_) => self.reads.get(&expr.span.start),
            ExprKind::Field(..) | ExprKind::Index(..) | ExprKind::Call(_) => self.fields.get(&expr.span.end),
            ExprKind::Group(inner) => self.value(inner),
            _ => None,
        }
    }

    /// The function that a method call leads to, by the name in it, if the object is one that the script made.
    pub(crate) fn method_at(&self, name: Span) -> Option<&Value> {
        self.fields.get(&name.end)
    }

    /// Whether something is known about a variable or a field that is read here.
    pub fn has_value(&self, span: Span) -> bool {
        self.reads.contains_key(&span.start) || self.fields.contains_key(&span.end)
    }

    /// The same in words.
    pub fn describe(&self, expr: &Expr) -> String {
        self.value(expr).unwrap_or(&Value::ALL).describe()
    }

    /// The function that a variable always stands for, if it is only ever called.
    pub fn callee_of(&self, variable: LocalId) -> Option<FunctionId> {
        self.callee[variable]
    }

    /// Whether the declaration of this variable says what it is, and nobody changes that.
    pub fn is_fixed(&self, variable: LocalId) -> bool {
        self.fixed[variable]
    }

    /// Whether the words around a place, such as a "return" above it, already keep every run away from it.
    pub fn is_cut_off(&self, at: u32) -> bool {
        !self.reached_by_form[self.paths.spot_at(at, self.paths.function_at(at)) as usize]
    }
}

/// They are there in every script.
pub(crate) const GLOBAL_FUNCTIONS: [&str; 16] = [
    "print", "warn", "error", "assert", "pcall", "xpcall", "type", "typeof", "tostring", "tonumber", "pairs", "ipairs",
    "next", "select", "unpack", "require",
];

fn is_builtin_function(expr: &Expr, is_replaced: impl Fn(&str) -> bool) -> bool {
    match &expr.ungrouped().kind {
        ExprKind::Global(name) => GLOBAL_FUNCTIONS.contains(&&**name) && !is_replaced(name),
        ExprKind::Field(object, name, _) => match &object.kind {
            ExprKind::Global(library) => !is_replaced(library) && is_library_function(library, name),
            _ => false,
        },
        _ => false,
    }
}

/// Whether Luau has a function in one of its libraries with this name.
pub(crate) fn is_library_function(library: &str, name: &str) -> bool {
    // The other ones are Roblox's own types.
    library.starts_with(|first: char| first.is_ascii_lowercase())
        && !matches!(name, "pi" | "huge" | "e" | "tau" | "phi" | "sqrt2" | "nan" | "charpattern" | "zero" | "one")
        && api().libraries.get(library).is_some_and(|members| members.contains_key(name))
}

/// The fields that a function reads, or nothing if it can read any.
type Names<'t> = Option<Rc<[&'t str]>>;

/// What explains the values.
pub(crate) struct Details<'t> {
    /// What a variable is after each of [`Paths::changes`], if it can't be anything.
    pub changes: HashMap<u32, Value>,
    pub given: Vec<Given<'t>>,
    pub said: Vec<&'t Expr>,
    pub returns: Vec<(u32, &'t [Expr])>,
    pub callee: Vec<Option<FunctionId>>,
    pub handed: Vec<Vec<FunctionId>>,
    pub direct: Vec<bool>,
}

/// What a walk through one function writes down.
#[derive(Default)]
struct Found {
    reads: Vec<(u32, Value)>,
    judged: Vec<u32>,
    fields: Vec<(u32, Value)>,
    changes: Vec<(u32, Value)>,
    reached: Vec<bool>,
    open: Vec<bool>,
    /// What it gives to functions of which all calls are known.
    calls: Vec<(FunctionId, Vec<Value>)>,
    returns: Option<Returns>,
    failures: Vec<(Span, Failure)>,
    worked_out: Vec<u32>,
    gives: Vec<(Span, Value)>,
    /// For each spot, whether it is a [doubtful](Known::is_doubtful) one.
    doubtful: Vec<bool>,
    /// The variables that inner functions keep, with their values. See [`Keeps`].
    keeps: Vec<(u32, Value)>,
}

/// A variable that never gets another value. Every function that is made while it is there keeps this one.
#[derive(Clone)]
struct Keeps {
    /// All values that it has had so far, in any run.
    value: Value,
    changed: u8,
    /// The functions that read it, other than the one that declares it.
    readers: Vec<FunctionId>,
}

/// What is known about a function from the others.
struct Turn {
    /// What it gets, once somebody calls it.
    args: Option<Vec<Value>>,
    returns: Returns,
    /// How often these two changed.
    changed: (u8, u8),
    /// Who works with what it returns.
    asked_by: BTreeSet<u32>,
}

fn turns(ast: &Ast) -> Vec<Turn> {
    let turn = |_| Turn { args: None, returns: Returns::all(Value::NONE), changed: (0, 0), asked_by: BTreeSet::new() };
    (0..ast.parents.len()).map(turn).collect()
}

struct Walk<'t, 'p> {
    ast: &'t Ast,
    paths: &'p Paths,
    code: Code<'t>,
    acts: Acts<'t>,
    calc: Calc,
    /// Where each variable is read of which something can be known, from top to bottom.
    reads: Vec<(u32, u32)>,
    /// What each variable can be at any time, from all that it ever gets.
    fixed: Vec<Value>,
    /// Whether its declaration writes down what it is, and nobody changes it.
    written: Vec<bool>,
    /// How many variables each function declares.
    owned: Vec<u32>,
    /// By the number in the tree.
    turns: RefCell<Vec<Turn>>,
    /// The functions whose results the current walk needed.
    asked: RefCell<Vec<FunctionId>>,
    steps: Steps,
    is_detailed: bool,
    help: Help,
    room: RefCell<Room>,
    /// The functions of the script. Only made when one of them may run.
    functions: OnceCell<Functions<'t>>,
    pieces: RefCell<HashMap<FunctionId, Option<Rc<Piece<'t>>>>>,
    /// What each of them reads of a table around it. A big one that is called often takes long to look at.
    fields_of: RefCell<HashMap<(FunctionId, LocalId), Names<'t>>>,
    /// A function could run, if somebody knew what it does.
    wants_functions: Cell<bool>,
    /// The variables that can have something from another script.
    borrowed: Vec<bool>,
    /// The conditions that depend on that, by the numbers of [`Paths::said`].
    borrowed_tests: Vec<bool>,
    /// The functions that are made at a [doubtful](Known::is_doubtful) place.
    doubtful: RefCell<HashSet<u32>>,
    /// What the room was asked, by the places. Only with `is_detailed`.
    asks: RefCell<HashMap<(u32, u32), Evaluation>>,
    shared: Shared,
    /// What the function that is looked at now does to the table of each parameter.
    touched: RefCell<Vec<Touched>>,
    /// The variables that never change, and that inner functions use. Empty as long as nobody looked at their values.
    keeps: RefCell<HashMap<u32, Keeps>>,
    /// The function that is looked at now.
    current: Cell<FunctionId>,
    /// What stands behind the objects of each class, and behind a table with that class: see [`Self::behind`].
    classes: RefCell<HashMap<LocalId, Option<Rc<Shape>>>>,
    /// What each call gave when it was looked at last, by its end. Only for those that were looked at by themselves.
    gave: RefCell<HashMap<u32, Returns>>,
    /// The functions that are looked at with the arguments of one certain call, from the outside to the inside.
    within: RefCell<Vec<(FunctionId, Vec<Value>)>>,
    /// What came out of that, as long as nothing else changes.
    known: RefCell<HashMap<FunctionId, Vec<Within>>>,
    /// How many more spots may be looked at this way.
    patience: Cell<usize>,
    /// What the variables of a loop have in the round that is looked at now, by the numbers of the changes.
    rounds: RefCell<HashMap<usize, Value>>,
    /// A loop is looked at round by round.
    is_in_round: Cell<bool>,
    /// How much more may be done for that, in all functions together.
    effort: Cell<usize>,
    /// The tables of earlier rounds: see [`Self::make_room`].
    copies: RefCell<Copies>,
}

/// A function that was looked at with certain arguments.
struct Within {
    args: Vec<Value>,
    returns: Returns,
    /// The functions that this needed to know about.
    asked: Vec<FunctionId>,
}

/// Longer functions aren't looked at for each call.
const SHORT: u32 = 40;
/// How many calls may be looked at inside of each other.
const DEEP: usize = 3;
/// How many different arguments of a function are looked at.
const WAYS: usize = 12;
/// How many values can come after `local a, b, c = ...` that somebody asks for.
const LONGEST_LIST: usize = 250;
/// How many spots may be looked at for that, for each function of the script.
const PATIENT: usize = 60;

impl<'t, 'p> Walk<'t, 'p> {
    fn new(ast: &'t Ast, paths: &'p Paths, code: Code<'t>, calc: Calc, help: Help) -> Self {
        let values = paths.changes.iter().zip(&code.given).filter_map(|(change, given)| match given {
            Given::Value(value) | Given::Further(value, _) | Given::Looped(Some(value), 1) => {
                Some((change.variable as usize, *value))
            }
            _ => None,
        });
        let acts = Acts::new(ast, &values.collect::<Vec<_>>(), help.mode != Mode::Off, help.imports.as_deref());
        let mut walk = Self {
            ast,
            paths,
            code,
            acts,
            calc,
            reads: Vec::new(),
            fixed: vec![Value::ALL; ast.locals.len()],
            written: vec![false; ast.locals.len()],
            owned: vec![0; ast.parents.len()],
            turns: RefCell::new(turns(ast)),
            asked: RefCell::default(),
            steps: Steps::default(),
            is_detailed: false,
            room: RefCell::new(Room::new(help.mode, calc.is_wrong())),
            help,
            functions: OnceCell::new(),
            pieces: RefCell::default(),
            fields_of: RefCell::default(),
            wants_functions: Cell::new(false),
            asks: RefCell::default(),
            borrowed: Vec::new(),
            borrowed_tests: Vec::new(),
            doubtful: RefCell::default(),
            shared: Shared::default(),
            touched: RefCell::default(),
            keeps: RefCell::default(),
            current: Cell::new(MAIN),
            classes: RefCell::default(),
            gave: RefCell::default(),
            within: RefCell::default(),
            known: RefCell::default(),
            rounds: RefCell::default(),
            is_in_round: Cell::default(),
            effort: Cell::new(ALL_ROUNDS),
            copies: RefCell::default(),
            patience: Cell::new(ast.parents.len() * PATIENT + 500),
        };
        let mut in_place = vec![false; ast.parents.len()];
        paths.functions.iter().for_each(|route| in_place[route.id as usize] |= route.in_place);
        walk.shared = Shared::new(ast, &walk.acts, &in_place);
        walk.borrow();
        walk.look();
        walk
    }

    /// Forgets what came out, to do it once more with more help.
    fn again(&mut self) {
        self.reads.clear();
        self.fixed.fill(Value::ALL);
        self.owned.fill(0);
        self.turns.replace(turns(self.ast));
        self.asked.take();
        self.doubtful.take();
        self.classes.take();
        self.gave.take();
        self.known.take();
        self.patience.set(self.ast.parents.len() * PATIENT + 500);
        self.effort.set(ALL_ROUNDS);
        self.look();
    }

    /// Finds what depends on other scripts. Somebody can change a number there at any time, and a switch such as
    /// "if Config.Debug then" is there to be changed, so no such condition makes code count as "never runs".
    fn borrow(&mut self) {
        self.borrowed = vec![false; self.ast.locals.len()];
        self.borrowed_tests = vec![false; self.code.said.len()];
        if self.help.imports.as_ref().is_none_or(|imports| imports.is_empty()) {
            return;
        }
        let functions = self.ast.functions();
        let mut returns = vec![false; functions.len()];
        // Each variable with a value that it can get.
        let mut given: Vec<(LocalId, &Expr)> = Vec::new();
        for (change, one) in self.paths.changes.iter().zip(&self.code.given) {
            let variable = change.variable as usize;
            match one {
                Given::Value(value)
                | Given::Further(value, _)
                | Given::Adds(_, value)
                | Given::Looped(Some(value), _) => given.push((variable, value)),
                Given::Counted(from, to, step) => {
                    given.extend([Some(*from), Some(*to), *step].into_iter().flatten().map(|value| (variable, value)));
                }
                _ => {}
            }
        }
        self.ast.main.body.each_stat(&mut |stat| match &stat.kind {
            StatKind::Assign { targets, values } => {
                let roots = targets.iter().filter_map(root_of);
                given.extend(roots.flat_map(|root| values.iter().map(move |value| (root, value))));
            }
            StatKind::Compound { target, value, .. } => given.extend(root_of(target).map(|root| (root, value))),
            _ => {}
        });
        self.ast.main.body.each_expr(&mut |expr| {
            let ExprKind::Call(call) = &expr.kind else { return };
            for function in self.acts.callees(call) {
                given.extend(self.acts.params[*function].iter().copied().zip(&call.args));
            }
        });
        // What a condition decides about: "if Config.Debug then mode = 'slow' end" makes "mode" depend on the switch too.
        let mut decides: Vec<(&Expr, Vec<&Block>)> = Vec::new();
        self.ast.main.body.each_stat(&mut |stat| match &stat.kind {
            StatKind::If { arms, otherwise } => {
                let blocks: Vec<&Block> = arms.iter().map(|(_, body)| body).chain(otherwise).collect();
                decides.extend(arms.iter().map(|(cond, _)| (cond, blocks.clone())));
            }
            StatKind::While { cond, body } | StatKind::Repeat { cond, body } => decides.push((cond, vec![body])),
            _ => {}
        });
        let mut is_seen = vec![false; functions.len()];
        let mut is_new = true;
        while is_new {
            is_new = false;
            decides.retain(|(cond, blocks)| {
                let is_open = !self.is_borrowed(cond, &returns);
                if !is_open {
                    let mut changed = HashSet::default();
                    blocks.iter().for_each(|block| self.changed_in(block, &functions, &mut changed, &mut is_seen));
                    for id in changed {
                        is_new |= !std::mem::replace(&mut self.borrowed[id], true);
                    }
                }
                is_open
            });
            for (id, value) in &given {
                if !self.borrowed[*id] && self.is_borrowed(value, &returns) {
                    self.borrowed[*id] = true;
                    is_new = true;
                }
            }
            for (id, function) in functions.iter().enumerate() {
                let Some(function) = function.filter(|_| !returns[id]) else { continue };
                function.body.each_expr(&mut |expr| returns[id] |= self.is_borrowed_name(expr));
                is_new |= returns[id];
            }
        }
        self.borrowed_tests = self.code.said.iter().map(|cond| self.is_borrowed(cond, &returns)).collect();
    }

    /// The variables that this code gives something else, or whose tables it can change. The functions that were seen
    /// aren't looked at again.
    fn changed_in(
        &self,
        body: &Block,
        functions: &[Option<&Function>],
        changed: &mut HashSet<LocalId>,
        is_seen: &mut [bool],
    ) {
        body.each_stat(&mut |stat| match &stat.kind {
            StatKind::Assign { targets, .. } => changed.extend(targets.iter().filter_map(root_of)),
            StatKind::Compound { target, .. } => changed.extend(root_of(target)),
            _ => {}
        });
        let mut next = Vec::new();
        body.each_expr(&mut |expr| {
            let ExprKind::Call(call) = &expr.kind else { return };
            // "print" changes nothing.
            if !matches!(&call.func.kind, ExprKind::Global(name) if GLOBAL_FUNCTIONS.contains(&&**name)) {
                changed.extend(call.args.iter().filter_map(root_of));
            }
            changed.extend(call.method.as_ref().and_then(|_| root_of(&call.func)));
            next.extend(self.acts.callees(call).iter().copied());
        });
        for function in next {
            if !std::mem::replace(&mut is_seen[function], true) {
                if let Some(function) = functions[function] {
                    self.changed_in(&function.body, functions, changed, is_seen);
                }
            }
        }
    }

    fn is_borrowed_name(&self, expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Local(id) => self.borrowed[*id],
            ExprKind::Global(name) => &**name == "require",
            _ => false,
        }
    }

    /// `functions` are those that use something from another script.
    fn is_borrowed(&self, expr: &Expr, functions: &[bool]) -> bool {
        let mut is = false;
        expr.walk(&mut |inner| {
            is = is || self.is_borrowed_name(inner);
            if let ExprKind::Local(id) = inner.kind {
                is =
                    is || self.acts.callee[id].iter().chain(&self.acts.handed[id]).any(|function| functions[*function]);
            }
        });
        is
    }

    fn look(&mut self) {
        // What a function returns isn't known yet, so here it is anything.
        let before = self.turns.replace(Vec::new());
        let nothing = State::default();
        let mut gathered: HashMap<u32, Value> = HashMap::default();
        for (change, given) in self.paths.changes.iter().zip(&self.code.given) {
            let variable = change.variable as usize;
            let local = &self.ast.locals[variable];
            if local.assigned() {
                let value = match gathered.get(&change.variable) {
                    Some(before) if before.is_any() => continue,
                    Some(before) => both(before, &self.given(*given, change, &nothing, &mut Vec::new()), false),
                    None => self.given(*given, change, &nothing, &mut Vec::new()),
                };
                gathered.insert(change.variable, outside(value));
                continue;
            }
            let written = match given {
                Given::Value(value) => Some(value.ungrouped()),
                Given::Nothing | Given::Missing | Given::Function(_) => None,
                _ => {
                    self.fixed[variable] = outside(self.given(*given, change, &nothing, &mut Vec::new()));
                    continue;
                }
            };
            self.written[variable] = written.is_none_or(|value| {
                matches!(
                    value.kind,
                    ExprKind::Nil
                        | ExprKind::Bool(_)
                        | ExprKind::Number(_)
                        | ExprKind::Str(_)
                        | ExprKind::Table(_)
                        | ExprKind::Function(_)
                )
            });
            let shape = written.filter(|value| local.captured && matches!(value.kind, ExprKind::Table(_)));
            let shape = shape.and_then(|table| {
                self.acts.fixed(variable, table, &|value| outside(self.value(value, &nothing, &mut Vec::new())))
            });
            self.fixed[variable] = match shape {
                Some(shape) => Value::new(What::Fixed(shape.into())),
                None => outside(self.given(*given, change, &nothing, &mut Vec::new())),
            };
        }
        for (variable, value) in gathered {
            // A parameter also has what it got in the call.
            if self.ast.locals[variable as usize].kind != LocalKind::Parameter {
                self.fixed[variable as usize] = value;
            }
        }
        self.turns.replace(before);
        for (id, local) in self.ast.locals.iter().enumerate() {
            self.owned[local.home] += 1;
            let is_kept = local.captured && !local.assigned() && !local.is_exported && self.fixed[id].is_any();
            if is_kept {
                let readers = local.reads.iter().filter(|place| !place.in_type && place.function != local.home);
                let mut readers: Vec<FunctionId> = readers.map(|place| place.function).collect();
                readers.sort_unstable();
                readers.dedup();
                self.keeps.get_mut().insert(id as u32, Keeps { value: Value::NONE, changed: 0, readers });
            }
            let is_tracked = |place: &&Use| self.shared.is_tracked(self.ast, id as u32, place.function);
            let is_known = |place: &&Use| !self.fixed[id].is_any() || is_kept || is_tracked(place);
            let places = local.reads.iter().filter(|place| !place.in_type).filter(is_known);
            self.reads.extend(places.map(|place| (place.span.start, id as u32)));
        }
        self.reads.sort_unstable();
    }

    /// Goes through the functions until nobody learns anything new.
    fn all(&self) -> Vec<Option<Found>> {
        let count = self.paths.functions.len();
        let mut numbers = vec![u32::MAX; self.ast.parents.len()];
        for (number, route) in (0..).zip(&self.paths.functions) {
            numbers[route.id as usize] = number;
        }
        let mut done: Vec<Option<Found>> = (0..count).map(|_| None).collect();
        let mut next = BTreeSet::from([0]);
        let mut left = count * TURNS + 100;
        let mut is_made = vec![false; count];
        is_made[0] = true;
        loop {
            let Some(number) = next.pop_first() else {
                if !self.settle(&is_made, &done, &mut next) {
                    return done;
                }
                continue;
            };
            left -= 1;
            if left == 0 {
                return self.give_up();
            }
            let found = self.function(number);
            for (variable, value) in &found.keeps {
                if let Some(readers) = self.keep(*variable, value) {
                    let is_done = |route: &u32| *route != u32::MAX && done[*route as usize].is_some();
                    next.extend(readers.into_iter().map(|function| numbers[function]).filter(is_done));
                }
            }
            for (function, args) in &found.calls {
                let route = numbers[*function];
                if route != u32::MAX && self.gets(*function, args) {
                    next.insert(route);
                }
            }
            for (inner, route) in (0..).zip(&self.paths.functions).skip(number as usize + 1) {
                if route.start >= self.paths.functions[number as usize].end {
                    break;
                }
                if route.parent != number {
                    continue;
                }
                let spot = self.paths.spot_at(route.start, number) - self.paths.functions[number as usize].first;
                let is_doubtful = found.doubtful.get(spot as usize).is_some_and(|is| *is);
                let is_other = if is_doubtful {
                    self.doubtful.borrow_mut().insert(inner)
                } else {
                    self.doubtful.borrow_mut().remove(&inner)
                };
                if is_other && done[inner as usize].is_some() {
                    next.insert(inner);
                }
                if !is_made[inner as usize] && found.reached[spot as usize] {
                    is_made[inner as usize] = true;
                    // The others wait until somebody calls them.
                    if !self.acts.direct[route.id as usize] {
                        next.insert(inner);
                    }
                }
            }
            let id = self.paths.functions[number as usize].id as usize;
            for function in self.asked.take() {
                self.turns.borrow_mut()[function].asked_by.insert(number);
            }
            if let Some(returns) = &found.returns {
                if self.returns(id, returns) {
                    next.extend(&self.turns.borrow()[id].asked_by);
                }
            }
            done[number as usize] = Some(found);
        }
    }

    /// When nobody has anything to do any more: functions that nobody calls can get anything, and those that never
    /// return may do it after all. Tells whether there is something to do again.
    fn settle(&self, is_made: &[bool], done: &[Option<Found>], next: &mut BTreeSet<u32>) -> bool {
        let mut turns = self.turns.borrow_mut();
        for (number, route) in (0..).zip(&self.paths.functions) {
            let turn = &mut turns[route.id as usize];
            if is_made[number as usize] && done[number as usize].is_none() {
                turn.args = None;
                next.insert(number);
            } else if (turn.returns.is_none() || turn.returns.leaves.is_none()) && !turn.asked_by.is_empty() {
                turn.returns = Returns::all(Value::ALL);
                self.known.take();
                next.extend(&turn.asked_by);
            }
        }
        !next.is_empty()
    }

    /// A variable that never changes has this value in some run. If that is new, this gives the functions that read it.
    fn keep(&self, variable: u32, value: &Value) -> Option<Vec<FunctionId>> {
        let mut all = self.keeps.borrow_mut();
        let one = all.get_mut(&variable)?;
        let next = match one.changed {
            changed if changed > CHANGES => Value::ALL,
            changed => both(&one.value, value, changed as usize >= PATIENCE),
        };
        if next == one.value {
            return None;
        }
        one.changed = one.changed.saturating_add(1);
        self.known.take();
        one.value = next;
        Some(one.readers.clone())
    }

    /// Nothing is known about any function from the others.
    fn give_up(&self) -> Vec<Option<Found>> {
        self.keeps.take();
        self.known.take();
        self.gave.take();
        self.patience.set(0);
        for turn in self.turns.borrow_mut().iter_mut() {
            turn.args = None;
            turn.returns = Returns::all(Value::ALL);
        }
        let mut done: Vec<Option<Found>> = Vec::with_capacity(self.paths.functions.len());
        for (number, route) in (0..).zip(&self.paths.functions) {
            // A function in a place where no run comes is never made.
            let around = &self.paths.functions[route.parent as usize];
            let spot = (self.paths.spot_at(route.start, route.parent) - around.first) as usize;
            let is_made = number == 0 || done[route.parent as usize].as_ref().is_some_and(|found| found.reached[spot]);
            done.push(is_made.then(|| self.function(number)));
        }
        done
    }

    /// Somebody calls a function with this. Tells whether that is new.
    fn gets(&self, function: FunctionId, args: &[Value]) -> bool {
        let turn = &mut self.turns.borrow_mut()[function];
        let next = match &turn.args {
            None => args.to_vec(),
            Some(_) if turn.changed.0 > CHANGES => vec![Value::ALL; args.len()],
            Some(before) => {
                let wide = turn.changed.0 as usize >= PATIENCE;
                before.iter().zip(args).map(|(a, b)| both(a, b, wide)).collect()
            }
        };
        if turn.args.as_ref() == Some(&next) {
            return false;
        }
        turn.changed.0 = turn.changed.0.saturating_add(1);
        turn.args = Some(next);
        true
    }

    fn returns(&self, function: FunctionId, found: &Returns) -> bool {
        let turn = &mut self.turns.borrow_mut()[function];
        let next = if turn.changed.1 > CHANGES {
            Returns::all(Value::ALL)
        } else {
            turn.returns.with(found, turn.changed.1 as usize >= PATIENCE)
        };
        if turn.returns == next {
            return false;
        }
        turn.changed.1 = turn.changed.1.saturating_add(1);
        self.known.take();
        turn.returns = next;
        true
    }

    fn function(&self, number: u32) -> Found {
        self.asked.borrow_mut().clear();
        let route = &self.paths.functions[number as usize];
        let id = route.id as usize;
        self.current.set(id);
        self.is_in_round.set(false);
        self.touched.replace(vec![Touched::default(); self.acts.params[id].len().min(PARAMS)]);
        // The loops that never end, by the spot after them.
        let mut endless = HashSet::default();
        let mut ends = self.ends_of(number, &endless);
        for _ in 0..ROUNDS {
            let Some(known) = &ends else { break };
            let end_at = |spot: u32| known.at[(spot - route.first) as usize].as_ref();
            let is_open = |way: usize| self.after(way, known, route.first, id).is_some();
            let loops = self.paths.loops_of(number).filter(|one| {
                end_at(one.first).is_some() && end_at(one.last).is_none() && !self.paths.ways_out(one).any(is_open)
            });
            let more: Vec<u32> = loops.map(|one| one.last).collect();
            if more.is_empty() {
                break;
            }
            endless.extend(more);
            ends = self.ends_of(number, &endless);
        }
        if let Some(ends) = ends {
            return self.write_down(number, &ends, &endless);
        }
        // It takes too long, so only what is certain without the variables stays.
        let spots = route.first as usize..route.last as usize;
        let mut calls: Vec<FunctionId> = Vec::new();
        for (_, act) in &self.acts.of[id] {
            match act {
                Act::Call(calling) => calls.extend(self.acts.callees(calling.call)),
                Act::Protect(function, _) if !self.shared.of(*function).is_empty() => calls.push(*function),
                _ => {}
            }
        }
        let is_home = |variable: &&u32| self.ast.locals[**variable as usize].home == id;
        let args = |id: FunctionId| vec![Value::ALL; self.acts.params[id].len() + self.shared.of(id).len()];
        Found {
            reached: self.paths.reached[spots].to_vec(),
            open: self.paths.numbered_ways(number).map(|(way, _)| self.paths.open[way]).collect(),
            calls: calls.into_iter().map(|id| (id, args(id))).collect(),
            returns: Some(Returns::all(Value::ALL)),
            keeps: self
                .keeps
                .borrow()
                .keys()
                .filter(|variable| is_home(variable))
                .map(|id| (*id, Value::ALL))
                .collect(),
            ..Found::default()
        }
    }

    /// For each spot of a function, what is known at its end, if a run comes to it.
    fn ends_of(&self, number: u32, endless: &HashSet<u32>) -> Option<Ends> {
        let route = &self.paths.functions[number as usize];
        let mut ends = Ends { at: vec![None; (route.last - route.first) as usize], ..Ends::default() };
        let variables = self.owned[route.id as usize] as usize + self.shared.of(route.id as usize).len();
        if variables * ends.at.len() > MOST {
            return None;
        }
        let mut heads: HashMap<u32, Head> = HashMap::default();
        for way in self.paths.ways_of(number).iter().filter(|way| way.is_back()) {
            heads.insert(way.to, Head::default());
        }
        for round in 0..ROUNDS {
            let is_done = self.go_through(number, &mut ends, endless, &mut heads, Some(round));
            // Those that were looked at round by round are done.
            if heads.values().all(|head| head.is_done) || is_done && round <= PATIENCE {
                return Some(ends);
            }
            if is_done {
                // The limits may have gone too far. Whatever follows from something that is certain is certain too, so
                // one more round brings back those that the loop has itself.
                self.go_through(number, &mut ends, endless, &mut heads, None);
                return Some(ends);
            }
        }
        None
    }

    /// Goes through all spots of a function once. Tells whether nothing is different from the time before.
    fn go_through(
        &self,
        number: u32,
        ends: &mut Ends,
        endless: &HashSet<u32>,
        heads: &mut HashMap<u32, Head>,
        round: Option<usize>,
    ) -> bool {
        let route = &self.paths.functions[number as usize];
        let mut is_done = true;
        let mut next = 0;
        let mut effort = Effort::default();
        let mut spot = route.first;
        while spot < route.last {
            let since = next;
            let one = heads.get(&spot).filter(|head| !head.is_open).and_then(|_| self.paths.loop_from(spot, number));
            if let Some(one) = one {
                let entry = self.begin(number, spot, &mut next, ends, endless, false);
                let inside = (one.first - route.first) as usize..(one.last - route.first) as usize;
                let before = ends.at[inside.clone()].to_vec();
                let is_done_here = match entry {
                    // No run comes here so far.
                    None => true,
                    Some(entry) => self.try_unroll(number, one, entry, ends, &mut effort),
                };
                if is_done_here {
                    heads.iter_mut().filter(|(at, _)| (one.first..one.last).contains(at)).for_each(|(_, head)| {
                        head.is_done = true;
                    });
                    is_done = is_done && before == ends.at[inside];
                    spot = one.last;
                    next = self.paths.ways_of(number).partition_point(|way| way.to < spot);
                    continue;
                }
                for way in self.paths.ways_out(one) {
                    ends.exits.remove(&way);
                }
                heads.iter_mut().filter(|(at, _)| (one.first..one.last).contains(at)).for_each(|(_, head)| {
                    head.is_done = false;
                });
                heads.get_mut(&spot).expect("it is there").is_open = true;
                next = since;
            }
            let mut state = self.begin(number, spot, &mut next, ends, endless, true);
            if let (Some(state), Some(head), Some(round)) = (&mut state, heads.get_mut(&spot), round) {
                if round > PATIENCE {
                    *state = join(&head.before, state, true);
                }
                head.before = state.clone();
            }
            if let Some(state) = &mut state {
                self.go(number, spot, state, &mut None);
            }
            let end = &mut ends.at[(spot - route.first) as usize];
            is_done = is_done && *end == state;
            *end = state;
            spot += 1;
        }
        is_done
    }

    /// What a function knows when it begins.
    fn start(&self, number: u32) -> State {
        let id = self.paths.functions[number as usize].id as usize;
        let is_doubtful = self.doubtful.borrow().contains(&number);
        let mut state = Rc::new(Known { is_doubtful, ..Known::default() });
        let within = self.within.borrow();
        let turns = self.turns.borrow();
        let args = match within.last().filter(|(function, _)| *function == id) {
            Some((_, args)) => Some(args),
            None => turns.get(id).and_then(|turn| turn.args.as_ref()),
        };
        if let Some(args) = args {
            let params = self.acts.params[id];
            for (at, (param, value)) in params.iter().zip(args).enumerate() {
                if !self.shared.is_tracked(self.ast, *param as u32, id) {
                    continue;
                }
                let mut value = value.clone();
                if let What::Fresh(shape) = &value.what {
                    let site = GIVEN | at as u32;
                    let shape = self.land_param(shape, site, &mut 0, &mut state);
                    Rc::make_mut(&mut state).put(site, shape);
                    value.what = What::Site(site);
                }
                set(&mut state, *param as u32, value);
            }
            for ((variable, _), value) in self.shared.of(id).iter().zip(args.get(params.len()..).unwrap_or_default()) {
                set(&mut state, *variable, value.clone());
            }
        }
        state
    }

    /// What is known where a spot begins, from all that leads to it, or only from what comes before a loop. `next` is
    /// the first way that wasn't looked at yet.
    fn begin(
        &self,
        number: u32,
        spot: u32,
        next: &mut usize,
        ends: &Ends,
        endless: &HashSet<u32>,
        with_back: bool,
    ) -> Option<State> {
        let route = &self.paths.functions[number as usize];
        let mut state = (spot == route.first).then(|| self.start(number));
        while let Some(way) = self.paths.ways_of(number).get(*next).filter(|way| way.to == spot) {
            let one = self.paths.first_way_of(number) + *next;
            *next += 1;
            if way.is_past() && !endless.contains(&spot) || way.is_back() && !with_back {
                continue;
            }
            let after = self.after(one, ends, route.first, route.id as usize);
            state = match (state, after) {
                (Some(before), Some(after)) => Some(join(&before, &after, false)),
                (state, after) => state.or(after),
            };
        }
        state
    }

    /// Once nothing changes any more, notes what is certain.
    fn write_down(&self, number: u32, known: &Ends, endless: &HashSet<u32>) -> Found {
        let ends = &known.at;
        let route = &self.paths.functions[number as usize];
        let id = route.id as usize;
        let mut found = Found { reached: ends.iter().map(Option::is_some).collect(), ..Found::default() };
        found.doubtful = ends.iter().map(|end| end.as_ref().is_some_and(|end| end.is_doubtful)).collect();
        let mut returns = Returns::all(Value::NONE);
        let mut leaves: Option<Leaves> = None;
        // The parameters whose table some of the runs give back.
        let mut given_back: Vec<Option<u32>> = Vec::new();
        let mut leave = |values: &[Expr], same: Option<u32>, state: &State| {
            given_back.push(same);
            if state.is_waiting {
                return;
            }
            let more = self.leaves(id, values, same, state);
            leaves = Some(leaves.as_ref().map_or_else(|| more.clone(), |leaves| leaves.with(&more, false)));
        };
        for (one, way) in self.paths.numbered_ways(number) {
            let is_open = self.after(one, known, route.first, id).is_some();
            found.open.push(is_open && (!way.is_past() || endless.contains(&way.to)));
        }
        let first = self.code.returns.partition_point(|(spot, _)| *spot < route.first);
        for (spot, values) in self.code.returns[first..].iter().take_while(|(spot, _)| *spot < route.last) {
            if let Some(state) = &ends[(*spot - route.first) as usize] {
                let one = self.returned(values, state);
                leave(values, one.same, state);
                returns = returns.with(&one, false);
            }
        }
        if let Some(Some(state)) = ends.last() {
            leave(&[], None, state);
            returns = returns.with(&Returns::one(std::array::from_fn(|_| Value::kinds(NIL)), Value::kinds(NIL)), false);
        }
        for one in given_back.into_iter().filter(|one| *one != returns.same) {
            leaves.iter_mut().for_each(|leaves| leaves.lose(one));
        }
        returns.leaves = leaves;
        found.returns = Some(returns);
        if !self.keeps.borrow().is_empty() {
            let start = self.start(number);
            for param in self.acts.params[id].iter().filter(|param| self.keeps.borrow().contains_key(&(**param as u32)))
            {
                found.keeps.push((*param as u32, outside(self.get(&start, *param as u32))));
            }
        }
        let (mut next, mut idle_until) = (0, route.first);
        for spot in route.first..route.last {
            if let Some(one) = self.paths.loop_from(spot, number).filter(|one| one.last > idle_until) {
                let entry = self.begin(number, spot, &mut next.clone(), known, endless, false);
                if entry.is_some_and(|entry| self.is_idle(one, &entry)) {
                    idle_until = one.last;
                }
            }
            let Some(mut state) = self.begin(number, spot, &mut next, known, endless, true) else { continue };
            if spot >= idle_until {
                self.go(number, spot, &mut state, &mut Some(&mut found));
                continue;
            }
            // Only what others work with.
            let mut idle = Found::default();
            self.go(number, spot, &mut state, &mut Some(&mut idle));
            found.calls.append(&mut idle.calls);
            found.keeps.append(&mut idle.keeps);
            found.changes.append(&mut idle.changes);
        }
        found
    }

    fn returned(&self, values: &[Expr], state: &State) -> Returns {
        let mut lost = Vec::new();
        let state = &self.with_later(values.last().map_or(0, |value| value.span.end), state);
        // "return load()" gives everything on.
        if let [Expr { kind: ExprKind::Call(call), .. }] = values {
            if self.worked_out(call, 0, state).is_none() {
                if let Some(mut returns) = self.results(call, state) {
                    let first = returns.first[0].clone();
                    if first.site().is_some() {
                        returns.same = self.gives_back(values, state);
                        returns.first[0] = self.fresh(first, state);
                    }
                    return returns.given();
                }
            }
        }
        let mut first: Case = std::array::from_fn(|_| Value::kinds(NIL));
        let mut rest = Value::kinds(NIL);
        let count = values.len();
        for (at, value) in values.iter().enumerate() {
            // Whoever gets one of these tables twice, or in another one, isn't told about what is in it.
            let is_alone = || {
                let mut sites = HashSet::default();
                let others = values.iter().enumerate().filter(|(other, _)| *other != at);
                others.for_each(|(_, other)| self.reach(other, state, &mut sites));
                self.value(value, state, &mut Vec::new()).site().is_none_or(|site| !sites.contains(&site))
            };
            let result = match &value.kind {
                _ if at >= RESULTS => {
                    rest = Value::ALL;
                    break;
                }
                ExprKind::Table(_) => {
                    let mut state = state.clone();
                    let made = self.make(value, &mut state, &mut lost);
                    self.fresh(made, &state)
                }
                _ if count == 1 || is_alone() => self.fresh(self.value(value, state, &mut lost), state),
                _ => outside(self.value(value, state, &mut lost)),
            };
            first[at] = result.given();
            if at + 1 == count && value.is_multi() {
                (at + 1..RESULTS).for_each(|more| {
                    first[more] = outside(self.further(value, more - at, state)).given();
                });
                rest = Value::ALL;
            }
        }
        Returns { same: self.gives_back(values, state), ..Returns::one(first, rest) }
    }

    /// The parameter whose table comes out as the first result, and in no other one.
    fn gives_back(&self, values: &[Expr], state: &State) -> Option<u32> {
        let [first, others @ ..] = values else { return None };
        let site = self.value(first, state, &mut Vec::new()).site().filter(|site| state.table(*site).is_some())?;
        let param = param_of(site)?;
        let mut sites = HashSet::default();
        others.iter().for_each(|other| self.reach(other, state, &mut sites));
        (!sites.contains(&site)).then_some(param)
    }

    /// A function that comes back can leave others behind that change its tables later.
    fn with_later(&self, at: u32, state: &State) -> State {
        let mut state = state.clone();
        let current = self.current.get();
        for (id, change) in &self.acts.later {
            if self.ast.locals[*id].home != current || self.acts.late.get(id).is_none_or(|first| *first > at) {
                continue;
            }
            let Some(site) = state.get(*id as u32).and_then(Value::site) else { continue };
            let Some(shape) = state.table(site) else { continue };
            let mut shape = shape.clone();
            let mut lost = Vec::new();
            match change {
                Some(Some(key)) if shape.fields.len() < FIELDS => {
                    lost.extend(shape.field(key).site());
                    Rc::make_mut(&mut shape).set(key.clone(), Value::ALL);
                }
                Some(None) => Rc::make_mut(&mut shape).weaken(ANY, &Value::ALL, &mut lost),
                _ => {
                    leak(&mut state, &mut vec![site]);
                    continue;
                }
            }
            Rc::make_mut(&mut state).put(site, shape);
            leak(&mut state, &mut lost);
        }
        state
    }

    /// What a function leaves behind when it returns these values. `same` is the parameter whose table is the first one.
    fn leaves(&self, function: FunctionId, values: &[Expr], same: Option<u32>, state: &State) -> Leaves {
        let shared = self.shared.of(function);
        let variables = shared.iter().map(|(variable, _)| outside(self.get(state, *variable))).collect();
        let touched = self.touched.borrow();
        let mut gone = state.gone;
        // Whoever gets one of these values has the tables in it too. The same goes for what is in another table.
        if !touched.is_empty() {
            let mut sites = HashSet::default();
            values.iter().for_each(|value| self.reach(value, state, &mut sites));
            // Whoever called knows about that one.
            same.map(|param| sites.remove(&(GIVEN | param)));
            for (_, Kept(shape)) in state.tables.iter() {
                sites.extend(shape.values().filter_map(Value::site));
            }
            sites.into_iter().filter_map(param_of).for_each(|param| gone |= 1 << param);
        }
        let table = |(at, touched): (usize, &Touched)| {
            let shape = state.table(GIVEN | at as u32).filter(|_| gone & 1 << at == 0)?;
            Some((alone(shape), touched.clone()))
        };
        Leaves { variables, tables: touched.iter().enumerate().map(table).collect() }
    }

    /// All tables that somebody can reach who has this value.
    fn reach(&self, expr: &Expr, state: &State, sites: &mut HashSet<u32>) {
        let mut state = state.clone();
        let mut next = Vec::new();
        let value = self.make(expr, &mut state, &mut next);
        next.extend(value.site());
        reach_from(next, &state, sites);
    }

    /// A table that leaves its function. If nothing else leads to it, whoever gets it is the only one who has it.
    fn fresh(&self, mut value: Value, state: &State) -> Value {
        let is_new = |site: &u32| param_of(*site).is_none() && !state.is_in_table(*site);
        if let Some(shape) = value.site().filter(is_new).and_then(|site| state.table(site)) {
            value.what = What::Fresh(with_inner(shape, state, INNER));
            return value;
        }
        if let What::Fresh(shape) = &value.what {
            // A function that puts what it gives itself into a table would never come to an end.
            value.what = What::Fresh(with_inner(shape, state, INNER));
            return value;
        }
        if let What::Fixed(_) = &value.what {
            // Nobody ever changes this one.
            return value;
        }
        outside(value)
    }

    fn get(&self, state: &State, variable: u32) -> Value {
        if state.is_doubtful && self.borrowed[variable as usize] || state.is_judged(variable) {
            return Value::ALL;
        }
        let fixed = &self.fixed[variable as usize];
        match state.get(variable) {
            Some(value) if fixed.is_any() => value.clone(),
            Some(value) => value.meet(fixed),
            None if self.ast.locals[variable as usize].home == self.current.get() => fixed.clone(),
            None => self.keeps.borrow().get(&variable).map_or_else(|| fixed.clone(), |one| one.value.clone()),
        }
    }

    /// What is known after an answer, or nothing if there can't be that answer.
    fn answer(&self, before: &State, when: Option<(usize, bool)>, function: FunctionId) -> Option<State> {
        let mut state = before.clone();
        let Some((test, answer)) = when else { return Some(state) };
        let asked = self.paths.tests[test].start;
        let mut is_possible = true;
        let mut lost = Vec::new();
        for number in self.paths.said_after(test, answer) {
            let (said, cond) = (&self.paths.said[number], self.code.said[number]);
            if said.start == asked && self.value(cond, before, &mut lost).holds() == Some(!said.is) {
                if !self.borrowed_tests[number] || self.is_never(cond, said.is, before) {
                    return None;
                }
                Rc::make_mut(&mut state).is_doubtful = true;
                continue;
            }
            let is_later = said.start != asked;
            tells(cond, said.is, &mut |subject, fact| {
                self.steps.tick();
                if is_later && fact.other().is_some_and(|other| !self.is_lasting(other, said.end, asked)) {
                    return;
                }
                if let Some(id) = self.is_wrapped(subject, fact, &state).filter(|_| !is_later) {
                    set(&mut state, id as u32, Value::kinds(TABLE | OTHER));
                    return;
                }
                let place = match &subject.kind {
                    ExprKind::Local(id) if self.shared.is_tracked(self.ast, *id as u32, function) => {
                        if is_later && self.paths.is_changed(*id as u32, said.end, asked) {
                            return;
                        }
                        let span = Span { start: said.start, end: said.end };
                        if self.shared.is_changed_inside(*id as u32)
                            && (is_later || self.is_changed_in(*id as u32, span, function))
                        {
                            return;
                        }
                        Err(*id as u32)
                    }
                    ExprKind::Field(..) | ExprKind::Index(..) if said.start == asked => {
                        match self.field_of(subject, &state) {
                            Some(place) => Ok(place),
                            None => return,
                        }
                    }
                    _ => return,
                };
                let value = match &place {
                    Err(variable) => self.get(&state, *variable),
                    Ok((site, key)) => state.table(*site).map_or(Value::ALL, |shape| shape.field(key).clone()),
                };
                // Whoever gives it the value has to come first.
                if value.is_none() {
                    return;
                }
                let value = self.left_by(value, fact, &state);
                if value.is_none() && self.borrowed_tests[number] {
                    Rc::make_mut(&mut state).is_doubtful = true;
                    return;
                }
                is_possible = is_possible && !value.is_none();
                match place {
                    Err(variable) => {
                        is_possible = self.follow(&mut state, variable, &value) && is_possible;
                        set(&mut state, variable, value);
                    }
                    Ok((site, key)) => {
                        let mut shape = state.table(site).expect("it was there before").clone();
                        Rc::make_mut(&mut shape).set(key, value);
                        Rc::make_mut(&mut state).put(site, shape);
                    }
                }
            });
            self.judged_by_others(cond, before, &mut |variable| {
                let is_new = is_later && self.paths.is_changed(variable, said.end, asked);
                if !is_new && !state.judged.contains(&(variable, test as u32, answer)) {
                    Rc::make_mut(&mut state).judged.push((variable, test as u32, answer));
                }
            });
        }
        // "if local x = f() then": the new variable has the value that was asked about.
        if let Some(id) = self.code.lets[test] {
            let value = self.get(&state, id as u32);
            if !value.is_none() {
                let value = value.only(if answer { !NO } else { NO });
                if value.is_none() && self.borrowed[id] {
                    Rc::make_mut(&mut state).is_doubtful = true;
                    return is_possible.then_some(state);
                }
                is_possible = is_possible && !value.is_none();
                set(&mut state, id as u32, value);
            }
        }
        is_possible.then_some(state)
    }

    /// Whether a condition never has this answer, whatever the other scripts give. For "ticks[Config.rate]", it only
    /// matters that nothing is in `ticks`.
    fn is_never(&self, cond: &Expr, answer: bool, state: &State) -> bool {
        let mut calls = false;
        cond.walk(&mut |inner| {
            if let ExprKind::Call(call) = &inner.kind {
                calls = calls || !self.is_builtin(&call.func, "typeof") && !self.is_builtin(&call.func, "type");
            }
        });
        let mut state = state.clone();
        Rc::make_mut(&mut state).is_doubtful = true;
        !calls && self.value(cond, &state, &mut Vec::new()).holds() == Some(!answer)
    }

    /// Finds the variables without a value that a condition gives to a function whose answer isn't known:
    /// "if isThere(door) then".
    fn judged_by_others(&self, cond: &Expr, state: &State, tell: &mut dyn FnMut(u32)) {
        cond.walk(&mut |inner| {
            let ExprKind::Call(call) = &inner.kind else { return };
            let is_replaced = |name: &str| self.acts.replaced.contains(name);
            if call.method.is_none() && is_builtin_function(&call.func, is_replaced) {
                return;
            }
            let mut is_unknown = None;
            for arg in &call.args {
                let ExprKind::Local(id) = arg.ungrouped().kind else { continue };
                let value = self.get(state, id as u32);
                let is_open = || self.value(inner, state, &mut Vec::new()).holds().is_none();
                if !value.is_none() && value.is(NO) && *is_unknown.get_or_insert_with(is_open) {
                    tell(id as u32);
                }
            }
        });
    }

    /// Whether an expression has the same value at a later place as when a condition was asked.
    fn is_lasting(&self, expr: &Expr, from: u32, to: u32) -> bool {
        let is_same = |expr: &Expr| self.is_lasting(expr, from, to);
        match &expr.kind {
            ExprKind::Nil | ExprKind::Bool(_) | ExprKind::Number(_) | ExprKind::Str(_) => true,
            ExprKind::Local(id) => {
                let (variable, fixed) = (*id as u32, &self.fixed[*id]);
                !self.shared.is_changed_inside(variable)
                    && !self.paths.is_changed(variable, from, to)
                    // What is in a table can change as well.
                    && (!fixed.can(TABLE) || matches!(fixed.what, What::Fixed(_) | What::Import(_)))
            }
            ExprKind::Field(object, ..) => is_same(object),
            ExprKind::Index(a, b) | ExprKind::Binary(_, a, b) => is_same(a) && is_same(b),
            ExprKind::Group(inner) | ExprKind::Unary(_, inner) => is_same(inner),
            ExprKind::Table(items) => items.iter().all(|item| match item {
                TableItem::Positional(value) | TableItem::Named(_, _, value) => is_same(value),
                TableItem::Keyed(key, value) => is_same(key) && is_same(value),
            }),
            _ => false,
        }
    }

    /// Whether a call in this part of a function can change the variable.
    fn is_changed_in(&self, variable: u32, span: Span, function: FunctionId) -> bool {
        let acts = &self.acts.of[function];
        let first = acts.partition_point(|(at, _)| *at < span.start);
        acts[first..].iter().take_while(|(at, _)| *at < span.end).any(|(_, act)| match act {
            Act::Call(calling) => {
                self.acts.callees(calling.call).iter().any(|callee| self.shared.can_change(*callee, variable))
            }
            Act::Protect(callee, _) => self.shared.can_change(*callee, variable),
            _ => false,
        })
    }

    /// What follows for the variables that got their values together with this one. Tells whether that is possible.
    fn follow(&self, state: &mut State, variable: u32, value: &Value) -> bool {
        if value.is_none() {
            return true;
        }
        let mut is_possible = true;
        for (other, allowed) in follow_links(state, variable, value) {
            let before = self.get(state, other);
            if before.is_none() {
                continue;
            }
            let value = before.meet(&allowed);
            if value.is_none() && self.borrowed[other as usize] {
                Rc::make_mut(state).is_doubtful = true;
                continue;
            }
            is_possible = is_possible && !value.is_none();
            set(state, other, value);
        }
        is_possible
    }

    /// The table that is followed, and the name of the field in it.
    fn field_of(&self, expr: &Expr, state: &State) -> Option<(u32, Key)> {
        let (object, key) = match &expr.kind {
            ExprKind::Field(object, name, _) => (object, Key::Text(name.as_bytes().into())),
            ExprKind::Index(object, key) => (object, self.value(key, state, &mut Vec::new()).key()?),
            _ => return None,
        };
        // Texts and objects have fields too, so an answer about the field may not be about this table.
        let site = Some(self.value(object, state, &mut Vec::new())).filter(|value| !value.can(TEXT | OTHER))?.site()?;
        state.table(site).map(|_| (site, key))
    }

    /// `value:IsA("Model") and typeof(value.unwrap) == "function"`: no model has such a function, so the variable holds
    /// something of the game's own that answers like one.
    fn is_wrapped(&self, subject: &Expr, fact: Fact, state: &State) -> Option<LocalId> {
        let (ExprKind::Field(object, name, _), Fact::Type("function", true)) = (&subject.kind, fact) else {
            return None;
        };
        let ExprKind::Local(id) = object.kind else { return None };
        let value = self.get(state, id as u32);
        let What::Object(class, false) = &value.what else { return None };
        (api().member(class, name).is_none() && !api().descendant_has(class, name)).then_some(id)
    }

    /// What it can still be if this is so.
    fn left_by(&self, value: Value, fact: Fact, state: &State) -> Value {
        let value_of = |expr: &Expr| self.value(expr, state, &mut Vec::new());
        match fact {
            Fact::True(yes) => value.only(if yes { !NO } else { NO }),
            Fact::There(yes) => value.only(if yes { !NILS } else { NILS }),
            Fact::Type(name, yes) => {
                let (kinds, is_all) = match name {
                    "nil" => (NILS, true),
                    "boolean" => (TRUE | FALSE, true),
                    "number" => (NUMBER, true),
                    "string" => (TEXT, true),
                    "table" => (TABLE, true),
                    "function" => (FUNCTION, true),
                    _ => (OTHER, false),
                };
                match (yes, is_all) {
                    (true, false) if api().types.contains_key(name) => left_by_class(value, name),
                    (true, _) => value.only(kinds),
                    (false, true) => value.only(!kinds),
                    (false, false) => value,
                }
            }
            Fact::IsA(class) if value.can(OTHER) && api().types.get(class).is_some_and(|ty| ty.is_class) => {
                left_by_class(value, class)
            }
            Fact::IsA(_) => value,
            Fact::Equal(other, yes) => {
                let other = value_of(other);
                match yes {
                    _ if other.is_none() => value,
                    true => value.meet(&other.equals()),
                    false if other.is_constant() => value.without(&other),
                    false => value,
                }
            }
            Fact::Below { limit, .. } | Fact::Above { limit, .. } if value_of(limit).is_none() => value,
            Fact::Below { limit, or_equal, or_nan } => value.beside(&value_of(limit), true, or_equal, or_nan),
            Fact::Above { limit, or_equal, or_nan } => value.beside(&value_of(limit), false, or_equal, or_nan),
            Fact::Member(list, true) | Fact::Listed(list, true) => {
                let value = value.only(!NILS);
                let is_name = matches!(fact, Fact::Member(..));
                let names = if let ExprKind::Table(items) = &list.ungrouped().kind {
                    self.shape_of(items, &mut state.clone(), &mut Vec::new()).members(is_name)
                } else {
                    let list = value_of(list);
                    self.shape(&list, state).and_then(|shape| shape.members(is_name))
                };
                match names {
                    Some(names) if !names.is_none() => value.meet(&names.equals()),
                    _ => value,
                }
            }
            Fact::Member(_, false) | Fact::Listed(_, false) => value,
        }
    }

    /// Goes through a spot, and changes what is known. With `found`, it also writes down what is certain.
    fn go(&self, function: u32, spot: u32, state: &mut State, found: &mut Option<&mut Found>) {
        let (first, last) = (self.paths.spots[spot as usize].at, self.paths.end_of(spot, function));
        let route = &self.paths.functions[function as usize];
        let is_last = spot + 1 == route.last;
        let is_here = |at: u32| self.paths.function_at(at) == function;
        let ends_here = |end: u32| end < last || is_last && end == last;
        let changes = &self.paths.changes;
        let acts = &self.acts.of[route.id as usize];
        let mut change = changes.partition_point(|change| change.end < first);
        let mut act = acts.partition_point(|(at, _)| *at < first);
        let mut read = self.reads.partition_point(|(at, _)| *at < first);
        loop {
            while changes.get(change).is_some_and(|one| one.function != function && one.end < last) {
                change += 1;
            }
            let next = changes.get(change).filter(|one| ends_here(one.end) && one.function == function);
            let step = acts.get(act).filter(|(at, _)| ends_here(*at));
            // What happens at the same place as a change belongs to it, and comes first.
            let step = step.filter(|(at, _)| next.is_none_or(|one| *at <= one.end));
            let until = step.map(|(at, _)| *at).or(next.map(|one| one.end)).unwrap_or(last);
            while let Some((at, variable)) =
                self.reads.get(read).filter(|(at, _)| *at < until || step.is_some() && *at == until)
            {
                self.steps.tick();
                read += 1;
                if let Some(found) = found {
                    let value = self.seen(self.get(state, *variable), state);
                    if !value.is_any() && is_here(*at) {
                        found.reads.push((*at, value));
                    } else if state.is_judged(*variable) {
                        found.judged.push(*at);
                    }
                }
            }
            if let Some((_, one)) = step {
                self.steps.tick();
                act += 1;
                self.act(*one, state, found);
                continue;
            }
            let Some(one) = next else { return };
            // All values of "a, b = b, a" are worked out before the first variable changes.
            let same = |other: &&Change| other.end == one.end && other.start == one.start;
            let together = changes[change..].iter().take_while(same).count();
            self.change(change..change + together, state);
            if let Some(found) = found {
                for one in changes.iter().skip(change).take(together) {
                    if self.keeps.borrow().contains_key(&one.variable) {
                        found.keeps.push((one.variable, outside(self.get(state, one.variable)).given()));
                    }
                }
            }
            if let Some(found) = found {
                for (number, one) in changes.iter().enumerate().skip(change).take(together) {
                    let value = self.get(state, one.variable);
                    if !value.is_any() {
                        found.changes.push((number as u32, value));
                    }
                }
            }
            change += together;
        }
    }

    /// Some variables get their values at the same time.
    fn change(&self, numbers: std::ops::Range<usize>, state: &mut State) {
        let mut lost = Vec::new();
        for number in numbers.clone() {
            if let Given::Value(value) = self.code.given[number] {
                self.prepare(value, state);
            }
        }
        let mut values: [Value; 1] = [Value::ALL];
        let mut more = Vec::new();
        let function = self.function_of(numbers.start);
        for (at, number) in numbers.clone().enumerate() {
            self.steps.tick();
            let (change, given) = (&self.paths.changes[number], self.code.given[number]);
            let now = self.rounds.borrow_mut().remove(&number);
            if let (None, 0, Given::Looped(Some(list), _)) = (&now, at, given) {
                // Nobody knows which part of the list the variables have.
                let list = self.value(looped_list(list), state, &mut lost);
                if let Some(shape) = list.site().and_then(|site| state.table(site)) {
                    lost.extend(shape.values().filter_map(Value::site));
                }
            }
            let value = if !self.shared.is_tracked(self.ast, change.variable, function) {
                Value::ALL
            } else if let Some(now) = now {
                if self.acts.is_followed(change.variable as usize) {
                    now
                } else {
                    lost.extend(now.site());
                    outside(now)
                }
            } else if self.acts.is_followed(change.variable as usize) {
                match given {
                    Given::Value(value) => self.make(value, state, &mut lost),
                    Given::Further(value, number) if (1..RESULTS).contains(&number) => {
                        self.land(self.exact_further(value, number, state), value.span.start, number as u32, state)
                    }
                    _ => self.given(given, change, state, &mut lost),
                }
            } else {
                outside(self.given(given, change, state, &mut lost))
            };
            // In "a, b = 1, f()", Luau gives 'a' its value before it calls 'f', which can change it again.
            let span = Span { start: change.start, end: change.end };
            let is_late =
                self.shared.is_changed_inside(change.variable) && self.is_changed_in(change.variable, span, function);
            let value = if is_late { value.join(&self.get(state, change.variable), &mut lost) } else { value };
            if at == 0 {
                values[0] = value;
            } else {
                more.push(value);
            }
        }
        let link = self.link(numbers.clone(), state);
        for (number, value) in numbers.zip(values.into_iter().chain(more)) {
            let variable = self.paths.changes[number].variable;
            unlink(state, variable);
            if state.is_judged(variable) {
                Rc::make_mut(state).judged.retain(|(judged, ..)| *judged != variable);
            }
            set(state, variable, value);
        }
        if let Some(link) = link {
            Rc::make_mut(state).links.push(link);
        }
        leak(state, &mut lost);
    }

    /// The function that a change is in, by its number in the tree.
    fn function_of(&self, change: usize) -> FunctionId {
        self.paths.functions[self.paths.changes[change].function as usize].id as usize
    }

    /// The variables that get several results of the same call.
    fn link(&self, numbers: std::ops::Range<usize>, state: &State) -> Option<Link> {
        let last = numbers.clone().last().filter(|_| numbers.len() > 1)?;
        let Given::Further(Expr { kind: ExprKind::Call(call), .. }, _) = self.code.given[last] else { return None };
        // If it is certain what this call gives, an answer about it says nothing new.
        if self.worked_out(call, 0, state).is_some_and(|value| value.is_constant()) {
            return None;
        }
        let returns = self.results(call, state)?;
        let mut variables = Vec::new();
        for number in numbers {
            let result = match self.code.given[number] {
                Given::Value(Expr { kind: ExprKind::Call(other), .. }) if std::ptr::eq(&**other, &**call) => 0,
                Given::Further(_, result) if result < RESULTS => result as u8,
                _ => continue,
            };
            let variable = self.paths.changes[number].variable;
            variables.retain(|(other, _)| *other != variable);
            if self.shared.is_tracked(self.ast, variable, self.function_of(number)) {
                variables.push((variable, result));
            }
        }
        Link::new(&returns, variables)
    }

    /// Writes down what the interpreter says about a call.
    fn ask(&self, expr: &Expr, state: &State, found: &mut Found) {
        let ExprKind::Call(call) = &expr.kind else { return };
        match self.work_out(call, None, state).as_deref() {
            Some(Outcome::Fails(failure)) => found.failures.push((expr.span, failure.clone())),
            Some(Outcome::Known(_) | Outcome::MayFail(..)) => found.worked_out.push(expr.span.end),
            _ => {}
        }
    }

    fn act(&self, act: Act<'t>, state: &mut State, found: &mut Option<&mut Found>) {
        let mut lost = Vec::new();
        match act {
            Act::Look(expr) => {
                if let Some(found) = found {
                    let value = self.seen(self.value(expr, state, &mut lost), state);
                    if !value.is_any() {
                        found.fields.push((expr.span.end, value));
                    }
                    if !matches!(&expr.kind, ExprKind::Call(call) if is_own_call(call)) {
                        self.ask(expr, state, found);
                    }
                    lost.clear();
                }
            }
            Act::Ask(expr) => found.iter_mut().for_each(|found| self.ask(expr, state, found)),
            Act::Lend(expr, call) => {
                if !self.takes(call, expr) && !self.leaves_alone(call, state) {
                    let value = self.value(expr, state, &mut lost);
                    lost.extend(value.site());
                }
            }
            Act::Leak(expr) => {
                let value = self.value(expr, state, &mut lost);
                lost.extend(value.site());
            }
            Act::Give(expr) => {
                if let Some(found) = found {
                    found.gives.push((expr.span, outside(self.value(expr, state, &mut lost))));
                    lost.clear();
                }
            }
            Act::Spread(expr) => {
                let value = self.value(expr, state, &mut lost);
                if let Some(shape) = value.site().and_then(|site| state.table(site)) {
                    lost.extend(shape.values().filter_map(Value::site));
                }
            }
            Act::Call(calling) => {
                self.look_within(calling, state, found, &mut lost);
                self.call_own(calling, state, found, &mut lost);
            }
            Act::Method(calling) => self.look_within(calling, state, found, &mut lost),
            Act::Class(call) => self.give_class(call, state, &mut lost),
            Act::Fill(from, to, step, table, by) => {
                let count = |expr: &Expr| self.value(expr, state, &mut Vec::new()).single_number();
                let step = step.map_or(Some(1.0), count);
                let site = self.value(table, state, &mut Vec::new()).site();
                if let (Some(from), Some(to), Some(step), Some(site)) = (count(from), count(to), step, site) {
                    let rounds = ((to - from) / step).floor() + 1.0;
                    if let (Some(shape), true) = (state.table(site), (1.0..=FIELDS as f64).contains(&rounds)) {
                        let mut shape = shape.clone();
                        let places: Vec<f64> = (0..rounds as u32).map(|round| from + f64::from(round) * step).collect();
                        // Between whole numbers with whole steps, there are no other places.
                        if step.abs() == 1.0 && from.fract() == 0.0 {
                            Rc::make_mut(&mut shape).fill(&places, by);
                            Rc::make_mut(state).put(site, shape);
                        }
                    }
                }
            }
            Act::Others(at) => {
                let current = self.current.get();
                for (id, first) in &self.acts.late {
                    if *first <= at && self.ast.locals[*id].home == current {
                        lost.extend(state.get(*id as u32).and_then(Value::site));
                    }
                }
            }
            Act::Protect(function, calling) => {
                let shared = self.shared.of(function);
                if shared.is_empty() {
                    return;
                }
                if let Some(found) = found {
                    let mut args = vec![Value::ALL; self.acts.params[function].len()];
                    args.extend(shared.iter().map(|(variable, _)| self.seen_by(*variable, calling, state)));
                    found.calls.push((function, args));
                }
                // It can stop at any place, so each value that somebody ever gives to them is possible.
                for (variable, _) in shared.iter().filter(|(_, changes)| *changes) {
                    self.change_from_call(*variable, Value::ALL, true, calling, state);
                }
            }
            Act::Edit(edit, calling) => self.edit(edit, calling, state, &mut lost),
            Act::Write(target, value) => {
                let value = match value {
                    Some(value) => {
                        self.prepare(value, state);
                        self.make(value, state, &mut lost).given()
                    }
                    None => Value::ALL,
                };
                self.write(target, value, state, &mut lost);
            }
            Act::Compound(target, op, value) => {
                let before = self.value(target, state, &mut lost);
                let value = self.value(value, state, &mut lost);
                let value = self.calculate(op, &before, &value);
                self.write(target, value, state, &mut lost);
            }
        }
        leak(state, &mut lost);
    }

    /// The same value for somebody who doesn't know that something stands behind the table.
    fn seen(&self, value: Value, state: &State) -> Value {
        let has_class = value.site().and_then(|site| state.table(site)).is_some_and(|shape| shape.class.is_some());
        if has_class {
            outside(value)
        } else {
            value
        }
    }

    /// The function in a field that the script gave to a table of its own: `Door.new`.
    fn own_function(&self, func: &Expr, state: &State) -> Value {
        let value = self.value(func, state, &mut Vec::new());
        if matches!(value.what, What::Function(_)) || !value.can(FUNCTION) {
            return value;
        }
        if let ExprKind::Field(object, name, _) = &func.kind {
            if let ExprKind::Local(id) = object.kind {
                if let Some([Put::Function(function)]) = self.acts.bases.get(&id).and_then(|base| base.get(name)) {
                    return Value::new(What::Function(*function as u32));
                }
            }
        }
        value
    }

    /// What somebody finds who doesn't find something in an object, and asks this table next.
    fn behind(&self, expr: &Expr, depth: usize) -> Option<Rc<Shape>> {
        let ExprKind::Local(id) = expr.kind else { return None };
        if let Some(known) = self.classes.borrow().get(&id) {
            return known.clone();
        }
        let shape = self.shape_behind(id, depth).map(Rc::new);
        self.classes.borrow_mut().insert(id, shape.clone());
        shape
    }

    fn shape_behind(&self, id: LocalId, depth: usize) -> Option<Shape> {
        let base = self.acts.bases.get(&id).filter(|_| depth < 6)?;
        let mut shape = match base.behind {
            Some(more) => (*self.class_of(more, depth + 1)?).clone(),
            None => Shape::empty(),
        };
        let nothing = State::default();
        for (name, all) in &base.fields {
            let key = Key::Text(name.as_bytes().into());
            let value = match &all[..] {
                // Before that, nobody can make an object which has it.
                [Put::Function(function)] => Value::new(What::Function(*function as u32)),
                _ if base.is_shared => Value::ALL,
                all => all.iter().fold(Value::kinds(NIL), |before, put| match put {
                    Put::Value(value) => both(&before, &outside(self.value(value, &nothing, &mut Vec::new())), false),
                    Put::Function(function) => both(&before, &Value::new(What::Function(*function as u32)), false),
                    Put::Unknown => Value::ALL,
                }),
            };
            if shape.fields.len() >= 4 * FIELDS {
                return None;
            }
            shape.set(key, value);
        }
        if base.is_shared {
            shape.rest = Value::ALL;
        }
        shape.of = base.behind.is_none().then_some(id as u32);
        Some(shape)
    }

    /// What stands behind a table with this metatable: what is in its `__index`.
    fn class_of(&self, meta: &Expr, depth: usize) -> Option<Rc<Shape>> {
        const PLAIN: [&str; 12] = [
            "__index",
            "__tostring",
            "__eq",
            "__lt",
            "__le",
            "__add",
            "__sub",
            "__mul",
            "__div",
            "__unm",
            "__concat",
            "__metatable",
        ];
        let is_plain = |name: &str| !name.starts_with("__") || PLAIN.contains(&name);
        if self.acts.replaced.contains("setmetatable") {
            return None;
        }
        match &meta.kind {
            ExprKind::Local(id) => {
                let base = self.acts.bases.get(id)?;
                if !base.fields.iter().all(|(name, _)| is_plain(name)) {
                    return None;
                }
                match base.get("__index")? {
                    [Put::Value(index)] => self.behind(index, depth),
                    _ => None,
                }
            }
            ExprKind::Table(items) => {
                let mut index = None;
                for item in items {
                    match item {
                        TableItem::Named(name, _, value) if is_plain(name) => {
                            index = if &**name == "__index" { Some(value) } else { index };
                        }
                        _ => return None,
                    }
                }
                self.behind(index?, depth)
            }
            _ => None,
        }
    }

    /// `setmetatable(object, Class)`: from here on, the class stands behind the object.
    fn give_class(&self, call: &Call, state: &mut State, lost: &mut Vec<u32>) {
        let Some(site) = self.value(&call.args[0], state, lost).site() else { return };
        let Some(shape) = state.table(site) else { return };
        self.touch(site, None);
        match self.with_class(shape, &call.args[1]) {
            Some(shape) => Rc::make_mut(state).put(site, shape.into()),
            None => lost.push(site),
        }
    }

    fn with_class(&self, shape: &Shape, meta: &Expr) -> Option<Shape> {
        let class = self.class_of(meta, 0)?;
        if !shape.rest.is(NILS) || shape.class.is_some() {
            return None;
        }
        let mut shape = Shape { class: Some(class), ..shape.clone() };
        for (key, value) in shape.fields.clone() {
            shape.give(key, value);
        }
        Some(shape)
    }

    /// Looks at a function with the arguments of this call, if that can tell more than all calls together. Afterwards,
    /// [`Self::gave`] has what comes out of it, and an object that it is called with has what the function did to it.
    fn look_within(
        &self,
        calling: Calling<'t>,
        state: &mut State,
        found: &mut Option<&mut Found>,
        lost: &mut Vec<u32>,
    ) {
        let call = calling.call;
        let end = call.func.span.end;
        self.gave.borrow_mut().remove(&end);
        let mut args: Vec<Value> = Vec::new();
        let mut object = None;
        // "Door.new():open()": nobody else has this object.
        let mut fresh: Option<Rc<Shape>> = None;
        let function = if let Some((name, span)) = &call.method {
            let value = self.value(&call.func, state, lost);
            let shape = match &value.what {
                What::Site(site) => state.table(*site),
                What::Fresh(shape) => Some(shape),
                // "Shop:open()" of another module: nobody changes what is known of it.
                What::Import(import) if value.is(TABLE) => {
                    let function = import.shape.field(&Key::Text(name.as_bytes().into()));
                    if let Some(found) = found.as_mut().filter(|_| !function.is_any()) {
                        found.fields.push((span.end, function.clone()));
                    }
                    if let Some(returns) = self.returns_of(function) {
                        self.gave.borrow_mut().insert(end, returns);
                    }
                    return;
                }
                _ => None,
            };
            // Nobody follows this one any more, or never did: "self".
            let Some(shape) = shape else {
                if let Some(id) = self.acts.method_of(&call.func, name) {
                    self.asked.borrow_mut().push(id);
                    let returns = self.turns.borrow().get(id).map(|turn| turn.returns.clone());
                    if let Some(returns) = returns {
                        self.gave.borrow_mut().insert(end, returns.given());
                    }
                }
                return;
            };
            if value.can(TEXT | OTHER) {
                return lost.extend(value.site());
            }
            let function = shape.field(&Key::Text(name.as_bytes().into())).clone();
            if let Some(found) = found {
                if !function.is_any() {
                    found.fields.push((span.end, outside(function.clone())));
                }
            }
            args.push(Value { what: What::Fresh(alone(shape)), kinds: TABLE });
            // What is in it goes there too.
            lost.extend(shape.values().filter_map(Value::site));
            object = value.site();
            fresh = object.is_none().then(|| shape.clone());
            function
        } else {
            // The interpreter knows it exactly already.
            if self.worked_out(call, 0, state).is_some_and(|value| value.is_constant()) {
                return;
            }
            // The next look at the script does this, with the interpreter.
            if self.wants_functions.get() && self.help.effects.is_none() {
                return;
            }
            self.own_function(&call.func, state)
        };
        let results = match &function.what {
            What::Gives(gives) => Some(gives.results.clone()),
            What::Foreign(foreign) => foreign.snippet.gives.clone(),
            _ => None,
        };
        if let (true, Some(results)) = (call.method.is_some(), results) {
            object.iter().for_each(|site| self.touch(*site, None));
            let shape = object.and_then(|site| state.table(site)).or(fresh.as_ref());
            let after = results.on_self.as_ref().zip(shape).map(|(on_self, shape)| {
                let mut shape = (**shape).clone();
                for name in on_self {
                    // It can have another value now, or something else in the table that it has.
                    let key = Key::Text(name.name.as_bytes().into());
                    let value = if name.is_written { Value::ALL } else { outside(shape.field(&key).clone()) };
                    lost.extend(shape.field(&key).site());
                    shape.give(key, value);
                }
                Rc::new(shape)
            });
            let mut returns = self.given_back(&results);
            match (object, after) {
                (Some(site), Some(after)) => Rc::make_mut(state).put(site, after),
                (Some(site), None) => lost.push(site),
                (None, after) => hand_back(&mut returns, 0, after),
            }
            self.gave.borrow_mut().insert(end, returns);
            return;
        }
        let What::Function(id) = function.what else { return lost.extend(object) };
        let id = id as usize;
        if call.method.is_some() && !self.is_param_followed(id, 0) {
            // It does something with the object that nobody follows.
            args[0] = Value::kinds(TABLE);
        }
        // The tables that go in, with the numbers of their parameters.
        let mut given: Vec<(u32, usize)> = object.map(|site| (site, 0)).into_iter().collect();
        for arg in &call.args {
            let value = self.value(arg, state, &mut Vec::new());
            let is_followed = self.is_param_followed(id, args.len());
            args.push(match (&arg.ungrouped().kind, value.site()) {
                (ExprKind::Table(_), _) if is_followed => {
                    let mut state = state.clone();
                    let made = self.make(arg, &mut state, &mut Vec::new());
                    match made.site().and_then(|site| state.table(site)) {
                        Some(shape) => Value { what: What::Fresh(alone(shape)), ..made },
                        None => outside(value),
                    }
                }
                (_, Some(site)) if is_followed => match state.table(site) {
                    Some(shape) => {
                        given.push((site, args.len()));
                        let param = self.acts.params[id].get(args.len());
                        let is_alone = param.is_some_and(|param| self.acts.leaves_inside_alone(*param));
                        let shape = if is_alone { frozen(shape, state, &mut vec![site]) } else { alone(shape) };
                        Value { what: What::Fresh(shape), ..value }.given()
                    }
                    None => outside(value).given(),
                },
                _ => outside(value).given(),
            });
        }
        if !given.is_empty() {
            // What the function can reach in another way.
            let mut others = HashSet::default();
            let inside = |shape: &Rc<Shape>| shape.values().filter_map(Value::site).collect();
            if let (None, Some(shape)) = (object, &fresh) {
                reach_from(inside(shape), state, &mut others);
            }
            for (site, _) in &given {
                state.table(*site).iter().for_each(|shape| reach_from(inside(shape), state, &mut others));
            }
            for (arg, at) in call.args.iter().zip(usize::from(call.method.is_some())..) {
                if !given.iter().any(|(_, other)| *other == at) {
                    self.reach(arg, state, &mut others);
                }
            }
            // It can't know that two of its tables are the same one, or that one is in the other.
            for (site, at) in &given {
                if others.contains(site) || given.iter().filter(|(other, _)| other == site).count() > 1 {
                    args[*at].what = What::Open;
                }
            }
        }
        if call.args.last().is_some_and(Expr::is_multi) {
            // As many as somebody could ask for.
            args.resize(self.acts.params[id].len().max(args.len()) + LONGEST_LIST, Value::ALL);
        }
        if args.len() < self.acts.params[id].len() {
            args.resize(self.acts.params[id].len(), Value::kinds(NIL));
        }
        let shared = self.shared.of(id);
        if !shared.is_empty() {
            args.truncate(self.acts.params[id].len());
            args.extend(shared.iter().map(|(variable, _)| self.seen_by(*variable, calling, state)));
        }
        // Its further arguments would be where the variables are.
        let is_clear = shared.is_empty() || !self.acts.is_vararg[id];
        let mut returns = if is_clear { self.within(id, &args, call.method.is_some()) } else { None };
        if let Some(site) = object {
            let after = returns.as_ref().and_then(|returns| returns.leaves.as_ref());
            let after = after.and_then(|leaves| leaves.tables.first().cloned().flatten());
            match after {
                Some((_, Touched::Some(keys))) if keys.is_empty() => {}
                Some((shape, _)) if calling.is_alone => {
                    self.touch(site, None);
                    let mut shape = shape.clone();
                    Rc::make_mut(&mut shape).is_changed();
                    Rc::make_mut(state).put(site, shape);
                }
                _ => {
                    self.touch(site, None);
                    lost.push(site);
                }
            }
        }
        // What all calls together say can be better: they went around more often.
        let turns = self.turns.borrow();
        let usual = turns.get(id).map(|turn| &turn.returns);
        let is_worse = |one: &Value, usual: &Value| one.kinds == usual.kinds && matches!(one.what, What::Open);
        returns = returns.filter(|returns| {
            let is_worse = |usual: &Returns| (0..2).all(|at| is_worse(returns.get(at), usual.get(at)));
            !returns.is_none() && (returns.same.is_some() || !usual.is_some_and(is_worse))
        });
        if returns.is_none() && call.method.is_some() {
            // Nobody else will ask for it.
            self.asked.borrow_mut().push(id);
            returns = usual.cloned();
        }
        drop(turns);
        if let Some(mut returns) = returns {
            // A table that is only there for this call comes back with what the function did to it.
            if let Some(param) = returns.same {
                let at = param as usize;
                let arg = at.checked_sub(usize::from(call.method.is_some())).and_then(|at| call.args.get(at));
                let is_new = arg.is_some_and(|arg| matches!(arg.ungrouped().kind, ExprKind::Table(_)));
                if is_new || at == 0 && fresh.is_some() {
                    let after = returns.leaves.as_ref().and_then(|leaves| leaves.tables.get(at).cloned().flatten());
                    hand_back(&mut returns, param, after.map(|(shape, _)| shape));
                }
            }
            self.gave.borrow_mut().insert(end, returns.given());
        }
    }

    /// What a function returns if it gets exactly this. Nothing if that would take too long, or if it is no better than
    /// what is known anyway.
    fn within(&self, id: FunctionId, args: &[Value], has_object: bool) -> Option<Returns> {
        if self.help.mode < Mode::Balanced
            || args.iter().all(Value::is_any)
            || self.shared.of(id).iter().any(|(_, changes)| *changes)
        {
            return None;
        }
        let number = self.paths.functions.iter().position(|route| route.id as usize == id)?;
        let route = &self.paths.functions[number];
        let is_inside = self.within.borrow().iter().any(|(function, _)| *function == id) || self.current.get() == id;
        if is_inside || route.last - route.first > SHORT || self.within.borrow().len() >= DEEP {
            return None;
        }
        {
            let turns = self.turns.borrow();
            let turn = turns.get(id)?;
            // Functions that go around in a circle get there sooner together.
            if turn.changed.1 as usize >= PATIENCE {
                return None;
            }
            // Every call is like this one.
            if !has_object && turn.args.as_deref() == Some(args)
                || !has_object && turn.returns.first.iter().all(|one| one.is_constant())
            {
                return None;
            }
        }
        if let Some(one) = self.known.borrow().get(&id).and_then(|all| all.iter().find(|one| one.args == args)) {
            self.asked.borrow_mut().extend(&one.asked);
            return Some(one.returns.clone());
        }
        let cost = (route.last - route.first) as usize + 1;
        if self.patience.get() < cost || self.known.borrow().get(&id).is_some_and(|all| all.len() >= WAYS) {
            return None;
        }
        self.patience.set(self.patience.get() - cost);
        let (current, asked, touched) = (self.current.get(), self.asked.take(), self.touched.take());
        self.within.borrow_mut().push((id, args.to_vec()));
        let found = self.function(number as u32);
        self.within.borrow_mut().pop();
        let mut inner = self.asked.replace(asked);
        self.touched.replace(touched);
        self.current.set(current);
        inner.push(id);
        inner.sort_unstable();
        inner.dedup();
        self.asked.borrow_mut().extend(&inner);
        let returns = found.returns?;
        let one = Within { args: args.to_vec(), returns: returns.clone(), asked: inner };
        self.known.borrow_mut().entry(id).or_default().push(one);
        Some(returns)
    }

    /// A field gets a value.
    fn write(&self, target: &Expr, value: Value, state: &mut State, lost: &mut Vec<u32>) {
        let (object, key) = match &target.kind {
            ExprKind::Field(object, name, _) => (object, Value::text(name.as_bytes().into())),
            ExprKind::Index(object, key) => (object, self.value(key, state, &mut Vec::new())),
            _ => return,
        };
        let site = self.value(object, state, lost).site();
        let Some((site, shape)) = site.and_then(|site| Some((site, state.table(site)?))) else {
            // Somebody else has this table, so now they have the value as well.
            return lost.extend(value.site());
        };
        let mut shape = shape.clone();
        let one = Rc::make_mut(&mut shape);
        match key.key() {
            Some(name) if one.fields.len() < FIELDS => {
                self.touch(site, Some(&name));
                one.give(name, value);
            }
            _ => {
                // Each field that has such a name either stays or gets the value.
                self.touch(site, None);
                match &key.what {
                    What::Numbers(range) if key.is(NUMBER) && !(range.lo.is_infinite() && range.hi.is_infinite()) => {
                        one.spread((range.lo, range.hi), &value, target.span.end, lost);
                    }
                    What::Texts(texts) if key.is(TEXT) && one.fields.len() + texts.len() <= FIELDS => {
                        for name in texts.iter() {
                            let name = Key::Text(name.clone());
                            let either = one.field(&name).join(&value, lost);
                            one.give(name, either);
                        }
                    }
                    _ => one.weaken(key.kinds, &value, lost),
                }
            }
        }
        Rc::make_mut(state).put(site, shape);
    }

    /// Somebody changes this field of a table. If the table comes from outside, others want to know that.
    fn touch(&self, site: u32, key: Option<&Key>) {
        let mut touched = self.touched.borrow_mut();
        if let Some(touched) = param_of(site).and_then(|param| touched.get_mut(param as usize)) {
            touched.add(key);
        }
    }

    /// One of Luau's own functions changes a list.
    fn edit(&self, edit: Edit, calling: Calling<'t>, state: &mut State, lost: &mut Vec<u32>) {
        let call = calling.call;
        let new = match (edit, &call.args[..]) {
            (Edit::Insert, [.., value]) => {
                self.prepare(value, state);
                Some(self.make(value, state, lost).given())
            }
            _ => None,
        };
        let site = self.value(&call.args[0], state, lost).site();
        let Some((site, mut shape)) = site.and_then(|site| Some((site, state.table(site)?.clone()))) else {
            return lost.extend(new.iter().filter_map(Value::site));
        };
        self.touch(site, None);
        if !calling.is_alone {
            lost.extend(new.iter().filter_map(Value::site));
            return lost.push(site);
        }
        if edit == Edit::Clear {
            return Rc::make_mut(state).put(site, Shape::empty().into());
        }
        if self.edit_exactly(edit, call, Rc::make_mut(&mut shape), new.as_ref(), state, lost) {
            Rc::make_mut(state).put(site, shape);
            return;
        }
        let is_place = |(key, _): &&(Key, Value)| matches!(key, Key::Number(_));
        let places = || {
            let list = shape.list.iter().map(|list| &list.value);
            shape.fields.iter().filter(is_place).map(|(_, value)| value).chain([&shape.rest]).chain(list)
        };
        let nil = Value::kinds(NIL);
        // What each place of the list can have now, besides what it had before.
        let more = match (edit, call.args.len(), new) {
            (Edit::Insert, 2, Some(new)) => new,
            (Edit::Remove, 1, _) => nil,
            // They all move.
            (_, _, new) => {
                places().fold(new.unwrap_or(Value::NONE), |all, value| all.join(value, lost)).join(&nil, lost)
            }
        };
        if edit == Edit::Remove {
            // Somebody else gets one of them.
            lost.extend(places().filter_map(Value::site));
        }
        let one = Rc::make_mut(&mut shape);
        if edit == Edit::Insert && call.args.len() == 2 {
            // It goes behind everything that is certainly there.
            let there = |place: usize| !one.field(&Key::number(place as f64).expect("a place")).can(NILS);
            let first = (1..=FIELDS).find(|place| !there(*place)).unwrap_or(1);
            one.is_changed();
            one.spread((first as f64, f64::INFINITY), &more, 0, lost);
        } else if one.rest.is(NILS) && one.class.is_none() {
            // Whatever moves stays in the list, which begins at one.
            let places = one.fields.iter().filter_map(|(key, value)| match key {
                Key::Number(bits) if !value.is(NILS) => Some(f64::from_bits(*bits)),
                _ => None,
            });
            let first = one.list.as_ref().map_or(1.0, |list| list.lo.min(1.0));
            let last = places.fold(one.list.as_ref().map_or(1.0, |list| list.hi), f64::max);
            let first = one.fields.iter().fold(first, |first, (key, _)| match key {
                Key::Number(bits) => first.min(f64::from_bits(*bits)),
                Key::Text(_) => first,
            });
            one.is_changed();
            one.spread((first, last + 1.0), &more, 0, lost);
        } else {
            one.weaken(NUMBER, &more, lost);
        }
        Rc::make_mut(state).put(site, shape);
    }

    /// The same for a list of which everything is known, so each value has a certain place afterwards.
    fn edit_exactly(
        &self,
        edit: Edit,
        call: &Call,
        shape: &mut Shape,
        new: Option<&Value>,
        state: &State,
        lost: &mut Vec<u32>,
    ) -> bool {
        let Some(length) = shape.length() else { return false };
        let place = |at: usize| Key::number(at as f64).expect("a place");
        // "table.remove(list, i)": the place is known, or it isn't exact.
        let named = match (edit, &call.args[..]) {
            (Edit::Insert, [_, at, _]) | (Edit::Remove, [_, at]) => {
                let Some(at) = self.value(at, state, &mut Vec::new()).single_number() else { return false };
                if at.fract() != 0.0 || at < 1.0 || at > (length + 1) as f64 {
                    return false;
                }
                Some(at as usize)
            }
            _ => None,
        };
        let get = |shape: &Shape, at: usize| shape.field(&place(at)).clone();
        match edit {
            Edit::Insert if length < FIELDS => {
                let Some(new) = new.filter(|new| !new.can(NILS)) else { return false };
                let at = named.unwrap_or(length + 1);
                for to in (at..=length).rev() {
                    shape.set(place(to + 1), get(shape, to));
                }
                shape.set(place(at), new.clone());
            }
            Edit::Remove => {
                let at = named.unwrap_or(length);
                if (1..=length).contains(&at) {
                    // Somebody else gets it.
                    lost.extend(get(shape, at).site());
                    for to in at..length {
                        shape.set(place(to), get(shape, to + 1));
                    }
                    shape.set(place(length), Value::kinds(NIL));
                }
            }
            _ => return false,
        }
        true
    }

    /// Whether the function that certainly gets this argument of a call tells what happens to the table in it.
    fn takes(&self, call: &Expr, arg: &Expr) -> bool {
        let ExprKind::Call(call) = &call.kind else { return false };
        let at = call.args.iter().position(|one| std::ptr::eq(one.ungrouped(), arg));
        at.zip(self.certain_callee(call)).is_some_and(|(at, function)| self.is_param_followed(function, at))
    }

    fn is_param_followed(&self, function: FunctionId, at: usize) -> bool {
        at < PARAMS && self.acts.params[function].get(at).is_some_and(|param| self.acts.has_tables(*param))
    }

    /// The only function that a call can call, if every call of that one is known.
    fn certain_callee(&self, call: &Call) -> Option<FunctionId> {
        let ExprKind::Local(id) = call.func.kind else { return None };
        let function = self.acts.callee[id].filter(|_| call.method.is_none())?;
        let value = &self.fixed[id];
        let is_it = self.ast.locals[id].kind == LocalKind::Function
            || value.is(FUNCTION | NILS) && value.what == What::Function(function as u32);
        is_it.then_some(function)
    }

    /// What a function finds in a variable around it when it is called.
    fn seen_by(&self, variable: u32, calling: Calling, state: &State) -> Value {
        let is_there = |change: &Change| {
            change.variable == variable && change.start <= calling.span.start && calling.span.end <= change.end
        };
        // In "a, b = c, f()", 'a' can have its new value already.
        if calling.is_among_changes && self.paths.changes.iter().any(is_there) {
            return Value::ALL;
        }
        outside(self.get(state, variable))
    }

    /// A function of the script is called of which every call is known.
    fn call_own(&self, calling: Calling<'t>, state: &mut State, found: &mut Option<&mut Found>, lost: &mut Vec<u32>) {
        let call = calling.call;
        let callees = self.acts.callees(call);
        let most = callees.iter().map(|function| self.acts.params[*function].len()).max().unwrap_or(0);
        let certain = self.certain_callee(call);
        // The tables that go in, with the numbers of their parameters.
        let mut given: Vec<(u32, usize)> = Vec::new();
        // What somebody can reach who has what is in these tables, or one of the other arguments.
        let mut others = HashSet::default();
        let mut args: Vec<Value> = Vec::with_capacity(most);
        let last = call.args.len().wrapping_sub(1);
        for at in 0..most.max(call.args.len()) {
            let value = match call.args.get(at) {
                Some(arg) => self.value(arg, state, &mut Vec::new()),
                None if call.args.last().is_some_and(Expr::is_multi) => {
                    self.further(&call.args[last], at - last, state)
                }
                None => Value::kinds(NIL),
            };
            let arg = call.args.get(at);
            let is_followed = arg.is_some_and(|arg| arg.ungrouped().place().is_some())
                && certain.is_some_and(|function| self.is_param_followed(function, at));
            let table = value.site().filter(|_| is_followed).and_then(|site| Some((site, state.table(site)?)));
            // A table that is made for the call.
            let is_new = matches!(value.what, What::Fresh(_))
                || arg.is_some_and(|arg| matches!(arg.ungrouped().kind, ExprKind::Table(_)));
            if is_new && callees.iter().all(|function| self.is_param_followed(*function, at)) {
                let mut state = state.clone();
                let made = arg.map(|arg| self.make(arg, &mut state, &mut Vec::new()));
                if let Some(shape) = made.and_then(|made| made.site()).and_then(|site| state.table(site)) {
                    self.reach(arg.expect("it was made"), &state, &mut others);
                    args.push(Value { what: What::Fresh(alone(shape)), ..value }.given());
                    continue;
                }
            }
            args.push(if let Some((site, shape)) = table {
                given.push((site, at));
                let inside: Vec<u32> = shape.values().filter_map(Value::site).collect();
                let is_alone = |function: &FunctionId| {
                    self.acts.params[*function].get(at).is_some_and(|param| self.acts.leaves_inside_alone(*param))
                };
                let shape = if callees.iter().all(is_alone) {
                    frozen(shape, state, &mut vec![site])
                } else {
                    // Nobody follows these on the way.
                    lost.extend(&inside);
                    alone(shape)
                };
                reach_from(inside, state, &mut others);
                Value { what: What::Fresh(shape), ..value }.given()
            } else {
                if let Some(arg) = arg.filter(|_| certain.is_some()) {
                    self.reach(arg, state, &mut others);
                }
                outside(value).given()
            });
        }
        // The function can't know that two of its tables are the same one, or that one is in the other.
        for number in 0..given.len() {
            let (site, at) = given[number];
            if others.contains(&site) || given.iter().filter(|(other, _)| *other == site).count() > 1 {
                args[at].what = What::Open;
                lost.push(site);
            }
        }
        given.retain(|(site, _)| !lost.contains(site));
        if let Some(found) = found {
            for function in callees {
                let mut args = args[..self.acts.params[*function].len()].to_vec();
                let shared = self.shared.of(*function).iter();
                args.extend(shared.map(|(variable, _)| self.seen_by(*variable, calling, state)));
                found.calls.push((*function, args));
            }
        }
        let before = state.clone();
        for function in callees {
            let shared = self.shared.of(*function);
            if shared.is_empty() && given.is_empty() {
                continue;
            }
            self.asked.borrow_mut().push(*function);
            // If it never came back so far, nobody comes further than this. Once it does, this is looked at again.
            let leaves = self.turns.borrow().get(*function).and_then(|turn| turn.returns.leaves.clone());
            let Some(leaves) = leaves else {
                Rc::make_mut(state).is_waiting |= certain.is_some();
                continue;
            };
            for (at, (variable, _)) in shared.iter().enumerate().filter(|(_, (_, changes))| *changes) {
                let value = leaves.variables.get(at).cloned().unwrap_or(Value::ALL);
                self.change_from_call(*variable, value, certain.is_none(), calling, state);
            }
            for (site, at) in &given {
                let Some((shape, (after, touched))) =
                    before.table(*site).zip(leaves.tables.get(*at).and_then(Option::as_ref))
                else {
                    lost.push(*site);
                    continue;
                };
                let keys = match touched {
                    Touched::Some(keys) if keys.is_empty() => continue,
                    Touched::Some(keys) if shape.fields.len() + keys.len() <= FIELDS => Some(keys),
                    _ => None,
                };
                match keys {
                    Some(keys) => keys.iter().for_each(|key| self.touch(*site, Some(key))),
                    None => self.touch(*site, None),
                }
                if !calling.is_alone {
                    lost.push(*site);
                    continue;
                }
                let mut shape = shape.clone();
                match keys {
                    Some(keys) => {
                        let shape = Rc::make_mut(&mut shape);
                        keys.iter().for_each(|key| shape.set(key.clone(), after.field(key).clone()));
                    }
                    None => shape = after.clone(),
                }
                Rc::make_mut(state).put(*site, shape);
            }
        }
    }

    /// A call gives another value to a variable, or maybe doesn't.
    fn change_from_call(&self, variable: u32, value: Value, may_stay: bool, calling: Calling, state: &mut State) {
        let local = &self.ast.locals[variable as usize];
        // The same statement can use the value from before too: `count + next()`.
        let is_used = |place: &Use| {
            let (at, around, span) = (place.span.start, calling.around, calling.span);
            around.start <= at && at < around.end && !(span.start <= at && at < span.end)
        };
        let is_kept = may_stay || local.reads.iter().chain(&local.writes).any(is_used);
        let value = if is_kept { both(&value, &self.get(state, variable), false) } else { value };
        unlink(state, variable);
        set(state, variable, value);
    }

    /// Before a table is made again at the same place: whoever has the one from before has another table.
    fn prepare(&self, expr: &Expr, state: &mut State) {
        let mut forget = |site: u32| self.make_room(site, expr.span.start, state);
        match &expr.kind {
            ExprKind::Group(inner) => self.prepare(inner, state),
            ExprKind::Table(items) => {
                forget(expr.span.start);
                for item in items {
                    let (TableItem::Positional(value) | TableItem::Named(_, _, value) | TableItem::Keyed(_, value)) =
                        item;
                    self.prepare(value, state);
                }
            }
            _ => forget(expr.span.start | CALLED),
        }
    }

    /// The value of an expression whose tables are followed from here on. See [`Self::prepare`].
    fn make(&self, expr: &Expr, state: &mut State, lost: &mut Vec<u32>) -> Value {
        let (site, shape) = match &expr.kind {
            ExprKind::Group(inner) => return self.make(inner, state, lost),
            ExprKind::Table(items) => (expr.span.start, self.shape_of(items, state, lost).into()),
            ExprKind::Call(call) if crate::acts::is_clone(call) && !self.acts.replaced.contains("table") => {
                let value = self.value(&call.args[0], state, lost);
                let copy = value.site().and_then(|site| state.table(site)).filter(|shape| shape.class.is_none());
                let Some(shape) = copy.cloned().filter(|_| value.is(TABLE)) else {
                    // What is in it belongs to somebody else as well now.
                    if let Some(shape) = value.site().and_then(|site| state.table(site)) {
                        lost.extend(shape.values().filter_map(Value::site));
                    }
                    return outside(self.value(expr, state, lost));
                };
                let site = expr.span.start | CALLED;
                Rc::make_mut(state).put(site, shape);
                return Value::new(What::Site(site));
            }
            _ => {
                let value = self.value(expr, state, lost);
                return self.land(value, expr.span.start, 0, state);
            }
        };
        Rc::make_mut(state).put(site, shape);
        Value::new(What::Site(site))
    }

    /// If a call gave a table that nobody else has, it is followed from here on.
    fn land(&self, value: Value, call: u32, number: u32, state: &mut State) -> Value {
        let What::Fresh(shape) = &value.what else { return value };
        let site = (call & !SECOND) | (number * (SECOND & SECOND.wrapping_neg())) | CALLED;
        let shape = self.land_inner(shape, site, &mut 0, state);
        Rc::make_mut(state).put(site, shape);
        Value { what: What::Site(site), ..value }
    }

    /// The tables in it get numbers too, so that whatever changes one of them is seen.
    fn land_inner(&self, shape: &Rc<Shape>, outer: u32, count: &mut u32, state: &mut State) -> Rc<Shape> {
        let is_inner = |value: &Value| matches!(value.what, What::Fresh(_));
        if !shape.values().any(is_inner) {
            return shape.clone();
        }
        let mut one = |value: &Value| {
            let What::Fresh(inner) = &value.what else { return value.clone() };
            if outer & !(CALLED | SECOND) >= 1 << WITHIN || *count + 1 >= 1 << (28 - WITHIN) {
                return outside(value.clone());
            }
            *count += 1;
            let site = outer | *count << WITHIN;
            // There can be one from the last round of a loop.
            self.make_room(site, outer & ((1 << WITHIN) - 1), state);
            let inner = self.land_inner(inner, outer, count, state);
            Rc::make_mut(state).put(site, inner);
            Value { what: What::Site(site), ..value.clone() }
        };
        let fields = shape.fields.iter().map(|(key, value)| (key.clone(), one(value))).collect();
        Shape { fields, rest: outside(shape.rest.clone()), ..(**shape).clone() }.into()
    }

    /// The tables in a table that a parameter got get numbers too.
    fn land_param(&self, shape: &Rc<Shape>, param: u32, count: &mut usize, state: &mut State) -> Rc<Shape> {
        if !shape.values().any(|value| matches!(value.what, What::Fresh(_))) {
            return alone(shape);
        }
        let mut one = |value: &Value| {
            let What::Fresh(inner) = &value.what else { return outside(value.clone()) };
            *count += 1;
            let site = self.copies.borrow_mut().number(param, *count, u32::MAX);
            let inner = self.land_param(inner, param, count, state);
            Rc::make_mut(state).put(site, inner);
            Value { what: What::Site(site), ..value.clone() }
        };
        let fields = shape.fields.iter().map(|(key, value)| (key.clone(), one(value))).collect();
        Shape { fields, rest: outside(shape.rest.clone()), ..(**shape).clone() }.into()
    }

    fn shape_of(&self, items: &[TableItem], state: &mut State, lost: &mut Vec<u32>) -> Shape {
        let mut shape = Shape::empty();
        let mut count = 0.0;
        let mut is_whole = items.len() <= FIELDS;
        for (at, item) in items.iter().enumerate() {
            let (key, value) = match item {
                TableItem::Positional(value) => {
                    count += 1.0;
                    is_whole &= at + 1 < items.len() || !value.is_multi();
                    (Key::number(count), value)
                }
                TableItem::Named(name, _, value) => (Some(Key::Text(name.as_bytes().into())), value),
                TableItem::Keyed(key, value) => (self.value(key, state, lost).key(), value),
            };
            let value = self.make(value, state, lost).given();
            match key {
                Some(key) if is_whole => shape.set(key, value),
                _ => {
                    is_whole = false;
                    lost.extend(value.site());
                }
            }
        }
        if !is_whole {
            lost.extend(shape.fields.iter().filter_map(|(_, value)| value.site()));
            shape = Shape { rest: Value::ALL, ..Shape::empty() };
        }
        shape
    }

    fn given(&self, given: Given, change: &Change, state: &State, lost: &mut Vec<u32>) -> Value {
        match given {
            Given::Value(value) => self.value(value, state, lost),
            Given::Nothing => Value::kinds(UNSET),
            Given::Missing => Value::kinds(NIL),
            Given::Function(id) => Value::new(What::Function(id as u32)),
            Given::Further(value, number) => self.further(value, number, state),
            Given::Adds(op, value) => {
                let before = self.get(state, change.variable);
                self.calculate(op, &before, &self.value(value, state, lost))
            }
            Given::Counted(from, to, step) => {
                let step = step.map_or(Value::number(1.0), |step| self.value(step, state, lost));
                let value = Value::counted(&self.value(from, state, lost), &self.value(to, state, lost), &step);
                if value.is_none() && self.borrowed[change.variable as usize] {
                    Value::kinds(NUMBER)
                } else {
                    value
                }
            }
            Given::Looped(list, number) => self.looped(list, number, state),
        }
    }

    /// What a loop gives: the names of the fields first, and then the values. Here the list is as it is in each round.
    fn looped(&self, list: Option<&Expr>, number: usize, state: &State) -> Value {
        let unknown = Value::kinds(if number == 0 { ANY & !NILS } else { ANY });
        let Some(list) = list.filter(|_| number < 2) else { return unknown };
        let (list, is_list) = match &list.kind {
            ExprKind::Call(call) => match &call.args[..] {
                [table] if call.method.is_none() && self.is_builtin(&call.func, "ipairs") => (table, true),
                [table] if call.method.is_none() && self.is_builtin(&call.func, "pairs") => (table, false),
                _ => return unknown,
            },
            _ => (list, false),
        };
        // "ipairs" counts, whatever is in the list.
        if is_list && number == 0 {
            return Value::range(Range { lo: 1.0, hi: f64::INFINITY, nan: false });
        }
        let mut lost = Vec::new();
        let written;
        let value = self.value(list, state, &mut lost);
        let shape = if let ExprKind::Table(items) = &list.ungrouped().kind {
            written = self.shape_of(items, &mut state.clone(), &mut lost);
            &written
        } else {
            match (&value.what, self.shape(&value, state)) {
                // A function or an object would give something else.
                (What::Site(_) | What::Fixed(_) | What::Import(_), Some(shape))
                    if !value.can(FUNCTION | OTHER) && shape.class.is_none() =>
                {
                    shape
                }
                _ => return unknown,
            }
        };
        let places = || shape.fields.iter().filter(|(key, _)| matches!(key, Key::Number(_))).map(|(_, value)| value);
        let found = match (number, is_list) {
            (0, _) => shape.keys().unwrap_or(unknown.clone()),
            (_, true) => {
                let rest = shape.list.as_ref().map_or(&shape.rest, |list| &list.value).clone();
                places().fold(rest, |all, value| all.join(value, &mut lost)).only(!NILS)
            }
            _ => shape.some_field(&mut lost).only(!NILS),
        };
        // An empty list has no round. Whoever writes a loop for it still means something, so this says nothing.
        if found.is_none() {
            return unknown;
        }
        // What is in one of these stays as it is too.
        if matches!(value.what, What::Fixed(_) | What::Import(_)) && !matches!(found.what, What::Site(_)) {
            return found;
        }
        outside(found)
    }

    /// One of the results of a call after the first one, which is number 0. A table that is new isn't followed from here,
    /// so nothing may be said about what is in it: the next line can change that.
    fn further(&self, expr: &Expr, number: usize, state: &State) -> Value {
        if let ExprKind::Vararg = expr.kind {
            return self.further_argument(number);
        }
        outside(self.exact_further(expr, number, state))
    }

    /// The same for somebody who follows a table that is new.
    fn exact_further(&self, expr: &Expr, number: usize, state: &State) -> Value {
        let ExprKind::Call(call) = &expr.kind else { return self.further(expr, number, state) };
        if let Some(outcome) = self.work_out(call, None, state) {
            if let Outcome::Known(values) | Outcome::MayFail(values, _) = &*outcome {
                let value = values.get(number).cloned().unwrap_or(Value::kinds(NIL));
                // Two of them can be the same table.
                let is_only = values.iter().filter(|value| value.can(TABLE)).count() == 1;
                return if is_only { value } else { outside(value) };
            }
        }
        self.results(call, state).map_or(Value::ALL, |returns| returns.get(number).clone())
    }

    /// One of the arguments that `...` stands for, if this is about one certain call.
    fn further_argument(&self, number: usize) -> Value {
        let within = self.within.borrow();
        let Some((id, args)) = within.last().filter(|(id, _)| *id == self.current.get()) else { return Value::ALL };
        args.get(self.acts.params[*id].len() + number).cloned().unwrap_or(Value::kinds(NIL))
    }

    /// `a + b` and the like. What is known exactly, the interpreter works out.
    fn calculate(&self, op: BinOp, a: &Value, b: &Value) -> Value {
        // Joining texts isn't calculating, for a test that has something else behind the door.
        if self.help.mode != Mode::Off && !(op == BinOp::Concat && self.calc.is_wrong()) {
            if let (Some(one), Some(other)) = (Input::plain(a), Input::plain(b)) {
                if let Some(value) = self.operate(Operator::Two(op), &[vec![one], vec![other]]) {
                    return value;
                }
            }
        }
        Value::calculate(op, a, b, &self.calc)
    }

    fn operate(&self, op: Operator, inputs: &[Vec<Input>]) -> Option<Value> {
        let ask = Ask { work: Work::Operator(op), inputs: Some(inputs), is_certain: true, effects: 0 };
        match &*self.room.borrow_mut().ask(&ask) {
            Outcome::Known(values) => values.first().cloned(),
            _ => None,
        }
    }

    /// One of the results of a call, if the interpreter can tell it.
    fn worked_out(&self, call: &Call, number: usize, state: &State) -> Option<Value> {
        let value = one_of(&*self.work_out(call, None, state)?, number)?;
        Some(self.or_known(value, call, number, state))
    }

    /// If the interpreter only says "a table", because the function got it from somewhere, somebody may know which one.
    fn or_known(&self, value: Value, call: &Call, number: usize, state: &State) -> Value {
        if !value.is(TABLE) || value.what != What::Open {
            return value;
        }
        let known = self.results(call, state).map(|returns| returns.get(number).clone());
        known
            .filter(|known| matches!(known.what, What::Import(_) | What::Site(_)))
            .map_or(value, |known| Value { kinds: TABLE, ..known })
    }

    /// Whether a call of a function of the script neither changes nor keeps nor gives back a table that it gets.
    fn leaves_alone(&self, call: &Expr, state: &State) -> bool {
        let ExprKind::Call(call) = &call.kind else { return false };
        let is_open = |value: &Value| match &value.what {
            What::Fresh(shape) => shape.fields.iter().any(|(_, value)| value.can(TABLE)),
            _ => value.can(TABLE),
        };
        match self.work_out(call, None, state).as_deref() {
            Some(Outcome::Known(values) | Outcome::MayFail(values, _)) => !values.iter().any(is_open),
            _ => false,
        }
    }

    /// Asks the closed room about a call, if it is one that a room may know something about. "object" is what a method
    /// belongs to, if that is known already.
    fn work_out(&self, call: &Call, object: Option<&Value>, state: &State) -> Option<Rc<Outcome>> {
        // The list isn't what it was before any more.
        if self.help.mode == Mode::Off || Edit::of(call).is_some() {
            return None;
        }
        let (name, root) = match (&call.method, &call.func.kind) {
            (None, ExprKind::Local(_) | ExprKind::Index(..)) if self.help.mode >= Mode::Balanced => {
                return self.call_foreign(call, state).or_else(|| self.call_piece(call, state));
            }
            (Some((method, _)), _) => (allowed("string", method), "string"),
            (None, ExprKind::Global(function)) => (allowed("", function), &**function),
            (None, ExprKind::Field(library, function, _)) => match &library.kind {
                ExprKind::Global(library) => (allowed(library, function), &**library),
                _ => return self.call_foreign(call, state),
            },
            _ => return None,
        };
        let name = name.filter(|name| !matches!(*name, "pairs" | "ipairs"))?;
        let mut lost = Vec::new();
        let mut effects = 0;
        let mut inputs = Some(Vec::new());
        if call.method.is_some() {
            // Only what is certainly a text has the functions of texts. Zero values means that nobody comes here.
            let text = object.cloned().unwrap_or_else(|| self.value(&call.func, state, &mut lost));
            if !text.is(TEXT) {
                return None;
            }
            inputs = self.inputs_of(&text, state).map(|one| vec![one]);
        }
        let more = self.inputs(&call.args, state, false, &mut effects)?;
        let inputs = inputs.zip(more).map(|(mut inputs, more)| {
            inputs.extend(more);
            inputs
        });
        if inputs.is_none() && !self.is_detailed {
            return None;
        }
        let is_certain = self.functions().is_builtin(root);
        let ask = Ask { work: Work::Library(name), inputs: inputs.as_deref(), is_certain, effects };
        let outcome = self.room.borrow_mut().ask(&ask);
        self.note(call, name, &outcome);
        Some(outcome)
    }

    /// The same for a function that a module gives. What it does besides giving back a value was looked at there.
    fn call_foreign(&self, call: &Call, state: &State) -> Option<Rc<Outcome>> {
        if self.help.imports.as_ref().is_none_or(|imports| imports.is_empty()) {
            return None;
        }
        let What::Foreign(foreign) = self.value(&call.func, state, &mut Vec::new()).what else { return None };
        let mut effects = 0;
        let inputs = self.inputs(&call.args, state, true, &mut effects)?;
        if inputs.is_none() && !self.is_detailed {
            return None;
        }
        let ask = Ask { work: Work::Foreign(&foreign), inputs: inputs.as_deref(), is_certain: true, effects };
        let outcome = self.room.borrow_mut().ask(&ask);
        let name = match &call.func.kind {
            ExprKind::Local(id) => &*self.ast.locals[*id].name,
            ExprKind::Field(_, name, _) => name,
            _ => "",
        };
        self.note(call, name, &outcome);
        Some(outcome)
    }

    fn functions(&self) -> &Functions<'t> {
        self.functions.get_or_init(|| Functions::new(self.ast))
    }

    /// Writes down what the room says about a calculation, also if it didn't run.
    fn note_operator(&self, expr: &Expr, op: Operator, sides: &[&Value], state: &State) {
        if !self.is_detailed || self.help.mode == Mode::Off || sides.iter().any(|side| side.is_none()) {
            return;
        }
        let inputs: Option<Vec<_>> = sides.iter().map(|side| Some(vec![self.input(side, state, 0)?])).collect();
        // A table can have a metatable, unless all of it is known.
        let hidden = inputs.is_none() && sides.iter().any(|side| side.can(TABLE | OTHER));
        let effects = if hidden { effects::HIDDEN } else { 0 };
        let ask = Ask { work: Work::Operator(op), inputs: inputs.as_deref(), is_certain: true, effects };
        let outcome = self.room.borrow_mut().ask(&ask);
        self.write_evaluation(expr.span, op.name(), &outcome);
    }

    fn note(&self, call: &Call, what: &str, outcome: &Rc<Outcome>) {
        let end = call.args.last().map_or(call.name_at(), |arg| arg.span.end);
        self.write_evaluation(Span { start: call.func.span.start, end }, what, outcome);
    }

    fn write_evaluation(&self, span: Span, what: &str, outcome: &Rc<Outcome>) {
        if self.is_detailed {
            let one = Evaluation { span, what: what.to_owned(), outcome: outcome.clone() };
            self.asks.borrow_mut().insert((span.start, span.end), one);
        }
    }

    /// See [`Piece::fields_of`].
    fn fields_of(&self, piece: &Piece<'t>, table: LocalId) -> Option<Rc<[&'t str]>> {
        let mut all = self.fields_of.borrow_mut();
        all.entry((piece.id, table)).or_insert_with(|| piece.fields_of(table).map(Into::into)).clone()
    }

    /// The same for a function of the script.
    fn call_piece(&self, call: &Call, state: &State) -> Option<Rc<Outcome>> {
        // The variables aren't known before the functions had their turns.
        let What::Function(id) = self.value(&call.func, state, &mut Vec::new()).what else { return None };
        let id = id as usize;
        let find = || {
            let piece = self.functions().piece(id)?;
            // Nobody has to look at the arguments for one that will be refused.
            let can_run = piece.operations.iter().all(|name| crate::room::is_known(name));
            (can_run || self.is_detailed).then(|| Rc::new(piece))
        };
        let piece = self.pieces.borrow_mut().entry(id).or_insert_with(find).clone()?;
        let mut effects = 0;
        let inputs = self.inputs(&call.args, state, true, &mut effects)?;
        if inputs.is_none() && !self.is_detailed {
            return None;
        }
        let input = |id: &LocalId| {
            let value = &self.fixed[*id];
            // The rest of a table doesn't matter for a function that only reads some of it.
            self.input(value, state, 0).or_else(|| self.part(value, self.fields_of(&piece, *id).as_deref()?, state))
        };
        let known: Option<Vec<Input>> = piece.known.iter().map(input).collect();
        if known.is_none() && !self.is_detailed {
            return None;
        }
        let Some(done) = &self.help.effects else {
            self.wants_functions.set(true);
            return None;
        };
        effects |= done[id];
        let work = Work::Function(&piece, &self.ast.locals, known.as_deref());
        let ask = Ask { work, inputs: inputs.as_deref(), is_certain: true, effects };
        let outcome = self.room.borrow_mut().ask(&ask);
        let name = if let ExprKind::Local(id) = call.func.kind { &*self.ast.locals[id].name } else { "" };
        self.note(call, name, &outcome);
        Some(outcome)
    }

    /// What goes into a call, for each argument all that it can be. Nothing at all if nobody comes here so far, and
    /// nothing in it if something isn't known. `effects` gets what can happen with that.
    #[allow(clippy::option_option)]
    fn inputs(
        &self,
        args: &[Expr],
        state: &State,
        is_own: bool,
        effects: &mut Effects,
    ) -> Option<Option<Vec<Vec<Input>>>> {
        let mut inputs = Some(Vec::with_capacity(args.len()));
        for (at, arg) in args.iter().enumerate() {
            let mut lost = Vec::new();
            if at + 1 == args.len() && arg.is_multi() {
                // How many values come out of it matters.
                let outcome =
                    if let ExprKind::Call(call) = &arg.kind { self.work_out(call, None, state) } else { None };
                if let Some(Outcome::Known(values)) = outcome.as_deref() {
                    if is_own || values.len() == 1 {
                        let more: Option<Vec<_>> = values.iter().map(|value| self.inputs_of(value, state)).collect();
                        inputs = inputs.zip(more).map(|(mut inputs, more)| {
                            inputs.extend(more);
                            inputs
                        });
                        continue;
                    }
                }
                if self.value(arg, state, &mut lost).is_none() {
                    return None;
                }
                inputs = None;
                continue;
            }
            let (value, input) = if let ExprKind::Table(_) = arg.ungrouped().kind {
                let mut state = state.clone();
                let value = self.make(arg, &mut state, &mut lost);
                let input = self.inputs_of(&value, &state);
                (value, input)
            } else {
                let value = self.value(arg, state, &mut lost);
                let input = self.inputs_of(&value, state);
                (value, input)
            };
            if value.is_none() {
                return None;
            }
            if input.is_none() {
                // A function would be called, and a table can have a metatable.
                *effects |= if value.can(FUNCTION) { effects::UNKNOWN } else { 0 };
                *effects |= if value.can(TABLE | OTHER) { effects::HIDDEN } else { 0 };
            }
            inputs = inputs.zip(input).map(|(mut inputs, input)| {
                inputs.push(input);
                inputs
            });
        }
        Some(inputs)
    }

    /// All that a value can be, if that is only a few.
    fn inputs_of(&self, value: &Value, state: &State) -> Option<Vec<Input>> {
        if value.is(TABLE) {
            return self.input(value, state, 0).map(|one| vec![one]);
        }
        let most = self.room.borrow().bounds().ways;
        Input::each(value, most)
    }

    fn input(&self, value: &Value, state: &State, depth: usize) -> Option<Input> {
        if !value.is(TABLE) {
            return Input::plain(value);
        }
        // A table can be in itself.
        if depth > 5 {
            return None;
        }
        let shape = self.shape(value, state).filter(|shape| shape.is_whole())?;
        let same = match &value.what {
            What::Site(site) => Some(Same::Site(*site)),
            What::Fixed(shape) => Some(Same::Shape(Rc::as_ptr(shape) as usize)),
            What::Import(import) => Some(Same::Shape(Rc::as_ptr(&import.shape) as usize)),
            _ => None,
        };
        let there = shape.fields.iter().filter(|(_, value)| !value.is(NILS));
        let fields: Option<Vec<_>> =
            there.map(|(key, value)| Some((key.clone(), self.input(value, state, depth + 1)?))).collect();
        Some(Input::Table(same, fields?.into()))
    }

    /// A table that only has these fields.
    fn part(&self, value: &Value, names: &[&str], state: &State) -> Option<Input> {
        let shape = if value.is(TABLE) { self.shape(value, state)? } else { return None };
        if shape.class.is_some() {
            return None;
        }
        let mut fields = Vec::new();
        for name in names {
            let key = Key::Text(name.as_bytes().into());
            match shape.fields.iter().find(|(other, _)| *other == key) {
                Some((_, value)) if value.is(NILS) => {}
                Some((_, value)) => fields.push((key, self.input(value, state, 1)?)),
                None if shape.is_whole() => {}
                None => return None,
            }
        }
        Some(Input::Table(None, fields.into()))
    }

    /// The value for something that a module gives. Every table and every function is only made once.
    fn imported(&self, gift: &Gift) -> Value {
        let print = match gift {
            Gift::Some(kinds) => return Value::kinds(*kinds),
            Gift::Number(number) => return Value::number(*number),
            Gift::Text(text) => return Value::text((&**text).into()),
            Gift::Module(_) => return Value::ALL,
            Gift::Table(gifts) => gifts.print,
            Gift::Function(snippet) => snippet.print,
            Gift::Gives(results) => results.print,
            Gift::Or(kinds, table) => {
                let value = self.imported(table);
                return Value { kinds: value.kinds | kinds, ..value };
            }
            Gift::New(gifts) => gifts.print,
        };
        if let Some(value) = self.help.imported.borrow().get(&print) {
            return value.clone();
        }
        let value = match gift {
            Gift::Table(gifts) => {
                let field = |(name, field): &(Name, Field)| (Key::of(name), self.imported(&field.gift));
                let fields = gifts.fields.iter().map(field).collect();
                let rest = if gifts.is_open { Value::ALL } else { Value::kinds(NIL) };
                let shape = Shape { fields, rest, ..Shape::empty() }.into();
                Value::new(What::Import(Import { shape, gifts: gifts.clone() }.into()))
            }
            Gift::Function(snippet) => match Foreign::new(snippet) {
                Some(foreign) => Value::new(What::Foreign(foreign.into())),
                None => Value::kinds(FUNCTION),
            },
            Gift::Gives(results) => {
                let returns = self.given_back(results);
                Value::new(What::Gives(Gives { returns, results: results.clone() }.into()))
            }
            Gift::New(gifts) => {
                let field = |(name, field): &(Name, Field)| (Key::of(name), self.imported(&field.gift));
                let rest = if gifts.is_open { Value::ALL } else { Value::kinds(NIL) };
                let class = match &gifts.class {
                    None => None,
                    Some(Class::Table(class)) => {
                        let fields = class.fields.iter().map(field).collect();
                        let rest = if class.is_open { Value::ALL } else { Value::kinds(NIL) };
                        Some(Shape { fields, rest, ..Shape::empty() }.into())
                    }
                    Some(Class::Own) => Some(Shape { rest: Value::ALL, ..Shape::empty() }.into()),
                };
                let fields = gifts.fields.iter().map(field).collect();
                Value::new(What::Fresh(Shape { fields, rest, class, ..Shape::empty() }.into()))
            }
            _ => Value::ALL,
        };
        self.help.imported.borrow_mut().insert(print, value.clone());
        value
    }

    /// What a function of a module returns.
    fn given_back(&self, results: &Results) -> Returns {
        let case = |case: &[Gift; RESULTS]| case.each_ref().map(|gift| self.imported(gift));
        let mut returns = Returns::one(case(&results.first), Value::ALL);
        returns.cases = results.cases.iter().map(case).collect();
        if let Some(others) = results.gives_self {
            returns.first[0] = Value::kinds(TABLE | others);
            returns.cases = [].into();
            returns.same = Some(0);
        }
        returns
    }

    /// What a call returns, if that is known: the results of a function of this script, or what "pcall" and "assert"
    /// make of them.
    fn results(&self, call: &Call, state: &State) -> Option<Returns> {
        let mut returns = self.any_results(call, state)?;
        // "return self": it is the table that went in.
        if let Some(param) = returns.same.take() {
            let given = match (&call.method, param) {
                (Some(_), 0) => Some(&call.func),
                (Some(_), param) => call.args.get(param as usize - 1),
                (None, param) => call.args.get(param as usize),
            };
            let value = given.map(|given| self.value(given, state, &mut Vec::new()));
            if let Some(site) = value.and_then(|value| value.site()).filter(|_| returns.first[0].can(TABLE)) {
                returns.first[0].what = What::Site(site);
            }
        }
        Some(returns)
    }

    fn any_results(&self, call: &Call, state: &State) -> Option<Returns> {
        if let Some(returns) = self.gave.borrow().get(&call.func.span.end) {
            return Some(returns.clone());
        }
        if call.method.is_some() {
            return None;
        }
        let ExprKind::Global(name) = &call.func.kind else {
            return self.returns_of(&self.own_function(&call.func, state));
        };
        if self.acts.replaced.contains(&**name) {
            return None;
        }
        match (&**name, &call.args[..]) {
            ("pcall" | "xpcall", [function, ..]) => {
                let function = self.value(function, state, &mut Vec::new());
                let returns = self
                    .returns_of(&function)
                    .unwrap_or(Returns::one(Case::from([const { Value::ALL }; RESULTS]), Value::ALL));
                if returns.is_none() {
                    return Some(returns);
                }
                // The message of an error can be anything, also nil.
                let rest = || if &**name == "pcall" { Value::kinds(NIL) } else { Value::ALL };
                let fails = Returns::one([Value::bool(false), Value::ALL, rest(), rest()], rest());
                Some(returns.after(&Value::bool(true)).with(&fails, false))
            }
            ("assert", [Expr { kind: ExprKind::Call(inner), .. }]) => Some(self.results(inner, state)?.that_hold()),
            _ => None,
        }
    }

    fn first_result(&self, call: &Call, state: &State) -> Value {
        self.results(call, state)
            .map_or(Value::ALL, |mut returns| std::mem::replace(&mut returns.first[0], Value::NONE))
    }

    /// What a function of this script returns.
    fn returns_of(&self, function: &Value) -> Option<Returns> {
        match &function.what {
            What::Gives(gives) => return Some(gives.returns.clone()),
            What::Foreign(foreign) => return foreign.snippet.gives.as_ref().map(|results| self.given_back(results)),
            _ => {}
        }
        let What::Function(id) = function.what else { return None };
        let turns = self.turns.borrow();
        let turn = turns.get(id as usize)?;
        self.asked.borrow_mut().push(id as usize);
        Some(turn.returns.clone())
    }

    /// What is in a table.
    fn shape<'v>(&self, value: &'v Value, state: &'v State) -> Option<&'v Shape> {
        match &value.what {
            What::Site(site) => state.table(*site).map(|shape| &**shape),
            What::Fixed(shape) | What::Fresh(shape) => Some(shape),
            What::Import(import) => Some(&import.shape),
            _ => None,
        }
    }

    fn field(&self, object: &Expr, key: Option<Key>, state: &State, lost: &mut Vec<u32>) -> Value {
        let object = self.value(object, state, lost);
        // Everything else has no fields, so a run stops there.
        match self.shape(&object, state) {
            Some(shape) if !object.can(TEXT | OTHER) => match key {
                Some(key) => shape.field(&key).clone(),
                None => shape.some_field(lost),
            },
            _ if object.is_none() => Value::NONE,
            _ => match (&object.what, key) {
                (What::Object(class, _), Some(Key::Text(name))) if object.can(OTHER) && object.is(OTHER | NIL) => {
                    std::str::from_utf8(&name).map_or(Value::ALL, |name| member_of(class, name))
                }
                _ => Value::ALL,
            },
        }
    }

    /// What a method of Roblox gives that is called like any other function: `local wait = part.WaitForChild`.
    fn gets_from(&self, class: &str, name: &str, args: &[Expr], state: &State) -> Value {
        if name == "GetService" {
            let service = args.get(1).map(|name| self.value(name, state, &mut Vec::new()));
            let service = service.as_ref().and_then(Value::single_text).and_then(|name| std::str::from_utf8(name).ok());
            return service.map_or(Value::ALL, |name| Value::new(What::Object(name.into(), true)));
        }
        result_of(class, name)
    }

    /// Whether a global is what Luau and Roblox made it.
    fn is_builtin(&self, expr: &Expr, wanted: &str) -> bool {
        matches!(&expr.kind, ExprKind::Global(name) if &**name == wanted && !self.acts.replaced.contains(wanted))
    }

    fn call(&self, call: &Call, state: &State, lost: &mut Vec<u32>) -> Value {
        // Looked at once: in "text:lower():upper():rep(2)" each call has another one in front.
        let object = call.method.as_ref().map(|_| self.value(&call.func, state, lost));
        let worked_out = match &object {
            Some(object) if !object.is(TEXT) => None,
            Some(object) => self.work_out(call, Some(object), state).and_then(|outcome| one_of(&outcome, 0)),
            None => self.worked_out(call, 0, state),
        };
        if let Some(value) = worked_out {
            return value;
        }
        let named = |arg: Option<&Expr>| match arg.map(|arg| &arg.kind) {
            Some(ExprKind::Str(name)) => std::str::from_utf8(name).ok().map(|name| What::Object(name.into(), true)),
            _ => None,
        };
        match (&call.func.kind, &call.method) {
            (ExprKind::Local(_), None) => match self.value(&call.func, state, lost).what {
                What::Method(class, name) => self.gets_from(class, name, &call.args, state),
                _ => self.first_result(call, state),
            },
            (ExprKind::Call(_), None) => self.first_result(call, state),
            (_, Some(_)) if self.gave.borrow().contains_key(&call.func.span.end) => self.first_result(call, state),
            (ExprKind::Global(name), None)
                if &**name == "setmetatable"
                    && !self.acts.replaced.contains("setmetatable")
                    && call.args.len() == 2 =>
            {
                let table = &call.args[0];
                if table.place().is_some() {
                    return self.value(table, state, lost);
                }
                let ExprKind::Table(items) = &table.ungrouped().kind else { return Value::ALL };
                let shape = self.shape_of(items, &mut state.clone(), &mut Vec::new());
                match self.with_class(&alone(&shape.into()), &call.args[1]) {
                    Some(shape) => Value::new(What::Fresh(shape.into())),
                    None => Value::kinds(TABLE),
                }
            }
            (ExprKind::Global(_), Some((method, _))) if &**method == "GetService" => {
                named(call.args.first()).filter(|_| self.is_builtin(&call.func, "game")).map_or(Value::ALL, Value::new)
            }
            // Without the object the call fails, and nothing comes after it.
            (_, Some((method, _))) => match object.filter(|object| object.can(OTHER) && object.is(OTHER | NIL)) {
                // The name says of which class it is. One that isn't on the list is newer than the list.
                Some(Value { what: What::Object(..), .. })
                    if matches!(call.args.first().map(|arg| &arg.kind), Some(ExprKind::Str(name)) if !is_class(name))
                        && NAMES_CLASS.contains(&&**method) =>
                {
                    Value::ALL
                }
                Some(Value { what: What::Object(class, _), .. }) => result_of(&class, method),
                _ => Value::ALL,
            },
            (ExprKind::Global(name), None) if !self.acts.replaced.contains(&**name) => {
                match (&**name, &call.args[..]) {
                    ("tostring", [value]) => self.value(value, state, lost).shown(&self.calc),
                    ("pcall" | "xpcall" | "assert", _) => self.first_result(call, state),
                    ("type" | "typeof", [value, ..]) => {
                        let value = self.value(value, state, lost);
                        let sorts = [
                            (NILS, "nil"),
                            (TRUE | FALSE, "boolean"),
                            (NUMBER, "number"),
                            (TEXT, "string"),
                            (TABLE, "table"),
                            (FUNCTION, "function"),
                        ];
                        let sort = sorts.iter().find(|(kinds, _)| !value.is_none() && value.is(*kinds));
                        sort.map_or(Value::kinds(TEXT), |(_, name)| Value::text(name.as_bytes().into()))
                    }
                    ("tick" | "time", _) => Value::kinds(NUMBER),
                    ("print" | "warn", _) => Value::kinds(NIL),
                    ("require", [module]) => {
                        let field = self.help.imports.as_ref().and_then(|all| all.get(&call.func.span.start));
                        if let Some(field) =
                            field.filter(|_| !state.is_doubtful && self.functions().is_builtin("require"))
                        {
                            return self.imported(&field.gift);
                        }
                        module_name(module).map_or(Value::ALL, |name| Value::new(What::Module(name)))
                    }
                    ("tonumber", [_, ..]) => Value::kinds(NUMBER | NIL),
                    _ => Value::ALL,
                }
            }
            (ExprKind::Field(library, name, _), None) => match (&library.kind, &**name) {
                (ExprKind::Global(library), _) if self.acts.replaced.contains(&**library) => Value::ALL,
                (ExprKind::Global(library), name) => match (&**library, name) {
                    // "Instance.new(class)" makes something, whatever its class is.
                    ("Instance", "new") => {
                        Value::new(named(call.args.first()).unwrap_or(What::Object("Instance".into(), false)))
                    }
                    ("math", "random") => match &call.args[..] {
                        [from, to] if !to.is_multi() => {
                            let (from, to) = (self.value(from, state, lost), self.value(to, state, lost));
                            Value::counted(&from, &to, &Value::number(1.0))
                        }
                        _ => Value::kinds(NUMBER),
                    },
                    (
                        "math",
                        "floor" | "ceil" | "round" | "abs" | "sqrt" | "max" | "min" | "clamp" | "sin" | "cos" | "tan",
                    )
                    | ("math", "rad" | "deg" | "exp" | "log" | "pow" | "sign" | "fmod" | "noise")
                    | ("os", "clock" | "time")
                    | ("string", "len")
                    | ("buffer", "len")
                    | ("task", "wait") => Value::kinds(NUMBER),
                    ("string", "format" | "sub" | "rep" | "lower" | "upper" | "reverse" | "char")
                    | ("table", "concat")
                    | ("buffer", "tostring" | "readstring")
                    | ("coroutine", "status") => Value::kinds(TEXT),
                    ("table", "create" | "pack") | ("string", "split") => Value::kinds(TABLE),
                    // "list = table.insert(list, item)": they change the list and give nothing back.
                    ("table", "insert" | "sort" | "clear") | ("task", "cancel") => Value::kinds(NIL),
                    ("buffer", "create" | "fromstring")
                    | ("coroutine", "create" | "running")
                    | ("task", "spawn" | "defer" | "delay") => Value::kinds(OTHER),
                    _ => Value::ALL,
                },
                // "Shop.find(item)", with a function of this script or of another one
                _ => self.first_result(call, state),
            },
            _ => Value::ALL,
        }
    }

    /// What an expression can be. If a table comes out that can't be followed any more, it is in `lost`.
    fn value(&self, expr: &Expr, state: &State, lost: &mut Vec<u32>) -> Value {
        match &expr.kind {
            ExprKind::Nil => Value::kinds(NIL),
            ExprKind::Bool(is) => Value::bool(*is),
            ExprKind::Number(number) => Value::number(*number),
            ExprKind::Str(text) => Value::text(text.clone()),
            ExprKind::Table(_) => Value::kinds(TABLE),
            ExprKind::Function(func) => Value::new(What::Function(func.id as u32)),
            ExprKind::Group(inner) | ExprKind::Let(_, inner) => self.value(inner, state, lost),
            ExprKind::Local(id) => self.get(state, *id as u32).given(),
            ExprKind::Field(object, name, _) if &**name == "huge" && self.is_builtin(object, "math") => {
                Value::number(f64::INFINITY)
            }
            ExprKind::Field(object, name, _)
                if matches!(&object.kind, ExprKind::Global(library)
                    if !self.acts.replaced.contains(&**library) && is_library_function(library, name)) =>
            {
                Value::kinds(FUNCTION)
            }
            ExprKind::Field(object, name, _) => {
                self.field(object, Some(Key::Text(name.as_bytes().into())), state, lost)
            }
            ExprKind::Index(object, key) => {
                let key = self.value(key, state, lost).key();
                self.field(object, key, state, lost)
            }
            ExprKind::Call(call) => self.call(call, state, lost),
            ExprKind::Interp(texts, values) => {
                let mut all = Value::text(texts[0].clone());
                for (value, text) in values.iter().zip(&texts[1..]) {
                    let value = self.value(value, state, lost).shown(&self.calc);
                    if value.is_none() {
                        return value;
                    }
                    all = self.calculate(BinOp::Concat, &all, &value);
                    all = self.calculate(BinOp::Concat, &all, &Value::text(text.clone()));
                }
                all
            }
            ExprKind::Unary(UnOp::Not, inner) => {
                let value = self.value(inner, state, lost);
                if value.is_none() {
                    return value;
                }
                Value::answer(value.holds().map(|is| !is))
            }
            ExprKind::Unary(UnOp::Neg, inner) => {
                let value = self.value(inner, state, lost);
                Value::negated(&value, &self.calc)
            }
            ExprKind::Unary(UnOp::Len, inner) => {
                let value = self.value(inner, state, lost);
                if self.help.mode != Mode::Off && value.is(TEXT | TABLE) {
                    let known = self.inputs_of(&value, state).filter(|inputs| inputs.len() == 1);
                    if let Some(length) = known.and_then(|inputs| self.operate(Operator::One(UnOp::Len), &[inputs])) {
                        return length;
                    }
                }
                match value.kinds {
                    0 => Value::NONE,
                    _ if value.can(OTHER) => Value::ALL,
                    _ if value.is(TEXT) => Value::range(Range { lo: 0.0, hi: f64::INFINITY, nan: false }),
                    _ => Value::kinds(NUMBER),
                }
            }
            ExprKind::Binary(op @ (BinOp::And | BinOp::Or), a, b) => {
                let one = self.value(a, state, lost);
                let is_yes = if *op == BinOp::And { NO } else { !NO };
                if one.is(is_yes) {
                    return one;
                }
                let other = self.value(b, state, lost);
                if !one.can(is_yes) {
                    lost.extend(one.site());
                    return if one.is_none() { one } else { other };
                }
                let site = one.site();
                let stays = one.only(is_yes);
                lost.extend(site.filter(|_| stays.site().is_none()));
                stays.join(&other, lost)
            }
            ExprKind::Binary(op, a, b) => {
                let (one, other) = (self.value(a, state, lost), self.value(b, state, lost));
                let answer = match op {
                    _ if one.is_none() || other.is_none() => return Value::NONE,
                    BinOp::Eq => one.is_equal(&other),
                    BinOp::Ne => one.is_equal(&other).map(|is| !is),
                    BinOp::Lt => one.is_below(&other, false),
                    BinOp::Le => one.is_below(&other, true),
                    BinOp::Gt => other.is_below(&one, false),
                    BinOp::Ge => other.is_below(&one, true),
                    _ => {
                        self.note_operator(expr, Operator::Two(*op), &[&one, &other], state);
                        return self.calculate(*op, &one, &other);
                    }
                };
                Value::answer(answer)
            }
            ExprKind::IfElse(parts) => {
                let [cond, yes, no] = &**parts;
                let cond = self.value(cond, state, lost);
                match cond.holds() {
                    _ if cond.is_none() => Value::NONE,
                    Some(true) => self.value(yes, state, lost),
                    Some(false) => self.value(no, state, lost),
                    None => {
                        let (yes, no) = (self.value(yes, state, lost), self.value(no, state, lost));
                        yes.join(&no, lost)
                    }
                }
            }
            ExprKind::Global(name) if GLOBAL_FUNCTIONS.contains(&&**name) && !self.acts.replaced.contains(&**name) => {
                Value::kinds(FUNCTION)
            }
            ExprKind::Global(_) if self.is_builtin(expr, "game") => Value::new(What::Object("DataModel".into(), true)),
            ExprKind::Global(_) if self.is_builtin(expr, "workspace") => {
                Value::new(What::Object("Workspace".into(), true))
            }
            // What is for another Lua never runs here: if _VERSION == "Lua 5.1" then
            ExprKind::Global(_) if self.is_builtin(expr, "_VERSION") => Value::text(b"Luau"[..].into()),
            ExprKind::Vararg => self.further_argument(0),
            ExprKind::Global(_) | ExprKind::Error => Value::ALL,
        }
    }
}

/// A value of a type as Roblox's lists name it.
fn of_roblox(name: &str, is_optional: bool) -> Value {
    let value = match name {
        "number" => Value::kinds(NUMBER),
        "string" => Value::kinds(TEXT),
        "boolean" => Value::kinds(TRUE | FALSE),
        _ if name.starts_with('{') => Value::kinds(TABLE),
        // An object that isn't there is nil, whether the list says so or not.
        _ => match api().types.get_key_value(name) {
            Some((name, _)) => return Value { kinds: OTHER | NIL, what: What::Object((*name).into(), false) },
            None => return Value::ALL,
        },
    };
    if is_optional {
        Value { kinds: value.kinds | NIL, ..value }
    } else {
        value
    }
}

/// What a member of an object of Roblox is.
fn member_of(class: &str, name: &str) -> Value {
    let Some(member) = api().member(class, name) else { return Value::ALL };
    if member.is_method() {
        let class = api().types.get_key_value(class).map(|(class, _)| *class);
        let name = api().methods.get_key_value(name).map(|(name, _)| *name);
        return class.zip(name).map_or(Value::ALL, |(class, name)| Value::new(What::Method(class, name)));
    }
    member.result.map_or(Value::ALL, |result| of_roblox(result, member.is_optional))
}

/// One of the results that the closed room knows.
fn one_of(outcome: &Outcome, number: usize) -> Option<Value> {
    match outcome {
        Outcome::Known(values) | Outcome::MayFail(values, _) => {
            Some(values.get(number).cloned().unwrap_or(Value::kinds(NIL)))
        }
        // Nobody comes further than this. But what comes after it stays in the picture.
        _ => None,
    }
}

/// Methods whose first argument is the name of the class that they give.
const NAMES_CLASS: [&str; 6] = [
    "GetService",
    "FindService",
    "FindFirstChildOfClass",
    "FindFirstChildWhichIsA",
    "FindFirstAncestorOfClass",
    "FindFirstAncestorWhichIsA",
];

/// Whether Roblox's list has a class with this name.
fn is_class(name: &[u8]) -> bool {
    std::str::from_utf8(name).is_ok_and(|name| api().types.contains_key(name))
}

/// Methods that always give a table, though Roblox's list doesn't say of what.
const GIVES_TABLE: [&str; 7] = [
    "GetTags",
    "GetAllTags",
    "GetAttributes",
    "GetWaypoints",
    "GetAccessories",
    "GetConnectedGamepads",
    "GetPlayingAnimationTracks",
];

/// What a method of an object of Roblox gives back.
fn result_of(class: &str, name: &str) -> Value {
    let member = api().member(class, name).filter(|member| member.is_method());
    if member.is_some_and(|member| member.result.is_none()) && GIVES_TABLE.contains(&name) {
        return Value::kinds(TABLE);
    }
    // Nobody wrote down what it gives, or it can give several values.
    member.and_then(|member| Some(of_roblox(member.result?, member.is_optional))).unwrap_or(Value::ALL)
}

/// It is an object of this class or data type of Roblox.
fn left_by_class(value: Value, class: &str) -> Value {
    match &value.what {
        What::Object(known, _) if api().inherits(known, class) => value.only(OTHER),
        // It can't be both. Better to claim nothing.
        What::Object(known, _) if !api().inherits(class, known) => Value::kinds(value.kinds & OTHER),
        _ if !value.can(OTHER) => value.only(OTHER),
        _ => Value::new(What::Object(class.into(), false)),
    }
}

/// The variable at the beginning of `a.b.c`.
fn root_of(target: &Expr) -> Option<LocalId> {
    match &target.kind {
        ExprKind::Local(id) => Some(*id),
        ExprKind::Field(object, ..) | ExprKind::Index(object, _) | ExprKind::Group(object) => root_of(object),
        _ => None,
    }
}

/// The name of the module in `require(script.Parent.Shop)`, if it is written there.
fn module_name(module: &Expr) -> Option<Rc<str>> {
    let of_text = |text: &[u8]| {
        let name = std::str::from_utf8(text).ok()?.rsplit('/').next()?;
        (!name.is_empty()).then(|| name.into())
    };
    match &module.kind {
        ExprKind::Field(_, name, _) => Some(name.clone()),
        ExprKind::Str(text) => of_text(text),
        ExprKind::Number(number) => Some(crate::number::format(*number).into()),
        ExprKind::Call(call) => match (&call.method, call.args.first().map(|arg| &arg.kind)) {
            (Some((method, _)), Some(ExprKind::Str(text)))
                if matches!(&**method, "FindFirstChild" | "WaitForChild") =>
            {
                of_text(text)
            }
            _ => None,
        },
        _ => None,
    }
}
