//! Counts why the value of a variable or a field isn't known where it is read. Each such place is followed back to the
//! first thing that nobody can look into. Reads the same list as `findings.rs`, and looks at each script by itself.
//! With a word, it also prints up to 40 places with that reason.

use std::collections::BTreeMap;
use std::io::Read;

use sharp_luau::ast::*;
use sharp_luau::diag::LineMap;
use sharp_luau::flow::Flow;
use sharp_luau::parser::parse;

const FAR: u32 = 12;

struct Look<'t> {
    ast: &'t Ast,
    flow: &'t Flow,
    /// All that each variable gets.
    gets: Vec<Vec<Got<'t>>>,
    /// Where each function goes that is written down as a value.
    goes: Vec<Goes>,
    /// Which argument of which local function an expression is.
    params: Vec<Option<FunctionId>>,
}

#[derive(Clone, Copy)]
enum Got<'t> {
    Value(&'t Expr),
    Further(&'t Expr),
    Looped(&'t Expr),
    Known,
}

#[derive(Clone, Copy, PartialEq)]
enum Goes {
    Elsewhere,
    ToOwnFunction,
    Named,
}

impl<'t> Look<'t> {
    fn new(ast: &'t Ast, flow: &'t Flow) -> Self {
        let count = ast.parents.len();
        let mut look = Self {
            ast,
            flow,
            gets: vec![Vec::new(); ast.locals.len()],
            goes: vec![Goes::Elsewhere; count],
            params: vec![None; ast.locals.len()],
        };
        let mut give = |id: LocalId, got| look.gets[id].push(got);
        let mut named: Vec<(LocalId, FunctionId)> = Vec::new();
        ast.main.body.each_stat(&mut |stat| match &stat.kind {
            StatKind::Local { vars, values } => {
                for (at, id) in vars.iter().enumerate() {
                    give(*id, got(values, at));
                    if let Some(ExprKind::Function(func)) = values.get(at).map(|value| &value.kind) {
                        named.push((*id, func.id));
                    }
                }
            }
            StatKind::Assign { targets, values } => {
                for (at, target) in targets.iter().enumerate() {
                    if let ExprKind::Local(id) = target.kind {
                        give(id, got(values, at));
                    }
                }
            }
            StatKind::Compound { target, value, .. } => {
                if let ExprKind::Local(id) = target.kind {
                    give(id, Got::Value(value));
                }
            }
            StatKind::GenericFor { vars, values, .. } => {
                vars.iter().for_each(|id| values.first().into_iter().for_each(|list| give(*id, Got::Looped(list))));
            }
            StatKind::LocalFunction { var, func } => named.push((*var, func.id)),
            _ => {}
        });
        for (_, function) in &named {
            look.goes[*function] = Goes::Named;
        }
        let functions = ast.functions();
        for (id, function) in functions.iter().enumerate() {
            function
                .iter()
                .for_each(|function| function.params.iter().for_each(|param| look.params[*param] = Some(id)));
        }
        ast.main.body.each_expr(&mut |expr| {
            let ExprKind::Call(call) = &expr.kind else { return };
            let is_own = call.method.is_none()
                && matches!(call.func.kind, ExprKind::Local(id) if named.iter().any(|(name, _)| *name == id));
            for arg in &call.args {
                if let (ExprKind::Function(func), true) = (&arg.kind, is_own) {
                    look.goes[func.id] = Goes::ToOwnFunction;
                }
            }
        });
        look
    }

    fn is_known(&self, expr: &Expr) -> bool {
        self.flow.value(expr).is_some()
    }

    fn variable(&self, id: LocalId, far: u32) -> &'static str {
        let local = &self.ast.locals[id];
        if far == 0 {
            return "too far";
        }
        if local.kind == LocalKind::Parameter && !local.assigned() {
            let Some(function) = self.params[id] else { return "parameter, others call the function" };
            return match self.goes[function] {
                Goes::ToOwnFunction => "parameter of a function given to a function of the script",
                Goes::Named if local.captured => "parameter that an inner function uses",
                Goes::Named => "parameter of a named function",
                Goes::Elsewhere => "parameter, others call the function",
            };
        }
        if local.writes.iter().any(|place| place.function != local.home) {
            return "changed by an inner function";
        }
        let mut unknown = self.gets[id].iter().filter_map(|got| match got {
            Got::Value(value) => self.reason(value, far - 1),
            Got::Further(value) => Some(self.further(value)),
            Got::Looped(list) => Some(match &list.ungrouped().kind {
                ExprKind::Call(call) if call.args.first().is_some_and(|arg| self.is_table(arg, far)) => {
                    "loop over a table of the script"
                }
                _ if self.is_table(list, far) => "loop over a table of the script",
                _ => "loop over something else",
            }),
            Got::Known => None,
        });
        unknown.next_back().unwrap_or("other")
    }

    /// Whether this is a table that the script makes, as far as one can see.
    fn is_table(&self, expr: &Expr, far: u32) -> bool {
        match &expr.ungrouped().kind {
            ExprKind::Table(_) => true,
            ExprKind::Local(id) if far > 0 => {
                self.gets[*id].iter().any(|got| matches!(got, Got::Value(value) if self.is_table(value, far - 1)))
            }
            _ => false,
        }
    }

    fn further(&self, expr: &Expr) -> &'static str {
        let ExprKind::Call(call) = &expr.ungrouped().kind else { return "varargs" };
        match &call.func.kind {
            ExprKind::Global(name) if matches!(&**name, "pcall" | "xpcall") => "what pcall gives",
            ExprKind::Local(id) if self.flow_function(*id) => "a further result of a function of the script",
            _ => "a further result of something else",
        }
    }

    fn flow_function(&self, id: LocalId) -> bool {
        self.ast.locals[id].kind == LocalKind::Function
            || self.gets[id].iter().any(|got| matches!(got, Got::Value(Expr { kind: ExprKind::Function(_), .. })))
    }

    /// Why this isn't known. Nothing if it is.
    fn reason(&self, expr: &Expr, far: u32) -> Option<&'static str> {
        if far == 0 {
            return Some("too far");
        }
        Some(match &expr.kind {
            ExprKind::Group(inner) | ExprKind::Let(_, inner) => return self.reason(inner, far - 1),
            ExprKind::Local(id) if !self.is_known(expr) => self.variable(*id, far - 1),
            ExprKind::Field(object, ..) | ExprKind::Index(object, _) if !self.is_known(expr) => {
                if self.is_table(object, far) {
                    self.table(object)
                } else {
                    match &object.ungrouped().kind {
                        ExprKind::Global(_) => "global or roblox",
                        ExprKind::Local(_) if self.is_known(object) => "global or roblox",
                        _ => self.reason(object, far - 1).unwrap_or("global or roblox"),
                    }
                }
            }
            ExprKind::Call(call) if !self.is_known(expr) => match (&call.func.kind, &call.method) {
                (_, Some(_)) => "what a method gives",
                (ExprKind::Global(name), _) if matches!(&**name, "pcall" | "xpcall") => "what pcall gives",
                (ExprKind::Global(name), _) if &**name == "require" => "a module",
                (ExprKind::Global(name), _) if &**name == "setmetatable" => "setmetatable",
                (ExprKind::Local(id), _) if self.flow_function(*id) => "the result of a function of the script",
                (ExprKind::Local(id), _) if self.ast.locals[*id].kind == LocalKind::Parameter => "calls a parameter",
                (ExprKind::Field(..) | ExprKind::Index(..), _) => "calls a field",
                _ => "calls something else",
            },
            ExprKind::Binary(BinOp::And | BinOp::Or, a, b) => {
                return self.reason(b, far - 1).or_else(|| self.reason(a, far - 1))
            }
            ExprKind::Binary(_, a, b) => return self.reason(a, far - 1).or_else(|| self.reason(b, far - 1)),
            ExprKind::IfElse(parts) => {
                return self.reason(&parts[1], far - 1).or_else(|| self.reason(&parts[2], far - 1))
            }
            ExprKind::Global(_) => "global or roblox",
            ExprKind::Vararg => "varargs",
            _ => return None,
        })
    }

    /// Why nothing is known about what is in a table of the script.
    fn table(&self, object: &Expr) -> &'static str {
        let ExprKind::Local(id) = object.ungrouped().kind else { return "a field of a table: a table in a table" };
        let local = &self.ast.locals[id];
        if local.captured {
            return "a field of a table that inner functions use";
        }
        let (mut to_own, mut to_others) = (false, false);
        self.ast.main.body.each_expr(&mut |expr| {
            let ExprKind::Call(call) = &expr.kind else { return };
            if call.args.iter().any(|arg| matches!(arg.kind, ExprKind::Local(other) if other == id)) {
                match call.func.kind {
                    ExprKind::Local(func) if self.flow_function(func) => to_own = true,
                    _ => to_others = true,
                }
            }
        });
        match (to_own, to_others) {
            (true, false) => "a field of a table given to a function of the script",
            (_, true) => "a field of a table given to something else",
            _ => "a field of a table: other",
        }
    }
}

