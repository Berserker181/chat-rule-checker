//! What a script really means where it uses something: `local all = { buy = Remotes.Buy }` and then `all.buy:FireServer()`
//! is about `Remotes.Buy`. This follows variables, the fields of tables and of objects, what functions of the script give
//! back, and what they are called with.
//!
//! It only answers if there is one answer. If something gets its value in two places, nobody knows which one counts.

use crate::quick::Map as HashMap;
use std::sync::Arc;

use crate::ast::{Ast, BinOp, Call, Expr, ExprKind, Function, LocalId, Stat, StatKind, TableItem};
use crate::diag::Span;

/// Values of values further than this aren't followed.
const DEEP: usize = 12;
/// How many steps one script is worth. An ordinary large one takes a few thousand.
const MOST: usize = 200_000;
/// A field that is written in more places than this has no single value.
const MANY: usize = 8;

/// What a module can give that only its own script shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A data store.
    Store,
    /// `Players.LocalPlayer`
    Player,
}

/// Something that a module gives: a field ("Coins", or "Stores.Coins" for one in
/// a table), or what a function gives back. The name is empty if it is all that it gives.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Given {
    pub name: Arc<str>,
    pub is_result: bool,
    pub kind: Kind,
}

#[derive(Default, Debug, PartialEq)]
pub struct Sources {
    /// Where something ends that is used, in bytes, and the place of what it stands for. In order.
    pub of: Vec<(u32, Span)>,
    pub gives: Vec<Given>,
}

