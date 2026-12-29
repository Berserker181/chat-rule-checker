//! Reports arguments that a function can't use. What it needs is worked out in [`crate::needs`].

use std::collections::HashSet;

use super::infer::Type;
use super::{Linter, Use};
use crate::ast::*;
use crate::diag::Span;
use crate::flow::Flow;
use crate::needs::{counts, described, of_module, taken, wanted, Around, Look};
use crate::possible::{Kinds, What, ANY, FALSE, FUNCTION, NILS, NUMBER, OTHER, TABLE, TEXT, TRUE};

impl<'a> Around<'a> for Linter<'a> {
    fn ast(&self) -> &'a Ast {
        self.ast
    }
    fn flow(&self) -> &Flow {
        self.flow
    }
    fn callee(&self, call: &Call) -> Option<&'a Function> {
        match (&call.method, &call.func.kind) {
            (None, ExprKind::Local(id)) => self.local_functions.get(id).copied(),
            (None, ExprKind::Field(object, name, _)) => {
                let ExprKind::Local(id) = object.kind else { return None };
                Some(self.methods.get(&(id, name.clone()))?.func)
            }
            _ => None,
        }
    }
    fn builtin(&self, func: &Expr) -> Option<String> {
        self.builtin_path(func)
    }
    fn is_signal(&self, expr: &Expr) -> bool {
        matches!(self.infer(expr), Type::Object("RBXScriptSignal", _))
    }
}

impl<'a> Linter<'a> {
    /// All kinds that a value can have, as far as that is known.
    pub(super) fn kinds_of(&self, expr: &Expr) -> Kinds {
        match self.infer(expr) {
            Type::Nil => NILS,
            Type::Bool => TRUE | FALSE,
            Type::Number => NUMBER,
            Type::Str => TEXT,
            Type::Table => TABLE,
            Type::Function => FUNCTION,
            // "it:IsA(...)" says that it is an object. But a table of the script can have a function "IsA" too.
            Type::Object(..) if expr.place().is_some() && !self.is_surely_object(expr) => OTHER | TABLE,
            Type::Object(..) => OTHER,
            Type::Unknown => match self.flow.value(expr) {
                Some(value) if value.kinds != 0 => value.kinds,
                _ => ANY,
            },
        }
    }

    fn is_surely_object(&self, expr: &Expr) -> bool {
        self.flow.value(expr).is_some_and(|value| value.is(OTHER) && matches!(value.what, What::Object(_, true)))
    }

    /// Checks what a built-in function gets.
    pub(super) fn builtin_arguments(&mut self, path: &str, call: &Call, span: Span) {
        for (at, arg) in call.args.iter().enumerate() {
            let takes = taken(path, at);
            if takes == ANY || at + 1 == call.args.len() && arg.is_multi() && !matches!(arg.kind, ExprKind::Call(_)) {
                continue;
            }
            self.has_to_be(arg, takes);
            // Others look at tables already.
            if takes == TABLE {
                continue;
            }
            let kinds = self.kinds_of(arg);
            // Luau turns "5" into a number by itself, but not "five".
            let is_no_number = counts(path, at) && self.is_no_number(arg);
            // error("...", "2")
            if takes & NUMBER != 0 && matches!(arg.kind, ExprKind::Str(_)) && !self.is_no_number(arg) {
                continue;
            }
            // The interpreter says more, if it can run the call.
            if kinds & takes != 0 && !is_no_number || self.flow.failures().iter().any(|(failing, _)| *failing == span) {
                continue;
            }
            let message = format!("'{path}' needs {} here, but this is {}", wanted(takes), described(kinds));
            self.error("TypeMismatch", arg.span, message);
            return;
        }
    }

    /// A global that isn't there is nil. Here that makes the line fail.
    fn has_to_be(&mut self, arg: &Expr, takes: Kinds) {
        if let (0, ExprKind::Global(_)) = (takes & NILS, &arg.kind) {
            if let Some(global) = self.globals.iter_mut().rev().find(|global| global.span == arg.span) {
                global.kind = Use::Needed;
            }
        }
    }

