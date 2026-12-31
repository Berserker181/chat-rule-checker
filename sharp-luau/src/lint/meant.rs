//! Lines that can't do what they are written for: a comparison inside of `type(...)`, a default on the wrong side.

use std::rc::Rc;

use super::calls::FIXED;
use super::infer::{same, with_article, Type};
use super::roblox::MemberKind;
use super::Linter;
use crate::ast::*;
use crate::diag::Span;
use crate::possible::{FALSE, NILS};
use crate::quick::Set as HashSet;

/// Methods of every object that take a text first, so that a text in front shows that the object is missing.
const TAKES_TEXT: [&str; 9] = [
    "FindFirstChild",
    "WaitForChild",
    "FindFirstChildOfClass",
    "FindFirstChildWhichIsA",
    "FindFirstAncestor",
    "FindFirstAncestorOfClass",
    "GetPropertyChangedSignal",
    "GetAttribute",
    "IsA",
];

/// Properties that people look for as children, by the class that has them.
const NO_CHILDREN: [(&str, &str); 3] =
    [("Player", "Character"), ("Workspace", "CurrentCamera"), ("Players", "LocalPlayer")];

fn is_comparison(expr: &Expr) -> bool {
    use BinOp::*;
    match &expr.ungrouped().kind {
        ExprKind::Binary(op, ..) => matches!(op, Eq | Ne | Lt | Le | Gt | Ge),
        ExprKind::Unary(UnOp::Not, _) => true,
        _ => false,
    }
}

/// `a or b or c`, one after the other.
fn choices<'e>(expr: &'e Expr, all: &mut Vec<&'e Expr>) {
    match &expr.ungrouped().kind {
        ExprKind::Binary(BinOp::Or, a, b) => {
            choices(a, all);
            choices(b, all);
        }
        _ => all.push(expr),
    }
}

/// Whether the expression always needs a member of this value, whatever else happens in it.
fn needs_member(expr: &Expr, value: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Field(object, ..) => same(object, value) || needs_member(object, value),
        ExprKind::Index(object, key) => same(object, value) || needs_member(object, value) || needs_member(key, value),
        ExprKind::Call(call) => {
            call.method.is_some() && same(&call.func, value)
                || needs_member(&call.func, value)
                || call.args.iter().any(|arg| needs_member(arg, value))
        }
        ExprKind::Binary(BinOp::And | BinOp::Or, a, _) => needs_member(a, value),
        ExprKind::Binary(_, a, b) => needs_member(a, value) || needs_member(b, value),
        ExprKind::Unary(_, inner) | ExprKind::Group(inner) => needs_member(inner, value),
        _ => false,
    }
}

