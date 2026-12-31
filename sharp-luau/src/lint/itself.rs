//! Functions that call themselves for ever: whatever they ask before the call has the same answer in the next call, so
//! that one comes to the same call again.
//!
//! This is only said if everything that runs before the call is known and changes nothing. A call that waits is left out
//! too: it takes days until the stack is full.

use std::cell::{Cell, RefCell};

use super::{infer, Linter};
use crate::ast::*;
use crate::diag::Span;

/// Methods of Roblox and of texts that only look, and give the same answer as long as nothing changes.
const LOOKS: [&str; 34] = [
    "IsA",
    "GetChildren",
    "GetDescendants",
    "FindFirstChild",
    "FindFirstChildOfClass",
    "FindFirstChildWhichIsA",
    "FindFirstAncestor",
    "FindFirstAncestorOfClass",
    "FindFirstAncestorWhichIsA",
    "FindFirstDescendant",
    "GetAttribute",
    "GetAttributes",
    "GetTags",
    "HasTag",
    "GetFullName",
    "IsDescendantOf",
    "IsAncestorOf",
    "GetPivot",
    "GetService",
    "GetPlayers",
    "Dot",
    "Cross",
    "byte",
    "find",
    "format",
    "gmatch",
    "len",
    "lower",
    "match",
    "rep",
    "reverse",
    "split",
    "sub",
    "upper",
];

/// How a piece of code goes on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    /// Everything is as it was.
    Same,
    /// Nothing after it runs.
    Over,
    /// It changed something, waited, or did something that nobody knows.
    New,
}

struct Look<'l, 'a> {
    lint: &'l Linter<'a>,
    func: &'l Function,
    is_itself: &'l dyn Fn(&Call) -> bool,
    /// The variables of the loops around the current place.
    loops: RefCell<Vec<LocalId>>,
    /// All that was asked since the first of these loops is what kind of thing their variables are.
    asks_kinds: Cell<bool>,
    /// Something was asked that can be different the next time, such as how deep it is.
    has_asked: Cell<bool>,
    /// How often something new was met.
    news: Cell<u32>,
    /// The calls, and whether only the kinds of things were asked in the loops around them.
    found: RefCell<Vec<(Endless, bool)>>,
}

/// A call that never comes back.
struct Endless {
    span: Span,
    /// It is the first thing that the function does.
    is_first: bool,
}

impl Linter<'_> {
    /// Reports each call that certainly never comes back, because the function comes to it again and again.
    pub(super) fn endless_calls(&mut self) {
        self.ast.main.body.each_stat(&mut |stat| match &stat.kind {
            StatKind::Function { target, func } => self.calls_itself(target, func),
            StatKind::LocalFunction { var, func } => self.local_calls_itself(*var, func),
            _ => {}
        });
    }

    /// The function that `function a.b()` makes.
    fn calls_itself(&mut self, target: &Expr, func: &Function) {
        let is_named = |call: &Call| call.method.is_none() && infer::same(&call.func, target);
        match &target.kind {
            // Nothing else may ever take its place.
            ExprKind::Local(id) if self.ast.locals[*id].writes.len() == 1 => self.never_ends(func, &is_named),
            ExprKind::Global(name) if self.global_functions.contains_key(name) => self.never_ends(func, &is_named),
            ExprKind::Field(object, name, _) => {
                let ExprKind::Local(class) = object.kind else { return };
                if self.ast.locals[class].assigned() || !self.methods.contains_key(&(class, name.clone())) {
                    return;
                }
                let own = func.params.first().copied().filter(|own| {
                    self.objects.get(own) == Some(&class) && self.classes.contains(&class) && !self.given.contains(name)
                });
                let is_own = Cell::new(false);
                let is_itself = |call: &Call| match (&call.method, &call.func.kind) {
                    (Some((method, _)), ExprKind::Local(id)) if method == name => {
                        is_own.set(is_own.get() | (own == Some(*id)));
                        *id == class || own == Some(*id)
                    }
                    (Some(_), _) => false,
                    (None, _) => infer::same(&call.func, target),
                };
                let calls = Look::new(self, func, &is_itself).calls();
                // "Door.close(part)" hands over something that has its own "close".
                if !calls.is_empty() && is_own.get() && self.is_called_by_name(target, func) {
                    return;
                }
                self.tell(calls);
            }
            _ => {}
        }
    }

    /// The same for `local function`.
    fn local_calls_itself(&mut self, var: LocalId, func: &Function) {
        let is_used = self.ast.locals[var].reads.iter().any(|place| place.function == func.id);
        if is_used && !self.ast.locals[var].assigned() {
            self.never_ends(func, &|call| {
                call.method.is_none() && matches!(call.func.kind, ExprKind::Local(id) if id == var)
            });
        }
    }

    fn never_ends(&mut self, func: &Function, is_itself: &dyn Fn(&Call) -> bool) {
        let calls = Look::new(self, func, is_itself).calls();
        self.tell(calls);
    }

    fn tell(&mut self, calls: Vec<Endless>) {
        for call in calls {
            let message = if call.is_first {
                "This function calls itself before it does anything else, so it never ends and always fails"
            } else {
                "This function calls itself here, and nothing that it asks about has changed, so it never ends and always fails"
            };
            if !self.excused.contains(&call.span.start) {
                self.error("InfiniteLoop", call.span, message);
            }
        }
    }

    /// Whether something outside this function calls it like `Door.close(...)`.
    fn is_called_by_name(&self, target: &Expr, func: &Function) -> bool {
        let mut is_called = false;
        self.ast.main.body.each_expr(&mut |expr| {
            if let ExprKind::Call(call) = &expr.kind {
                let is_inside = expr.span.start >= func.span.start && expr.span.end <= func.span.end;
                is_called |= !is_inside && call.method.is_none() && infer::same(&call.func, target);
            }
        });
        is_called
    }
}

