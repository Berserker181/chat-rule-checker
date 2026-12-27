//! Which functions have more locals than Luau has room for.
//!
//! A function has 200 places for locals. Luau (`Compiler.cpp`) does without a place for two kinds: a local that only
//! stands for a value it can work out before the script runs, and one that nothing uses from there on. So a script with
//! 300 locals at its top can be fine, and counting names would call it broken.

use crate::ast::{Ast, BinOp, Block, Call, Expr, ExprKind, FunctionId, LocalId, Part, StatKind, UnOp};
use crate::calc::Calc;
use crate::parser::MAX_LOCALS;

/// The first local without a place, for each of these functions that has one.
pub fn overflows(ast: &Ast, functions: &[FunctionId]) -> Vec<LocalId> {
    if functions.is_empty() {
        return Vec::new();
    }
    let fixed = fixed(ast);
    let known = ast.functions();
    let mut crowded = functions.to_vec();
    crowded.sort_unstable();
    crowded.dedup();
    let overflow = |id: FunctionId| {
        let function = known[id]?;
        let mut room = Room { ast, fixed: &fixed, taken: Vec::new(), depth: 0, overflow: None };
        function.params.iter().for_each(|param| room.declare(*param, None));
        room.block(&function.body);
        room.overflow
    };
    crowded.into_iter().filter_map(overflow).collect()
}

/// A value that Luau knows before the script runs.
#[derive(Clone, PartialEq)]
enum Known {
    Nil,
    Bool(bool),
    Number(f64),
    Text(Vec<u8>),
}

/// For each local, the value that it stands for from beginning to end.
fn fixed(ast: &Ast) -> Vec<Option<Known>> {
    let mut made: Vec<(&[LocalId], &[Expr])> = Vec::new();
    ast.main.body.each_stat(&mut |stat| {
        if let StatKind::Local { vars, values } = &stat.kind {
            made.push((vars, values));
        }
    });
    // A value can only need locals that were declared before.
    made.sort_unstable_by_key(|(vars, _)| vars.first().copied());
    let mut fixed = Fixed { values: vec![None; ast.locals.len()], written: vec![None; ast.locals.len()] };
    for (vars, values) in made {
        let has_rest = values.last().is_some_and(Expr::is_multi);
        for (index, var) in vars.iter().enumerate() {
            let value = values.get(index).map_or((!has_rest).then_some(Known::Nil), |value| known(value, &fixed));
            let local = &ast.locals[*var];
            if !local.assigned() && !local.is_exported {
                (fixed.values[*var], fixed.written[*var]) = (value, values.get(index));
            }
        }
    }
    fixed.values
}

/// What is known about the locals that never change, by their numbers.
struct Fixed<'t> {
    values: Vec<Option<Known>>,
    /// What stands behind the "=".
    written: Vec<Option<&'t Expr>>,
}

