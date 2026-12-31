//! The checks on expressions, members and calls.

use std::rc::Rc;

use super::infer::{same, with_article, Type};
use super::roblox::{self, closest, MemberKind};
use super::{arguments, deprecation, did_you_mean, Linter, Use};
use crate::ast::*;
use crate::diag::{Severity, Span};
use crate::flow::is_library_function;
use crate::possible::{What, FALSE, FUNCTION, NILS, NUMBER, OTHER, TABLE, TEXT, TRUE};
use crate::stdlib::{format::count_values, pattern};

/// The fewest and the most arguments of built-in functions.
pub(super) const ARGUMENTS: &[(&str, usize, usize)] = &[
    ("assert", 1, ANY),
    ("ipairs", 1, 1),
    ("next", 1, 2),
    ("pairs", 1, 1),
    ("pcall", 1, ANY),
    ("rawequal", 2, 2),
    ("rawget", 2, 2),
    ("rawlen", 1, 1),
    ("rawset", 3, 3),
    ("require", 1, 1),
    ("select", 1, ANY),
    ("setmetatable", 2, 2),
    ("tonumber", 1, 2),
    ("tostring", 1, 1),
    ("type", 1, 1),
    ("typeof", 1, 1),
    ("xpcall", 2, ANY),
    ("math.abs", 1, 1),
    ("math.atan2", 2, 2),
    ("math.ceil", 1, 1),
    ("math.clamp", 3, 3),
    ("math.cos", 1, 1),
    ("math.deg", 1, 1),
    ("math.floor", 1, 1),
    ("math.fmod", 2, 2),
    ("math.lerp", 3, 3),
    ("math.max", 1, ANY),
    ("math.min", 1, ANY),
    ("math.noise", 1, 3),
    ("math.pow", 2, 2),
    ("math.rad", 1, 1),
    ("math.random", 0, 2),
    ("math.round", 1, 1),
    ("math.sign", 1, 1),
    ("math.sin", 1, 1),
    ("math.sqrt", 1, 1),
    ("math.tan", 1, 1),
    ("string.byte", 1, 3),
    ("string.find", 2, 4),
    ("string.format", 1, ANY),
    ("string.gmatch", 2, 2),
    ("string.gsub", 3, 4),
    ("string.len", 1, 1),
    ("string.lower", 1, 1),
    ("string.match", 2, 3),
    ("string.rep", 2, 3),
    ("string.reverse", 1, 1),
    ("string.split", 1, 2),
    ("string.sub", 2, 3),
    ("string.upper", 1, 1),
    ("table.clear", 1, 1),
    ("table.clone", 1, 1),
    ("table.concat", 1, 4),
    ("table.create", 1, 2),
    ("table.find", 2, 3),
    ("table.freeze", 1, 1),
    ("table.insert", 2, 3),
    ("table.isfrozen", 1, 1),
    ("table.move", 4, 5),
    ("table.remove", 1, 2),
    ("table.sort", 1, 2),
    ("table.unpack", 1, 3),
    ("task.cancel", 1, 1),
    ("task.defer", 1, ANY),
    ("task.delay", 2, ANY),
    ("task.spawn", 1, ANY),
    ("task.wait", 0, 1),
];

/// Data types that Roblox hardly ever changes, and that scripts can't put anything into.
pub(super) const FIXED: [&str; 8] = ["Vector3", "Vector2", "CFrame", "Color3", "BrickColor", "UDim2", "UDim", "Rect"];
const ANY: usize = usize::MAX;

/// A type of Roblox's lists, in words.
fn described(ty: &str) -> String {
    match ty {
        "string" => "text".into(),
        "boolean" => "true or false".into(),
        "table" => "a table".into(),
        "function" => "a function".into(),
        _ => with_article(ty),
    }
}

/// Functions that do nothing but compute a result.
const PURE_GLOBALS: [&str; 6] = ["tostring", "tonumber", "type", "typeof", "select", "rawlen"];
const PURE_LIBRARIES: [&str; 5] = ["string", "bit32", "utf8", "vector", "math"];
const PURE_TABLE: [&str; 6] = ["concat", "find", "unpack", "clone", "pack", "create"];
const PURE_TYPES: [&str; 5] = ["CFrame", "Vector3", "Vector2", "Color3", "UDim2"];

/// Methods whose argument is the name of a class.
const TAKES_CLASS: [&str; 5] =
    ["IsA", "FindFirstChildOfClass", "FindFirstChildWhichIsA", "FindFirstAncestorOfClass", "FindFirstAncestorWhichIsA"];

#[derive(Clone, Copy, PartialEq)]
enum Access {
    Read,
    Call,
    Assign,
}

fn literal(expr: Option<&Expr>) -> Option<&Rc<[u8]>> {
    match &expr?.ungrouped().kind {
        ExprKind::Str(text) => Some(text),
        _ => None,
    }
}

