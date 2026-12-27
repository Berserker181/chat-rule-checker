//! Whether two pieces of code are the same, apart from spaces, comments, types and the names of variables.

use std::collections::HashMap;

use crate::ast::*;

/// Compares piece by piece, in the order of the text. It may be the same tree or another one.
#[derive(Default)]
pub struct Alike {
    /// Which variable of the second piece stands for each one that the first piece declares.
    twins: HashMap<LocalId, LocalId>,
}

/// What the surroundings of an expression take from it.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Slot {
    /// All values of a call count here, as in "print(f())", and not only the first one.
    pub is_open: bool,
    /// Only whether it counts as true matters.
    pub is_asked: bool,
}

pub const ONE: Slot = Slot { is_open: false, is_asked: false };
pub const ASKED: Slot = Slot { is_open: false, is_asked: true };

/// Each value of a list, and what is taken of it.
pub fn slots(values: &[Expr]) -> impl Iterator<Item = (&Expr, Slot)> {
    let last = values.len().wrapping_sub(1);
    values.iter().enumerate().map(move |(at, value)| (value, Slot { is_open: at == last, is_asked: false }))
}

/// Somebody who wants to compare some places in another way.
pub trait Judge {
    fn alike(&mut self) -> &mut Alike;
    /// Nothing if there is nothing special about this place.
    fn expr(&mut self, _: &Expr, _: &Expr, _: Slot) -> Option<bool> {
        None
    }
    /// The same for the next statements. Says how many of each side it took.
    fn stats(&mut self, _: &[Stat], _: &[Stat]) -> Option<Option<(usize, usize)>> {
        None
    }
}

impl Judge for Alike {
    fn alike(&mut self) -> &mut Alike {
        self
    }
}

pub fn same_blocks(a: &Block, b: &Block) -> bool {
    blocks(&mut Alike::default(), a, b)
}

pub fn same(a: &Expr, b: &Expr) -> bool {
    exprs(&mut Alike::default(), a, b, ONE)
}

fn declare(judge: &mut dyn Judge, a: &[LocalId], b: &[LocalId]) -> bool {
    judge.alike().twins.extend(a.iter().copied().zip(b.iter().copied()));
    a.len() == b.len()
}

fn is_twin(judge: &mut dyn Judge, a: LocalId, b: LocalId) -> bool {
    *judge.alike().twins.get(&a).unwrap_or(&a) == b
}

pub fn blocks(judge: &mut dyn Judge, a: &Block, b: &Block) -> bool {
    let (mut a, mut b) = (&a.stats[..], &b.stats[..]);
    while !a.is_empty() {
        let (first, second) = match judge.stats(a, b) {
            Some(Some(taken)) => taken,
            Some(None) => return false,
            None if b.is_empty() || !stats(judge, &a[0], &b[0]) => return false,
            None => (1, 1),
        };
        (a, b) = (&a[first..], &b[second..]);
    }
    b.is_empty()
}

pub fn functions(judge: &mut dyn Judge, a: &Function, b: &Function) -> bool {
    a.is_vararg == b.is_vararg
        && a.is_method == b.is_method
        && declare(judge, &a.params, &b.params)
        && blocks(judge, &a.body, &b.body)
}

fn lists(judge: &mut dyn Judge, a: &[Expr], b: &[Expr]) -> bool {
    a.len() == b.len() && slots(a).zip(b).all(|((a, slot), b)| exprs(judge, a, b, slot))
}