    /// The same for a function of another module.
    fn elsewhere(
        &self,
        call: &'a Call,
        span: Span,
        problems: &mut Vec<(Span, String)>,
        needed: &mut Vec<(&'a Expr, Kinds)>,
    ) {
        let (function, name, skip) = match (&call.method, &call.func.kind) {
            (Some((name, at)), _) => (self.flow.method_at(*at), name.clone(), 1),
            (None, ExprKind::Field(_, name, _)) => (self.flow.value(&call.func), name.clone(), 0),
            (None, ExprKind::Local(id)) => (self.flow.value(&call.func), self.name(*id), 0),
            _ => return,
        };
        let Some(function) = function else { return };
        // The interpreter says more, if it can run the call.
        if self.flow.failures().iter().any(|(failing, _)| *failing == span) {
            return;
        }
        for (at, needs) in of_module(function).iter().skip(skip).enumerate().filter(|(_, needs)| **needs != ANY) {
            let arg = call.args.get(at);
            if let Some(arg) = arg {
                needed.push((arg, *needs));
            }
            let kinds = self.kinds_given(call, at);
            if kinds & needs == 0 {
                let given = arg.map_or("nothing", |_| described(kinds));
                let which = ["first", "second", "third"].get(at).map_or("next", |which| which);
                let message = format!(
                    "'{name}' needs {} as its {which} value, or it stops with an error, but gets {given}",
                    wanted(*needs)
                );
                problems.push((arg.map_or(call.func.span, |arg| arg.span), message));
                return;
            }
        }
    }

    /// What a call gives at this place.
    fn kinds_given(&self, call: &Call, at: usize) -> Kinds {
        match call.args.get(at) {
            Some(arg) if at + 1 == call.args.len() && matches!(arg.kind, ExprKind::Vararg) => ANY,
            Some(arg) => self.kinds_of(arg),
            None if call.args.last().is_some_and(Expr::is_multi) => ANY,
            None => NILS,
        }
    }

    /// Checks what the functions of the script get.
    pub(super) fn own_arguments(&mut self) {
        if self.is_second {
            return;
        }
        let mut calls: Vec<(&'a Call, Span)> = Vec::new();
        self.ast.main.body.each_expr(&mut |expr| {
            if let ExprKind::Call(call) = &expr.kind {
                if call.method.is_some() || matches!(call.func.kind, ExprKind::Local(_) | ExprKind::Field(..)) {
                    calls.push((call, expr.span));
                }
            }
        });
        self.find_local_functions();
        let mut problems: Vec<(Span, String)> = Vec::new();
        let mut needed: Vec<(&'a Expr, Kinds)> = Vec::new();
        let told: HashSet<u32> = self.found.iter().map(|one| one.span.start).collect();
        let mut look = Look::new(self);
        for (call, span) in calls {
            self.steps.tick();
            if self.excused.contains(&span.start) {
                continue;
            }
            let Some(callee) = self.callee(call) else {
                self.elsewhere(call, span, &mut problems, &mut needed);
                continue;
            };
            let needs = look.of(callee);
            for (at, need) in needs.iter().enumerate() {
                let Some(need) = need.filter(|need| !told.contains(&need.at.start)) else { continue };
                let arg = call.args.get(at);
                let kinds = self.kinds_given(call, at);
                if let Some(arg) = arg {
                    needed.push((arg, need.kinds));
                }
                if kinds & need.kinds != 0 {
                    continue;
                }
                let name = match &call.func.kind {
                    ExprKind::Local(id) => self.name(*id),
                    ExprKind::Field(_, name, _) => name.clone(),
                    _ => continue,
                };
                let param = self.name(callee.params[at]);
                let line = self.lines.line(need.at.start);
                let given = arg.map_or("nothing".into(), |_| described(kinds).to_owned());
                let message = format!(
                    "'{name}' needs {} as its '{param}' because of line {line}, but gets {given}",
                    wanted(need.kinds)
                );
                problems.push((arg.map_or(call.func.span, |arg| arg.span), message));
                break;
            }
        }
        for (arg, kinds) in needed {
            self.has_to_be(arg, kinds);
        }
        for (span, message) in problems {
            self.error("TypeMismatch", span, message);
        }
    }
}
