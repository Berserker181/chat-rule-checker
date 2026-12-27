//! Numbers about a function: how much it decides, how deep it goes and how long it is.
//!
//! They are for somebody who asks for them. A high number is no mistake, so none of this is ever a finding.
//!
//! What is counted:
//!
//! - Decisions: each `if`, `elseif`, loop, `and` and `or`, and each `if` in a value.
//! - Effort, for how hard it is to follow: 1 for each `if` and loop, and 1 more for each one that it stands in. `elseif`
//!   and `else` are always 1, because they go on with something that the reader knows already. So is a row of the same
//!   `and` or `or`, however long it is.
//! - Depth: how many `if`s and loops are around the innermost line. `do` doesn't count.
//!
//! A function in another one has numbers of its own, and the outer one doesn't get them.

use std::collections::HashMap;
use std::fmt::Write;

use crate::ast::*;
use crate::diag::{LineMap, Span};
use crate::parser::Parsed;

/// A function with less effort than this needs no advice.
const HARD: u32 = 8;
/// A piece with less effort than this isn't worth a function of its own.
const PIECE: u32 = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Measure {
    pub name: String,
    /// Where it starts, from 1.
    pub line: u32,
    pub lines: u32,
    pub decisions: u32,
    pub effort: u32,
    pub depth: u32,
    /// Without the `self` that nobody wrote.
    pub params: u32,
    /// The first and the last line of a piece that could be a function of its own.
    pub piece: Option<(u32, u32)>,
}

impl Measure {
    /// What was counted, in words.
    pub fn describe(&self) -> String {
        let count = |n: u32, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
        let mut text = format!(
            "{}, {} deep, {}, {}",
            count(self.decisions, "decision"),
            count(self.depth, "level"),
            count(self.lines, "line"),
            count(self.params, "parameter")
        );
        if let Some((first, last)) = self.piece {
            let _ = write!(text, ". Lines {first} to {last} could be a function of their own");
        }
        text
    }
}

/// The script itself, and then each function in the order of the text.
pub fn functions(source: &str, parsed: &Parsed) -> Vec<Measure> {
    let lines = LineMap::new(source.as_bytes());
    let mut all: Vec<&Function> = parsed.ast.functions().into_iter().flatten().collect();
    all.sort_by_key(|func| (func.id != MAIN, func.span.start));
    let mut names = HashMap::new();
    parsed.ast.main.body.each_stat(&mut |stat| {
        if let StatKind::Function { target, func } = &stat.kind {
            names.insert(func.id, whole_name(&parsed.ast, target, func.is_method));
        }
    });
    let named = |func: &Function| {
        let mut one = measure(source, &parsed.ast, &lines, func);
        if let Some(name) = names.remove(&func.id) {
            one.name = name;
        }
        one
    };
    all.into_iter().map(named).collect()
}

/// `a.b:c`
fn whole_name(ast: &Ast, target: &Expr, is_method: bool) -> String {
    match &target.kind {
        ExprKind::Field(object, name, _) => {
            format!("{}{}{name}", whole_name(ast, object, false), if is_method { ':' } else { '.' })
        }
        ExprKind::Global(name) => name.to_string(),
        ExprKind::Local(id) => ast.locals[*id].name.to_string(),
        _ => String::new(),
    }
}

fn measure(source: &str, ast: &Ast, lines: &LineMap, func: &Function) -> Measure {
    let whole = if func.id == MAIN { Span { start: 0, end: source.trim_end().len() as u32 } } else { func.span };
    let mut count = Count::default();
    count.block(&func.body, 0);
    let (first, last) = ends(lines, whole);
    let piece = if count.effort >= HARD { piece(ast, func, &count) } else { None };
    Measure {
        name: match &func.name {
            _ if func.id == MAIN => "the script itself".into(),
            Some(name) => name.to_string(),
            None => "a function without a name".into(),
        },
        line: first,
        lines: last - first + 1,
        decisions: count.decisions,
        effort: count.effort,
        depth: count.depth,
        params: func.params.len() as u32 - u32::from(func.is_method),
        piece: piece.map(|span| ends(lines, span)),
    }
}

fn ends(lines: &LineMap, span: Span) -> (u32, u32) {
    (lines.line(span.start), lines.line(span.end.saturating_sub(1).max(span.start)))
}

#[derive(Default)]
struct Count<'t> {
    decisions: u32,
    effort: u32,
    depth: u32,
    /// Each `if` and loop with its effort, if it was reached at the depth 0.
    outer: Vec<(&'t Stat, u32)>,
}

