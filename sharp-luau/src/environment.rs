//! Whether other names can come into a script than those that it sets itself: "setfenv(1, names)", "getfenv().name = 5",
//! or a text that it runs.

use crate::ast::*;
use crate::quick::{Map as HashMap, Set as HashSet};

/// The functions that can change which names a script has.
pub fn is_opener(name: &str) -> bool {
    matches!(name, "getfenv" | "setfenv" | "loadstring")
}

/// Whether the names of a script can change. One that only keeps "local getfenv = getfenv" for later or reads
/// "getfenv().script" does nothing to them. Only worth asking if [`is_opener`] is true for one of its globals.
pub fn is_open(ast: &Ast) -> bool {
    let mut look = Look::default();
    // Both parts get each piece before what is inside it.
    let kept = std::cell::RefCell::new(&mut look);
    ast.main.body.walk(&mut |stat| kept.borrow_mut().stat(ast, stat), &mut |expr| kept.borrow_mut().expr(expr));
    look.mentions.iter().any(|at| !look.harmless.contains(at))
}

#[derive(Default)]
struct Look {
    /// The variables that hold one of the functions.
    held: HashMap<LocalId, bool>,
    /// The places where one of the functions is named, by where they begin.
    mentions: Vec<u32>,
    /// Those that change nothing.
    harmless: HashSet<u32>,
    /// Where fields get a value.
    targets: HashSet<u32>,
}

impl Look {
    /// Whether this names one of the functions, and whether that is "getfenv".
    fn named(&self, expr: &Expr) -> Option<bool> {
        match &expr.ungrouped().kind {
            ExprKind::Global(name) => is_opener(name).then_some(&**name == "getfenv"),
            ExprKind::Local(id) => self.held.get(id).copied(),
            _ => None,
        }
    }

    fn is_harmless(&mut self, expr: &Expr) {
        if self.named(expr).is_some() {
            self.harmless.insert(expr.ungrouped().span.start);
        }
    }

    /// "getfenv(1)" where nobody keeps the names that it gives.
    fn is_only_read(&mut self, expr: &Expr) {
        if let ExprKind::Call(call) = &expr.ungrouped().kind {
            if call.method.is_none() && self.named(&call.func) == Some(true) {
                self.harmless.insert(call.func.ungrouped().span.start);
            }
        }
    }

    fn stat(&mut self, ast: &Ast, stat: &Stat) {
        match &stat.kind {
            StatKind::Local { vars, values } => {
                for (var, value) in vars.iter().zip(values).filter(|(var, _)| !ast.locals[**var].assigned()) {
                    if let Some(is_getfenv) = self.named(value) {
                        self.held.insert(*var, is_getfenv);
                        self.is_harmless(value);
                    }
                }
            }
            StatKind::If { arms, .. } => arms.iter().for_each(|(cond, _)| self.is_harmless(cond)),
            StatKind::Assign { targets, .. } => self.targets.extend(targets.iter().map(|target| target.span.end)),
            StatKind::Compound { target, .. } | StatKind::Function { target, .. } => {
                self.targets.insert(target.span.end);
            }
            _ => {}
        }
    }

    fn expr(&mut self, expr: &Expr) {
        match &expr.kind {
            ExprKind::Global(_) | ExprKind::Local(_) if self.named(expr).is_some() => {
                self.mentions.push(expr.span.start);
            }
            ExprKind::Binary(op, a, b) => {
                if matches!(op, BinOp::Eq | BinOp::Ne) {
                    [a, b].into_iter().for_each(|side| {
                        self.is_harmless(side);
                        self.is_only_read(side);
                    });
                } else if *op == BinOp::And {
                    self.is_harmless(a);
                }
            }
            ExprKind::Unary(UnOp::Not, inner) => self.is_harmless(inner),
            ExprKind::IfElse(parts) => self.is_harmless(&parts[0]),
            ExprKind::Field(object, ..) | ExprKind::Index(object, _) if !self.targets.contains(&expr.span.end) => {
                self.is_only_read(object);
            }
            ExprKind::Call(call) if call.method.is_none() => {
                if matches!(&call.func.kind, ExprKind::Global(name) if matches!(&**name, "type" | "typeof")) {
                    call.args.iter().for_each(|arg| self.is_harmless(arg));
                }
            }
            _ => {}
        }
    }
}