impl<'t> Fixed<'t> {
    /// What a name stands for, if it only is another name for it.
    fn meant(&self, mut value: &'t Expr) -> &'t Expr {
        // Each of them was declared before the one that it is for, so this ends.
        while let ExprKind::Local(id) = value.kind {
            let Some(written) = self.written[id] else { break };
            value = written;
        }
        value
    }

    /// What a function of "bit32" gives. With "--!optimize 2", Luau works these out before the script runs.
    fn bits(&self, call: &'t Call) -> Option<Known> {
        let ExprKind::Field(library, name, _) = &self.meant(&call.func).kind else { return None };
        let is_bits = matches!(&self.meant(library).kind, ExprKind::Global(library) if &**library == "bit32");
        if !is_bits || call.method.is_some() {
            return None;
        }
        let number = |value| match known(value, self)? {
            Known::Number(value) => Some(value as i64 as u32),
            _ => None,
        };
        let numbers = call.args.iter().map(number).collect::<Option<Vec<_>>>()?;
        let result = match (&**name, &numbers[..]) {
            ("band", [first, rest @ ..]) => rest.iter().fold(*first, |all, one| all & one),
            ("bor", [first, rest @ ..]) => rest.iter().fold(*first, |all, one| all | one),
            ("bxor", [first, rest @ ..]) => rest.iter().fold(*first, |all, one| all ^ one),
            ("bnot", [value]) => !value,
            ("lshift", [value, by]) => value.checked_shl(*by)?,
            ("rshift", [value, by]) => value.checked_shr(*by)?,
            ("arshift", [value, by]) => (*value as i32).checked_shr(*by)? as u32,
            _ => return None,
        };
        Some(Known::Number(f64::from(result)))
    }
}

fn known<'t>(value: &'t Expr, fixed: &Fixed<'t>) -> Option<Known> {
    let is_true = |value: &Known| !matches!(value, Known::Nil | Known::Bool(false));
    Some(match &value.kind {
        ExprKind::Nil => Known::Nil,
        ExprKind::Bool(value) => Known::Bool(*value),
        ExprKind::Number(value) => Known::Number(*value),
        ExprKind::Str(value) => Known::Text(value.to_vec()),
        ExprKind::Local(id) => return fixed.values[*id].clone(),
        ExprKind::Field(library, name, _) if matches!(&library.kind, ExprKind::Global(library) if &**library == "math") =>
        {
            use std::f64::consts::{E, PI, SQRT_2, TAU};
            Known::Number(match &**name {
                "huge" => f64::INFINITY,
                "nan" => f64::NAN,
                "pi" => PI,
                "tau" => TAU,
                "e" => E,
                "phi" => f64::midpoint(1.0, 5f64.sqrt()),
                "sqrt2" => SQRT_2,
                _ => return None,
            })
        }
        ExprKind::Call(call) => return fixed.bits(call),
        ExprKind::Group(inner) => return known(inner, fixed),
        ExprKind::Unary(op, inner) => match (op, known(inner, fixed)?) {
            (UnOp::Not, value) => Known::Bool(!is_true(&value)),
            (UnOp::Neg, Known::Number(value)) => Known::Number(-value),
            (UnOp::Len, Known::Text(value)) => Known::Number(value.len() as f64),
            _ => return None,
        },
        ExprKind::Binary(op, a, b) => {
            let first = known(a, fixed)?;
            // Only what comes out has to be known, so "true or f()" is.
            match (op, is_true(&first)) {
                (BinOp::And, true) | (BinOp::Or, false) => return known(b, fixed),
                (BinOp::And, false) | (BinOp::Or, true) => return Some(first),
                _ => {}
            }
            match (op, first, known(b, fixed)?) {
                (BinOp::Eq, a, b) => Known::Bool(a == b),
                (BinOp::Ne, a, b) => Known::Bool(a != b),
                (BinOp::Lt, Known::Number(a), Known::Number(b)) => Known::Bool(a < b),
                (BinOp::Le, Known::Number(a), Known::Number(b)) => Known::Bool(a <= b),
                (BinOp::Gt, Known::Number(a), Known::Number(b)) => Known::Bool(a > b),
                (BinOp::Ge, Known::Number(a), Known::Number(b)) => Known::Bool(a >= b),
                (BinOp::Concat, Known::Text(a), Known::Text(b)) => Known::Text([a, b].concat()),
                // `Calc` leaves this one to the interpreter, which has two ways for it. Here the last digit is no matter.
                (BinOp::Pow, Known::Number(a), Known::Number(b)) => Known::Number(a.powf(b)),
                (op, Known::Number(a), Known::Number(b)) => Known::Number(Calc::default().number(*op, a, b)?),
                _ => return None,
            }
        }
        ExprKind::IfElse(parts) => {
            let [cond, yes, no] = &**parts;
            return known(if is_true(&known(cond, fixed)?) { yes } else { no }, fixed);
        }
        _ => return None,
    })
}

struct Room<'t> {
    ast: &'t Ast,
    fixed: &'t [Option<Known>],
    /// The locals that have a place now. With the depth of the block whose statement made it: only a local of a
    /// `local` statement gives its place back early, and only between the statements of its own block.
    taken: Vec<(LocalId, Option<u32>)>,
    depth: u32,
    overflow: Option<LocalId>,
}

impl Room<'_> {
    fn declare(&mut self, id: LocalId, depth: Option<u32>) {
        if self.ast.locals[id].is_exported || self.overflow.is_some() {
            return;
        }
        self.taken.push((id, depth));
        if self.taken.len() > MAX_LOCALS {
            self.overflow = Some(id);
        }
    }

    fn block(&mut self, block: &Block) {
        let before = self.taken.len();
        self.depth += 1;
        for stat in &block.stats {
            if self.overflow.is_some() {
                break;
            }
            let (ast, depth) = (self.ast, self.depth);
            self.taken.retain(|(id, made)| *made != Some(depth) || is_needed(ast, *id, stat.span.start));
            let is_local = matches!(stat.kind, StatKind::Local { .. } | StatKind::LocalFunction { .. });
            let around = self.taken.len();
            // All names of a "local" statement have a place, unless each of them only stands for a value.
            let is_alone = matches!(&stat.kind, StatKind::Local { vars, values }
                if values.len() <= vars.len() && vars.iter().all(|var| self.fixed[*var].is_some()));
            if !is_alone {
                stat.parts(&mut |part| self.part(part, is_local.then_some(depth)));
            }
            if !is_local {
                self.taken.truncate(around); // The variables of a loop.
            }
        }
        self.depth -= 1;
        self.taken.truncate(before);
    }

    fn part(&mut self, part: Part, depth: Option<u32>) {
        match part {
            Part::Declares(id) => self.declare(id, depth),
            Part::Block(block) => self.block(block),
            Part::Expr(value) | Part::Maybe(value) => value.parts(&mut |part| self.part(part, None)),
            _ => {}
        }
    }
}

/// Whether something from this place on uses the local. Whoever keeps it in a function of its own always does.
fn is_needed(ast: &Ast, id: LocalId, from: u32) -> bool {
    let local = &ast.locals[id];
    local.captured || local.reads.iter().chain(&local.writes).any(|place| place.span.start >= from)
}