impl<'l, 'a> Look<'l, 'a> {
    fn new(lint: &'l Linter<'a>, func: &'l Function, is_itself: &'l dyn Fn(&Call) -> bool) -> Self {
        Self {
            lint,
            func,
            is_itself,
            loops: RefCell::default(),
            asks_kinds: Cell::new(true),
            has_asked: Cell::new(false),
            news: Cell::new(0),
            found: RefCell::default(),
        }
    }

    fn calls(self) -> Vec<Endless> {
        // Most functions don't call themselves at all.
        let mut is_there = false;
        for stat in &self.func.body.stats {
            stat.each_expr(&mut |expr| {
                is_there |= matches!(&expr.kind, ExprKind::Call(call) if (self.is_itself)(call));
            });
        }
        if is_there {
            self.block(&self.func.body);
            if self.found.borrow().is_empty() {
                self.only_call();
            }
        }
        self.found.into_inner().into_iter().map(|(call, _)| call).collect()
    }

    /// `return self:get(text, text:reader():length())` as all that the function does. What it asks for first can change
    /// something, but nothing looks at that. Only a call that waits could make this a slow loop that somebody wanted.
    fn only_call(&self) {
        let [Stat { kind: StatKind::Return(values), .. }] = &*self.func.body.stats else { return };
        let [Expr { kind: ExprKind::Call(call), span, .. }] = &**values else { return };
        if !(self.is_itself)(call) {
            return;
        }
        let mut is_plain = true;
        for value in &call.args {
            value.walk(&mut |part| {
                is_plain &= match &part.kind {
                    ExprKind::Call(asked) => match &asked.method {
                        Some((name, _)) => {
                            !["Wait", "wait", "Async", "Yield", "yield", "await"].iter().any(|slow| name.contains(slow))
                        }
                        None => false,
                    },
                    ExprKind::Local(_) | ExprKind::Field(..) | ExprKind::Number(_) | ExprKind::Str(_) => true,
                    _ => false,
                };
            });
        }
        if is_plain {
            self.found.borrow_mut().push((Endless { span: *span, is_first: true }, true));
        }
    }

    fn new_way(&self) -> Way {
        self.news.set(self.news.get() + 1);
        Way::New
    }

    fn block(&self, block: &'l Block) -> Way {
        for stat in &block.stats {
            match self.stat(stat) {
                Way::Same => {}
                other => return other,
            }
        }
        Way::Same
    }