impl<'t> Count<'t> {
    fn block(&mut self, block: &'t Block, around: u32) {
        self.depth = self.depth.max(around);
        for stat in &block.stats {
            let before = self.effort;
            self.stat(stat, around);
            if around == 0 && self.effort > before && has_blocks(stat) {
                self.outer.push((stat, self.effort - before));
            }
        }
    }

    fn stat(&mut self, stat: &'t Stat, around: u32) {
        let is_loop = is_loop(stat);
        if is_loop {
            self.decide(1 + around);
        }
        if let StatKind::If { arms, otherwise } = &stat.kind {
            self.decide(1 + around);
            arms[1..].iter().for_each(|_| self.decide(1));
            self.effort += u32::from(otherwise.is_some());
        }
        let inside = around + u32::from(is_loop || matches!(stat.kind, StatKind::If { .. }));
        stat.parts(&mut |part| self.part(part, around, inside));
    }

    fn part(&mut self, part: Part<'t>, around: u32, inside: u32) {
        match part {
            Part::Expr(expr) | Part::Maybe(expr) => self.expr(expr, around, None),
            Part::Target(expr) => expr.target_parts(&mut |part| self.part(part, around, inside)),
            Part::Block(block) => self.block(block, inside),
            Part::Function(_) | Part::Reads(_) | Part::Writes(_) | Part::Declares(_) | Part::Calls(_) => {}
        }
    }

    /// `row` is the `and` or `or` that this is a direct part of.
    fn expr(&mut self, expr: &'t Expr, around: u32, row: Option<BinOp>) {
        match &expr.kind {
            ExprKind::Group(inner) => self.expr(inner, around, row),
            ExprKind::Binary(op @ (BinOp::And | BinOp::Or), a, b) => {
                self.decide(u32::from(row != Some(*op)));
                self.expr(a, around, Some(*op));
                self.expr(b, around, Some(*op));
            }
            ExprKind::IfElse(_) => {
                self.decide(1 + around);
                self.arms(expr, around);
            }
            _ => expr.parts(&mut |part| self.part(part, around, around)),
        }
    }

    /// The parts of an `if` in a value, whose first line is counted already.
    fn arms(&mut self, expr: &'t Expr, around: u32) {
        let ExprKind::IfElse(parts) = &expr.kind else { return };
        let [cond, yes, no] = &**parts;
        self.expr(cond, around, None);
        self.expr(yes, around + 1, None);
        if matches!(no.kind, ExprKind::IfElse(_)) {
            self.decide(1);
            self.arms(no, around);
        } else {
            self.effort += 1;
            self.expr(no, around + 1, None);
        }
    }

    fn decide(&mut self, effort: u32) {
        self.decisions += 1;
        self.effort += effort;
    }
}

fn is_loop(stat: &Stat) -> bool {
    use StatKind::*;
    matches!(stat.kind, While { .. } | Repeat { .. } | NumericFor { .. } | GenericFor { .. })
}

fn has_blocks(stat: &Stat) -> bool {
    is_loop(stat) || matches!(stat.kind, StatKind::If { .. } | StatKind::Do(_))
}

/// The hardest `if` or loop that could be moved out as it is. Not if nothing hard is left then: that only moves it.
fn piece(ast: &Ast, func: &Function, count: &Count) -> Option<Span> {
    let can_move = |(stat, effort): &&(&Stat, u32)| {
        *effort >= PIECE && count.effort - effort >= PIECE && !leaves(stat, false) && !is_tied(ast, func, stat)
    };
    // The first one of those that are equally hard.
    count.outer.iter().rev().filter(can_move).max_by_key(|(_, effort)| *effort).map(|(stat, _)| stat.span)
}

/// Whether it ends something that goes on around it.
fn leaves(stat: &Stat, in_loop: bool) -> bool {
    match stat.kind {
        StatKind::Return(_) => return true,
        StatKind::Break | StatKind::Continue => return !in_loop,
        _ => {}
    }
    let in_loop = in_loop || is_loop(stat);
    let mut found = false;
    stat.parts(&mut |part| {
        if let Part::Block(block) = part {
            found |= block.stats.iter().any(|stat| leaves(stat, in_loop));
        }
    });
    found
}

/// Whether it changes a variable of the function around it, or uses its `...`
fn is_tied(ast: &Ast, func: &Function, piece: &Stat) -> bool {
    let is_inside = |span: Span| piece.span.start <= span.start && span.end <= piece.span.end;
    let changes = ast.locals.iter().any(|local| {
        local.home == func.id && !is_inside(local.span) && local.writes.iter().any(|write| is_inside(write.span))
    });
    let mut uses_rest = false;
    piece.each_expr(&mut |expr| uses_rest |= matches!(expr.kind, ExprKind::Vararg));
    changes || uses_rest
}
