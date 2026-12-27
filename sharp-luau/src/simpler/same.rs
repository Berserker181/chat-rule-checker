//! Whether a rewritten script does the same as before, as far as that can be checked: everything outside of the changed
//! place has to be the same, comments too, and the place itself has to be what its kind of rewriting may make of it.
//!
//! This reads both texts anew and knows nothing of how the new one was made, so it notices a mistake there.

use super::alike::*;
use super::{comments, Kind, Simpler};
use crate::ast::*;
use crate::diag::Span;
use crate::lexer::lex;
use crate::parser::parse;

struct Change {
    alike: Alike,
    kind: Kind,
    at: Span,
    is_found: bool,
}

/// Says why not, as the end of a sentence.
pub fn holds(before: &str, after: &str, one: &Simpler) -> Result<(), String> {
    let (old, new) = (parse(before.as_bytes()), parse(after.as_bytes()));
    if !old.errors.is_empty() || !new.errors.is_empty() {
        return Err("the new script couldn't be read".into());
    }
    let all = |source: &str| -> Vec<String> {
        let tokens = lex(source.as_bytes()).tokens;
        comments(source, &tokens)
            .iter()
            .map(|at| source[at.start as usize..at.end as usize].trim_end().into())
            .collect()
    };
    if all(before) != all(after) {
        return Err("a comment would be lost".into());
    }
    let mut change = Change { alike: Alike::default(), kind: one.kind, at: one.span, is_found: false };
    if !functions(&mut change, &old.ast.main, &new.ast.main) || !change.is_found {
        return Err("it would change more than it should".into());
    }
    Ok(())
}

impl Judge for Change {
    fn alike(&mut self) -> &mut Alike {
        &mut self.alike
    }

    fn expr(&mut self, a: &Expr, b: &Expr, slot: Slot) -> Option<bool> {
        if self.is_found || a.span != self.at || self.kind.is_statement() {
            return None;
        }
        self.is_found = true;
        Some(self.changed(a, b, slot).unwrap_or(false))
    }

    fn stats(&mut self, a: &[Stat], b: &[Stat]) -> Option<Option<(usize, usize)>> {
        if self.is_found || a[0].span != self.at || !self.kind.is_statement() {
            return None;
        }
        self.is_found = true;
        Some(self.changed_stats(a, b))
    }
}

/// The parts of "a and b and c". With parentheses, they are still asked in the same order, up to the first "no".
fn every<'t>(expr: &'t Expr, all: &mut Vec<&'t Expr>) {
    match &expr.ungrouped().kind {
        ExprKind::Binary(BinOp::And, a, b) => {
            every(a, all);
            every(b, all);
        }
        _ => all.push(expr),
    }
}

impl Change {
    /// The same, but there can be parentheses around the new one that weren't there before, or the other way round.
    fn loose(&mut self, a: &Expr, b: &Expr, slot: Slot) -> bool {
        // Without parentheses, a call can suddenly give more than one value.
        if slot.is_open && b.is_multi() {
            return false;
        }
        exprs(self, a.ungrouped(), b.ungrouped(), Slot { is_open: false, ..slot })
    }

    /// Whether `b` is true exactly when `a` is false. Both are always true or false.
    fn opposite(&mut self, a: &Expr, b: &Expr) -> bool {
        match (&a.ungrouped().kind, &b.ungrouped().kind) {
            (ExprKind::Binary(BinOp::Eq, a, x), ExprKind::Binary(BinOp::Ne, b, y))
            | (ExprKind::Binary(BinOp::Ne, a, x), ExprKind::Binary(BinOp::Eq, b, y)) => {
                self.loose(a, b, ONE) && self.loose(x, y, ONE)
            }
            (ExprKind::Unary(UnOp::Not, inner), _) => self.loose(inner, b, Slot { is_open: true, is_asked: false }),
            (_, ExprKind::Unary(UnOp::Not, inner)) => self.loose(a, inner, ASKED),
            _ => false,
        }
    }