    fn stat(&self, stat: &'l Stat) -> Way {
        match &stat.kind {
            StatKind::Local { values, .. } => self.values(values),
            StatKind::LocalFunction { .. } | StatKind::Type(_) => Way::Same,
            StatKind::Call(call) => self.value(call),
            StatKind::Do(block) => self.block(block),
            StatKind::Return(values) => match self.values(values) {
                Way::Same => Way::Over,
                other => other,
            },
            StatKind::Break | StatKind::Continue => Way::Over,
            StatKind::Assign { targets, values } => {
                let way = self.values(values);
                match way {
                    // A variable of this very call.
                    Way::Same if targets.iter().all(|target| self.is_own(target)) => Way::Same,
                    Way::Same => self.new_way(),
                    other => other,
                }
            }
            StatKind::If { arms, otherwise } => {
                let asked = self.asks_kinds.get();
                let mut ways = Vec::new();
                for (cond, block) in arms {
                    match self.value(cond) {
                        Way::Same => {}
                        other => return other,
                    }
                    self.has_asked.set(true);
                    self.asks_kinds.set(self.asks_kinds.get() && self.is_about_kind(cond));
                    ways.push(self.block(block));
                }
                ways.push(otherwise.as_ref().map_or(Way::Same, |block| self.block(block)));
                self.asks_kinds.set(asked);
                if ways.contains(&Way::New) {
                    Way::New
                } else if ways.contains(&Way::Same) {
                    Way::Same
                } else {
                    Way::Over
                }
            }
            StatKind::NumericFor { from, to, step, body, .. } => {
                for value in [Some(from), Some(to), step.as_ref()].into_iter().flatten() {
                    match self.value(value) {
                        Way::Same => {}
                        other => return other,
                    }
                }
                self.repeated(body, false)
            }
            StatKind::GenericFor { vars, values, body } => match self.values(values) {
                Way::Same => {
                    let count = self.loops.borrow().len();
                    self.loops.borrow_mut().extend(vars);
                    let way = self.repeated(body, values.first().is_some_and(|value| self.is_given(value)));
                    self.loops.borrow_mut().truncate(count);
                    way
                }
                other => other,
            },
            _ => self.new_way(),
        }
    }

    /// A loop. What it does for one thing can change what it finds at the next one, unless it is only asked what kind of
    /// thing that is.
    fn repeated(&self, body: &'l Block, goes_through_given: bool) -> Way {
        let (news, count) = (self.news.get(), self.found.borrow().len());
        self.has_asked.set(true);
        self.block(body);
        if self.news.get() == news {
            return Way::Same;
        }
        let mut place = 0;
        self.found.borrow_mut().retain(|(_, asks_kinds)| {
            place += 1;
            place <= count || goes_through_given && *asks_kinds
        });
        Way::New
    }

    fn values(&self, values: &'l [Expr]) -> Way {
        values.iter().map(|value| self.value(value)).find(|way| *way != Way::Same).unwrap_or(Way::Same)
    }

    fn value(&self, expr: &'l Expr) -> Way {
        match &expr.kind {
            ExprKind::Function(_) => return Way::Same,
            ExprKind::Error => return self.new_way(),
            _ => {}
        }
        let mut way = Way::Same;
        expr.parts(&mut |part| {
            if way != Way::Same {
                return;
            }
            way = match part {
                Part::Expr(inner) => self.value(inner),
                Part::Maybe(inner) => {
                    self.has_asked.set(true);
                    let asked = self.asks_kinds.replace(false);
                    let way = self.value(inner);
                    self.asks_kinds.set(asked);
                    if way == Way::Over {
                        Way::Same
                    } else {
                        way
                    }
                }
                Part::Calls(call) => self.call(call, expr.span),
                _ => Way::Same,
            };
        });
        way
    }