fn got(values: &[Expr], at: usize) -> Got<'_> {
    match (values.get(at), values.last()) {
        (Some(value), _) => Got::Value(value),
        (None, Some(last)) if last.is_multi() => Got::Further(last),
        _ => Got::Known,
    }
}

fn main() {
    let word = std::env::args().nth(1);
    let mut list = String::new();
    std::io::stdin().read_to_string(&mut list).expect("a list");
    let work = move || {
        let (mut counts, mut all, mut known, mut shown) = (BTreeMap::new(), 0, 0, 0);
        for line in list.lines() {
            let mut parts = line.split('\t').skip(1);
            let (Some(name), Some(file)) = (parts.next(), parts.next()) else {
                panic!("not a line of the list: {line}")
            };
            let source = std::fs::read(file).unwrap_or_else(|error| panic!("{file}: {error}"));
            let parsed = parse(&source);
            if !parsed.errors.is_empty() {
                continue;
            }
            let look = Look::new(&parsed.ast, parsed.flow());
            let lines = LineMap::new(&source);
            parsed.ast.main.body.each_expr(&mut |expr| {
                let is_asked = match &expr.kind {
                    ExprKind::Local(id) => look.flow.callee_of(*id).is_none(),
                    ExprKind::Field(object, ..) | ExprKind::Index(object, _) => look.is_table(object, FAR),
                    _ => false,
                };
                if !is_asked || !look.flow.paths.is_reached(expr.span.start) {
                    return;
                }
                all += 1;
                let Some(reason) = look.reason(expr, FAR) else {
                    known += 1;
                    return;
                };
                *counts.entry(reason).or_insert(0) += 1;
                if shown < 40 && word.as_ref().is_some_and(|word| reason.contains(word.as_str())) {
                    shown += 1;
                    println!(
                        "{name}:{} {}",
                        lines.line(expr.span.start),
                        String::from_utf8_lossy(&source[expr.span.start as usize..expr.span.end as usize])
                    );
                }
            });
        }
        let mut counts: Vec<_> = counts.into_iter().collect();
        counts.sort_by_key(|(_, count): &(&str, usize)| std::cmp::Reverse(*count));
        println!("{all} places, {known} known");
        counts
            .iter()
            .for_each(|(reason, count)| println!("{count:>8}  {:>4.1}%  {reason}", *count as f64 * 100.0 / all as f64));
    };
    std::thread::Builder::new().stack_size(64 << 20).spawn(work).expect("a thread").join().expect("no panic");
}
