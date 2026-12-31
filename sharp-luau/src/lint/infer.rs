//! What can be told about the type of an expression without running it, and
//! the checks on operators and conditions.

use std::cell::Cell;
use std::rc::Rc;

use super::calls::FIXED;
use super::{roblox, Linter};
use crate::ast::*;
use crate::because::Reason;
use crate::diag::Span;
use crate::flow::{is_library_function, GLOBAL_FUNCTIONS};
use crate::possible::*;
use crate::quick::{Map as HashMap, Set as HashSet};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Type {
    #[default]
    Unknown,
    Nil,
    Bool,
    Number,
    Str,
    Table,
    Function,
    /// An instance of a Roblox class or data type; `true` if it cannot be of
    /// a more specific class.
    Object(&'static str, bool),
}

/// Whether a table that is followed has no metatable. Nobody follows one whose metatable isn't known.
fn is_plain(value: &Value) -> bool {
    match &value.what {
        What::Fixed(shape) | What::Fresh(shape) => shape.class.is_none(),
        What::Site(_) | What::Import(_) => true,
        _ => false,
    }
}

impl Type {
    pub fn describe(self) -> String {
        match self {
            Type::Unknown => "an unknown value".into(),
            Type::Nil => "nil".into(),
            Type::Bool => "a boolean".into(),
            Type::Number => "a number".into(),
            Type::Str => "a string".into(),
            Type::Table => "a table".into(),
            Type::Function => "a function".into(),
            Type::Object(name, _) => with_article(name),
        }
    }
}

pub(super) fn with_article(name: &str) -> String {
    format!("{} {name}", if name.starts_with(['A', 'E', 'I', 'O']) { "an" } else { "a" })
}

/// The dotted name of an expression, if it has one.
pub(super) fn path(linter: &Linter, expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::Global(name) => Some(name.to_string()),
        ExprKind::Local(id) => Some(linter.name(*id).to_string()),
        ExprKind::Field(object, name, _) => Some(format!("{}.{name}", path(linter, object)?)),
        ExprKind::Group(inner) => path(linter, inner),
        _ => None,
    }
}

/// The name of something that can be missing.
fn name_of(linter: &Linter, expr: &Expr) -> Option<String> {
    let expr = expr.ungrouped();
    matches!(expr.kind, ExprKind::Local(_) | ExprKind::Field(..)).then(|| path(linter, expr)).flatten()
}

/// Whether two expressions always have the same value and no side effects.
pub(super) fn same(a: &Expr, b: &Expr) -> bool {
    match (&a.ungrouped().kind, &b.ungrouped().kind) {
        (ExprKind::Nil, ExprKind::Nil) => true,
        (ExprKind::Bool(a), ExprKind::Bool(b)) => a == b,
        (ExprKind::Number(a), ExprKind::Number(b)) => a == b,
        (ExprKind::Str(a), ExprKind::Str(b)) => a == b,
        (ExprKind::Local(a), ExprKind::Local(b)) => a == b,
        (ExprKind::Global(a), ExprKind::Global(b)) => a == b,
        (ExprKind::Field(a, x, _), ExprKind::Field(b, y, _)) => x == y && same(a, b),
        (ExprKind::Index(a, x), ExprKind::Index(b, y)) => same(a, b) && same(x, y),
        (ExprKind::Unary(o, a), ExprKind::Unary(p, b)) => o == p && same(a, b),
        (ExprKind::Binary(o, a, x), ExprKind::Binary(p, b, y)) => o == p && same(a, b) && same(x, y),
        _ => false,
    }
}

pub(super) fn constant(expr: &Expr) -> Option<f64> {
    match &expr.ungrouped().kind {
        ExprKind::Number(n) => Some(*n),
        ExprKind::Unary(UnOp::Neg, inner) => constant(inner).map(|n| -n),
        _ => None,
    }
}

/// Whether a literal counts as true.
fn truth(expr: &Expr) -> Option<bool> {
    match expr.ungrouped().kind {
        ExprKind::Nil | ExprKind::Bool(false) => Some(false),
        ExprKind::Bool(true)
        | ExprKind::Number(_)
        | ExprKind::Str(_)
        | ExprKind::Table(_)
        | ExprKind::Function(_)
        | ExprKind::Interp(..) => Some(true),
        _ => None,
    }
}

fn is_text(expr: &Expr) -> bool {
    matches!(expr.ungrouped().kind, ExprKind::Str(_) | ExprKind::Interp(..))
}

/// Functions of Luau and Roblox that are nothing else, next to [`GLOBAL_FUNCTIONS`].
const MORE_FUNCTIONS: [&str; 19] = [
    "settings",
    "UserSettings",
    "wait",
    "delay",
    "spawn",
    "tick",
    "time",
    "elapsedTime",
    "stats",
    "getmetatable",
    "setmetatable",
    "rawget",
    "rawset",
    "rawequal",
    "rawlen",
    "newproxy",
    "loadstring",
    "getfenv",
    "setfenv",
];

/// "Enum.UserInputType.Touch"
fn is_enum_item(expr: &Expr) -> bool {
    let ExprKind::Field(list, ..) = &expr.kind else { return false };
    matches!(&list.kind, ExprKind::Field(all, ..) if matches!(&all.kind, ExprKind::Global(name) if &**name == "Enum"))
}

/// Splits `subject == literal` (or `~=`).
fn comparison(expr: &Expr, wanted: BinOp) -> Option<(&Expr, &Expr)> {
    let ExprKind::Binary(op, a, b) = &expr.ungrouped().kind else { return None };
    if *op != wanted {
        return None;
    }
    let literal = |e: &Expr| match &e.kind {
        ExprKind::Str(_) | ExprKind::Number(_) | ExprKind::Bool(_) | ExprKind::Nil => true,
        _ => is_enum_item(e),
    };
    match (literal(a), literal(b)) {
        (false, true) => Some((a, b)),
        (true, false) => Some((b, a)),
        _ => None,
    }
}