    fn changed(&mut self, a: &Expr, b: &Expr, slot: Slot) -> Option<bool> {
        Some(match (self.kind, &a.kind) {
            (Kind::Truth, ExprKind::Binary(op @ (BinOp::Eq | BinOp::Ne), x, y)) => {
                let (asked, with) = match (&x.kind, &y.kind) {
                    (_, ExprKind::Bool(with)) => (x, *with),
                    (ExprKind::Bool(with), _) => (y, *with),
                    _ => return None,
                };
                if (*op == BinOp::Eq) == with {
                    self.loose(asked, b, slot)
                } else {
                    let ExprKind::Unary(UnOp::Not, inner) = &b.ungrouped().kind else { return None };
                    self.loose(asked, inner, ASKED)
                }
            }
            (Kind::NotEqual, ExprKind::Unary(UnOp::Not, inner)) => {
                !matches!(b.ungrouped().kind, ExprKind::Unary(..)) && self.opposite(inner, b)
            }
            (Kind::NotNot, ExprKind::Unary(UnOp::Not, inner)) => {
                let ExprKind::Unary(UnOp::Not, inner) = &inner.ungrouped().kind else { return None };
                self.loose(inner, b, slot)
            }
            (Kind::Again, ExprKind::Call(call)) => {
                let [arg] = &call.args[..] else { return None };
                // What Luau's own functions give here is always one value.
                let is_one = matches!((&arg.kind, &b.kind), (ExprKind::Call(_), ExprKind::Call(_)));
                self.loose(arg, b, if is_one { ONE } else { slot })
            }
            (Kind::SameSides, ExprKind::Binary(BinOp::And | BinOp::Or, x, _)) => self.loose(x, b, slot),
            (Kind::SameSides, ExprKind::IfElse(parts)) => self.loose(&parts[1], b, slot),
            _ => return None,
        })
    }

    fn changed_stats(&mut self, a: &[Stat], b: &[Stat]) -> Option<(usize, usize)> {
        let new = &b.first()?.kind;
        match (self.kind, &a[0].kind) {
            (Kind::SameBranches, StatKind::If { arms, otherwise: Some(_) }) => {
                let StatKind::Do(body) = new else { return None };
                blocks(self, &arms[0].1, body).then_some((1, 1))
            }
            (Kind::Nested, StatKind::If { arms, otherwise: None }) => {
                let ([(first, outer)], StatKind::If { arms: new, otherwise: None }) = (&arms[..], new) else {
                    return None;
                };
                let [Stat { kind: StatKind::If { arms: inner, otherwise: None }, .. }] = &outer.stats[..] else {
                    return None;
                };
                let ([(second, body)], [(cond, new_body)]) = (&inner[..], &new[..]) else { return None };
                let (mut old, mut new) = (Vec::new(), Vec::new());
                every(first, &mut old);
                every(second, &mut old);
                every(cond, &mut new);
                let is_same = old.len() == new.len() && old.iter().zip(new).all(|(a, b)| self.loose(a, b, ASKED));
                (is_same && blocks(self, body, new_body)).then_some((1, 1))
            }
            (Kind::Answer, StatKind::If { arms, otherwise }) => {
                let ([(cond, yes)], StatKind::Return(new)) = (&arms[..], new) else { return None };
                let given = |stat: Option<&Stat>| match &stat?.kind {
                    StatKind::Return(values) => match values[..] {
                        [Expr { kind: ExprKind::Bool(is), .. }] => Some(is),
                        _ => None,
                    },
                    _ => None,
                };
                let taken = if otherwise.is_some() { 1 } else { 2 };
                let no = given(otherwise.as_ref().map_or(a.get(1), |block| block.stats.first()))?;
                let ([new], true) = (&new[..], given(yes.stats.first())? != no) else { return None };
                let open = Slot { is_open: true, is_asked: false };
                let is_same = if no { self.opposite(cond, new) } else { self.loose(cond, new, open) };
                is_same.then_some((taken, 1))
            }
            _ => None,
        }
    }
}