    fn call(&self, call: &'l Call, span: Span) -> Way {
        if (self.is_itself)(call) {
            // Whatever it gets, every call comes here.
            if self.has_asked.get() && !self.comes_again(call) {
                return self.new_way();
            }
            let first = self.func.body.stats.first();
            let is_first = first.is_some_and(|first| match &first.kind {
                StatKind::Call(call) => call.ungrouped().span == span,
                StatKind::Return(values) => values.first().is_some_and(|value| value.ungrouped().span == span),
                _ => false,
            });
            self.found.borrow_mut().push((Endless { span, is_first }, self.asks_kinds.get()));
            return Way::Over;
        }
        let is_known = match (&call.method, &call.func.kind) {
            (Some((name, _)), _) => LOOKS.contains(&&**name) && !self.lint.fields.contains(name),
            (None, ExprKind::Global(name)) if self.lint.assigned.contains(name) => false,
            (None, ExprKind::Global(name)) => match &**name {
                "error" => return Way::Over,
                "assert" => {
                    self.has_asked.set(true);
                    true
                }
                "type" | "typeof" | "tostring" | "tonumber" | "rawequal" | "rawget" | "rawlen" | "select" | "next"
                | "pairs" | "ipairs" | "unpack" => true,
                _ => false,
            },
            (None, ExprKind::Field(library, name, _)) => {
                let ExprKind::Global(library) = &library.kind else { return self.new_way() };
                !self.lint.assigned.contains(library)
                    && match &**library {
                        "math" => !matches!(&**name, "random" | "randomseed"),
                        "string" => &**name != "gsub",
                        "table" => matches!(&**name, "find" | "concat" | "unpack" | "pack" | "clone" | "create"),
                        "bit32" | "utf8" | "vector" | "Vector2" | "Vector3" | "CFrame" | "Color3" | "UDim"
                        | "UDim2" => true,
                        _ => false,
                    }
            }
            _ => false,
        };
        if is_known {
            Way::Same
        } else {
            self.new_way()
        }
    }

    /// Whether the next call gets the same values, except for what nobody has looked at before this call.
    fn comes_again(&self, call: &Call) -> bool {
        let object = call.method.as_ref().map(|_| &call.func);
        let mut given = object.into_iter().chain(&call.args);
        let locals = &self.lint.ast.locals;
        let is_rest = |value: Option<&Expr>| matches!(value.map(|value| &value.kind), Some(ExprKind::Vararg));
        for param in &self.func.params {
            let value = given.next();
            let is_same =
                matches!(value.map(|value| &value.ungrouped().kind), Some(ExprKind::Local(id)) if id == param);
            let is_asked =
                || locals[*param].reads.iter().any(|place| !place.in_type && place.span.start < call.func.span.start);
            if locals[*param].assigned() || !is_same && is_asked() || is_rest(value) {
                return false;
            }
        }
        !self.func.is_vararg || is_rest(given.next())
    }

    /// A variable that this call has for itself. All that it can get comes from the same values.
    fn is_own(&self, target: &Expr) -> bool {
        matches!(target.kind, ExprKind::Local(id) if {
            let local = &self.lint.ast.locals[id];
            local.home == self.func.id && local.kind != LocalKind::Parameter
        })
    }

    /// Whether a loop goes through what was handed to this function: "list", "pairs(list)", "folder:GetChildren()".
    fn is_given(&self, value: &Expr) -> bool {
        match &value.ungrouped().kind {
            ExprKind::Local(id) => self.func.params.contains(id),
            ExprKind::Call(call) => match (&call.method, &call.func.kind) {
                (Some((name, _)), ExprKind::Local(id)) => {
                    matches!(&**name, "GetChildren" | "GetDescendants") && self.func.params.contains(id)
                }
                (None, ExprKind::Global(name)) => {
                    matches!(&**name, "pairs" | "ipairs") && call.args.first().is_some_and(|list| self.is_given(list))
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// Whether a condition only asks what kind of thing the variable of a loop is. That stays as it is.
    fn is_about_kind(&self, cond: &Expr) -> bool {
        let is_variable = |expr: &Expr| matches!(expr.kind, ExprKind::Local(id) if self.loops.borrow().contains(&id));
        match &cond.ungrouped().kind {
            ExprKind::Unary(UnOp::Not, inner) => self.is_about_kind(inner),
            ExprKind::Binary(BinOp::And | BinOp::Or, a, b) => self.is_about_kind(a) && self.is_about_kind(b),
            ExprKind::Binary(BinOp::Eq | BinOp::Ne, a, b) => match (&a.kind, &b.kind) {
                (ExprKind::Field(object, name, _), ExprKind::Str(_)) => &**name == "ClassName" && is_variable(object),
                (ExprKind::Call(call), ExprKind::Str(_)) => {
                    matches!(&call.func.kind, ExprKind::Global(name) if matches!(&**name, "type" | "typeof"))
                        && call.args.first().is_some_and(is_variable)
                }
                _ => false,
            },
            ExprKind::Call(call) => {
                call.method.as_ref().is_some_and(|(name, _)| &**name == "IsA") && is_variable(&call.func)
            }
            _ => false,
        }
    }
}