/// How a variable gets its only value.
#[derive(Clone, Copy)]
enum Get<'t> {
    /// This value of a list: a call at the end of it can give more than one.
    Value(&'t Expr, usize),
    Func(&'t Function),
    /// This parameter of a function.
    Param(usize, usize),
    Several,
}

/// Where the way ends.
#[derive(Clone, Copy)]
enum End<'t> {
    Expr(&'t Expr),
    Func(&'t Function),
}

struct Reader<'t> {
    ast: &'t Ast,
    gets: HashMap<LocalId, Get<'t>>,
    /// What is written into the fields with each name: the object, and the value.
    sets: HashMap<&'t str, Vec<(&'t Expr, End<'t>)>>,
    /// The calls of each variable.
    calls: HashMap<LocalId, Vec<&'t Call>>,
    /// The variable that has each function, by the number of the function.
    names: HashMap<usize, LocalId>,
    used: Vec<&'t Expr>,
    steps: usize,
}

impl Sources {
    pub fn new(ast: &Ast) -> Self {
        let mut reader = Reader::new(ast);
        let mut all = Self::default();
        for used in std::mem::take(&mut reader.used) {
            let Some(End::Expr(end)) = reader.follow(used, 0) else { continue };
            let is_elsewhere = end.span != used.ungrouped().span;
            if is_elsewhere && matches!(end.kind, ExprKind::Field(..) | ExprKind::Index(..) | ExprKind::Call(_)) {
                all.of.push((used.span.end, end.span));
            }
        }
        all.of.sort_unstable_by_key(|(at, span)| (*at, span.start));
        all.of.dedup_by_key(|(at, _)| *at);
        all.gives = reader.gives();
        all
    }

    /// The place of what the thing that ends here stands for.
    pub fn at(&self, end: u32) -> Option<Span> {
        self.of.binary_search_by_key(&end, |(at, _)| *at).ok().map(|found| self.of[found].1)
    }
}

pub fn makes_store(name: &str) -> bool {
    matches!(name, "GetDataStore" | "GetOrderedDataStore" | "GetGlobalDataStore")
}

fn is_nil(expr: &Expr) -> bool {
    matches!(expr.ungrouped().kind, ExprKind::Nil)
}

/// `game:GetService("DataStoreService"):GetDataStore("Coins")` and `Players.LocalPlayer`
fn kind_of(expr: &Expr) -> Option<Kind> {
    match &expr.kind {
        ExprKind::Call(call) => {
            let (name, _) = call.method.as_ref()?;
            makes_store(name).then_some(Kind::Store)
        }
        ExprKind::Field(_, name, _) if &**name == "LocalPlayer" => Some(Kind::Player),
        ExprKind::Field(_, name, _) => makes_store(name).then_some(Kind::Store),
        _ => None,
    }
}

impl<'t> Reader<'t> {
    fn new(ast: &'t Ast) -> Self {
        let mut all = Self {
            ast,
            gets: HashMap::default(),
            sets: HashMap::default(),
            calls: HashMap::default(),
            names: HashMap::default(),
            used: Vec::new(),
            steps: 0,
        };
        ast.main.body.each_stat(&mut |stat| all.see_stat(stat));
        ast.main.body.each_expr(&mut |expr| all.see_expr(expr));
        all
    }

    fn get(&mut self, id: LocalId, get: Get<'t>) {
        self.gets.entry(id).and_modify(|old| *old = Get::Several).or_insert(get);
        if let Get::Func(func) = get {
            self.names.insert(func.id, id);
        }
    }

    fn get_values(&mut self, vars: impl Iterator<Item = (usize, LocalId)>, values: &'t [Expr]) {
        for (at, var) in vars {
            match (values.get(at), values.last()) {
                (Some(Expr { kind: ExprKind::Nil, .. }), _) => {}
                (Some(Expr { kind: ExprKind::Function(func), .. }), _) => self.get(var, Get::Func(func)),
                (Some(value), _) => self.get(var, Get::Value(value, 0)),
                (None, Some(last)) if last.is_multi() => {
                    self.get(var, Get::Value(last, at + 1 - values.len()));
                }
                _ => {}
            }
        }
    }

    fn see_params(&mut self, func: &'t Function) {
        for (at, param) in func.params.iter().enumerate() {
            self.get(*param, Get::Param(func.id, at));
        }
    }

    fn see_stat(&mut self, stat: &'t Stat) {
        match &stat.kind {
            StatKind::Local { vars, values } => self.get_values(vars.iter().copied().enumerate(), values),
            StatKind::LocalFunction { var, func } => {
                self.get(*var, Get::Func(func));
                self.see_params(func);
            }
            StatKind::Function { target, func } => {
                match &target.kind {
                    ExprKind::Local(id) => self.get(*id, Get::Func(func)),
                    ExprKind::Field(object, name, _) => {
                        self.sets.entry(name).or_default().push((object, End::Func(func)));
                    }
                    _ => {}
                }
                self.see_params(func);
            }
            StatKind::Assign { targets, values } => {
                let local = |(at, target): (usize, &Expr)| match target.kind {
                    ExprKind::Local(id) => Some((at, id)),
                    _ => None,
                };
                self.get_values(targets.iter().enumerate().filter_map(local), values);
                for (at, target) in targets.iter().enumerate() {
                    let ExprKind::Field(object, name, _) = &target.kind else { continue };
                    let value = match values.get(at) {
                        Some(Expr { kind: ExprKind::Nil, .. }) => continue,
                        Some(Expr { kind: ExprKind::Function(func), .. }) => End::Func(func),
                        Some(value) => End::Expr(value),
                        // Nobody follows the second result into a field. The target itself stands for "unknown".
                        None => End::Expr(target),
                    };
                    self.sets.entry(name).or_default().push((object, value));
                }
            }
            StatKind::Compound { target: Expr { kind: ExprKind::Local(id), .. }, .. } => self.get(*id, Get::Several),
            StatKind::NumericFor { var, .. } => self.get(*var, Get::Several),
            StatKind::GenericFor { vars, .. } => vars.iter().for_each(|var| self.get(*var, Get::Several)),
            _ => {}
        }
    }

    fn see_expr(&mut self, expr: &'t Expr) {
        match &expr.kind {
            ExprKind::Call(call) => match (&call.method, &call.func.kind) {
                (None, ExprKind::Local(id)) => self.calls.entry(*id).or_default().push(call),
                (Some((name, _)), _) => {
                    self.used.push(&call.func);
                    // "self.zone.entered:Connect(...)" is also about what "self.zone" is.
                    if let ExprKind::Field(object, ..) = &call.func.kind {
                        self.used.extend(Some(&**object).filter(|object| matches!(object.kind, ExprKind::Field(..))));
                    }
                    if matches!(&**name, "FireServer" | "InvokeServer") {
                        self.used.extend(call.args.first());
                    }
                }
                (None, ExprKind::Field(object, ..)) => self.used.push(object),
                _ => {}
            },
            ExprKind::Field(object, name, _)
                if matches!(&**name, "leaderstats" | "OnServerEvent" | "OnServerInvoke") =>
            {
                self.used.push(object);
            }
            ExprKind::Function(func) => self.see_params(func),
            ExprKind::Let(var, _) => self.get(*var, Get::Several),
            _ => {}
        }
    }

    /// Where the way from this value ends. Nothing if there is more than one way, or it is too long.
    fn follow(&mut self, expr: &'t Expr, depth: usize) -> Option<End<'t>> {
        self.steps += 1;
        if depth >= DEEP || self.steps > MOST {
            return None;
        }
        match &expr.kind {
            ExprKind::Group(inner) => self.follow(inner, depth),
            ExprKind::Function(func) => Some(End::Func(func)),
            ExprKind::Binary(BinOp::And, _, value) => self.follow(value, depth + 1),
            // "ok and store or nil", and "if ok then store else nil"
            ExprKind::Binary(BinOp::Or, value, other) if is_nil(other) => self.follow(value, depth + 1),
            ExprKind::IfElse(parts) if is_nil(&parts[2]) => self.follow(&parts[1], depth + 1),
            ExprKind::Local(id) => match self.gets.get(id).copied() {
                Some(Get::Value(value, 0)) => self.follow(value, depth + 1),
                Some(Get::Value(value, at)) => {
                    let ExprKind::Call(call) = &value.kind else { return None };
                    self.result(call, at, depth + 1)
                }
                Some(Get::Func(func)) => Some(End::Func(func)),
                Some(Get::Param(func, at)) => self.argument(func, at, depth + 1),
                Some(Get::Several) | None => None,
            },
            ExprKind::Field(object, name, _) => {
                let value = self.field(object, name, depth + 1);
                match value {
                    Some(End::Expr(value)) => self.follow(value, depth + 1),
                    Some(func) => Some(func),
                    None => Some(End::Expr(expr)),
                }
            }
            ExprKind::Call(call) => {
                let same = match (&call.method, &call.func.kind) {
                    (None, ExprKind::Global(name)) if matches!(&**name, "setmetatable" | "assert") => call.args.first(),
                    (None, ExprKind::Field(library, name, _)) if &**name == "freeze" => match &library.kind {
                        ExprKind::Global(library) if &**library == "table" => call.args.first(),
                        _ => None,
                    },
                    _ => None,
                };
                match same {
                    Some(value) => self.follow(value, depth + 1),
                    None => self.result(call, 0, depth + 1).or(Some(End::Expr(expr))),
                }
            }
            _ => Some(End::Expr(expr)),
        }
    }

    /// What a function of this script gives back at this place, if every "return" with something gives the same.
    fn result(&mut self, call: &'t Call, at: usize, depth: usize) -> Option<End<'t>> {
        // "local ok, store = pcall(function() return service:GetDataStore("Coins") end)"
        if let (None, ExprKind::Global(name)) = (&call.method, &call.func.kind) {
            if !matches!(&**name, "pcall" | "xpcall") || at == 0 {
                return None;
            }
            return match self.follow(call.args.first()?, depth)? {
                End::Func(func) => self.returned(func, at - 1, depth),
                // "pcall(service.GetDataStore, service, "Coins")" stands for the store that this makes.
                End::Expr(expr) => (at == 1 && kind_of(expr) == Some(Kind::Store)).then_some(End::Expr(expr)),
            };
        }
        let func = match &call.method {
            None => self.follow(&call.func, depth)?,
            Some((name, _)) => self.field(&call.func, name, depth)?,
        };
        let End::Func(func) = func else { return None };
        self.returned(func, at, depth)
    }

    fn returned(&mut self, func: &'t Function, at: usize, depth: usize) -> Option<End<'t>> {
        let (mut values, mut is_unclear) = (Vec::new(), false);
        func.body.each_return(&mut |all| match all.get(at) {
            Some(Expr { kind: ExprKind::Nil, .. }) => {}
            Some(value) => values.push(value),
            None => is_unclear |= all.last().is_some_and(Expr::is_multi),
        });
        if is_unclear || values.len() > MANY {
            return None;
        }
        let mut found: Option<End<'t>> = None;
        for value in values {
            let end = self.follow(value, depth + 1)?;
            if found.is_some_and(|other| !is_same(other, end)) {
                return None;
            }
            found = Some(end);
        }
        found
    }

    /// What a function of this script gets here, if it is only ever called by its name, and always with the same.
    fn argument(&mut self, func: usize, at: usize, depth: usize) -> Option<End<'t>> {
        let id = *self.names.get(&func)?;
        let local = &self.ast.locals[id];
        let calls = self.calls.get(&id)?.clone();
        if !matches!(self.gets.get(&id), Some(Get::Func(_)))
            || local.is_exported
            || local.reads.len() != calls.len()
            || calls.len() > MANY
        {
            return None;
        }
        let mut found: Option<End<'t>> = None;
        for call in calls {
            let end = self.follow(call.args.get(at)?, depth + 1)?;
            if found.is_some_and(|other| !is_same(other, end)) {
                return None;
            }
            found = Some(end);
        }
        found
    }

    /// The only value that a field of this object gets. Nothing if nobody knows it.
    fn field(&mut self, object: &'t Expr, name: &str, depth: usize) -> Option<End<'t>> {
        let sets = self.sets.get(name).cloned().unwrap_or_default();
        if sets.len() > MANY {
            return None;
        }
        let holder = self.follow(object, depth);
        let mut found = Vec::new();
        if let Some(End::Expr(table)) = holder {
            let ExprKind::Table(items) = &table.kind else { return None };
            for item in items {
                match item {
                    TableItem::Named(key, _, value) if &**key == name => found.push(match &value.kind {
                        ExprKind::Function(func) => End::Func(func),
                        _ => End::Expr(value),
                    }),
                    TableItem::Keyed(..) => return None,
                    _ => {}
                }
            }
            for (other, value) in sets {
                let is_this = match self.follow(other, depth) {
                    Some(end) => is_same(end, End::Expr(table)),
                    // The methods of the object write into it as well.
                    None => self.is_self(other),
                };
                if is_this {
                    found.push(value);
                }
            }
        } else if self.is_self(object) {
            // Which object it is depends on the call. But the script has only one place that writes this field.
            found.extend(
                sets.iter().filter(|(other, _)| self.is_self(other) || self.is_made(other)).map(|(_, end)| *end),
            );
            if found.len() != sets.len() {
                return None;
            }
        }
        match found[..] {
            [only] => Some(only),
            _ => None,
        }
    }

    /// The "self" of a method.
    fn is_self(&self, expr: &Expr) -> bool {
        matches!(expr.kind, ExprKind::Local(id) if &*self.ast.locals[id].name == "self")
    }
    /// A variable that holds an object of a class: `local cart = setmetatable({}, Cart)`.
    fn is_made(&self, expr: &Expr) -> bool {
        let ExprKind::Local(id) = expr.kind else { return false };
        let Some(Get::Value(Expr { kind: ExprKind::Call(call), .. }, 0)) = self.gets.get(&id) else { return false };
        matches!(&call.func.kind, ExprKind::Global(name) if &**name == "setmetatable")
    }

    /// The names of all fields that this table could have.
    fn names_in(&self, items: &'t [TableItem]) -> Vec<&'t str> {
        let mut names: Vec<&str> = (items.iter())
            .filter_map(|item| if let TableItem::Named(name, ..) = item { Some(&**name) } else { None })
            .chain(self.sets.keys().copied())
            .collect();
        names.sort_unstable();
        names.dedup();
        names
    }

    /// What this script gives when it is required.
    fn gives(&mut self) -> Vec<Given> {
        let mut returned = Vec::new();
        self.ast.main.body.each_return(&mut |values| returned.extend(values.first()));
        let [value] = returned[..] else { return Vec::new() };
        let Some(End::Expr(end)) = self.follow(value, 0) else { return Vec::new() };
        let mut all = Vec::new();
        let mut add = |name: &str, is_result, end: Option<End>| {
            if let Some(kind) = end.and_then(|end| if let End::Expr(end) = end { kind_of(end) } else { None }) {
                all.push(Given { name: name.into(), is_result, kind });
            }
        };
        let ExprKind::Table(items) = &end.kind else {
            add("", false, Some(End::Expr(end)));
            return all;
        };
        for name in self.names_in(items) {
            match self.field(value, name, 1) {
                Some(End::Expr(value)) => {
                    let end = self.follow(value, 1);
                    add(name, false, end);
                    // "Shared.Stores = { Coins = ... }"
                    let Some(End::Expr(Expr { kind: ExprKind::Table(inner), .. })) = end else { continue };
                    for part in self.names_in(inner) {
                        let Some(End::Expr(value)) = self.field(value, part, 2) else { continue };
                        let end = self.follow(value, 2);
                        add(&format!("{name}.{part}"), false, end);
                    }
                }
                Some(End::Func(func)) => {
                    let end = self.returned(func, 0, 1);
                    add(name, true, end);
                }
                None => {}
            }
        }
        all
    }
}

fn is_same(one: End, other: End) -> bool {
    match (one, other) {
        (End::Expr(one), End::Expr(other)) => std::ptr::eq(one, other),
        (End::Func(one), End::Func(other)) => std::ptr::eq(one, other),
        _ => false,
    }
}
