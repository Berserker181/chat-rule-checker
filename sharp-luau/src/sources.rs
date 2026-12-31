//! What a script really means where it uses something: `local all = { buy = Remotes.Buy }` and then `all.buy:FireServer()`
//! is about `Remotes.Buy`. This follows variables, the fields of tables and of objects, what functions of the script give
//! back, and what they are called with.
//!
//! It only answers if there is one answer. If something gets its value in two places, nobody knows which one counts.

use crate::quick::Map as HashMap;
use std::collections::hash_map::Entry;
use std::sync::Arc;

use crate::ast::{Ast, BinOp, Call, Expr, ExprKind, Function, LocalId, Stat, StatKind, TableItem, UnOp};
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
    /// Each thing in this list, one after the other.
    Round(&'t Expr),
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
    /// All that a variable gets which has more than one value.
    others: HashMap<LocalId, Vec<Get<'t>>>,
    /// What is written into the fields with each name: the object, and the value.
    sets: HashMap<&'t str, Vec<(&'t Expr, End<'t>)>>,
    /// The calls of each variable.
    calls: HashMap<LocalId, Vec<&'t Call>>,
    /// The variable that has each function, by the number of the function.
    names: HashMap<usize, LocalId>,
    used: Vec<&'t Expr>,
    /// What is put into tables under names that nobody knows: `carts[player] = cart`, `table.insert(carts, cart)`.
    puts: Vec<(&'t Expr, End<'t>)>,
    /// How often each variable, and each field with a name, is used in a way that keeps its table where it is.
    kept: HashMap<Holder<'t>, usize>,
    /// How often each field is read at all.
    reads: HashMap<&'t str, usize>,
    /// What all things have in common that are in a table. The key is where the table is made.
    parts: Option<HashMap<u32, Parts<'t>>>,
    steps: usize,
}

/// What has a table.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Holder<'t> {
    Variable(LocalId),
    Field(&'t str),
}

fn holder_of(expr: &Expr) -> Option<Holder<'_>> {
    match &expr.ungrouped().kind {
        ExprKind::Local(id) => Some(Holder::Variable(*id)),
        ExprKind::Field(_, name, _) => Some(Holder::Field(name)),
        _ => None,
    }
}