impl Linter<'_> {
    /// `type(x == "table")`
    pub(super) fn type_of_comparison(&mut self, path: &str, call: &Call) {
        let [Expr { kind: ExprKind::Binary(BinOp::Eq | BinOp::Ne, _, name), .. }] = &call.args[..] else { return };
        const NAMES: [&[u8]; 9] =
            [b"nil", b"boolean", b"number", b"string", b"table", b"function", b"thread", b"userdata", b"Instance"];
        if matches!(&name.kind, ExprKind::Str(name) if NAMES.contains(&&**name)) {
            let message = format!(
                "This compares first, so '{path}' always gives 'boolean'; the bracket belongs in front of the comparison"
            );
            self.warn("AlwaysTrue", call.args[0].span, message);
        }
    }

    /// `typeof(x) == nil`
    pub(super) fn type_is_nil(&mut self, op: BinOp, call: &Expr, other: &Expr, span: Span) -> bool {
        let (ExprKind::Call(call), ExprKind::Nil) = (&call.ungrouped().kind, &other.ungrouped().kind) else {
            return false;
        };
        let is_type = self.builtin_path(&call.func).is_some_and(|path| matches!(&*path, "type" | "typeof"));
        if is_type {
            let result = if op == BinOp::Eq { "false" } else { "true" };
            let message = format!("This is always {result}: it gives a text, which is never nil; compare with \"nil\"");
            self.warn("AlwaysTrue", span, message);
        }
        is_type
    }

    /// `door.FindFirstChild("Handle")`
    pub(super) fn without_colon(&mut self, object: &Expr, name: &Rc<str>, span: Span, args: &[Expr]) {
        let [Expr { kind: ExprKind::Str(_), .. }] = args else { return };
        if !TAKES_TEXT.contains(&&**name) || self.fields.contains(name) || self.is_of_module(object) {
            return;
        }
        let message = format!("'{name}' is a method, so it has to be called with a colon: ':{name}(...)'");
        self.error("MethodCall", span, message);
    }

    /// A library or what another module gives can have functions with any name.
    fn is_of_module(&self, object: &Expr) -> bool {
        match &object.ungrouped().kind {
            ExprKind::Global(_) => true,
            ExprKind::Local(id) => {
                let local = &self.ast.locals[*id];
                local.kind != LocalKind::Parameter && local.name.starts_with(|first: char| first.is_uppercase())
            }
            ExprKind::Field(inner, ..) => self.is_of_module(inner),
            _ => false,
        }
    }

    /// `"now " .. (arg == "on" or arg == "true" and "locked" or "open")`
    pub(super) fn joins_an_answer(&mut self, side: &Expr) {
        if !matches!(side.ungrouped().kind, ExprKind::Binary(BinOp::Or, ..)) {
            return;
        }
        let mut all = Vec::new();
        choices(side, &mut all);
        all.pop();
        if let Some(answer) = all.into_iter().find(|choice| is_comparison(choice)) {
            let message = "This can be true, and joining that to text fails; \
                           put brackets around the whole condition in front of 'and'";
            self.error("TypeMismatch", answer.span, message);
        }
    }

    /// `part and part:IsA("Tool") or part:IsA("Model")`
    pub(super) fn nil_after_all(&mut self, first: &Expr, second: &Expr) {
        let ExprKind::Binary(BinOp::And, asked, _) = &first.ungrouped().kind else { return };
        let mut asked = &**asked;
        while let ExprKind::Binary(BinOp::And, inner, _) = &asked.ungrouped().kind {
            asked = inner;
        }
        let asked = asked.ungrouped();
        // Most who write this ask for something that is always there. What was searched for can be missing.
        let ExprKind::Local(id) = asked.kind else { return };
        if !self.searched().contains(&id) || !needs_member(second.ungrouped(), asked) {
            return;
        }
        if self.flow.value(asked).is_some_and(|value| value.kinds != 0 && !value.can(NILS | FALSE)) {
            return;
        }
        let name = &self.ast.locals[id].name;
        let message =
            format!("If '{name}' is nil, this part still runs and fails; put brackets around what stands behind 'and'");
        self.error("TypeMismatch", second.span, message);
    }

    /// Locals that got the answer of a search, which is nil when there is nothing.
    fn searched(&self) -> &HashSet<LocalId> {
        self.searched.get_or_init(|| {
            let mut found = HashSet::default();
            self.ast.main.body.each_stat(&mut |stat| {
                let StatKind::Local { vars, values } = &stat.kind else { return };
                for (var, value) in vars.iter().zip(values) {
                    let ExprKind::Call(call) = &value.kind else { continue };
                    if call.method.as_ref().is_some_and(|(name, _)| name.starts_with("FindFirst")) {
                        found.insert(*var);
                    }
                }
            });
            found
        })
    }

    /// `RunService.Stepped:Connect(function(dt) ... end)`
    pub(super) fn time_since_start(&mut self, event: &Expr, function: Option<&Expr>) {
        let ExprKind::Field(object, name, _) = &event.ungrouped().kind else { return };
        let Some(ExprKind::Function(func)) = function.map(|function| &function.kind) else { return };
        let [first] = func.params[..] else { return };
        let first = &self.ast.locals[first];
        let is_step =
            ["dt", "delta", "deltatime", "step", "elapsed"].contains(&&*first.name.to_lowercase().replace('_', ""));
        if &**name == "Stepped"
            && is_step
            && !first.reads.is_empty()
            && matches!(self.infer(object), Type::Object("RunService", _))
        {
            let message = format!(
                "The first value of 'Stepped' is how long the game runs; the time since the last step is the second: \
                 function(_, {})",
                first.name
            );
            self.warn("CallbackResult", first.span, message);
        }
    }

    /// `math.clamp(0, 1, value)`
    pub(super) fn clamps_a_number(&mut self, args: &[Expr]) {
        let [value, least, most] = args else { return };
        let is_number = |expr: &Expr| super::infer::constant(expr).is_some();
        if is_number(value) && is_number(least) && !is_number(most) {
            let message = "In 'math.clamp' the value comes first, then the smallest and the largest one";
            self.error("ArgumentCount", value.span, message);
        }
    }

    /// `node:GetAttribute("Until") or 0 > now`
    pub(super) fn default_of_comparison(&mut self, first: &Expr, second: &Expr) {
        let ExprKind::Binary(BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge, default, _) = &second.kind else { return };
        let ExprKind::Call(call) = &first.kind else { return };
        let gives_number = match &call.method {
            Some((name, _)) => &**name == "GetAttribute",
            None => self.builtin_path(&call.func).as_deref() == Some("tonumber"),
        };
        if gives_number && matches!(default.kind, ExprKind::Number(_)) {
            let message = "This compares only the number behind 'or'; the brackets are missing: (value or 0) > other";
            self.warn("ComparisonPrecedence", second.span, message);
        }
    }

    /// `player:WaitForChild("Character")`
    pub(super) fn property_as_child(&mut self, ty: &str, method: &str, name: Option<&Expr>, count: usize) {
        let Some((name, ExprKind::Str(text))) = name.map(|name| (name, &name.kind)) else { return };
        let is_one = |(class, property): &&(&str, &str)| *class == ty && property.as_bytes() == &**text;
        let Some((class, property)) = NO_CHILDREN.iter().find(is_one) else { return };
        let result = match method {
            "WaitForChild" if count == 1 => "waits forever",
            "WaitForChild" | "FindFirstChild" => "never finds anything",
            _ => return,
        };
        let message =
            format!("'{property}' is a property of {class} and no child, so this {result}; use '.{property}'");
        self.error("UnknownMember", name.span, message);
    }

    /// `part.BrickColor = BrickColor.new("Red").Color` for something that nobody knows the class of.
    pub(super) fn value_of_any(&mut self, name: &str, value: &Expr) {
        let Type::Object(given, _) = self.infer(value) else { return };
        // An own table can keep anything under "Delta" or "BackgroundColor".
        let is_only_of_roblox = name.ends_with("Color3") || matches!(name, "BrickColor" | "AnchorPoint");
        if !FIXED.contains(&given) || !is_only_of_roblox {
            return;
        }
        let mut wanted = None;
        for ty in self.api.types.values() {
            let Some(member) = ty.members.get(name) else { continue };
            match (member.kind, member.result) {
                (MemberKind::Property, Some(result)) if FIXED.contains(&result) => {
                    if *wanted.get_or_insert(result) != result {
                        return;
                    }
                }
                _ => return,
            }
        }
        if let Some(wanted) = wanted.filter(|wanted| *wanted != given) {
            let message = format!("'{name}' takes {}, but this is {}", with_article(wanted), with_article(given));
            self.error("TypeMismatch", value.span, message);
        }
    }

    /// `TweenService:Create(bar.Size, info, {Size = ...})`
    pub(super) fn tween_of_value(&mut self, args: &[Expr]) {
        let [object, _, goal] = args else { return };
        let (ExprKind::Field(_, property, span), ExprKind::Table(items)) = (&object.kind, &goal.kind) else { return };
        // Many keep a UIScale under this name.
        if &**property != "Scale"
            && items.iter().any(|item| matches!(item, TableItem::Named(name, ..) if name == property))
        {
            let message = format!("'Create' needs the object, not its {property}; leave out '.{property}'");
            self.error("TypeMismatch", *span, message);
        }
    }

    /// `select(index)`
    pub(super) fn selects_nothing(&mut self, call: &Call, span: Span) {
        if matches!(&call.args[..], [only] if !only.is_multi()) {
            self.warn("ArgumentCount", span, "'select' gets no list, so it gives nothing; write select(index, ...)");
        }
    }
}