impl Linter<'_> {
    /// A type as Roblox's lists name it.
    pub(super) fn object(&self, name: &str) -> Type {
        let name = match name.trim_end_matches('?') {
            "number" => return Type::Number,
            "string" => return Type::Str,
            "boolean" => return Type::Bool,
            list if list.starts_with('{') => return Type::Table,
            item if item.starts_with("Enum.") => "EnumItem",
            name => name,
        };
        self.api.types.get_key_value(name).map_or(Type::Unknown, |(name, _)| Type::Object(name, false))
    }

    pub(super) fn infer(&self, expr: &Expr) -> Type {
        self.declared_type(expr).unwrap_or_else(|| self.infer_value(expr))
    }

    pub(super) fn infer_value(&self, expr: &Expr) -> Type {
        match &expr.kind {
            ExprKind::Nil => Type::Nil,
            ExprKind::Bool(_) => Type::Bool,
            ExprKind::Number(_) => Type::Number,
            ExprKind::Str(_) | ExprKind::Interp(..) => Type::Str,
            ExprKind::Function(_) => Type::Function,
            ExprKind::Table(_) => Type::Table,
            ExprKind::Group(inner) => self.infer(inner),
            ExprKind::Local(_) if self.flow.is_judged(expr.span.start) => Type::Unknown,
            ExprKind::Local(id) => match self.facts[*id].ty {
                Type::Unknown => match self.type_here(expr) {
                    Type::Unknown => self.kept_in_local(*id),
                    ty => ty,
                },
                Type::Object(class, is_exact) => match self.type_here(expr) {
                    // After "if one == nil".
                    Type::Nil => Type::Nil,
                    // After "if one:IsA('Model')" it is more than an Instance.
                    Type::Object(here, is_here_exact) if !is_exact && self.api.inherits(here, class) => {
                        Type::Object(here, is_here_exact)
                    }
                    _ => Type::Object(class, is_exact),
                },
                // After "if Service then", the module gives something else than it does now.
                _ if self.flow.is_borrowed(*id) => self.type_here(expr),
                ty => ty,
            },
            ExprKind::Global(name) if self.is_builtin(name) => match &**name {
                "game" | "Game" => Type::Object("DataModel", true),
                "workspace" | "Workspace" => Type::Object("Workspace", true),
                "script" => Type::Object("LuaSourceContainer", false),
                "plugin" => Type::Object("Plugin", true),
                "Enum" => Type::Object("Enums", true),
                name if GLOBAL_FUNCTIONS.contains(&name) || MORE_FUNCTIONS.contains(&name) => Type::Function,
                _ => Type::Unknown,
            },
            ExprKind::Field(object, name, _) => match self.infer_field(object, name) {
                Type::Unknown => match self.type_here(expr) {
                    Type::Unknown => self.kept_in(object, name),
                    ty => ty,
                },
                ty => ty,
            },
            ExprKind::Index(list, _) => match self.items(list) {
                Type::Unknown => self.type_here(expr),
                ty => ty,
            },
            ExprKind::Call(call) => match self.infer_call(call) {
                Type::Unknown => self.type_here(expr),
                ty => ty,
            },
            ExprKind::Unary(UnOp::Not, _) => Type::Bool,
            ExprKind::Unary(UnOp::Len, _) => Type::Number,
            ExprKind::Unary(UnOp::Neg, inner) if self.infer(inner) == Type::Number => Type::Number,
            ExprKind::Binary(op, a, b) => match op {
                BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => Type::Bool,
                BinOp::And | BinOp::Or => Type::Unknown,
                _ => {
                    let plain = |e: &Expr| matches!(self.infer(e), Type::Number | Type::Str);
                    match op {
                        _ if !plain(a) || !plain(b) => Type::Unknown,
                        BinOp::Concat => Type::Str,
                        _ => Type::Number,
                    }
                }
            },
            _ => Type::Unknown,
        }
    }

    /// The type of a value that something is taken from. If it can be nil too, the line fails either way.
    pub(super) fn infer_owner(&self, expr: &Expr) -> Type {
        match (self.infer(expr), self.flow.value(expr)) {
            (Type::Unknown, Some(value))
                if value.can(OTHER) && value.is(OTHER | NIL) && self.declared(expr).is_none() =>
            {
                match &value.what {
                    What::Object(class, is_exact) => self.class_of(class, *is_exact),
                    _ => Type::Unknown,
                }
            }
            (ty, _) => ty,
        }
    }

    fn class_of(&self, class: &str, is_exact: bool) -> Type {
        let known = self.api.types.get_key_value(class);
        known.map_or(Type::Unknown, |(class, _)| Type::Object(class, is_exact))
    }

    /// What a variable or a field is at this place, after all that happened before.
    fn type_here(&self, expr: &Expr) -> Type {
        let Some(value) = self.flow.value(expr) else { return Type::Unknown };
        match &value.what {
            What::Object(class, is_exact) if value.is(OTHER) => self.class_of(class, *is_exact),
            _ if value.is(NILS) => Type::Nil,
            _ if value.is(TRUE | FALSE) => Type::Bool,
            _ if value.is(NUMBER) => Type::Number,
            _ if value.is(TEXT) => Type::Str,
            _ if value.is(FUNCTION) => Type::Function,
            _ if value.is(TABLE) && is_plain(value) => Type::Table,
            // Another table can have a metatable, which decides what can be done with it.
            _ => Type::Unknown,
        }
    }

    /// What "self" keeps in a field, if the script only ever puts new objects of one class there.
    fn kept_in(&self, object: &Expr, name: &str) -> Type {
        let ExprKind::Local(id) = object.ungrouped().kind else { return Type::Unknown };
        if &*self.ast.locals[id].name != "self" {
            return Type::Unknown;
        }
        self.kept.get_or_init(|| self.what_fields_keep()).get(name).copied().unwrap_or_default()
    }

    /// The type of each field that only ever gets a new object of Roblox, such as "Instance.new("BindableEvent")" or
    /// "OverlapParams.new()". Unknown if it can get something else too.
    fn what_fields_keep(&self) -> HashMap<Rc<str>, Type> {
        let mut kept: HashMap<Rc<str>, Type> = HashMap::default();
        let is_open = Cell::new(false);
        let mut put = |name: &Rc<str>, value: Option<&Expr>| {
            let value = value.map(Expr::ungrouped);
            if matches!(value.map(|value| &value.kind), Some(ExprKind::Nil)) {
                return;
            }
            let made = value.map_or(Type::Unknown, |value| self.newly_made(value));
            let old = kept.entry(name.clone()).or_insert(made);
            if *old != made {
                *old = Type::Unknown;
            }
        };
        let block = &self.ast.main.body;
        block.each_stat(&mut |stat| match &stat.kind {
            StatKind::Assign { targets, values } => {
                for (at, target) in targets.iter().enumerate() {
                    match &target.kind {
                        ExprKind::Field(_, name, _) => put(name, values.get(at)),
                        ExprKind::Index(object, _) if matches!(object.kind, ExprKind::Local(id) if &*self.ast.locals[id].name == "self") => is_open.set(true),
                        _ => {}
                    }
                }
            }
            StatKind::Compound { target, .. } => {
                if let ExprKind::Field(_, name, _) = &target.kind {
                    put(name, None);
                }
            }
            StatKind::Function { target, .. } => {
                if let ExprKind::Field(_, name, _) = &target.kind {
                    put(name, None);
                }
            }
            _ => {}
        });
        block.each_expr(&mut |expr| match &expr.kind {
            ExprKind::Table(items) => {
                for item in items {
                    match item {
                        TableItem::Named(name, _, value) => put(name, Some(value)),
                        TableItem::Keyed(key, _) => {
                            if let ExprKind::Str(key) = &key.kind {
                                put(&String::from_utf8_lossy(key).into(), None);
                            }
                        }
                        TableItem::Positional(_) => {}
                    }
                }
            }
            // "rawset(self, name, value)"
            ExprKind::Call(call) if matches!(&call.func.kind, ExprKind::Global(name) if &**name == "rawset") => {
                is_open.set(true);
            }
            _ => {}
        });
        if is_open.get() {
            return HashMap::default();
        }
        kept
    }

    /// What a variable keeps, if the script only ever puts objects of Roblox into it, wherever it does that.
    fn kept_in_local(&self, id: LocalId) -> Type {
        if !self.ast.locals[id].assigned() {
            return Type::Unknown;
        }
        self.kept_in_locals.get_or_init(|| self.what_locals_keep()).get(&id).copied().unwrap_or_default()
    }

    /// The type of each variable that is assigned to later, and only ever gets objects of Roblox or nil.
    fn what_locals_keep(&self) -> HashMap<LocalId, Type> {
        let mut kept: HashMap<LocalId, Type> = HashMap::default();
        let mut others: HashSet<LocalId> = HashSet::default();
        // How often each one is assigned to, as far as it is seen here.
        let mut seen: HashMap<LocalId, usize> = HashMap::default();
        let waits = self.is_only_of_roblox("WaitForChild");
        let mut put = |id: LocalId, value: Option<&Expr>| {
            let value = value.map(Expr::ungrouped);
            if matches!(value.map(|value| &value.kind), Some(ExprKind::Nil)) {
                return;
            }
            let made = match value.map(|value| &value.kind) {
                Some(ExprKind::Call(call))
                    if call.method.as_ref().is_some_and(|(name, _)| &**name == "WaitForChild") =>
                {
                    if waits {
                        self.object("Instance")
                    } else {
                        Type::Unknown
                    }
                }
                Some(_) => value.map_or(Type::Unknown, |value| self.newly_made(value)),
                None => Type::Unknown,
            };
            let old = kept.entry(id).or_insert(made);
            let is_instance = |ty: Type| matches!(ty, Type::Object(class, _) if self.api.inherits(class, "Instance"));
            if made == Type::Unknown || *old != made && !(is_instance(made) && is_instance(*old)) {
                others.insert(id);
            } else if *old != made {
                *old = Type::Object("Instance", false);
            }
        };
        let mut declared: HashSet<LocalId> = HashSet::default();
        self.ast.main.body.each_stat(&mut |stat| match &stat.kind {
            StatKind::Local { vars, values } => {
                for (at, var) in vars.iter().enumerate() {
                    declared.insert(*var);
                    // Without a value it starts as nil.
                    if at < values.len() || values.last().is_some_and(Expr::is_multi) {
                        put(*var, values.get(at));
                    }
                }
            }
            StatKind::Assign { targets, values } => {
                for (at, target) in targets.iter().enumerate() {
                    if let ExprKind::Local(id) = target.kind {
                        *seen.entry(id).or_default() += 1;
                        put(id, values.get(at));
                    }
                }
            }
            _ => {}
        });
        kept.retain(|id, _| {
            !others.contains(id) && declared.contains(id) && seen.get(id) == Some(&self.ast.locals[*id].writes.len())
        });
        kept
    }

    /// The type of what "Instance.new" makes here, or a function such as "OverlapParams.new". Other values, such as a
    /// size, are often only the start of a setting that other scripts put something else into.
    fn newly_made(&self, value: &Expr) -> Type {
        let ExprKind::Call(call) = &value.kind else { return Type::Unknown };
        if let Some((method, _)) = &call.method {
            // What "self" and other variables keep is only being found out here, so this can't ask for it.
            let mut asks = false;
            call.func.walk(&mut |part| {
                asks |= matches!(part.kind, ExprKind::Local(id)
                    if self.ast.locals[id].assigned() || &*self.ast.locals[id].name == "self");
            });
            if asks || !matches!(&**method, "Connect" | "Once" | "ConnectParallel") {
                return Type::Unknown;
            }
            return match self.infer(value) {
                made @ Type::Object("RBXScriptConnection", _) => made,
                _ => Type::Unknown,
            };
        }
        if !self.builtin_path(&call.func).is_some_and(|path| path == "Instance.new" || path.ends_with("Params.new")) {
            return Type::Unknown;
        }
        match self.infer_call(call) {
            made @ Type::Object(..) => made,
            _ => Type::Unknown,
        }
    }

    fn infer_field(&self, object: &Expr, name: &str) -> Type {
        match &object.kind {
            ExprKind::Global(library) if self.is_builtin(library) => match &**library {
                "Enum" => return Type::Object("Enum", true),
                "math" if matches!(name, "pi" | "huge" | "e" | "tau" | "phi" | "sqrt2" | "nan") => return Type::Number,
                "Vector3" | "Vector2" | "CFrame"
                    if matches!(name, "zero" | "one" | "xAxis" | "yAxis" | "zAxis" | "identity") =>
                {
                    return self.object(library);
                }
                _ if self.api.libraries.contains_key(&**library) => {
                    return if is_library_function(library, name) { Type::Function } else { Type::Unknown };
                }
                _ => {}
            },
            ExprKind::Field(root, ..) if matches!(&root.kind, ExprKind::Global(name) if &**name == "Enum") => {
                // "local find = Enum.KeyCode.FromName"
                if self.api.member("Enum", name).is_some() {
                    return Type::Unknown;
                }
                return Type::Object("EnumItem", true);
            }
            _ => {}
        }
        let ty = match self.infer_owner(object) {
            Type::Object(ty, _) => ty,
            // A text has the functions of "string", and nothing else.
            Type::Str if is_library_function("string", name) => return Type::Function,
            Type::Str => return Type::Nil,
            _ => return Type::Unknown,
        };
        match self.api.member(ty, name) {
            Some(member) if member.is_method() => Type::Unknown,
            Some(member) => member.result.map_or(Type::Unknown, |result| self.object(result)),
            // "game.Players" is the service. Nothing else can be in there.
            None if ty == "DataModel" => match self.api.types.get_key_value(name) {
                Some((name, about)) if about.service => Type::Object(name, true),
                _ => Type::Unknown,
            },
            None => Type::Unknown,
        }
    }

    /// Whether this can only be something inside of an object of Roblox: "script.Parent.Doors", whose class has no member
    /// with that name, or a variable that always holds it. Nobody can call it or calculate with it.
    pub(super) fn is_child(&self, expr: &Expr) -> bool {
        let ExprKind::Field(object, name, _) = &expr.ungrouped().kind else {
            return matches!(expr.ungrouped().kind, ExprKind::Local(id) if self.facts[id].is_child);
        };
        let is_none = |ty: &str, exact: bool| {
            self.api.member(ty, name).is_none()
                && (exact || !self.api.descendant_has(ty, name))
                && !self.api.hidden.contains_key(&**name)
                && !roblox::is_old_name(name)
        };
        // A type that somebody wrote can be wrong, and "__class" is the field of a table that only acts like an object.
        if name.starts_with('_') || self.declared(object).is_some() {
            return false;
        }
        match self.infer(object) {
            Type::Object("DataModel", _) => self.infer(expr) == Type::Unknown && is_none("DataModel", true),
            Type::Object(ty, exact) => self.api.inherits(ty, "Instance") && is_none(ty, exact),
            Type::Unknown => self.is_child(object) && is_none("Instance", false),
            _ => false,
        }
    }

    /// Whether somebody wrote "any" as the type of a value: "local Present: any = ...", "(signal :: any)". So it can have more
    /// than Roblox's list says, such as what the tests put in its place.
    pub(super) fn is_any(&self, expr: &Expr) -> bool {
        let is_any =
            |note: &TypeNote| matches!(&note.kind, TypeKind::Name { module: None, name, .. } if &**name == "any");
        self.ast.casts.get(&expr.span).is_some_and(is_any)
            || match &expr.kind {
                ExprKind::Group(inner) => self.is_any(inner),
                ExprKind::Local(id) => {
                    self.facts[*id].is_any || self.ast.locals[*id].note.as_deref().is_some_and(is_any)
                }
                _ => false,
            }
    }

    /// The type of a value that is called or calculated with.
    pub(super) fn infer_used(&self, expr: &Expr) -> Type {
        match self.infer(expr) {
            Type::Unknown if self.is_child(expr) => Type::Object("Instance", false),
            ty => ty,
        }
    }

    /// What is in a list that a method of Roblox gives back, such as "Players:GetPlayers()".
    fn items(&self, list: &Expr) -> Type {
        let ExprKind::Call(call) = &list.ungrouped().kind else { return Type::Unknown };
        let Some((method, _)) = &call.method else {
            let is_split = self.builtin_path(&call.func).is_some_and(|path| path == "string.split");
            return if is_split { Type::Str } else { Type::Unknown };
        };
        let ty = match self.infer_owner(&call.func) {
            Type::Object(ty, _) => ty,
            Type::Str if &**method == "split" => return Type::Str,
            Type::Unknown if &**method == "GetDescendants" && self.is_only_of_roblox(method) => "Instance",
            Type::Unknown
                if &**method == "GetChildren" && (self.is_inside(&call.func) || self.is_child(&call.func)) =>
            {
                "Instance"
            }
            _ => return Type::Unknown,
        };
        let result = self.api.member(ty, method).filter(|member| member.is_method()).and_then(|member| member.result);
        let item = result.and_then(|list| list.strip_prefix('{')?.strip_suffix('}'));
        item.map_or(Type::Unknown, |item| self.object(item))
    }

    /// Only objects of Roblox have a method with this name, unless the script makes one itself.
    pub(super) fn is_only_of_roblox(&self, method: &str) -> bool {
        let source = String::from_utf8_lossy(self.source);
        !source.match_indices(method).any(|(at, _)| {
            let line = source[..at].rsplit('\n').next().unwrap_or_default();
            line.contains("function ") || source[at + method.len()..].trim_start().starts_with('=')
        })
    }

    /// Notes what the variables of a loop are, if it goes through such a list.
    pub(super) fn listed(&mut self, vars: &[LocalId], values: &[Expr]) {
        let [value] = values else { return };
        let list = match &value.kind {
            ExprKind::Call(call) if call.method.is_none() => {
                match (self.builtin_path(&call.func).as_deref(), &*call.args) {
                    (Some("pairs" | "ipairs"), [list]) => list,
                    _ => return,
                }
            }
            _ => value,
        };
        let item = self.items(list);
        if item != Type::Unknown {
            self.note_facts(vars, [Type::Number, item]);
        }
    }

    /// Notes what the parameters of a function are that an event calls.
    pub(super) fn given_by_event(&mut self, call: &Call) {
        let (Some((method, _)), Some(ExprKind::Function(func))) =
            (&call.method, call.args.first().map(|arg| &arg.kind))
        else {
            return;
        };
        let ExprKind::Field(object, event, _) = &call.func.ungrouped().kind else { return };
        if !matches!(&**method, "Connect" | "Once" | "ConnectParallel") {
            return;
        }
        let Type::Object(ty, exact) = self.infer(object) else { return };
        // "Changed" gives the name of a property, but a NumberValue has its own, which gives the new value.
        if !exact && self.api.descendant_has(ty, event) {
            return;
        }
        if let Some(event) = self.api.member(ty, event) {
            let given: Vec<_> = event.gives.split(',').map(|ty| self.object(ty)).collect();
            self.note_facts(&func.params, given);
        }
    }

    fn note_facts(&mut self, vars: &[LocalId], types: impl IntoIterator<Item = Type>) {
        for (var, ty) in vars.iter().zip(types) {
            if self.meant[*var].is_none() && !self.ast.locals[*var].assigned() {
                self.facts[*var].ty = ty;
            }
        }
    }

    /// Is this a path that starts at something of Roblox, such as "workspace.Map.Doors"?
    fn is_inside(&self, expr: &Expr) -> bool {
        let ExprKind::Field(object, ..) = &expr.ungrouped().kind else { return false };
        match self.infer(object) {
            Type::Object(ty, _) => self.api.inherits(ty, "Instance"),
            Type::Unknown => self.is_inside(object),
            _ => false,
        }
    }

    fn infer_call(&self, call: &Call) -> Type {
        let class = || match &call.args.first()?.kind {
            ExprKind::Str(name) => self.api.types.get_key_value(std::str::from_utf8(name).ok()?).map(|(name, _)| *name),
            _ => None,
        };
        if let Some((method, _)) = &call.method {
            let receiver = self.infer_owner(&call.func);
            let Type::Object(ty, _) = receiver else {
                let finds = ["FindFirstChildOfClass", "FindFirstAncestorOfClass"].contains(&&**method);
                let finds_kind = ["FindFirstChildWhichIsA", "FindFirstAncestorWhichIsA"].contains(&&**method);
                if (finds || finds_kind) && receiver == Type::Unknown && self.is_only_of_roblox(method) {
                    return class().map_or(Type::Unknown, |class| Type::Object(class, finds));
                }
                // "workspace.Doors" is something in the workspace, whatever it is.
                if matches!(&**method, "GetChildren" | "GetDescendants") && self.is_inside(&call.func) {
                    return Type::Table;
                }
                return match &**method {
                    _ if receiver != Type::Str => Type::Unknown,
                    "upper" | "lower" | "sub" | "gsub" | "rep" | "reverse" | "format" => Type::Str,
                    "len" => Type::Number,
                    "split" => Type::Table,
                    _ => Type::Unknown,
                };
            };
            return match &**method {
                "GetService" | "FindService" => class().map_or(Type::Unknown, |class| Type::Object(class, true)),
                "FindFirstChildOfClass" | "FindFirstAncestorOfClass" => {
                    class().map_or(Type::Unknown, |class| Type::Object(class, true))
                }
                "FindFirstChildWhichIsA" | "FindFirstAncestorWhichIsA" => {
                    class().map_or(Type::Unknown, |class| Type::Object(class, false))
                }
                "Clone" => receiver,
                _ => match self.api.member(ty, method) {
                    Some(member) if member.is_method() => member.result.map_or(Type::Unknown, |ty| self.object(ty)),
                    _ => Type::Unknown,
                },
            };
        }
        match self.builtin_path(&call.func).as_deref() {
            Some("Instance.new") => match call.args.first().map(|class| &class.ungrouped().kind) {
                // "Instance.new(class)" makes something, whatever its class is.
                Some(kind) if !matches!(kind, ExprKind::Str(_)) => Type::Object("Instance", false),
                _ => class().map_or(Type::Unknown, |class| Type::Object(class, true)),
            },
            Some(
                "tostring" | "debug.traceback" | "type" | "typeof" | "string.format" | "string.rep" | "string.sub"
                | "string.lower" | "string.upper" | "string.gsub" | "string.reverse" | "table.concat",
            ) => Type::Str,
            Some("string.split") => Type::Table,
            Some(
                "string.len" | "math.floor" | "math.random" | "math.abs" | "math.sqrt" | "os.clock" | "os.time"
                | "tick",
            ) => Type::Number,
            Some(path) => match path.split_once('.') {
                Some((ty, name))
                    if name.starts_with("new")
                        || name.starts_with("from")
                        || matches!(name, "Angles" | "lookAt" | "lookAlong" | "now") =>
                {
                    self.object(ty)
                }
                _ => Type::Unknown,
            },
            None => Type::Unknown,
        }
    }

    /// The name of a built-in function such as `print` or `table.insert`.
    pub(super) fn builtin_path(&self, func: &Expr) -> Option<String> {
        match &func.kind {
            ExprKind::Global(name) if self.is_builtin(name) => Some(name.to_string()),
            ExprKind::Field(library, name, _) => match &library.kind {
                ExprKind::Global(library) if self.is_builtin(library) => {
                    self.api.libraries.get(&**library)?.contains_key(&**name).then(|| format!("{library}.{name}"))
                }
                _ => None,
            },
            _ => None,
        }
    }

    fn is_class(&self, ty: Type) -> bool {
        matches!(ty, Type::Object(name, _) if self.api.types[name].is_class)
    }

    /// Reports operators that always fail on their operands.
    pub(super) fn operands(&mut self, op: BinOp, a: &Expr, b: &Expr, span: Span) {
        self.leans_on.set(None);
        if !matches!(op, BinOp::And | BinOp::Or | BinOp::Eq | BinOp::Ne) {
            [a, b].into_iter().for_each(|side| self.has_to_be_there(side));
        }
        let before = self.found.len();
        self.look_at_operands(op, a, b, span);
        if self.found.len() == before && !matches!(op, BinOp::And | BinOp::Or | BinOp::Eq | BinOp::Ne) {
            let what = match op {
                BinOp::Concat => "joining it to text",
                BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => "comparing its size",
                _ => "calculating with it",
            };
            [a, b].iter().for_each(|side| self.may_be_nil(side, &|| what.into()));
            return;
        }
        let can_fail = !matches!(op, BinOp::And | BinOp::Or | BinOp::Eq | BinOp::Ne);
        if self.found.len() == before || !can_fail {
            return;
        }
        // The interpreter has the last word, if it knows both sides.
        match self.flow.try_out(op, a, b) {
            Some(Some(says)) => {
                let last = self.found.last_mut().expect("there is a new one");
                if !last.because.is_empty() {
                    last.because.push(Reason {
                        at: last.span.start,
                        there: None,
                        says: format!("Luau stops here: {says}"),
                    });
                }
            }
            Some(None) => self.found.truncate(before),
            None => {}
        }
    }

    /// Is it certainly a text, and not one of a number?
    pub(super) fn is_no_number(&self, expr: &Expr) -> bool {
        let is_no_number = |text: &Rc<[u8]>| crate::number::parse_runtime(text).is_none();
        match &expr.ungrouped().kind {
            ExprKind::Str(text) => is_no_number(text),
            _ => match self.flow.value(expr) {
                Some(Value { kinds: TEXT, what: What::Texts(texts) }) => texts.iter().all(is_no_number),
                _ => false,
            },
        }
    }

    /// Is it certainly a table without anything that decides what can be done with it?
    pub(super) fn is_plain_table(&self, expr: &Expr) -> bool {
        match &expr.ungrouped().kind {
            ExprKind::Table(_) => true,
            _ => self.flow.value(expr).is_some_and(|value| value.is(TABLE) && is_plain(value)),
        }
    }

    /// Different runs give it values of different kinds, such as nil and a table, and none of them can be calculated
    /// with or joined to text.
    fn never_counts(&self, expr: &Expr) -> bool {
        self.flow.value(expr).is_some_and(|value| {
            value.kinds != 0
                && value.kinds & (NUMBER | TEXT | OTHER) == 0
                && (value.kinds & TABLE == 0 || is_plain(value))
        })
    }

    /// Can the metatable of this side say what happens with a function or a table on the other one, as in
    /// "event -= handler"? Joining an unknown value to text goes wrong far more often than it's meant.
    fn may_decide(&self, op: BinOp, expr: &Expr) -> bool {
        let is_known = match self.infer(expr) {
            Type::Unknown => self.flow.value(expr).is_some_and(|value| value.kinds != 0),
            Type::Table => true,
            _ => return false,
        };
        if !is_known {
            return op != BinOp::Concat;
        }
        let is_module =
            self.flow.value(expr).is_some_and(|value| matches!(value.what, What::Site(_) | What::Import(_)));
        self.kinds_of(expr) & (TABLE | OTHER) != 0 && (is_module || !self.is_plain_table(expr))
    }

    fn look_at_operands(&mut self, op: BinOp, a: &Expr, b: &Expr, span: Span) {
        // Comparing does not fail, and a class that Roblox made later can have a property with that name.
        let types = match op {
            BinOp::Eq | BinOp::Ne => [self.infer(a), self.infer(b)],
            _ => [self.infer_used(a), self.infer_used(b)],
        };
        let sides = [(types[0], a), (types[1], b)];
        let can_be_meant = |ty: Type, side: &Expr, other: &Expr| {
            // "os.time - start": the brackets are missing. But "pattern / tostring" can be meant.
            if ty == Type::Function && op != BinOp::Div && self.builtin_path(side).is_some() {
                return false;
            }
            let is_given = matches!(ty, Type::Function | Type::Table)
                || ty == Type::Unknown && self.kinds_of(side) & !(FUNCTION | TABLE | NILS) == 0;
            is_given && self.may_decide(op, other)
        };
        let meant = [can_be_meant(types[0], a, b), can_be_meant(types[1], b, a)];
        let unmeant = || sides.into_iter().zip(meant).filter(|(_, meant)| !meant).map(|(side, _)| side);
        match op {
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::FloorDiv | BinOp::Mod | BinOp::Pow => {
                for (ty, side) in unmeant() {
                    if self.is_no_number(side) {
                        // "Kit.API / 'players'" puts an address together, if the metatable of the first says so.
                        let other = if std::ptr::eq(side, a) { b } else { a };
                        let is_decided = match self.infer(other) {
                            Type::Unknown if self.kinds_of(other) == 0 || self.flow.value(other).is_none() => {
                                op == BinOp::Div
                            }
                            Type::Unknown | Type::Table => self.may_decide(op, other),
                            _ => false,
                        };
                        if is_decided {
                            continue;
                        }
                        self.error(
                            "TypeMismatch",
                            side.span,
                            "This text is not a number, so calculating with it fails; '..' joins text",
                        );
                    } else if matches!(ty, Type::Nil | Type::Bool | Type::Function | Type::Table) || self.is_class(ty) {
                        self.error(
                            "TypeMismatch",
                            side.span,
                            format!("This is {}, and calculating with it fails", ty.describe()),
                        );
                    } else if ty == Type::Unknown && self.never_counts(side) {
                        self.error("TypeMismatch", side.span, "This is never a number, so calculating with it fails");
                    }
                }
                let vector = |ty| matches!(ty, Type::Object("Vector3" | "Vector2" | "CFrame" | "UDim2", _));
                let mixed =
                    (vector(types[0]) && types[1] == Type::Number) || (types[0] == Type::Number && vector(types[1]));
                if mixed && matches!(op, BinOp::Add | BinOp::Sub) {
                    let message = format!("Adding {} and {} fails", types[0].describe(), types[1].describe());
                    self.error("TypeMismatch", span, message);
                }
            }
            BinOp::Concat => {
                sides.iter().for_each(|(_, side)| self.joins_an_answer(side));
                for (ty, side) in unmeant() {
                    if !matches!(ty, Type::Unknown | Type::Number | Type::Str) {
                        let message = format!(
                            "Joining {} to text fails; use tostring() or a `text {{value}}` string",
                            ty.describe()
                        );
                        self.error("TypeMismatch", side.span, message);
                    } else if ty == Type::Unknown && self.never_counts(side) {
                        let message = "This is never text or a number, so joining it to text fails";
                        self.error("TypeMismatch", side.span, message);
                    }
                }
            }
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                let unordered = sides.iter().find(|(ty, side)| {
                    matches!(ty, Type::Nil | Type::Bool | Type::Function)
                        || self.is_class(*ty)
                        || matches!(ty, Type::Object(name, _) if FIXED.contains(name))
                        || self.is_plain_table(side)
                });
                if let Some((ty, side)) = unordered {
                    self.error(
                        "TypeMismatch",
                        side.span,
                        format!("This is {}, and comparing its size fails", ty.describe()),
                    );
                } else if matches!(types, [Type::Number, Type::Str] | [Type::Str, Type::Number]) {
                    self.error(
                        "TypeMismatch",
                        span,
                        "Comparing the size of a number and a string fails; use tonumber()",
                    );
                }
            }
            BinOp::Eq | BinOp::Ne => self.equality(op, a, b, types, span),
            BinOp::And | BinOp::Or => {
                if same(a, b) {
                    self.warn("DuplicateCondition", b.span, "This repeats the condition on its left");
                }
                if op == BinOp::Or {
                    self.unused_default(a, b);
                    self.nil_after_all(a, b);
                    self.default_of_comparison(a, b);
                }
                self.unused_choice(op, a, b);
                if let (BinOp::Or, ExprKind::Binary(BinOp::And, _, middle)) = (op, &a.ungrouped().kind) {
                    if truth(middle) == Some(false) {
                        let message =
                            "This always gives the value after 'or', because the one after 'and' is false or nil; \
                                       use 'if a then b else c'";
                        self.warn("MisleadingAndOr", span, message);
                    }
                }
            }
        }
    }

    /// "(stop + 1) or 1": a calculation gives a value or stops with an error, but never nil.
    fn unused_default(&mut self, made: &Expr, default: &Expr) {
        let (what, missing) = match &made.ungrouped().kind {
            ExprKind::Binary(BinOp::Concat, a, b) => ("A joined text", [Some(a), Some(b)]),
            ExprKind::Binary(op, a, b) if op.calculates() => ("A calculation", [Some(a), Some(b)]),
            ExprKind::Unary(UnOp::Len, inner) => ("A length", [Some(inner), None]),
            ExprKind::Unary(UnOp::Neg, inner) => ("A calculation", [Some(inner), None]),
            _ => return,
        };
        // What stands there as a name can be missing. "f(x) + 1 or 0" says less.
        let name = missing.into_iter().flatten().find_map(|side| name_of(self, side));
        let hint = match name {
            Some(name) => format!(". If '{name}' is nil, this line stops before; write ({name} or ...) instead"),
            None => String::new(),
        };
        self.warn(
            "MisleadingAndOr",
            default.span,
            format!("{what} is never nil or false, so the value after 'or' is never used{hint}"),
        );
    }

    /// `"Script" or "LocalScript"` is only the first text.
    fn unused_choice(&mut self, op: BinOp, first: &Expr, second: &Expr) {
        if !is_text(first) {
            return;
        }
        if op == BinOp::Or {
            let message = "A text is never nil or false, so the value after 'or' is never used; \
                           to compare with several, compare with each one: x == 'a' or x == 'b'";
            self.warn("MisleadingAndOr", second.span, message);
        } else if truth(second).is_none() {
            let message = "A text always counts as true, so only the value after 'and' counts";
            self.warn("MisleadingAndOr", first.span, message);
        }
    }

    /// `count == (1 or 2)`. The one above tells of texts.
    fn compared_choice(&mut self, side: &Expr) {
        let ExprKind::Binary(BinOp::Or, first, second) = &side.ungrouped().kind else { return };
        if !is_text(first) && (truth(first) == Some(true) || is_enum_item(first.ungrouped())) {
            let message = "This is never compared, because the value before 'or' is never nil or false; \
                           compare with each one: x == 1 or x == 2";
            self.warn("MisleadingAndOr", second.span, message);
        }
    }

    /// The enum that this item is from: "Enum.KeyCode.E", "humanoid.RigType" and "humanoid:GetState()".
    fn list_of(&self, item: &Expr) -> Option<&'static str> {
        let (object, name) = match &item.ungrouped().kind {
            ExprKind::Field(list, name, _) => match self.enum_of(list) {
                Some(list) => return self.api.enums[list].contains_key(&**name).then_some(list),
                None => (&**list, name),
            },
            ExprKind::Call(call) => (&call.func, &call.method.as_ref()?.0),
            _ => return self.declared_enum(item),
        };
        let Type::Object(ty, _) = self.infer_owner(object) else { return self.declared_enum(item) };
        self.api.member(ty, name)?.result?.strip_prefix("Enum.").filter(|list| !list.ends_with('?'))
    }

    /// The enum that somebody wrote as the type of this: "kind: Enum.HumanoidRigType".
    fn declared_enum(&self, item: &Expr) -> Option<&'static str> {
        let mut note = self.declared(item).filter(|_| self.is_second)?.note;
        while let TypeKind::Optional(inner) = &note.kind {
            note = inner;
        }
        match &note.kind {
            TypeKind::Name { module: Some(module), name, .. } if &**module == "Enum" => {
                self.api.enums.get_key_value(&**name).map(|(list, _)| *list)
            }
            _ => None,
        }
    }

    fn equality(&mut self, op: BinOp, a: &Expr, b: &Expr, types: [Type; 2], span: Span) {
        let result = if op == BinOp::Eq { "false" } else { "true" };
        if self.type_is_nil(op, a, b, span) || self.type_is_nil(op, b, a, span) {
            return;
        }
        for (side, other) in [(a, b), (b, a)] {
            // Nobody means "(10 or 2) == 10", except to try what "or" does.
            if truth(other).is_none() {
                self.compared_choice(side);
            }
        }
        if let (ExprKind::Unary(UnOp::Not, _), false) = (&a.kind, types[1] == Type::Bool) {
            let instead = if op == BinOp::Eq { "~=" } else { "==" };
            let message = format!(
                "This compares the result of 'not', so it is not the opposite of the comparison; use '{instead}'"
            );
            self.warn("ComparisonPrecedence", span, message);
        } else if let ExprKind::Binary(BinOp::Eq | BinOp::Ne, ..) = a.kind {
            if types[1] != Type::Bool {
                self.warn(
                    "ComparisonPrecedence",
                    span,
                    "This compares the result of the first comparison, not all three values",
                );
            }
        } else if op == BinOp::Eq && same(a, b) && !matches!(a.kind, ExprKind::Local(_) | ExprKind::Global(_)) {
            // `x ~= x` is the usual test for NaN.
            self.warn("DuplicateCondition", span, "Both sides of this comparison are the same");
        }
        for (call, name) in [(a, b), (b, a)] {
            let ExprKind::Str(name) = &name.kind else { continue };
            let (ExprKind::Call(call), Ok(name)) = (&call.kind, std::str::from_utf8(name)) else { continue };
            let path = if call.method.is_none() { self.builtin_path(&call.func) } else { None };
            self.type_name(path.as_deref(), name, span, result);
            return;
        }
        if let (Some(one), Some(two)) = (self.list_of(a), self.list_of(b)) {
            if one != two {
                let message =
                    format!("This is always {result}, because an item of Enum.{one} never equals one of Enum.{two}");
                self.warn("TypeMismatch", span, message);
            }
            return;
        }
        let distinct = |ty| matches!(ty, Type::Bool | Type::Number | Type::Str | Type::Function | Type::Object(..));
        let differ = match types {
            [Type::Object(a, _), Type::Object(b, _)] => a != b && [a, b].iter().any(|ty| !self.api.types[ty].is_class),
            [a, b] => distinct(a) && distinct(b) && a != b,
        };
        if differ {
            let hint = match types {
                [Type::Object("EnumItem", _), Type::Str] | [Type::Str, Type::Object("EnumItem", _)] => {
                    "; compare with the item itself, such as Enum.KeyCode.E"
                }
                _ => "",
            };
            let message = format!(
                "This is always {result}, because {} never equals {}{hint}",
                types[0].describe(),
                types[1].describe()
            );
            self.warn("TypeMismatch", span, message);
        }
    }

    /// Checks `type(x) == "name"`.
    fn type_name(&mut self, function: Option<&str>, name: &str, span: Span, result: &str) {
        const BASIC: [&str; 10] =
            ["nil", "boolean", "number", "string", "table", "function", "thread", "userdata", "buffer", "vector"];
        if BASIC.contains(&name) {
            return;
        }
        let known = self.api.types.get(name);
        let hint = match function {
            Some("type") if known.is_some() || self.api.enums.contains_key(name) => {
                "; 'typeof' knows Roblox's types".into()
            }
            Some("type") => super::did_you_mean(super::closest(name, BASIC)),
            Some("typeof") if name == "Instance" || known.is_some_and(|ty| !ty.is_class) => return,
            Some("typeof") if known.is_some() => {
                format!("; typeof gives 'Instance' for every class, use value:IsA(\"{name}\")")
            }
            Some("typeof") => {
                let types = self.api.types.iter().filter(|(_, ty)| !ty.is_class).map(|(name, _)| *name);
                match super::closest(name, types.chain(BASIC).chain(["Instance"])) {
                    Some(hint) => super::did_you_mean(Some(hint)),
                    None => return,
                }
            }
            _ => return,
        };
        self.warn("UnknownType", span, format!("This is always {result}, because no type is called '{name}'{hint}"));
    }

    /// Visits an expression that is only used as a yes or no.
    pub(super) fn condition(&mut self, expr: &Expr) {
        self.expr(expr);
        self.constant_condition(expr);
    }

    /// "local IsServer = RunService:IsStudio()"
    pub(super) fn asks_for_other_side(&mut self, var: LocalId, value: &Expr) {
        let ExprKind::Call(call) = &value.ungrouped().kind else { return };
        let Some((method, span)) = &call.method else { return };
        const SIDES: [&str; 3] = ["IsServer", "IsClient", "IsStudio"];
        let name = self.ast.locals[var].name.replace('_', "");
        let Some(meant) = SIDES.iter().find(|side| side.eq_ignore_ascii_case(&name)) else { return };
        if meant != &&**method
            && SIDES.contains(&&**method)
            && matches!(self.infer(&call.func), Type::Unknown | Type::Object("RunService", _))
        {
            let message = format!("'{}' gets the answer of '{method}'; did you mean '{meant}'?", self.name(var));
            self.warn("AlwaysTrue", *span, message);
        }
    }

    /// "if player:SetAttribute("Ready") then" and "local ready = player:SetAttribute("Ready")"
    pub(super) fn sets_instead(&mut self, expr: &Expr) {
        let ExprKind::Call(call) = &expr.ungrouped().kind else { return };
        let is_meant = |(name, _): &(Rc<str>, Span)| &**name == "SetAttribute";
        if call.args.len() == 1
            && call.method.as_ref().is_some_and(is_meant)
            && matches!(self.infer(&call.func), Type::Unknown | Type::Object(..))
            && self.is_only_of_roblox("SetAttribute")
        {
            let message = "'SetAttribute' without a value gives nothing back; did you mean 'GetAttribute'?";
            self.warn("AlwaysTrue", expr.span, message);
        }
    }

    fn constant_condition(&mut self, expr: &Expr) {
        let ExprKind::Binary(op @ (BinOp::And | BinOp::Or), a, b) = &expr.ungrouped().kind else {
            if let ExprKind::Unary(UnOp::Not, inner) = &expr.ungrouped().kind {
                self.constant_condition(inner);
            }
            self.sets_instead(expr);
            return;
        };
        self.constant_condition(a);
        self.constant_condition(b);
        if *op == BinOp::Or && truth(b) == Some(true) {
            let hint = match comparison(a, BinOp::Eq) {
                Some(_) => "; write out the whole comparison again after 'or'",
                None => "",
            };
            self.warn("AlwaysTrue", b.span, format!("This value counts as true, so the condition always holds{hint}"));
        }
        let (wanted, always, instead) = match op {
            BinOp::Or => (BinOp::Ne, "always", "and"),
            _ => (BinOp::Eq, "never", "or"),
        };
        if let (Some((x, first)), Some((y, second))) = (comparison(a, wanted), comparison(b, wanted)) {
            if same(x, y) && !same(first, second) {
                let message = format!("This is {always} true, whatever the value is; did you mean '{instead}'?");
                self.warn("AlwaysTrue", expr.span, message);
            }
        }
    }
}