/// The things in a table.
#[derive(Clone, Copy)]
enum Parts<'t> {
    /// Each of them is made in this way.
    Like(&'t Expr),
    Different,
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
            others: HashMap::default(),
            sets: HashMap::default(),
            calls: HashMap::default(),
            names: HashMap::default(),
            used: Vec::new(),
            puts: Vec::new(),
            kept: HashMap::default(),
            reads: HashMap::default(),
            parts: None,
            steps: 0,
        };
        ast.main.body.each_stat(&mut |stat| all.see_stat(stat));
        ast.main.body.each_expr(&mut |expr| all.see_expr(expr));
        all
    }

    fn get(&mut self, id: LocalId, get: Get<'t>) {
        match self.gets.entry(id) {
            Entry::Vacant(place) => _ = place.insert(get),
            Entry::Occupied(mut place) => {
                let old = place.insert(Get::Several);
                let others = self.others.entry(id).or_default();
                others.extend(Some(old).filter(|old| !matches!(old, Get::Several)));
                others.push(get);
            }
        }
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
                    if let ExprKind::Index(object, _) = &target.kind {
                        match values.get(at) {
                            Some(Expr { kind: ExprKind::Nil, .. }) => {}
                            Some(value) => self.puts.push((object, End::Expr(value))),
                            None => self.puts.push((object, End::Expr(target))),
                        }
                    }
                    let ExprKind::Field(object, name, _) = &target.kind else { continue };
                    // Writing a field doesn't read it.
                    *self.kept.entry(Holder::Field(name)).or_default() += 1;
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
            StatKind::GenericFor { vars, values, .. } => {
                let list = match &values[..] {
                    [Expr { kind: ExprKind::Call(call), .. }] => {
                        match (&call.method, &call.func.kind, &call.args[..]) {
                            (None, ExprKind::Global(name), [list]) if matches!(&**name, "pairs" | "ipairs") => {
                                Some(list)
                            }
                            _ => None,
                        }
                    }
                    [Expr { kind: ExprKind::Global(name), .. }, list] if &**name == "next" => {
                        self.keep(list);
                        Some(list)
                    }
                    [list] => {
                        self.keep(list);
                        Some(list)
                    }
                    _ => None,
                };
                for (at, var) in vars.iter().enumerate() {
                    self.get(*var, list.filter(|_| at == 1).map_or(Get::Several, Get::Round));
                }
            }
            _ => {}
        }
    }

    /// The table that this has stays where it is.
    fn keep(&mut self, table: &'t Expr) {
        if let Some(holder) = holder_of(table) {
            *self.kept.entry(holder).or_default() += 1;
        }
    }

    /// Functions of Luau that look at a table, or change what is in it.
    fn see_table_call(&mut self, call: &'t Call) {
        let (None, Some(first)) = (&call.method, call.args.first()) else { return };
        let name = match &call.func.kind {
            ExprKind::Global(name) if matches!(&**name, "pairs" | "ipairs" | "next") => return self.keep(first),
            ExprKind::Field(library, name, _) => match &library.kind {
                ExprKind::Global(library) if &**library == "table" => &**name,
                _ => return,
            },
            _ => return,
        };
        match (name, &call.args[1..]) {
            ("insert", [value] | [_, value]) => {
                self.keep(first);
                self.puts.push((first, End::Expr(value)));
            }
            ("remove" | "find" | "clear" | "sort", _) => self.keep(first),
            _ => {}
        }
    }

    fn see_expr(&mut self, expr: &'t Expr) {
        match &expr.kind {
            ExprKind::Index(object, _) => self.keep(object),
            ExprKind::Unary(UnOp::Len, object) => self.keep(object),
            ExprKind::Field(_, name, _) => *self.reads.entry(name).or_default() += 1,
            ExprKind::Call(call) => self.see_table_call(call),
            _ => {}
        }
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
                Some(Get::Round(list)) => self.part(list, depth + 1).map(End::Expr),
                Some(Get::Several) => self.kept(expr, depth + 1),
                None => None,
            },
            ExprKind::Binary(BinOp::Or, ..) => Some(self.kept(expr, depth + 1).unwrap_or(End::Expr(expr))),
            ExprKind::Index(table, _) => Some(End::Expr(self.part(table, depth + 1).unwrap_or(expr))),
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
                    // "setmetatable(Base.new(), Cart)" makes a "Cart" of it.
                    Some(value) => match self.follow(value, depth + 1) {
                        Some(End::Expr(Expr { kind: ExprKind::Call(_), .. }))
                            if call.args.len() > 1 && is_classed(call) =>
                        {
                            Some(End::Expr(expr))
                        }
                        end => end,
                    },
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

    /// How each thing is made that is in this table: `Cart.new(player)`. Nothing if nobody knows all of them, because
    /// somebody else has the table too, or if there are different ones.
    fn part(&mut self, table: &'t Expr, depth: usize) -> Option<&'t Expr> {
        let holder = holder_of(table)?;
        let End::Expr(made) = self.follow(table, depth)? else { return None };
        if !matches!(made.kind, ExprKind::Table(_)) || self.is_handed_on(holder) {
            return None;
        }
        if self.parts.is_none() {
            // What is asked while this is worked out has no answer yet.
            self.parts = Some(HashMap::default());
            let all = self.find_parts();
            self.parts = Some(all);
        }
        match self.parts.as_ref()?.get(&made.span.start)? {
            Parts::Like(value) => Some(value),
            Parts::Different => None,
        }
    }

    /// The call, if what is in the table is made in the same way.
    fn kept(&mut self, value: &'t Expr, depth: usize) -> Option<End<'t>> {
        let (table, made) = self.kept_or_made(value)?;
        let part = self.part(table, depth)?;
        is_made_alike(part, made).then_some(End::Expr(made))
    }

    /// The table and the call of something that is taken out of a table, or made if it isn't there yet:
    /// "hooks[id] or Signal.new()", and
    /// local hook = hooks[id]
    /// if not hook then hook = Signal.new() hooks[id] = hook end
    fn kept_or_made(&self, value: &'t Expr) -> Option<(&'t Expr, &'t Expr)> {
        let (old, new) = match &value.ungrouped().kind {
            ExprKind::Binary(BinOp::Or, old, new) => (&**old, &**new),
            ExprKind::Local(id) => match (self.gets.get(id)?, self.others.get(id).map(Vec::as_slice)) {
                (Get::Value(value, 0), _) if matches!(value.kind, ExprKind::Binary(BinOp::Or, ..)) => {
                    return self.kept_or_made(value);
                }
                (Get::Several, Some([Get::Value(old, 0), Get::Value(new, 0)])) => (*old, *new),
                _ => return None,
            },
            _ => return None,
        };
        match (&old.ungrouped().kind, &new.ungrouped().kind) {
            (ExprKind::Index(table, _), ExprKind::Call(_)) => Some((table, new.ungrouped())),
            _ => None,
        }
    }

    fn is_handed_on(&self, holder: Holder) -> bool {
        let kept = self.kept.get(&holder).copied().unwrap_or(0);
        match holder {
            Holder::Variable(id) => {
                let local = &self.ast.locals[id];
                local.is_exported || local.reads.iter().filter(|place| !place.in_type).count() > kept
            }
            Holder::Field(name) => self.reads.get(name).copied().unwrap_or(0) > kept,
        }
    }

    fn find_parts(&mut self) -> HashMap<u32, Parts<'t>> {
        let mut all: HashMap<u32, Parts<'t>> = HashMap::default();
        let puts = self.puts.clone();
        let named: Vec<_> = self.sets.values().flatten().copied().collect();
        for (table, value) in puts.into_iter().chain(named) {
            let Some(End::Expr(made)) = self.follow(table, 1) else { continue };
            let ExprKind::Table(items) = &made.kind else { continue };
            let end = match value {
                End::Expr(value) => {
                    match self.kept_or_made(value) {
                        // What was in there before is made in the same way, or another "put" says how.
                        Some((table, new))
                            if self.follow(table, 1).is_some_and(|end| is_same(end, End::Expr(made))) =>
                        {
                            Some(End::Expr(new))
                        }
                        _ => self.follow(value, 1),
                    }
                }
                End::Func(_) => None,
            };
            let call = match end {
                Some(End::Expr(end)) if items.is_empty() && matches!(end.kind, ExprKind::Call(_)) => Some(end),
                _ => None,
            };
            all.entry(made.span.start)
                .and_modify(|old| {
                    if !matches!((&*old, call), (Parts::Like(one), Some(other)) if is_made_alike(one, other)) {
                        *old = Parts::Different;
                    }
                })
                .or_insert(call.map_or(Parts::Different, Parts::Like));
        }
        all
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

/// `setmetatable(made, Class)`
fn is_classed(call: &Call) -> bool {
    matches!(&call.func.kind, ExprKind::Global(name) if &**name == "setmetatable")
}

/// Whether two calls call the same function: "Cart.new(player)" and "Cart.new(owner)".
fn is_made_alike(one: &Expr, other: &Expr) -> bool {
    fn is_path(one: &Expr, other: &Expr) -> bool {
        match (&one.kind, &other.kind) {
            (ExprKind::Local(one), ExprKind::Local(other)) => one == other,
            (ExprKind::Field(one, name, _), ExprKind::Field(other, second, _)) => name == second && is_path(one, other),
            _ => false,
        }
    }
    match (&one.kind, &other.kind) {
        (ExprKind::Call(one), ExprKind::Call(other)) => {
            one.method.is_none() && other.method.is_none() && is_path(&one.func, &other.func)
        }
        _ => false,
    }
}

fn is_same(one: End, other: End) -> bool {
    match (one, other) {
        (End::Expr(one), End::Expr(other)) => std::ptr::eq(one, other),
        (End::Func(one), End::Func(other)) => std::ptr::eq(one, other),
        _ => false,
    }
}
