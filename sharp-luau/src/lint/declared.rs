//! Hints that come from the types that people write. They are only found in a second look, and say so: nobody checks these
//! types while a game runs, so what doesn't fit them can still work.

use crate::quick::{Map as HashMap, Set as HashSet};
use std::rc::Rc;

use super::infer::Type;
use super::roblox::closest;
use super::{did_you_mean, Linter};
use crate::ast::*;
use crate::diag::{Diagnostic, Severity, Span};
use crate::possible::{What, FALSE, FUNCTION, NILS, NUMBER, OTHER, TABLE, TEXT, TRUE};
use crate::types::{count, Book, Field, Meant, Thing};

/// The type that a hint is because of.
#[derive(Clone, Copy)]
pub(super) enum Lean<'a> {
    /// At this place of the script.
    Here(u32),
    /// In somebody's description of a library.
    Book(&'a str),
}

impl<'a> Lean<'a> {
    fn on(meant: &Meant<'a>) -> Self {
        meant.book.map_or(Self::Here(meant.note.span.start), |book| Self::Book(book.name))
    }
}

/// A function of the script, or only its type.
pub(super) enum Signature<'a> {
    Written(&'a Function),
    Meant(Meant<'a>),
}

impl<'a> Linter<'a> {
    /// What the written types say about a value. Only in the second look.
    pub(super) fn declared(&self, expr: &Expr) -> Option<Meant<'a>> {
        if let Some(note) = self.ast.casts.get(&expr.span) {
            return Some(note.into());
        }
        match &expr.kind {
            ExprKind::Group(inner) => self.declared(inner),
            ExprKind::Local(id) => self.meant[*id].clone(),
            ExprKind::Field(object, name, _) => match self.types.field(&self.declared(object)?, name) {
                Field::Has(meant) => Some(meant),
                _ => None,
            },
            ExprKind::Index(object, _) => Some(self.types.items(&self.declared(object)?)?.1),
            ExprKind::Call(call) => match self.books.get(&expr.span.start) {
                Some(book) => book.meant(),
                None => self.result(call, 0),
            },
            _ => None,
        }
    }

    /// Notes which variables stand for a described module, for types such as `Signal.Signal`.
    pub(super) fn find_books(&mut self) {
        let mut found = Vec::new();
        self.ast.main.body.each_stat(&mut |stat| {
            let StatKind::Local { vars, values } = &stat.kind else { return };
            for (var, value) in vars.iter().zip(values) {
                if let Some(book) = self.books.get(&value.ungrouped().span.start) {
                    found.push((*var, *book));
                }
            }
        });
        self.types.books = found.into_iter().map(|(var, book)| (&*self.ast.locals[var].name, book)).collect();
    }

    /// Reports a call for nothing: the description says that the function changes nothing, and nobody takes its result.
    pub(super) fn unused_of_book(&mut self, call: &Call, span: Span) {
        let ExprKind::Field(object, name, _) = &call.func.kind else { return };
        let Some(meant) = self.declared(object) else { return };
        let is_module = |book: &&Book| book.gives.is_some_and(|gives| std::ptr::eq(gives, meant.note));
        if meant.book.filter(is_module).is_some_and(|book| book.pure.contains(&&**name)) {
            self.leans_on.set(Some(Lean::on(&meant)));
            self.warn("UnusedResult", span, format!("'{name}' only gives back a result, and nothing uses it here"));
        }
    }

    /// The type of one of the values that a call gives back.
    fn result(&self, call: &Call, at: usize) -> Option<Meant<'a>> {
        match self.signature(call)? {
            Signature::Written(func) => self.types.nth(&func.returns.as_deref()?.into(), at),
            Signature::Meant(meant) => match self.types.forms(&meant) {
                // Only if it is certain which one it is.
                Some(forms) => match &self.forms_for(&forms, call)?[..] {
                    [form] => self.types.result(form, at),
                    _ => None,
                },
                None => self.types.result(&meant, at),
            },
        }
    }

    /// The forms of a function that take the arguments of a call. Nothing if it isn't known what one of them is.
    fn forms_for(&self, forms: &[Meant<'a>], call: &Call) -> Option<Vec<Meant<'a>>> {
        let skip = usize::from(call.method.is_some());
        let given: Vec<Type> = call.args.iter().map(|arg| self.infer(arg)).collect();
        if given.iter().any(|ty| matches!(ty, Type::Unknown | Type::Nil)) || call.args.last()?.is_multi() {
            return None;
        }
        let takes = |form: &&Meant<'a>| {
            given.iter().enumerate().all(|(at, given)| match self.types.param(form, at + skip) {
                Some(wanted) => self.types.things(&wanted).iter().any(|thing| self.is_one(*given, thing)),
                None => true,
            })
        };
        Some(forms.iter().filter(takes).cloned().collect())
    }

    fn signature(&self, call: &Call) -> Option<Signature<'a>> {
        let written =
            |id: LocalId, name: &Rc<str>| Some(Signature::Written(self.methods.get(&(id, name.clone()))?.func));
        let field = |object: &Expr, name| match self.types.field(&self.declared(object)?, name) {
            Field::Has(meant) => Some(Signature::Meant(meant)),
            _ => None,
        };
        match (&call.method, &call.func.kind) {
            (Some((name, _)), ExprKind::Local(id)) => written(*id, name).or_else(|| field(&call.func, name)),
            (Some((name, _)), _) => field(&call.func, name),
            (None, ExprKind::Local(id)) if self.local_functions.contains_key(id) => {
                Some(Signature::Written(self.local_functions[id]))
            }
            (None, ExprKind::Field(object, name, _)) => match object.kind {
                ExprKind::Local(id) => written(id, name).or_else(|| field(object, name)),
                _ => field(object, name),
            },
            _ => self.declared(&call.func).map(Signature::Meant),
        }
    }

    /// The type of a value, if somebody wrote one. That can be "any" too: then nobody wants to hear about it.
    pub(super) fn declared_type(&self, expr: &Expr) -> Option<Type> {
        if !self.is_second {
            return None;
        }
        let meant = self.declared(expr)?;
        let ty = self.type_of(&meant);
        // After "if x:IsA('Model')" the question says more than the type does.
        if self.flow.value(expr).is_some_and(|value| value.is(OTHER) && matches!(value.what, What::Object(_, false))) {
            return None;
        }
        // After "if type(x) == 'table'" it is something else than its type says.
        let kinds = match ty {
            Type::Unknown => return Some(ty),
            Type::Nil => NILS,
            Type::Bool => TRUE | FALSE,
            Type::Number => NUMBER,
            Type::Str => TEXT,
            Type::Table => TABLE,
            Type::Function => FUNCTION,
            Type::Object(..) => OTHER,
        };
        if self.flow.value(expr).is_some_and(|value| !value.can(kinds)) {
            return Some(Type::Unknown);
        }
        self.lean_on(&meant);
        Some(ty)
    }

    pub(super) fn type_of(&self, meant: &Meant<'a>) -> Type {
        match self.types.one(meant) {
            Some(Thing::Bool) => Type::Bool,
            Some(Thing::Number) => Type::Number,
            Some(Thing::Text) => Type::Str,
            Some(Thing::Object(name)) => Type::Object(name, false),
            Some(Thing::Function(_)) => Type::Function,
            // A table can have a metatable, whatever its type says.
            _ => Type::Unknown,
        }
    }

    /// The next hint is because of this type.
    fn lean_on(&self, meant: &Meant<'a>) {
        if self.leans_on.get().is_none() {
            self.leans_on.set(Some(Lean::on(meant)));
        }
    }

    /// Notes the type of each variable of a statement.
    pub(super) fn note_types(&mut self, vars: &[LocalId], values: &[Expr]) {
        if !self.is_second {
            return;
        }
        for (at, var) in vars.iter().enumerate() {
            let local = &self.ast.locals[*var];
            let of_value = || match (values.get(at), values.last()) {
                (Some(value), _) => self.declared(value),
                (None, Some(Expr { kind: ExprKind::Call(call), .. })) => self.result(call, at + 1 - values.len()),
                _ => None,
            };
            self.meant[*var] = match &local.note {
                Some(note) => Some((&**note).into()),
                None if local.assigned() => None,
                None => of_value(),
            };
            // "if a.b then local b = a.b": the copy is there too.
            if local.note.is_none() && values.get(at).is_some_and(|value| self.is_known_there(value)) {
                self.are_there.insert(*var);
            }
        }
    }

    /// Notes the types of what a loop goes through.
    pub(super) fn note_items(&mut self, vars: &[LocalId], values: &[Expr]) {
        self.note_types(vars, &[]);
        let ([value], true) = (values, self.is_second) else { return };
        let list = match &value.kind {
            ExprKind::Call(call) if call.method.is_none() => {
                match (self.builtin_path(&call.func).as_deref(), &*call.args) {
                    (Some("pairs" | "ipairs"), [list]) => list,
                    _ => return,
                }
            }
            _ => value,
        };
        let Some((key, item)) = self.declared(list).and_then(|list| self.types.items(&list)) else { return };
        for (var, meant) in vars.iter().zip([key, Some(item)]) {
            let local = &self.ast.locals[*var];
            if local.note.is_none() && !local.assigned() {
                self.meant[*var] = meant;
            }
        }
    }

    /// Reports a field that isn't in the type of a table, if one with nearly the same name is.
    pub(super) fn declared_field(&mut self, object: &Expr, name: &str, span: Span) {
        if !self.is_second {
            return;
        }
        let Some(meant) = self.declared(object) else { return };
        let Field::Missing(names) = self.types.field(&meant, name) else { return };
        let hint = closest(name, names);
        // Whoever describes a library wants to hear about everything that isn't in the description.
        if hint.is_some() || meant.book.is_some() {
            self.lean_on(&meant);
            let message = format!("The type of this table has no '{name}'{}", did_you_mean(hint));
            self.warn("UnknownMember", span, message);
        }
    }

    /// Reports a method that isn't in the description of a library, and a call with too few values for what it says.
    pub(super) fn described_call(&mut self, call: &Call) {
        if self.books.is_empty() {
            return;
        }
        self.leans_on.set(None);
        if let Some((name, span)) = &call.method {
            if self.declared(&call.func).is_some_and(|meant| meant.book.is_some()) {
                self.declared_field(&call.func, name, *span);
            }
        }
        if call.args.last().is_some_and(Expr::is_multi) {
            return;
        }
        let Some(Signature::Meant(meant)) = self.signature(call).filter(|_| self.leans_on.get().is_none()) else {
            return;
        };
        let (Some(_), Some(Thing::Function(form))) = (meant.book, self.types.one(&meant)) else { return };
        let own = usize::from(call.method.is_some());
        let given = call.args.len() + own;
        let is_needed = |at: &usize| self.types.param(&form, *at).is_some_and(|wanted| !self.can_miss(&wanted));
        let TypeKind::Function { params, .. } = &form.note.kind else { return };
        // "...string" can be nothing.
        let is_open = |note: &TypeNote| matches!(note.kind, TypeKind::Rest(_) | TypeKind::Generic(_));
        let least = params.iter().take_while(|note| !is_open(note)).count();
        if let Some(last) = (given..least).rev().find(is_needed) {
            self.leans_on.set(Some(Lean::on(&meant)));
            let values = |count: usize| if count == 1 { "1 value".to_owned() } else { format!("{count} values") };
            let message = format!("This needs {}, but gets {}", values(last + 1 - own), values(given - own));
            self.warn("TypeMismatch", call.func.span, message);
        }
    }

    /// Checks the values that a function gets.
    pub(super) fn declared_params(&mut self, call: &Call) {
        if !self.is_second || call.args.is_empty() {
            return;
        }
        let Some(signature) = self.signature(call) else { return };
        if let Signature::Meant(meant) = &signature {
            if let Some(forms) = self.types.forms(meant) {
                if self.forms_for(&forms, call).is_some_and(|fitting| fitting.is_empty()) {
                    self.leans_on.set(Some(Lean::on(meant)));
                    let given: Vec<_> = call.args.iter().map(|arg| self.infer(arg).describe()).collect();
                    let given = given.join(" and ");
                    let message = format!("This function has {} forms, and none of them takes {given}", forms.len());
                    self.warn("TypeMismatch", call.args[0].span, message);
                }
                return;
            }
        }
        let skip = usize::from(call.method.is_some());
        for (at, arg) in call.args.iter().enumerate() {
            let (wanted, name) = match &signature {
                Signature::Written(func) => match (func.params.get(at + skip), &func.rest) {
                    (Some(id), _) => {
                        let local = &self.ast.locals[*id];
                        (local.note.as_deref().map(Meant::from), Some(local.name.clone()))
                    }
                    (None, Some(rest)) => (self.types.nth(&(&**rest).into(), 0), Some("...".into())),
                    _ => return,
                },
                Signature::Meant(meant) => (self.types.param(meant, at + skip), None),
            };
            if let Some(wanted) = wanted {
                let name = name.map_or("This parameter".into(), |name| format!("'{name}'"));
                self.fits(&wanted, arg, &|wanted| format!("{name} takes {wanted}"));
                self.has_all(None, &wanted, arg);
            }
        }
    }

    /// Checks the values that go into variables with a type.
    pub(super) fn declared_values(&mut self, var: LocalId, value: &Expr) {
        if let (Some(note), true) = (&self.ast.locals[var].note, self.is_second) {
            let name = self.name(var);
            let wanted = Meant::from(&**note);
            self.fits(&wanted, value, &|wanted| format!("'{name}' takes {wanted}"));
            self.has_all(Some(var), &wanted, value);
        }
    }

    /// Reports what a new table lacks. Many scripts put it in later, so this looks for that too.
    fn has_all(&mut self, var: Option<LocalId>, wanted: &Meant<'a>, value: &Expr) {
        let Some(items) = self.new_table(value).filter(|_| !self.ast.casts.contains_key(&value.span)) else { return };
        if !items.iter().all(|item| matches!(item, TableItem::Named(..))) {
            return;
        }
        let has = |name: &str| items.iter().any(|item| matches!(item, TableItem::Named(one, ..) if &**one == name));
        let mut missing = self.types.needed(wanted);
        let comes_later = |name: &str| var.is_some_and(|var| self.is_asked(&format!("{var}.{name}"), u32::MAX));
        missing.retain(|name| !has(name) && !comes_later(name));
        if let [first, more @ ..] = &missing[..] {
            let more = if more.is_empty() { String::new() } else { format!(" and {} more", more.len()) };
            self.leans_on.set(Some(Lean::on(wanted)));
            let message = format!("This table has no '{first}'{more}, which its type '{}' needs", wanted.note);
            self.warn("TypeMismatch", value.span, message);
        }
    }

    /// Checks what a function gives back.
    pub(super) fn declared_results(&mut self, values: &[Expr], span: Span) {
        let Some(Some(returns)) = self.returns.last().copied() else { return };
        let pack = Meant::from(returns);
        for (at, value) in values.iter().enumerate() {
            if let Some(wanted) = self.types.nth(&pack, at) {
                self.fits(&wanted, value, &|wanted| format!("This function gives back {wanted}"));
                self.has_all(None, &wanted, value);
            }
        }
        if values.last().is_some_and(Expr::is_multi) {
            return;
        }
        let can_miss = |note: &'a TypeNote| {
            let things = self.types.things(&note.into());
            things.iter().any(|thing| matches!(thing, Thing::Nil | Thing::Any | Thing::Elsewhere(..)))
        };
        // "any" can stand for several values too.
        if !matches!(returns.kind, TypeKind::Pack(_)) && matches!(self.types.one(&pack), Some(Thing::Any)) {
            return;
        }
        let (least, most) = count(returns, &can_miss);
        let is_wrong = values.len() < least || most.is_some_and(|most| values.len() > most);
        if is_wrong && self.meant_to_fail == 0 && self.flow.paths.is_reached(span.start) {
            let values_of = |count: usize| if count == 1 { "1 value".into() } else { format!("{count} values") };
            let wanted = values_of(if values.len() < least { least } else { most.unwrap_or(least) });
            let message = format!("This function gives back {wanted}, but here it is {}", values.len());
            self.leans_on.set(Some(Lean::Here(returns.span.start)));
            self.warn("TypeMismatch", span, message);
        }
    }

    /// Checks a value that somebody says is something else: `"5" :: number`.
    pub(super) fn declared_cast(&mut self, expr: &Expr) {
        let Some(note) = self.ast.casts.get(&expr.span).filter(|_| self.is_second) else { return };
        let given = match (&expr.kind, self.new_table(expr)) {
            (_, Some(_)) => Type::Table,
            // Only what is inside knows about a cast in a cast.
            (ExprKind::Group(inner), _) => self.infer(inner),
            _ => self.infer_value(expr),
        };
        let wanted = Meant::from(note);
        if matches!(given, Type::Unknown | Type::Nil)
            || self.types.things(&wanted).iter().any(|thing| self.is_one(given, thing))
        {
            return;
        }
        self.leans_on.set(Some(Lean::Here(note.span.start)));
        self.warn("TypeMismatch", expr.span, format!("This is {}, so it can't be '{note}'", given.describe()));
    }

    /// Reports a use that fails if there is no value, when the type says that there may be none and nobody asked.
    pub(super) fn may_be_nil(&mut self, expr: &Expr, doing: &dyn Fn() -> String) {
        if !self.is_second || self.meant_to_fail > 0 || !self.flow.paths.is_reached(expr.span.start) {
            return;
        }
        let expr = expr.ungrouped();
        let Some(meant) = self.declared(expr).filter(|meant| self.types.is_optional(meant)) else { return };
        let is_there = |expr: &Expr| self.flow.value(expr).is_some_and(|value| !value.can(NILS));
        let name = match &expr.kind {
            ExprKind::Local(id) => {
                let local = &self.ast.locals[*id];
                // Whoever makes a function inside may know more than this.
                let route = &self.flow.paths.functions[self.flow.paths.function_at(expr.span.start) as usize];
                if local.assigned() || local.home != route.id as usize || self.are_there.contains(id) {
                    return;
                }
                local.name.to_string()
            }
            ExprKind::Field(..) => match path_of(self.ast, expr) {
                Some((path, name)) if !self.is_asked(&path, expr.span.start) => name,
                _ => return,
            },
            // Nobody can ask before it is used.
            ExprKind::Call(_) => "what this gives".into(),
            _ => return,
        };
        if is_there(expr) || self.is_checked(expr) {
            return;
        }
        // Once is enough for each function.
        if let Some((path, _)) = path_of(self.ast, expr) {
            if !self.told.insert((self.flow.paths.function_at(expr.span.start), path)) {
                return;
            }
        }
        self.leans_on.set(Some(Lean::on(&meant)));
        let name = if matches!(expr.kind, ExprKind::Call(_)) { name } else { format!("'{name}'") };
        let message = format!("{name} can be nil, and then {} fails; ask first whether it is there", doing());
        self.warn("TypeMismatch", expr.span, message);
    }

    /// Whether a condition asked about a variable before, and only its answer isn't understood.
    fn is_checked(&self, expr: &Expr) -> bool {
        let is_known = self.flow.value(expr).is_some();
        let ExprKind::Local(_) = expr.kind else { return false };
        !is_known && path_of(self.ast, expr).is_some_and(|(path, _)| self.is_asked(&path, expr.span.start))
    }

    /// Whether somebody asked about a value before it is copied.
    fn is_known_there(&self, value: &Expr) -> bool {
        let is_copy = matches!(value.ungrouped().kind, ExprKind::Local(id) if self.are_there.contains(&id));
        is_copy || path_of(self.ast, value).is_some_and(|(path, _)| self.is_asked(&path, value.span.start))
    }

    /// Whether some condition above asks about this, or it gets a value there.
    fn is_asked(&self, path: &str, at: u32) -> bool {
        let asked = self.asked.get_or_init(|| {
            let mut asked: HashMap<String, u32> = HashMap::default();
            let mut ask = |expr: &Expr| {
                expr.walk(&mut |inner| {
                    if let Some((path, _)) = path_of(self.ast, inner) {
                        let first = asked.entry(path).or_insert(u32::MAX);
                        *first = (*first).min(inner.span.start);
                    }
                });
            };
            self.ast.main.body.walk(&mut |stat| conditions(stat, &mut ask), &mut |_| {});
            self.ast.main.body.each_expr(&mut |expr| match &expr.kind {
                ExprKind::Binary(BinOp::And | BinOp::Or | BinOp::Eq | BinOp::Ne, a, b) => {
                    ask(a);
                    ask(b);
                }
                ExprKind::Unary(UnOp::Not, inner) => ask(inner),
                ExprKind::IfElse(parts) => ask(&parts[0]),
                ExprKind::Call(call) if matches!(&call.func.kind, ExprKind::Global(name) if &**name == "assert") => {
                    call.args.first().into_iter().for_each(&mut ask);
                }
                _ => {}
            });
            asked
        });
        asked.get(path).is_some_and(|first| *first < at)
    }

    /// Reports types that don't exist, if one with nearly the same name does.
    pub(super) fn unknown_types(&mut self) {
        let mut notes: Vec<&'a TypeNote> = Vec::new();
        let mut generics: HashSet<&'a str> = HashSet::default();
        let functions = self.ast.functions();
        for func in functions.into_iter().flatten() {
            notes.extend(func.returns.as_deref().into_iter().chain(func.rest.as_deref()));
            generics.extend(func.generics.iter().map(|one| &*one.name));
        }
        notes.extend(self.ast.locals.iter().filter_map(|local| local.note.as_deref()));
        notes.extend(self.ast.casts.values());
        self.ast.main.body.each_stat(&mut |stat| {
            if let StatKind::Type(alias) = &stat.kind {
                notes.extend(&alias.value);
                generics.extend(alias.generics.iter().map(|one| &*one.name));
            }
        });
        let mut names: Vec<(&'a str, Span)> = Vec::new();
        for note in notes {
            note.each(&mut |note| match &note.kind {
                TypeKind::Name { module: None, name, .. } => names.push((name, note.span)),
                TypeKind::Function { generics: own, .. } => generics.extend(own.iter().map(|one| &*one.name)),
                _ => {}
            });
        }
        for (name, span) in names {
            if self.types.is_type(name) || generics.contains(name) {
                continue;
            }
            if let Some(hint) = closest(name, self.types.names().chain(self.api.types.keys().copied())) {
                let message = format!("There is no type named '{name}'{}", did_you_mean(Some(hint)));
                let (severity, rule) = (Severity::Warning, "UnknownMember");
                self.found.push(Diagnostic { severity, rule, message, span, because: Vec::new() });
            }
        }
    }

    /// What is written into a new table, if nobody says that it is something else: `{} :: any`.
    fn new_table<'e>(&self, expr: &'e Expr) -> Option<&'e [TableItem]> {
        match &expr.kind {
            ExprKind::Table(items) => Some(items),
            ExprKind::Group(inner) if !self.ast.casts.contains_key(&inner.span) => self.new_table(inner),
            _ => None,
        }
    }

    fn fits(&mut self, wanted: &Meant<'a>, value: &Expr, says: &dyn Fn(&str) -> String) {
        self.leans_on.set(None);
        let table = self.new_table(value);
        let given = if table.is_some() { Type::Table } else { self.infer(value) };
        // "local door: Part = nil" is how people write that it comes later.
        if matches!(given, Type::Unknown | Type::Nil) {
            return;
        }
        let words = match self.type_of(wanted) {
            Type::Unknown => format!("'{}'", wanted.note),
            ty => ty.describe(),
        };
        if self.types.things(wanted).iter().any(|thing| self.is_one(given, thing)) {
            match table {
                Some(items) => self.parts_fit(wanted, items),
                _ if given == Type::Str => self.word_fits(wanted, value, says),
                _ if given == Type::Function => self.function_fits(wanted, value, says),
                _ => {}
            }
            return;
        }
        self.leans_on.set(Some(Lean::on(wanted)));
        self.warn("TypeMismatch", value.span, format!("{}, but this is {}", says(&words), given.describe()));
    }

    /// Checks a text where only a few of them are allowed.
    fn word_fits(&mut self, wanted: &Meant<'a>, value: &Expr, says: &dyn Fn(&str) -> String) {
        let Some(words) = self.types.words(wanted) else { return };
        let given: Vec<Rc<[u8]>> = match (&value.ungrouped().kind, self.flow.value(value).map(|value| &value.what)) {
            (ExprKind::Str(text), _) => vec![text.clone()],
            (_, Some(What::Texts(texts))) => texts.to_vec(),
            _ => return,
        };
        if given.iter().any(|text| words.contains(&&**text)) {
            return;
        }
        let shown = |text: &[u8]| String::from_utf8_lossy(text).into_owned();
        let (first, names) = (shown(&given[0]), words.iter().map(|word| shown(word)).collect::<Vec<_>>());
        let hint = did_you_mean(closest(&first, names.iter().map(String::as_str)));
        self.leans_on.set(Some(Lean::on(wanted)));
        let message = format!("{}, but this is \"{first}\"{hint}", says(&format!("'{}'", wanted.note)));
        self.warn("TypeMismatch", value.span, message);
    }

    /// Checks a function that is given where a type says what it gets and gives back.
    fn function_fits(&mut self, wanted: &Meant<'a>, value: &Expr, says: &dyn Fn(&str) -> String) {
        let id = match &value.ungrouped().kind {
            ExprKind::Function(func) => func.id,
            ExprKind::Local(id) => match self.local_functions.get(id) {
                Some(func) => func.id,
                None => return,
            },
            _ => return,
        };
        let Some(func) = self.written.get(id).copied().flatten() else { return };
        // A function with several forms, or something else as well.
        let Some(Thing::Function(form)) = self.types.one(wanted) else { return };
        let mut problem = None;
        for (at, param) in func.params.iter().enumerate() {
            let local = &self.ast.locals[*param];
            let Some(note) = &local.note else { continue };
            let takes = Meant::from(&**note);
            match self.types.param(&form, at) {
                Some(gets) if !self.can_be(&gets, &takes) => {
                    problem = Some(format!("'{}' of this function is '{note}'", local.name));
                    break;
                }
                None if self.takes_at_most(&form, at) && !self.can_miss(&takes) => {
                    problem = Some(format!("this function also needs '{}'", local.name));
                    break;
                }
                _ => {}
            }
        }
        if let (Some(returns), None) = (&func.returns, &problem) {
            let gives = Meant::from(&**returns);
            let pair = self.types.nth(&gives, 0).zip(self.types.result(&form, 0));
            if pair.is_some_and(|(gives, wants)| !self.can_be(&gives, &wants)) {
                problem = Some(format!("this function gives back '{returns}'"));
            }
        }
        if let Some(problem) = problem {
            self.leans_on.set(Some(Lean::on(wanted)));
            self.warn("TypeMismatch", value.span, format!("{}, but {problem}", says(&format!("'{}'", wanted.note))));
        }
    }

    /// Whether a function type names all of its parameters, and has none at this place.
    fn takes_at_most(&self, form: &Meant<'a>, at: usize) -> bool {
        let TypeKind::Function { params, .. } = &form.note.kind else { return false };
        let is_open = params.iter().any(|note| matches!(note.kind, TypeKind::Rest(_) | TypeKind::Generic(_)));
        !is_open && at >= params.len()
    }

    fn can_miss(&self, meant: &Meant<'a>) -> bool {
        let things = self.types.things(meant);
        things.iter().any(|thing| matches!(thing, Thing::Nil | Thing::Any | Thing::Both(_) | Thing::Elsewhere(..)))
    }

    /// Whether some value of one type can be of the other one too. This only compares what kind of thing they are.
    fn can_be(&self, one: &Meant<'a>, other: &Meant<'a>) -> bool {
        let others = self.types.things(other);
        self.types.things(one).iter().any(|thing| {
            others.iter().any(|other| match (thing, other) {
                (Thing::Any | Thing::Both(_) | Thing::Elsewhere(..), _) => true,
                (Thing::Nil, other) => matches!(other, Thing::Nil | Thing::Any),
                (Thing::Bool, other) => self.is_one(Type::Bool, other),
                (Thing::Number, other) => self.is_one(Type::Number, other),
                (Thing::Text | Thing::Word(_), other) => self.is_one(Type::Str, other),
                (Thing::Table(_), other) => self.is_one(Type::Table, other),
                (Thing::Function(_), other) => self.is_one(Type::Function, other),
                (Thing::Object(name), other) => self.is_one(Type::Object(name, false), other),
            })
        })
    }

    /// Checks what is written into a new table.
    fn parts_fit(&mut self, wanted: &Meant<'a>, items: &[TableItem]) {
        for item in items {
            match item {
                TableItem::Named(name, _, value) => {
                    if let Field::Has(field) = self.types.field(wanted, name) {
                        self.fits(&field, value, &|wanted| format!("'{name}' takes {wanted}"));
                    }
                }
                TableItem::Positional(value) => {
                    if let Some((None, one)) = self.types.items(wanted) {
                        self.fits(&one, value, &|wanted| format!("This list takes {wanted}"));
                    }
                }
                TableItem::Keyed(..) => {}
            }
        }
    }

    /// Checks a value that goes into a field of a table with a type.
    pub(super) fn declared_field_value(&mut self, object: &Expr, name: &str, value: &Expr) {
        if !self.is_second {
            return;
        }
        let Some(meant) = self.declared(object) else { return };
        if let Field::Has(field) = self.types.field(&meant, name) {
            self.fits(&field, value, &|wanted| format!("'{name}' takes {wanted}"));
        }
    }

    /// Whether a value of a type can be such a thing.
    fn is_one(&self, given: Type, thing: &Thing) -> bool {
        match (given, thing) {
            (_, Thing::Any | Thing::Both(_) | Thing::Elsewhere(..)) => true,
            (Type::Bool, Thing::Bool)
            | (Type::Number, Thing::Number)
            | (Type::Str, Thing::Text)
            | (Type::Table, Thing::Table(_))
            | (Type::Function, Thing::Function(_)) => true,
            (Type::Object(given, _), Thing::Object(wanted)) => {
                self.api.inherits(given, wanted) || self.api.inherits(wanted, given)
            }
            _ => false,
        }
    }
}

/// A variable or a field of one, in a form that is the same for each place that uses it, and its name.
fn path_of(ast: &Ast, expr: &Expr) -> Option<(String, String)> {
    match &expr.kind {
        ExprKind::Local(id) => Some((format!("{id}"), ast.locals[*id].name.to_string())),
        ExprKind::Global(name) => Some((name.to_string(), name.to_string())),
        ExprKind::Field(object, name, _) => Some((format!("{}.{name}", path_of(ast, object)?.0), name.to_string())),
        ExprKind::Group(inner) => path_of(ast, inner),
        _ => None,
    }
}

/// The conditions of a statement, and what gets a value in it.
fn conditions<'t>(stat: &'t Stat, ask: &mut dyn FnMut(&'t Expr)) {
    match &stat.kind {
        StatKind::If { arms, .. } => arms.iter().for_each(|(cond, _)| ask(cond)),
        StatKind::While { cond, .. } | StatKind::Repeat { cond, .. } => ask(cond),
        StatKind::Assign { targets, .. } => targets.iter().for_each(ask),
        StatKind::Function { target, .. } | StatKind::Compound { target, .. } => ask(target),
        _ => {}
    }
}