fn stats(judge: &mut dyn Judge, a: &Stat, b: &Stat) -> bool {
    use StatKind::*;
    match (&a.kind, &b.kind) {
        // The variables only exist after their values.
        (Local { vars: a, values: x }, Local { vars: b, values: y }) => lists(judge, x, y) && declare(judge, a, b),
        (LocalFunction { var: a, func: f }, LocalFunction { var: b, func: g }) => {
            declare(judge, &[*a], &[*b]) && functions(judge, f, g)
        }
        (Function { target: a, func: f }, Function { target: b, func: g }) => {
            exprs(judge, a, b, ONE) && functions(judge, f, g)
        }
        (Assign { targets: a, values: x }, Assign { targets: b, values: y }) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| exprs(judge, a, b, ONE)) && lists(judge, x, y)
        }
        (Compound { target: a, op: o, value: x }, Compound { target: b, op: p, value: y }) => {
            o == p && exprs(judge, a, b, ONE) && exprs(judge, x, y, ONE)
        }
        (Call(a), Call(b)) => exprs(judge, a, b, ONE),
        (Do(a), Do(b)) => blocks(judge, a, b),
        (While { cond: a, body: x }, While { cond: b, body: y }) => exprs(judge, a, b, ASKED) && blocks(judge, x, y),
        (Repeat { cond: a, body: x }, Repeat { cond: b, body: y }) => blocks(judge, x, y) && exprs(judge, a, b, ASKED),
        (If { arms: a, otherwise: x }, If { arms: b, otherwise: y }) => {
            a.len() == b.len()
                && a.iter().zip(b).all(|((a, x), (b, y))| exprs(judge, a, b, ASKED) && blocks(judge, x, y))
                && match (x, y) {
                    (Some(x), Some(y)) => blocks(judge, x, y),
                    (None, None) => true,
                    _ => false,
                }
        }
        (
            NumericFor { var: a, from, to, step, body: x },
            NumericFor { var: b, from: other_from, to: other_to, step: other_step, body: y },
        ) => {
            exprs(judge, from, other_from, ONE)
                && exprs(judge, to, other_to, ONE)
                && match (step, other_step) {
                    (Some(a), Some(b)) => exprs(judge, a, b, ONE),
                    (None, None) => true,
                    _ => false,
                }
                && declare(judge, &[*a], &[*b])
                && blocks(judge, x, y)
        }
        (GenericFor { vars: a, values: x, body: p }, GenericFor { vars: b, values: y, body: q }) => {
            lists(judge, x, y) && declare(judge, a, b) && blocks(judge, p, q)
        }
        (Return(a), Return(b)) => lists(judge, a, b),
        (Break, Break) | (Continue, Continue) | (Type(_), Type(_)) => true,
        _ => false,
    }
}

pub fn exprs(judge: &mut dyn Judge, a: &Expr, b: &Expr, slot: Slot) -> bool {
    use ExprKind::*;
    if let Some(verdict) = judge.expr(a, b, slot) {
        return verdict;
    }
    match (&a.kind, &b.kind) {
        (Nil, Nil) | (Vararg, Vararg) => true,
        (Bool(a), Bool(b)) => a == b,
        (Number(a), Number(b)) => a.to_bits() == b.to_bits(),
        (Str(a), Str(b)) => a == b,
        (Local(a), Local(b)) => is_twin(judge, *a, *b),
        (Global(a), Global(b)) => a == b,
        (Field(a, x, _), Field(b, y, _)) => x == y && exprs(judge, a, b, ONE),
        (Index(a, x), Index(b, y)) => exprs(judge, a, b, ONE) && exprs(judge, x, y, ONE),
        (Call(a), Call(b)) => {
            a.method.as_ref().map(|(name, _)| name) == b.method.as_ref().map(|(name, _)| name)
                && exprs(judge, &a.func, &b.func, ONE)
                && lists(judge, &a.args, &b.args)
        }
        (Function(a), Function(b)) => functions(judge, a, b),
        (Table(a), Table(b)) => {
            let last = a.len().wrapping_sub(1);
            a.len() == b.len()
                && a.iter().zip(b).enumerate().all(|(at, pair)| match pair {
                    (TableItem::Positional(a), TableItem::Positional(b)) => {
                        exprs(judge, a, b, Slot { is_open: at == last, is_asked: false })
                    }
                    (TableItem::Named(x, _, a), TableItem::Named(y, _, b)) => x == y && exprs(judge, a, b, ONE),
                    (TableItem::Keyed(x, a), TableItem::Keyed(y, b)) => {
                        exprs(judge, x, y, ONE) && exprs(judge, a, b, ONE)
                    }
                    _ => false,
                })
        }
        (Unary(o, a), Unary(p, b)) => o == p && exprs(judge, a, b, if *o == UnOp::Not { ASKED } else { ONE }),
        (Binary(o, a, x), Binary(p, b, y)) => {
            let inner = if matches!(o, BinOp::And | BinOp::Or) { Slot { is_open: false, ..slot } } else { ONE };
            o == p && exprs(judge, a, b, inner) && exprs(judge, x, y, inner)
        }
        (IfElse(a), IfElse(b)) => {
            let inner = Slot { is_open: false, ..slot };
            exprs(judge, &a[0], &b[0], ASKED) && exprs(judge, &a[1], &b[1], inner) && exprs(judge, &a[2], &b[2], inner)
        }
        (Let(a, x), Let(b, y)) => exprs(judge, x, y, ONE) && declare(judge, &[*a], &[*b]),
        (Interp(a, x), Interp(b, y)) => {
            a == b && x.len() == y.len() && x.iter().zip(y).all(|(x, y)| exprs(judge, x, y, ONE))
        }
        (Group(a), Group(b)) => exprs(judge, a, b, Slot { is_open: false, ..slot }),
        _ => false,
    }
}