impl Linter<'_> {
    pub(super) fn expr(&mut self, expr: &Expr) {
        self.steps.tick();
        self.declared_cast(expr);
        match &expr.kind {
            ExprKind::Global(name) => self.use_global(name, expr.span, Use::Read),
            ExprKind::Field(object, name, span) => {
                self.needed(object);
                self.member(object, name, *span, Access::Read);
            }
            ExprKind::Index(object, key) => {
                self.needed(object);
                self.expr(key);
                self.indexed(object, None);
                if matches!((&object.kind, &key.kind), (ExprKind::Local(a), ExprKind::Local(b)) if a == b) {
                    let message = "This looks for the table inside of itself; is another name meant in the brackets?";
                    self.warn("UnknownMember", key.span, message);
                }
            }
            ExprKind::Call(call) => self.call(call, expr.span),
            ExprKind::Function(func) => self.function(func),
            ExprKind::Table(items) => self.table(items),
            ExprKind::Unary(op, inner) => {
                self.expr(inner);
                if *op != UnOp::Not {
                    self.has_to_be_there(inner);
                }
                let ty = self.infer_used(inner);
                let bad = match op {
                    UnOp::Not => false,
                    UnOp::Len => {
                        matches!(ty, Type::Nil | Type::Bool | Type::Number | Type::Function | Type::Object(..))
                    }
                    UnOp::Neg => {
                        matches!(
                            ty,
                            Type::Nil | Type::Bool | Type::Function | Type::Table | Type::Object("Instance", _)
                        ) || self.is_no_number(inner)
                    }
                };
                if bad {
                    let what = if *op == UnOp::Len { "taking its length" } else { "negating it" };
                    self.error("TypeMismatch", expr.span, format!("This is {}, and {what} fails", ty.describe()));
                }
            }
            ExprKind::Binary(op, a, b) => {
                self.expr(a);
                self.expr(b);
                self.operands(*op, a, b, expr.span);
            }
            ExprKind::IfElse(parts) => {
                self.with_condition(&parts[0], |lint| lint.expr(&parts[1]));
                self.expr(&parts[2]);
            }
            ExprKind::Interp(_, values) => values.iter().for_each(|value| self.expr(value)),
            ExprKind::Group(inner) | ExprKind::Let(_, inner) => self.expr(inner),
            ExprKind::Nil
            | ExprKind::Bool(_)
            | ExprKind::Number(_)
            | ExprKind::Str(_)
            | ExprKind::Vararg
            | ExprKind::Local(_)
            | ExprKind::Error => {}
        }
    }

    /// Visits an expression that is about to be called or indexed.
    fn needed(&mut self, expr: &Expr) {
        match &expr.kind {
            ExprKind::Global(name) => self.use_global(name, expr.span, Use::Needed),
            _ => {
                self.expr(expr);
                self.has_to_be_there(expr);
            }
        }
    }

    /// Visits an expression that is assigned to.
    pub(super) fn target(&mut self, expr: &Expr) {
        if let ExprKind::Field(table, ..) | ExprKind::Index(table, _) = &expr.kind {
            if self.flow.value(table).is_some_and(|value| value.is(TABLE) && value.is_frozen()) {
                let message = "This table comes out of table.freeze(), so changing it fails; change a copy from \
                               table.clone() instead";
                self.error("TypeMismatch", expr.span, message.to_owned());
            }
        }
        match &expr.kind {
            ExprKind::Global(name) => self.use_global(name, expr.span, Use::Write),
            ExprKind::Field(object, name, span) => {
                self.needed(object);
                self.member(object, name, *span, Access::Assign);
            }
            ExprKind::Index(object, key) => {
                self.needed(object);
                self.expr(key);
                self.has_to_be_there(key);
                self.indexed(object, None);
            }
            _ => {}
        }
    }

    fn table(&mut self, items: &[TableItem]) {
        let mut position = 0;
        let mut keys: Vec<(Vec<u8>, Span)> = Vec::new();
        for item in items {
            let (key, span) = match item {
                TableItem::Positional(value) => {
                    self.expr(value);
                    position += 1;
                    (Some(position.to_string().into_bytes()), value.span)
                }
                TableItem::Named(name, span, value) => {
                    self.expr(value);
                    (Some([b"'", name.as_bytes(), b"'"].concat()), *span)
                }
                TableItem::Keyed(key, value) => {
                    self.expr(key);
                    self.has_to_be_there(key);
                    self.expr(value);
                    if self.infer(key) == Type::Nil {
                        self.error("TypeMismatch", key.span, "This key is nil, which a table cannot have");
                    }
                    let text = match &key.kind {
                        ExprKind::Str(name) => Some([b"'", &name[..], b"'"].concat()),
                        ExprKind::Number(n) => Some(n.to_string().into_bytes()),
                        _ => None,
                    };
                    (text, key.span)
                }
            };
            let Some(key) = key else { continue };
            if let Some((_, first)) = keys.iter().find(|(other, _)| *other == key) {
                let line = self.lines.line(first.start);
                let text = String::from_utf8_lossy(&key).into_owned();
                self.warn(
                    "TableLiteral",
                    span,
                    format!("The key {text} is already set on line {line}; one of them is lost"),
                );
            } else if keys.len() < 1000 {
                // Longer tables are data, and comparing all keys gets slow.
                keys.push((key, span));
            }
        }
    }

    /// Reports indexing a value that has no members.
    fn indexed(&mut self, object: &Expr, member: Option<&str>) -> Type {
        self.leans_on.set(None);
        let ty = self.infer_owner(object);
        if matches!(ty, Type::Nil | Type::Bool | Type::Number | Type::Function) {
            let name = member.map_or("a member".into(), |name| format!("'{name}'"));
            let what = match &object.kind {
                ExprKind::Local(id) if ty == Type::Nil => format!("'{}' is always nil here", self.name(*id)),
                _ => format!("This is {}", ty.describe()),
            };
            self.error("TypeMismatch", object.span, format!("{what}, so getting {name} from it fails"));
        } else {
            let kinds = self.flow.value(object).map_or(0, |value| value.kinds);
            if kinds != 0 && kinds & !(NILS | TRUE | FALSE | NUMBER | FUNCTION) == 0 {
                let name = member.map_or("a member".into(), |name| format!("'{name}'"));
                let what = crate::needs::described(kinds);
                self.error("TypeMismatch", object.span, format!("This is {what}, so getting {name} from it fails"));
                return ty;
            }
            self.may_be_nil(object, &|| format!("getting {} from it", member.map_or("a member", |name| name)));
        }
        ty
    }

    /// Checks `object.name`.
    fn member(&mut self, object: &Expr, name: &Rc<str>, span: Span, access: Access) {
        match &object.kind {
            ExprKind::Global(library) if self.is_builtin(library) => {
                if &**library == "Enum" {
                    if !self.api.enums.contains_key(&**name) {
                        let hint = closest(name, self.api.enums.keys().copied());
                        self.unknown_member(span, format!("There is no enum named '{name}'"), hint, true);
                    }
                    return;
                }
                if let Some(members) = self.api.libraries.get(&**library).filter(|_| !self.is_open) {
                    if !members.contains_key(&**name) {
                        let asks = self.asks_if_there(Span { start: object.span.start, end: span.end }, false);
                        self.lacking.push((format!("{library}.{name}"), span, asks));
                    }
                    match members.get(&**name) {
                        _ if access == Access::Assign => {
                            self.error(
                                "ReadOnlyMember",
                                span,
                                format!("'{library}' is built in, and its members cannot be changed"),
                            );
                        }
                        Some(Some(replacement)) => {
                            self.warn("DeprecatedApi", span, deprecation(&format!("{library}.{name}"), replacement));
                        }
                        Some(None) => {}
                        None if self.only_errors && access != Access::Call => {}
                        None => {
                            let hint = did_you_mean(closest(name, members.keys().copied()));
                            let severity = if access == Access::Call { Severity::Error } else { Severity::Warning };
                            self.report(
                                severity,
                                "UnknownMember",
                                span,
                                format!("'{library}' has no member '{name}'{hint}"),
                            );
                        }
                    }
                    return;
                }
            }
            _ => {
                if let Some(name_of_enum) = self.enum_of(object) {
                    // "Enum.KeyCode.FromName" is a function of the enum, and no item.
                    let items = &self.api.enums[name_of_enum];
                    if !items.contains_key(&**name) && self.api.member("Enum", name).is_none() {
                        let hint = closest(name, items.keys().copied());
                        self.unknown_member(span, format!("'Enum.{name_of_enum}' has no item '{name}'"), hint, true);
                    }
                    return;
                }
            }
        }
        let (ty, exact) = match self.indexed(object, Some(name)) {
            Type::Object(ty, exact) => (ty, exact),
            Type::Str if access == Access::Assign => {
                return self.error("TypeMismatch", span, "This is a text, which has no fields that can be changed");
            }
            Type::Str if access == Access::Call && !is_library_function("string", name) => {
                let hint = did_you_mean(closest(name, self.api.libraries["string"].keys().copied()));
                return self.error("UnknownMember", span, format!("Strings have no function '{name}'{hint}"));
            }
            _ => return self.declared_field(object, name, span),
        };
        let is_class = self.api.types[ty].is_class;
        // Any name can be put into one: "state.job = 5"
        if ty == "SharedTable" {
            return;
        }
        if access == Access::Assign && self.may_not_change(ty, name, span) {
            return;
        }
        let Some(member) = self.api.member(ty, name) else {
            // The members of an enum depend on which one it is.
            if matches!(ty, "Enum" | "Enums") {
                return;
            }
            // A name that is only read may be that of a child.
            let maybe = is_class && (access == Access::Read || (!exact && self.api.descendant_has(ty, name)));
            if !maybe {
                let is_listed = (is_class || FIXED.contains(&ty)) && !self.api.hidden.contains_key(&**name);
                let hint = closest(name, self.api.member_names(ty));
                self.unknown_member(span, format!("{ty} has no member '{name}'"), hint, is_listed);
            }
            return;
        };
        if let Some(replacement) = member.deprecated {
            self.warn("DeprecatedApi", span, deprecation(name, replacement));
        }
        if access == Access::Assign {
            let message = match member.kind {
                MemberKind::Property | MemberKind::Callback => return,
                MemberKind::ReadOnly if is_class => format!("'{name}' of {ty} cannot be changed by scripts"),
                MemberKind::ReadOnly => {
                    format!("'{name}' of a {ty} cannot be changed; make a new {ty} and assign that instead")
                }
                MemberKind::Event => format!("'{name}' is an event; use '{name}:Connect(...)'"),
                MemberKind::Method => format!("'{name}' is a method of {ty} and cannot be replaced"),
            };
            self.error("ReadOnlyMember", span, message);
        }
    }

    /// Which of Roblox's enums this is: "Enum.KeyCode", or a variable that always holds it.
    pub(super) fn enum_of(&self, expr: &Expr) -> Option<&'static str> {
        match &expr.ungrouped().kind {
            ExprKind::Local(id) => self.facts[*id].is_enum,
            ExprKind::Field(root, name, _) => match &root.kind {
                ExprKind::Global(library) if &**library == "Enum" && self.is_builtin(library) => {
                    self.api.enums.get_key_value(&**name).map(|(name, _)| *name)
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// Something that Roblox's lists don't have. The reference alone leaves out some names that exist, but the API dump
    /// has all of them.
    pub(super) fn unknown_member(&mut self, span: Span, message: String, hint: Option<&str>, is_listed: bool) {
        match hint {
            Some(_) => self.error("UnknownMember", span, message + &did_you_mean(hint)),
            None if is_listed => self.error("UnknownMember", span, message + ", according to Roblox's list"),
            None => self.warn("UnknownMember", span, message + ", according to Roblox's reference"),
        }
    }

    /// Checks a value that is assigned to a property of a known type.
    pub(super) fn assigned_value(&mut self, target: &Expr, value: &Expr) {
        self.leans_on.set(None);
        if let ExprKind::Local(id) = target.kind {
            return self.declared_values(id, value);
        }
        let ExprKind::Field(object, name, _) = &target.kind else { return };
        self.declared_field_value(object, name, value);
        match self.infer_owner(object) {
            Type::Object(owner, _) => self.property_value(owner, name, value),
            Type::Unknown => self.value_of_any(name, value),
            _ => {}
        }
    }

    /// Checks a value that a property of this class gets.
    pub(super) fn property_value(&mut self, owner: &str, name: &str, value: &Expr) {
        let (Some(member), given) = (self.api.member(owner, name), self.infer(value)) else { return };
        if name == "FilterDescendantsInstances" && given == Type::Nil {
            self.error("TypeMismatch", value.span, format!("'{name}' takes a list, but this is nil"));
        }
        let is_fixed = |ty: &str| FIXED.contains(&ty) || ty == "Font";
        let is_class = |ty: &str| self.api.types.get(ty).is_some_and(|ty| ty.is_class);
        let Some(wanted) = member.result else { return };
        let wrong = match (wanted, given) {
            (_, Type::Unknown) => false,
            // Roblox turns "0.5" into a number and a number into a text, but nothing else.
            ("number", Type::Number) | ("string", Type::Str | Type::Number) | ("boolean", _) => false,
            ("number", Type::Str) => self.is_no_number(value),
            ("number" | "string", Type::Nil) => !member.is_optional,
            ("number" | "string", _) => true,
            (_, Type::Nil) => false,
            ("Font", Type::Object(ty, _)) => ty == "EnumItem" || is_fixed(ty) && ty != "Font",
            // An item can also be given by its name or number.
            (_, Type::Str | Type::Number) if wanted.starts_with("Enum.") => false,
            (_, Type::Object(ty, _)) if wanted.starts_with("Enum.") => is_fixed(ty),
            (_, Type::Object(ty, _)) if FIXED.contains(&wanted) => ty != wanted,
            (_, Type::Object(ty, _)) if is_class(wanted) => is_fixed(ty),
            _ => FIXED.contains(&wanted) || wanted.starts_with("Enum.") || is_class(wanted),
        };
        if wrong && member.kind == MemberKind::Property {
            let message = format!("'{name}' takes {}, but this is {}", described(wanted), given.describe());
            self.error("TypeMismatch", value.span, message);
        }
    }

    fn call(&mut self, call: &Call, span: Span) {
        if let Some((name, name_span)) = &call.method {
            self.needed(&call.func);
            self.method(call, name, *name_span);
        } else {
            match &call.func.kind {
                ExprKind::Field(object, name, name_span) => {
                    self.needed(object);
                    self.member(object, name, *name_span, Access::Call);
                    self.dot_call(object, name, *name_span, &call.args);
                }
                _ => self.needed(&call.func),
            }
            let ty = match self.infer_used(&call.func) {
                Type::Unknown if self.is_plain_table(&call.func) => Type::Table,
                ty => ty,
            };
            if !matches!(ty, Type::Unknown | Type::Function) {
                let what = match &call.func.kind {
                    ExprKind::Local(id) => format!("'{}' is {}", self.name(*id), ty.describe()),
                    _ => format!("This is {}", ty.describe()),
                };
                self.error("TypeMismatch", call.func.span, format!("{what}, and calling it fails"));
            } else {
                self.may_be_nil(&call.func, &|| "calling it".into());
            }
        }
        self.without_object(call);
        if self.meant_to_fail > 0 {
            self.excused.insert(span.start);
        }
        self.tries_name(call);
        // expect(function() return position * nil end).to.throw()
        let wants_error = matches!(&call.func.kind, ExprKind::Global(name) if &**name == "expect");
        self.meant_to_fail += u32::from(wants_error);
        self.given_by_event(call);
        self.made_with(call);
        call.args.iter().for_each(|arg| self.expr(arg));
        self.meant_to_fail -= u32::from(wants_error);
        self.declared_params(call);
        self.described_call(call);
        if call.method.is_none() {
            if let Some(path) = self.builtin_path(&call.func) {
                self.builtin_call(&path, call, span);
            } else {
                self.own_call(call, span);
            }
        }
    }

    /// "local ok, gui = pcall(function() return gethui() end)" asks whether there is such a function.
    fn tries_name(&mut self, call: &Call) {
        let is_pcall = matches!(&call.func.kind, ExprKind::Global(name) if matches!(&**name, "pcall" | "xpcall"));
        let Some(ExprKind::Function(func)) = call.args.first().map(|arg| &arg.kind).filter(|_| is_pcall) else {
            return;
        };
        let tried = match &func.body.stats[..] {
            [Stat { kind: StatKind::Return(values), .. }] => values.first(),
            [Stat { kind: StatKind::Call(call), .. }] => Some(call),
            _ => None,
        };
        let Some(ExprKind::Call(tried)) = tried.map(|value| &value.ungrouped().kind) else { return };
        if let (None, ExprKind::Global(name)) = (&tried.method, &tried.func.ungrouped().kind) {
            self.tried.insert(name.clone());
        }
    }

    /// Checks `object.name(...)` for a method that needs a `:`.
    fn dot_call(&mut self, object: &Expr, name: &Rc<str>, span: Span, args: &[Expr]) {
        if args.first().is_some_and(|first| same(first, object)) {
            return;
        }
        match self.infer_owner(object) {
            Type::Object(ty, _) => {
                // "Player.Move(player, direction)" gives the object itself.
                let mut gives_object = args.first().is_some_and(|first| match self.infer(first) {
                    Type::Object(first, _) => self.api.types[first].is_class,
                    first => first == Type::Unknown,
                });
                // "CFrame.new().pointToObjectSpace(frame, point)" only wants the method of an empty one.
                let is_empty = matches!(&object.ungrouped().kind, ExprKind::Call(made) if made.args.is_empty());
                if is_empty && args.len() > 1 {
                    let first = self.infer(&args[0]);
                    gives_object |= matches!(first, Type::Object(first, _) if first == ty);
                }
                if !gives_object && self.api.member(ty, name).is_some_and(|member| member.is_method()) {
                    let message = format!("'{name}' is a method, so it has to be called with a colon: ':{name}(...)'");
                    self.error("MethodCall", span, message);
                }
            }
            // "text.find(pattern)" searches in the pattern.
            Type::Str if self.api.libraries["string"].contains_key(&**name) => {
                let is_text = args.first().is_some_and(|first| !matches!(first.kind, ExprKind::Str(_)));
                let (_, least, _) = ARGUMENTS
                    .iter()
                    .find(|(path, ..)| path.strip_prefix("string.") == Some(&**name))
                    .copied()
                    .unwrap_or(("", 0, 0));
                if !is_text && args.len() < least && !args.last().is_some_and(Expr::is_multi) {
                    let message = format!("'{name}' has to be called with a colon here: ':{name}(...)'");
                    self.error("MethodCall", span, message);
                }
            }
            ty => {
                if ty == Type::Unknown {
                    self.without_colon(object, name, span, args);
                }
                let ExprKind::Local(id) = object.kind else { return };
                let Some(method) = self.methods.get(&(id, name.clone())) else { return };
                if method.is_method && args.is_empty() {
                    let line = self.lines.line(method.span.start);
                    let message =
                        format!("'{name}' was defined with ':' on line {line}; called with '.', its 'self' is nil");
                    self.warn("MethodCall", span, message);
                }
            }
        }
    }

    /// Checks `object:name(...)`.
    fn method(&mut self, call: &Call, name: &Rc<str>, span: Span) {
        let ty = self.indexed(&call.func, Some(name));
        // An object that the script made, with everything that stands behind it.
        let is_list = || {
            let ExprKind::Local(id) = call.func.ungrouped().kind else { return false };
            self.lists.get_or_init(|| super::lists::plain_lists(self.ast)).contains(&id)
        };
        if self.flow.method_at(span).is_some_and(|value| value.is(NILS)) || is_list() {
            self.error("UnknownMember", span, format!("This object has no function '{name}', so calling it fails"));
        }
        match ty {
            Type::Object(ty, exact) => {
                let is_any = self.is_any(&call.func)
                    || !exact && self.api.member(ty, name).is_none() && self.is_wrapped(&call.func, ty);
                self.object_method(ty, exact, name, span, is_any);
                self.roblox_arguments(ty, name, call);
                self.property_as_child(ty, name, call.args.first(), call.args.len());
                if ty == "TweenService" && &**name == "Create" {
                    self.tween_of_value(&call.args);
                }
            }
            Type::Str => {
                let members = &self.api.libraries["string"];
                if !members.contains_key(&**name) {
                    let hint = did_you_mean(closest(name, members.keys().copied()));
                    self.error("UnknownMember", span, format!("Strings have no method '{name}'{hint}"));
                }
            }
            _ if self.only_of_objects(&call.func, name, span) => {}
            _ if self.method_of_child(&call.func, name) => {}
            _ => self.unknown_method(call, name, span),
        }
        let first = call.args.first();
        match &**name {
            "GetPropertyChangedSignal" => self.property_of(ty, first),
            "GetService" | "FindService" if matches!(ty, Type::Object("DataModel", _)) => self.service(first),
            // An item of an enum can be asked for its enum.
            "IsA" if matches!(ty, Type::Object("EnumItem", _)) => {}
            "IsA" if ty == Type::Unknown && literal(first).is_some_and(|name| self.is_enum(name)) => {}
            _ if TAKES_CLASS.contains(&&**name) => {
                let finds = &**name != "IsA" && self.is_only_of_roblox(name);
                self.class_name(first, matches!(ty, Type::Object(..)), finds);
            }
            "RequestAsync" if matches!(ty, Type::Object("HttpService", _)) => self.web_request(first),
            // A module of the game can have its own "Connect", which takes a name first.
            "Connect" | "Once" | "ConnectParallel" => {
                self.callback(first, name, matches!(ty, Type::Object("RBXScriptSignal", _)));
                self.time_since_start(&call.func, first);
            }
            "format" if ty == Type::Str => {
                if let Some(template) = literal(Some(&call.func)) {
                    self.format(template, &call.args, call.func.span);
                }
            }
            "find" if call.args.len() > 2 => {}
            "find" | "match" | "gmatch" | "gsub" if !matches!(ty, Type::Object(..)) => self.pattern(first),
            _ => {}
        }
    }

    /// "Random:NextInteger(1, 5)": the library has no such function, only an object of the type has the method.
    fn only_of_objects(&mut self, library: &Expr, name: &Rc<str>, span: Span) -> bool {
        let ExprKind::Global(library) = &library.kind else { return false };
        let is_missing = self.is_builtin(library)
            && self.api.libraries.get(&**library).is_some_and(|members| !members.contains_key(&**name));
        if is_missing {
            let hint = match self.api.member(library, name) {
                Some(_) => format!("; only an object has it, such as one from '{library}.new(...)'"),
                None => did_you_mean(closest(name, self.api.libraries[&**library].keys().copied())),
            };
            self.error("UnknownMember", span, format!("'{library}' has no function '{name}'{hint}"));
        }
        is_missing
    }

    /// "remote.OnClientEvents:Connect(...)": what the class doesn't have can only be a child, and a child has nothing
    /// but the methods of Roblox's classes.
    fn method_of_child(&mut self, child: &Expr, method: &str) -> bool {
        let is_no_method =
            || self.api.member("Instance", method).is_none() && !self.api.descendant_has("Instance", method);
        let owner = match &child.ungrouped().kind {
            ExprKind::Field(object, name, span) => match self.infer(object) {
                Type::Object(ty, exact) => Some((ty, exact, name, *span)),
                _ => None,
            },
            _ => None,
        };
        let Some((ty, exact, name, span)) = owner else {
            if !self.is_child(child) || !is_no_method() {
                return false;
            }
            let (name, at) = match &child.ungrouped().kind {
                ExprKind::Field(_, name, span) => (name.clone(), *span),
                ExprKind::Local(id) => (self.name(*id), child.span),
                _ => return false,
            };
            let hint = match method {
                "Connect" | "Once" | "Wait" => "; only its events have it",
                _ => "",
            };
            let message = format!("'{name}' is an Instance, which has no function '{method}'{hint}");
            self.error("UnknownMember", at, message);
            return true;
        };
        let is_child = self.api.inherits(ty, "Instance")
            && self.api.member(ty, name).is_none()
            && (exact || !self.api.descendant_has(ty, name))
            && !self.api.hidden.contains_key(&**name);
        if !is_child || !is_no_method() || roblox::is_old_name(name) {
            return false;
        }
        let hint = did_you_mean(closest(name, self.api.member_names(ty)));
        let message = format!("{ty} has no '{name}', and a child has no function '{method}'{hint}");
        self.error("UnknownMember", span, message);
        true
    }

    /// Checks the name that "GetPropertyChangedSignal" gets.
    fn property_of(&mut self, ty: Type, name: Option<&Expr>) {
        let (Type::Object(ty, exact), Some(expr), Some(text)) = (ty, name, literal(name)) else { return };
        let Ok(name) = std::str::from_utf8(text) else { return };
        let is_there = self.api.member(ty, name).is_some()
            || !exact && self.api.descendant_has(ty, name)
            || self.api.hidden.contains_key(name);
        if self.api.inherits(ty, "Instance") && !is_there && !roblox::is_old_name(name) {
            let hint = did_you_mean(closest(name, self.api.member_names(ty)));
            let message = format!("{ty} has no property '{name}', so asking for its signal fails{hint}");
            self.error("UnknownMember", expr.span, message);
        }
    }

    /// Is this something of the game's own that has a part inside, and answers "IsA" for it? Then the script calls more
    /// than one function that no object of this class has.
    fn is_wrapped(&self, object: &Expr, ty: &str) -> bool {
        let ExprKind::Local(id) = object.ungrouped().kind else { return false };
        let mut own: Option<&str> = None;
        let mut is_wrapped = false;
        self.ast.main.body.each_expr(&mut |expr| {
            let ExprKind::Call(call) = &expr.kind else { return };
            let Some((name, _)) = &call.method else { return };
            if !matches!(call.func.ungrouped().kind, ExprKind::Local(other) if other == id)
                || self.api.member(ty, name).is_some()
                || self.api.descendant_has(ty, name)
                || closest(name, self.api.member_names(ty)).is_some()
            {
                return;
            }
            is_wrapped |= own.is_some_and(|own| own != &**name);
            own = Some(name);
        });
        is_wrapped
    }

    fn object_method(&mut self, ty: &'static str, exact: bool, name: &Rc<str>, span: Span, is_any: bool) {
        let Some(member) = self.api.member(ty, name) else {
            if !exact && self.api.descendant_has(ty, name) {
                return;
            }
            let names = self.api.member_names(ty);
            match closest(name, names) {
                Some(hint) if hint.eq_ignore_ascii_case(name) => {
                    self.warn("DeprecatedApi", span, format!("The method is written '{hint}', not '{name}'"));
                }
                Some(hint) => {
                    self.error("UnknownMember", span, format!("{ty} has no method '{name}'; did you mean '{hint}'?"));
                }
                None if self.api.hidden.contains_key(&**name) => {
                    self.warn("UnknownMember", span, format!("Only Roblox's own scripts can use '{name}' of {ty}"));
                }
                None if is_any => {}
                None => self.error("UnknownMember", span, format!("Roblox's list has no method '{name}' for {ty}")),
            }
            return;
        };
        if let Some(replacement) = member.deprecated {
            self.warn("DeprecatedApi", span, deprecation(name, replacement));
        }
        let hint = match member.kind {
            MemberKind::Method => return,
            MemberKind::Event => format!("an event; use '.{name}:Connect(...)'"),
            MemberKind::Property | MemberKind::ReadOnly => format!("a property; use '.{name}'"),
            MemberKind::Callback => "a callback that Roblox calls; assign a function to it".into(),
        };
        self.error("MethodCall", span, format!("'{name}' is {hint}"));
    }

    /// Checks what a method of Roblox gets. Only what Roblox can't turn into the right type is wrong.
    fn roblox_arguments(&mut self, ty: &str, name: &str, call: &Call) {
        let Some(takes) = self.api.takes(ty, name) else { return };
        for (at, (arg, wanted)) in call.args.iter().zip(takes.split(',')).enumerate() {
            let is_optional = wanted.ends_with('?');
            let wanted = wanted.trim_end_matches('?');
            let given = match self.infer(arg) {
                Type::Unknown => self.type_by_flow(arg),
                given => given,
            };
            let is_class = |ty: &str| self.api.types.get(ty).is_some_and(|ty| ty.is_class);
            let is_plain =
                |ty: &str| FIXED.contains(&ty) || matches!(ty, "TweenInfo" | "RaycastParams" | "OverlapParams");
            let wrong = match (wanted, given) {
                ("", _) | (_, Type::Unknown) => false,
                // Others can often be left out, whatever the list says.
                (_, Type::Nil) => at == 0 && wanted == "string" && !is_optional,
                ("string", Type::Table | Type::Function) => true,
                ("number", Type::Table | Type::Function) => true,
                ("number", Type::Str) => self.is_no_number(arg),
                ("string" | "number", Type::Object(ty, _)) => is_class(ty) || is_plain(ty),
                ("table", Type::Object(ty, _)) => is_class(ty) || is_plain(ty),
                ("table", given) => given != Type::Table,
                ("function", Type::Object(ty, _)) => is_plain(ty),
                ("function", given) => matches!(given, Type::Number | Type::Str | Type::Bool),
                (_, Type::Object(ty, _)) if is_plain(wanted) => ty != wanted,
                (_, Type::Object(ty, _)) if is_class(wanted) => is_plain(ty),
                _ => is_plain(wanted) || is_class(wanted),
            };
            if wrong {
                let which = ["first", "second", "third"].get(at).map_or("next", |which| which);
                let wanted = described(wanted);
                let message = format!("'{name}' takes {wanted} as its {which} value, but this is {}", given.describe());
                self.error("TypeMismatch", arg.span, message);
                return;
            }
        }
    }

    /// What an expression certainly is because of what the script did before.
    fn type_by_flow(&self, expr: &Expr) -> Type {
        let is = |kinds| self.flow.value(expr).is_some_and(|value| value.kinds != 0 && value.is(kinds));
        if self.is_plain_table(expr) {
            Type::Table
        } else if is(NUMBER) {
            Type::Number
        } else if is(TEXT) {
            Type::Str
        } else if is(TABLE) {
            Type::Table
        } else if is(FUNCTION) {
            Type::Function
        } else if is(TRUE | FALSE) {
            Type::Bool
        } else {
            Type::Unknown
        }
    }

    /// Checks a method call on something of unknown type.
    fn unknown_method(&mut self, call: &Call, name: &Rc<str>, span: Span) {
        if let ExprKind::Local(id) = call.func.kind {
            if let Some(method) = self.methods.get(&(id, name.clone())) {
                let first = method.params.first().map(|id| self.name(*id));
                let takes_self = |name: &str| {
                    name.starts_with('_') || ["self", "this", "class", "cls"].contains(&name) || *name == *self.name(id)
                };
                if let (false, Some(first)) = (method.is_method, first) {
                    if !takes_self(&first) {
                        let line = self.lines.line(method.span.start);
                        let table = self.name(id);
                        let message = format!(
                            "'{name}' was defined with '.' on line {line}; called with ':', it gets '{table}' as its '{first}'"
                        );
                        self.warn("MethodCall", span, message);
                    }
                }
                return;
            }
        }
        // The rest are warnings.
        if self.only_errors || self.fields.contains(name) || self.api.methods.contains_key(&**name) {
            return;
        }
        if &**name == "connect" {
            self.warn("DeprecatedApi", span, deprecation(name, "Connect"));
        } else if name.len() > 6 {
            // Own objects often have names like Roblox's, so look closely.
            let likely = |hint: &&str| {
                let plural = hint.trim_end_matches('s') == name.trim_end_matches('s');
                !plural && hint.get(..3) == name.get(..3) && super::roblox::distance(name, hint, 1) == Some(1)
            };
            let described = self.api.methods.iter().filter(|(_, described)| **described).map(|(name, _)| *name);
            if let Some(hint) = described.filter(likely).min() {
                self.warn("UnknownMember", span, format!("Is '{name}' a misspelling of '{hint}'?"));
            }
        }
    }

    fn service(&mut self, name: Option<&Expr>) {
        let (Some(expr), Some(text)) = (name, literal(name)) else { return };
        let text = String::from_utf8_lossy(text).into_owned();
        if self.api.types.get(&*text).is_some_and(|ty| ty.service) {
            return;
        }
        let services = self.api.types.iter().filter(|(_, ty)| ty.service && ty.described).map(|(name, _)| *name);
        match closest(&text, services) {
            Some(hint) => {
                self.error("UnknownType", expr.span, format!("There is no service '{text}'; did you mean '{hint}'?"))
            }
            None => self.warn("UnknownType", expr.span, format!("Roblox's reference lists no service '{text}'")),
        }
    }

    /// Reports a web request that is written out here and has no `Url`, such as one with `url`.
    fn web_request(&mut self, options: Option<&Expr>) {
        let Some((options, ExprKind::Table(items))) = options.map(|options| (options, &options.ungrouped().kind))
        else {
            return;
        };
        let mut written = None;
        for item in items {
            match item {
                TableItem::Named(name, ..) if &**name == "Url" => return,
                TableItem::Named(name, span, _) if name.eq_ignore_ascii_case("url") => written = Some(*span),
                TableItem::Keyed(..) => return,
                _ => {}
            }
        }
        let message = match written {
            Some(_) => "Roblox wants the address as 'Url', with a big U, so this request always fails",
            None => "This request has no 'Url', so it always fails",
        };
        self.error("UnknownMember", written.unwrap_or(options.span), message);
    }

    fn is_enum(&self, name: &[u8]) -> bool {
        std::str::from_utf8(name).is_ok_and(|name| self.api.enums.contains_key(name))
    }

    fn class_name(&mut self, name: Option<&Expr>, certain: bool, finds: bool) {
        if self.only_errors {
            return; // It only warns.
        }
        let (Some(expr), Some(text)) = (name, literal(name)) else { return };
        let text = String::from_utf8_lossy(text).into_owned();
        if self.api.types.get(&*text).is_some_and(|ty| ty.is_class) {
            return;
        }
        let classes = self.api.types.iter().filter(|(_, ty)| ty.is_class && ty.described).map(|(name, _)| *name);
        let hint = closest(&text, classes);
        if certain || hint.is_some() || finds {
            self.warn("UnknownType", expr.span, format!("There is no class '{text}'{}", did_you_mean(hint)));
        }
    }

    /// Checks a value that is passed to be called later.
    fn callback(&mut self, value: Option<&Expr>, user: &str, certain: bool) {
        let Some(value) = value else { return };
        if let ExprKind::Call(call) = &value.kind {
            let facts = match &call.func.kind {
                ExprKind::Local(id) => Some(&self.facts[*id]),
                ExprKind::Global(name) => self.global_functions.get(name),
                _ => None,
            };
            let gives_nothing = || self.flow.value(value).is_some_and(|value| value.is(NILS));
            if call.method.is_none() && (facts.is_some_and(|facts| facts.returns_nothing) || certain && gives_nothing())
            {
                let message =
                    format!("This calls the function right away and passes nil to '{user}'; leave out the '()'");
                self.error("CallbackResult", value.span, message);
            } else if certain {
                let kinds = self.kinds_of(value);
                if kinds & (FUNCTION | OTHER | TABLE) == 0 {
                    let given = crate::needs::described(kinds);
                    let message = format!("This calls the function right away and passes {given} to '{user}'");
                    self.error("CallbackResult", value.span, message);
                }
            }
            return;
        }
        let ty = self.infer(value);
        if certain && matches!(ty, Type::Nil | Type::Bool | Type::Number | Type::Str | Type::Object(..)) {
            self.error("TypeMismatch", value.span, format!("'{user}' needs a function, but this is {}", ty.describe()));
        }
    }

    fn format(&mut self, template: &[u8], values: &[Expr], span: Span) {
        let count = match count_values(template) {
            Ok(count) => count,
            Err(message) => return self.error("FormatString", span, format!("This format string fails: {message}")),
        };
        let given = values.len();
        let open = values.last().is_some_and(Expr::is_multi);
        if given < count && !open {
            self.error("FormatString", span, format!("This format string needs {count} values, but gets {given}"));
        } else if given > count && !(open && given == count + 1) {
            self.warn("FormatString", span, format!("This format string uses {count} values, but gets {given}"));
        }
    }

    fn pattern(&mut self, expr: Option<&Expr>) {
        let (Some(expr), Some(text)) = (expr, literal(expr)) else { return };
        if let Err(message) = pattern::validate(text) {
            self.error("FormatString", expr.span, format!("This pattern fails: {message}"));
        }
    }

    /// Is this a call of "string.gsub", not in brackets?
    fn is_gsub(&self, expr: &Expr) -> bool {
        let ExprKind::Call(call) = &expr.kind else { return false };
        match &call.method {
            Some((name, _)) => &**name == "gsub" && matches!(self.infer(&call.func), Type::Str),
            None => matches!(&call.func.kind, ExprKind::Field(library, name, _)
                if &**name == "gsub"
                    && matches!(&library.kind, ExprKind::Global(g) if &**g == "string" && self.is_builtin(g))),
        }
    }

    /// Reports a method of Roblox that is kept in a variable and called without its object: `getService("Players")`.
    fn without_object(&mut self, call: &Call) {
        let ExprKind::Local(id) = call.func.kind else { return };
        let Some(What::Method(class, name)) = self.flow.value(&call.func).map(|value| &value.what) else { return };
        let is_object = match call.args.first() {
            Some(first) => self.kinds_of(first) & OTHER != 0,
            None => false,
        };
        if !is_object {
            let message = format!(
                "'{}' is the method '{name}' of {class}, so the object has to be its first value",
                self.name(id)
            );
            self.error("MethodCall", call.func.span, message);
        }
    }

    fn builtin_call(&mut self, path: &str, call: &Call, span: Span) {
        let args = &call.args;
        let count = args.len();
        let open = args.last().is_some_and(Expr::is_multi);
        if let Some((_, least, most)) = ARGUMENTS.iter().find(|(name, ..)| *name == path) {
            if count < *least && !open {
                let message = format!("'{path}' needs at least {}, but gets {count}", arguments(*least));
                self.error("ArgumentCount", span, message);
            } else if count > *most && !(open && count == most + 1) {
                let message = format!("'{path}' takes at most {}, but gets {count}", arguments(*most));
                let fails = matches!(path, "table.insert" | "math.random");
                self.report(if fails { Severity::Error } else { Severity::Warning }, "ArgumentCount", span, message);
            }
        }
        if let Some(first) = args.first().filter(|_| crate::needs::TAKES_TABLE.contains(&path)) {
            let ty = self.infer(first);
            let is_loops = !matches!(path, "pairs" | "ipairs" | "next");
            let is_other = matches!(ty, Type::Nil | Type::Bool | Type::Number | Type::Str | Type::Function)
                || is_loops && matches!(ty, Type::Object(..)) && self.is_no_table(first);
            // The interpreter says more, if it can run the call.
            if is_other && !self.flow.failures().iter().any(|(failing, _)| *failing == span) {
                self.error(
                    "TypeMismatch",
                    first.span,
                    format!("'{path}' needs a table, but this is {}", ty.describe()),
                );
            }
        }
        self.builtin_arguments(path, call, span);
        match path {
            "type" | "typeof" => self.type_of_comparison(path, call),
            "math.clamp" => self.clamps_a_number(args),
            "select" => self.selects_nothing(call, span),
            // assert(typeof(list) == "table")
            "assert" => {
                let Some(ExprKind::Binary(BinOp::Eq, asked, wanted)) = args.first().map(|arg| &arg.kind) else {
                    return;
                };
                let (ExprKind::Call(asks), Some(text)) = (&asked.kind, literal(Some(wanted))) else { return };
                let is_type = self.builtin_path(&asks.func).is_some_and(|path| matches!(&*path, "type" | "typeof"));
                if let ([value], true) = (&asks.args[..], is_type && &**text != b"nil") {
                    self.has_to_be_there(value);
                }
            }
            // "string.gsub" also gives the number of changes, so the text ends up where the place in the list belongs.
            "table.insert" if count == 2 && self.is_gsub(&args[1]) => {
                let message = "'gsub' gives two values, so 'table.insert' takes the text for a number and fails; \
                               put the call into brackets: (...)";
                self.error("ArgumentCount", args[1].span, message.to_owned());
            }
            "Instance.new" => {
                let Some(text) = literal(args.first()) else { return };
                let text = String::from_utf8_lossy(text).into_owned();
                let class = self.api.types.get(&*text).filter(|ty| ty.is_class);
                if class.is_some_and(|class| class.creatable) {
                    return;
                }
                let hint = if class.is_some_and(|class| class.service) {
                    format!("'{text}' is a service; use game:GetService(\"{text}\")")
                } else if class.is_some() {
                    format!("Scripts cannot create a '{text}'")
                } else {
                    let classes = self.api.types.iter().filter(|(_, ty)| ty.creatable).map(|(name, _)| *name);
                    format!("There is no class '{text}'{}", did_you_mean(closest(&text, classes)))
                };
                self.error("UnknownType", args[0].span, hint);
            }
            "string.format" => {
                if let Some(template) = literal(args.first()) {
                    self.format(template, &args[1..], args[0].span);
                }
            }
            "string.find" if count > 3 => {}
            "string.find" | "string.match" | "string.gmatch" | "string.gsub" => self.pattern(args.get(1)),
            "task.spawn" | "task.defer" | "spawn" | "pcall" | "xpcall" | "coroutine.wrap" | "coroutine.create" => {
                self.callback(args.first(), path, true);
            }
            "task.delay" | "delay" => self.callback(args.get(1), path, true),
            "pairs" | "ipairs" | "next" => {
                if let Some(value) = args.first() {
                    let ty = self.infer_used(value);
                    if !matches!(ty, Type::Unknown | Type::Table) {
                        let children = matches!(ty, Type::Object(name, _) if self.api.types[name].is_class);
                        let hint = if children { "; did you mean to add ':GetChildren()'?" } else { "" };
                        let message = format!("'{path}' needs a table, but this is {}{hint}", ty.describe());
                        self.error("TypeMismatch", value.span, message);
                    }
                }
            }
            _ => {}
        }
    }

    /// Checks a call of a function that the script defines.
    fn own_call(&mut self, call: &Call, span: Span) {
        let (facts, name) = match &call.func.kind {
            ExprKind::Local(id) => (Some(&self.facts[*id]), self.name(*id)),
            ExprKind::Global(name) => (self.global_functions.get(name), name.clone()),
            _ => return,
        };
        let Some(most) = facts.and_then(|facts| facts.params) else { return };
        let count = call.args.len();
        let open = call.args.last().is_some_and(Expr::is_multi);
        if count > most && !(open && count == most + 1) {
            let message = format!("'{name}' takes {}, but gets {count}; the rest is ignored", arguments(most));
            self.warn("ArgumentCount", span, message);
        }
    }

    /// Reports a statement that computes something and throws it away.
    pub(super) fn unused_result(&mut self, expr: &Expr) {
        let ExprKind::Call(call) = &expr.kind else { return };
        if !self.books.is_empty() {
            return self.unused_of_book(call, expr.span);
        }
        let name = match &call.method {
            Some((name, _)) => match self.infer(&call.func) {
                Type::Str if &**name != "gsub" && self.api.libraries["string"].contains_key(&**name) => {
                    name.to_string()
                }
                Type::Object(ty, _) if PURE_TYPES.contains(&ty) => name.to_string(),
                _ => return,
            },
            None => {
                let Some(path) = self.builtin_path(&call.func) else { return };
                let pure = match path.split_once('.') {
                    None => PURE_GLOBALS.contains(&&*path),
                    Some(("table", name)) => PURE_TABLE.contains(&name),
                    Some((library, name)) => {
                        (PURE_LIBRARIES.contains(&library) || PURE_TYPES.contains(&library)) && name != "randomseed"
                    }
                };
                // Replacing with a function can be a way to go through matches.
                if !pure
                    || path == "string.gsub" && !matches!(call.args.get(2).map(|arg| self.infer(arg)), Some(Type::Str))
                {
                    return;
                }
                path
            }
        };
        self.warn("UnusedResult", expr.span, format!("'{name}' only returns a result, and nothing uses it here"));
    }
}

#[cfg(test)]
mod tests {
    use super::ARGUMENTS;
    use crate::vm::Vm;

    /// The interpreter has to agree on the fewest arguments of a function.
    #[test]
    fn fewest_arguments() {
        for (name, least, _) in ARGUMENTS.iter().filter(|(name, ..)| !name.starts_with("task.") && *name != "require") {
            if *least == 0 {
                continue;
            }
            // Values that are right for as many functions as possible.
            for value in ["{}", "'a'", "1", "print"] {
                let args = vec![value; least - 1].join(", ");
                let mut vm = Vm::new();
                let source = format!("return pcall({name}{}{args})", if args.is_empty() { "" } else { ", " });
                let function = vm.load(source.as_bytes(), "test").expect("it compiles");
                let results = vm.call(function, &[]).expect("pcall does not fail");
                assert_eq!(results[0], crate::value::Value::Bool(false), "{source}");
            }
        }
    }
}
