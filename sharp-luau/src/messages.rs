//! Who wrote what a script sends to the server: somebody who typed it into a box, or the game itself, as with a number,
//! a text of the script or the name of an object.

use crate::quick::Map as HashMap;
use std::cell::{Cell, RefCell};
use std::sync::Arc;

use crate::ast::{Ast, BinOp, Call, Expr, ExprKind, Function, LocalId, Stat, StatKind, TableItem};

/// Values of values further than this aren't followed.
const DEEP: usize = 16;
/// So many expressions are looked at for each message.
const MOST: usize = 4000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Writer {
    #[default]
    Game,
    /// Nobody can say.
    Unknown,
    /// Somebody typed it.
    Player,
}

/// What is sent in one place of a message.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Given {
    pub writer: Writer,
    /// The text, if it always is this one.
    pub text: Option<Arc<str>>,
    /// What the things are called of which nobody can say who wrote them.
    pub names: Vec<Arc<str>>,
    pub is_table: bool,
    /// The fields of a table that is made here.
    pub parts: Vec<(Arc<str>, Given)>,
    /// Who wrote what else is in that table.
    pub rest: Writer,
}

impl Given {
    fn by(writer: Writer) -> Self {
        Self { writer, ..Self::default() }
    }

    fn unknown(name: &str) -> Self {
        Self { names: vec![name.into()], ..Self::by(Writer::Unknown) }
    }

    /// The field with this name.
    pub fn part(&self, name: &str) -> Self {
        match self.parts.iter().find(|(part, _)| **part == *name) {
            Some((_, part)) => part.clone(),
            None if self.is_table => Self::by(self.rest),
            None => Self { names: self.names.clone(), ..Self::by(self.writer) },
        }
    }

    /// What it is if it can be this one or the other.
    pub fn or(self, other: Self) -> Self {
        if self == other {
            return self;
        }
        let mut names = self.names.clone();
        names.extend(other.names.iter().filter(|name| !self.names.contains(name)).cloned());
        let mut parts = Vec::new();
        for (name, part) in &self.parts {
            // A table can be made first and filled later.
            let theirs = if other.is_table { other.part(name) } else { Self::default() };
            parts.push((name.clone(), part.clone().or(theirs)));
        }
        for (name, part) in other.parts {
            if !self.parts.iter().any(|(ours, _)| *ours == name) {
                let ours = if self.is_table { Self::by(self.rest) } else { Self::default() };
                parts.push((name, ours.or(part)));
            }
        }
        Self {
            writer: self.writer.max(other.writer),
            text: None,
            names,
            is_table: self.is_table || other.is_table,
            parts,
            rest: self.rest.max(other.rest),
        }
    }

    /// Without what only the thing itself has.
    fn only_text(self) -> Self {
        Self { writer: self.writer, names: self.names, ..Self::default() }
    }

    fn put(&mut self, name: Option<Arc<str>>, value: Self) {
        self.writer = self.writer.max(value.writer);
        self.names.extend(value.names.iter().filter(|name| !self.names.contains(name)).cloned().collect::<Vec<_>>());
        let Some(name) = name else {
            self.rest = self.rest.max(value.writer);
            return;
        };
        match self.parts.iter_mut().find(|(part, _)| *part == name) {
            Some((_, part)) => *part = std::mem::take(part).or(value),
            None => self.parts.push((name, value)),
        }
    }
}

/// A message to the server.
#[derive(Debug, PartialEq)]
pub struct Message {
    /// Where the name of the method starts, in bytes.
    pub at: u32,
    pub given: Vec<Arc<Given>>,
    /// Who wrote what comes after that: `remote:FireServer(name, ...)`
    pub rest: Writer,
}

/// What a variable gets.
#[derive(Clone, Copy)]
enum Get<'t> {
    Value(&'t Expr),
    /// The key, or something else, of each of the things in here.
    Each(&'t Expr, usize),
    /// The argument of a local function, with its place.
    Argument(LocalId, usize),
    /// The same of one with this name in a table, that other scripts can have too.
    Shared(&'t str, usize),
    Written(Writer),
}

/// The name of a field, if it is known, and what is put there.
type Put<'t> = (Option<Arc<str>>, &'t Expr);

#[derive(Default)]
struct Script<'t> {
    gets: HashMap<LocalId, Vec<Get<'t>>>,
    /// What is put into a variable that has a table, and the name of the field if it has one.
    fields: HashMap<LocalId, Vec<Put<'t>>>,
    functions: HashMap<LocalId, &'t Function>,
    calls: HashMap<LocalId, Vec<&'t Call>>,
    shared_calls: HashMap<&'t str, Vec<&'t Call>>,
    /// How often a variable is only looked into, or sent.
    looks: HashMap<LocalId, usize>,
}

fn is_message(call: &Call) -> bool {
    call.method.as_ref().is_some_and(|(name, _)| matches!(&**name, "FireServer" | "InvokeServer"))
}

/// All messages of a script.
pub fn messages(ast: &Ast) -> Vec<Arc<Message>> {
    let mut calls = Vec::new();
    ast.main.body.each_expr(&mut |expr| match &expr.kind {
        ExprKind::Call(call) if is_message(call) => calls.push(&**call),
        _ => {}
    });
    if calls.is_empty() {
        return Vec::new();
    }
    let script = Script::new(ast);
    let message = |call: &&Call| {
        let reading = Reading { script: &script, ast, inside: RefCell::default(), left: Cell::new(MOST) };
        let given = call.args.iter().map(|arg| Arc::new(reading.of(arg, 0))).collect();
        let is_open = call.args.last().is_some_and(Expr::is_multi);
        let rest = if is_open { Writer::Unknown } else { Writer::Game };
        Arc::new(Message { at: call.name_at(), given, rest })
    };
    calls.iter().map(message).collect()
}

impl<'t> Script<'t> {
    fn new(ast: &'t Ast) -> Self {
        let mut all = Self::default();
        ast.main.body.each_stat(&mut |stat| all.see(stat));
        ast.main.body.each_expr(&mut |expr| all.see_expr(expr));
        all
    }

    fn add(&mut self, id: LocalId, get: Get<'t>) {
        self.gets.entry(id).or_default().push(get);
    }

    fn look(&mut self, expr: &Expr) {
        if let ExprKind::Local(id) = expr.kind {
            *self.looks.entry(id).or_default() += 1;
        }
    }

    fn see_expr(&mut self, expr: &'t Expr) {
        match &expr.kind {
            ExprKind::Field(object, ..) | ExprKind::Index(object, _) => self.look(object),
            ExprKind::Unary(_, inner) => self.look(inner),
            ExprKind::Call(call) => {
                let is_loop =
                    matches!(&call.func.kind, ExprKind::Global(name) if matches!(&**name, "pairs" | "ipairs"));
                if is_message(call) || is_loop {
                    call.args.iter().for_each(|arg| self.look(arg));
                }
                match (&call.method, &call.func.kind) {
                    (None, ExprKind::Local(id)) => self.calls.entry(*id).or_default().push(call),
                    (Some((name, _)), _) | (None, ExprKind::Field(_, name, _)) => {
                        self.shared_calls.entry(name).or_default().push(call);
                    }
                    _ => {}
                }
                // player.Chatted:Connect(function(message) ... end)
                let is_chat = |call: &Call| {
                    matches!(&call.func.kind, ExprKind::Field(_, event, _) if &**event == "Chatted")
                        && call.method.as_ref().is_some_and(|(name, _)| matches!(&**name, "Connect" | "Once"))
                };
                if let Some(ExprKind::Function(func)) = call.args.first().map(|arg| &arg.kind).filter(|_| is_chat(call))
                {
                    if let Some(message) = func.params.first() {
                        self.add(*message, Get::Written(Writer::Player));
                    }
                }
            }
            _ => {}
        }
    }

    fn see(&mut self, stat: &'t Stat) {
        let value = |values: &'t [Expr], at: usize| match (values.get(at), values.last()) {
            (Some(value), _) => Some(Get::Value(value)),
            (None, Some(last)) if last.is_multi() => Some(Get::Written(Writer::Unknown)),
            _ => None,
        };
        match &stat.kind {
            StatKind::Local { vars, values } => {
                for (at, var) in vars.iter().enumerate() {
                    if let Some(ExprKind::Function(func)) = values.get(at).map(|value| &value.kind) {
                        self.add_function(*var, func);
                    } else {
                        self.add(*var, value(values, at).unwrap_or(Get::Written(Writer::Game)));
                    }
                }
            }
            StatKind::LocalFunction { var, func } => self.add_function(*var, func),
            StatKind::Function { target, func } => {
                if let Some((_, name)) = part_of(target) {
                    self.add_shared(name, func);
                }
            }
            StatKind::Assign { targets, values } => {
                for (at, target) in targets.iter().enumerate() {
                    let get = value(values, at);
                    if let Some(ExprKind::Function(func)) = values.get(at).map(|value| &value.kind) {
                        if let Some((_, name)) = part_of(target) {
                            self.add_shared(name, func);
                        }
                    }
                    match &target.kind {
                        ExprKind::Local(id) => self.add(*id, get.unwrap_or(Get::Written(Writer::Game))),
                        ExprKind::Field(object, name, _) => self.fill(object, Some((**name).into()), values.get(at)),
                        ExprKind::Index(object, key) => self.fill(object, crate::ways::written(key), values.get(at)),
                        _ => {}
                    }
                }
            }
            StatKind::GenericFor { vars, values, .. } => {
                values.iter().for_each(|list| self.look(list));
                for (at, var) in vars.iter().enumerate() {
                    let get = if let [all] = &**values { Get::Each(all, at) } else { Get::Written(Writer::Unknown) };
                    self.add(*var, get);
                }
            }
            StatKind::NumericFor { var, .. } => self.add(*var, Get::Written(Writer::Game)),
            StatKind::Compound { target: Expr { kind: ExprKind::Local(id), .. }, value, .. } => {
                self.add(*id, Get::Value(value));
            }
            _ => {}
        }
    }

    fn fill(&mut self, object: &Expr, name: Option<Arc<str>>, value: Option<&'t Expr>) {
        if let (ExprKind::Local(id), Some(value)) = (&object.kind, value) {
            self.fields.entry(*id).or_default().push((name, value));
        }
    }

    fn add_function(&mut self, var: LocalId, func: &'t Function) {
        self.functions.insert(var, func);
        for (at, param) in func.params.iter().enumerate() {
            self.add(*param, Get::Argument(var, at));
        }
    }

    fn add_shared(&mut self, name: &'t str, func: &'t Function) {
        for (at, param) in func.params.iter().enumerate() {
            self.add(*param, Get::Shared(name, at));
        }
    }
}

/// The object and the name in "a.b".
fn part_of(expr: &Expr) -> Option<(&Expr, &str)> {
    match &expr.kind {
        ExprKind::Field(object, name, _) => Some((object, name)),
        _ => None,
    }
}

/// How something is called: the last name of a path.
fn name_of<'t>(expr: &'t Expr, ast: &'t Ast) -> &'t str {
    match &expr.ungrouped().kind {
        ExprKind::Local(id) => &ast.locals[*id].name,
        ExprKind::Global(name) | ExprKind::Field(_, name, _) => name,
        ExprKind::Index(object, _) => name_of(object, ast),
        ExprKind::Call(call) => match &call.method {
            Some((name, _)) => name,
            None => name_of(&call.func, ast),
        },
        _ => "",
    }
}

struct Reading<'r, 't> {
    script: &'r Script<'t>,
    ast: &'t Ast,
    /// The variables that are being looked at, because "text = text .. more" would never end.
    inside: RefCell<Vec<LocalId>>,
    left: Cell<usize>,
}

impl<'t> Reading<'_, 't> {
    fn of(&self, expr: &'t Expr, depth: usize) -> Given {
        let left = self.left.get();
        if depth > DEEP || left == 0 {
            return Given::unknown(name_of(expr, self.ast));
        }
        self.left.set(left - 1);
        let of = |expr: &'t Expr| self.of(expr, depth + 1);
        match &expr.kind {
            ExprKind::Nil | ExprKind::Bool(_) | ExprKind::Number(_) | ExprKind::Unary(..) | ExprKind::Function(_) => {
                Given::default()
            }
            ExprKind::Str(_) => Given { text: crate::ways::written(expr), ..Given::default() },
            ExprKind::Vararg | ExprKind::Error => Given::by(Writer::Unknown),
            ExprKind::Global(name) => Given::unknown(name),
            ExprKind::Local(id) => self.of_variable(*id, depth),
            ExprKind::Field(object, name, _) => self.of_part(object, name, depth),
            ExprKind::Index(object, key) => match crate::ways::written(key) {
                Some(name) => self.of_part(object, &name, depth),
                None => self.any_of(object, depth),
            },
            ExprKind::Call(call) => self.of_call(call, depth),
            ExprKind::Table(items) => {
                let mut table = Given { is_table: true, ..Given::default() };
                for item in items {
                    match item {
                        TableItem::Positional(value) => table.put(None, of(value)),
                        TableItem::Named(name, _, value) => table.put(Some((**name).into()), of(value)),
                        TableItem::Keyed(key, value) => table.put(crate::ways::written(key), of(value)),
                    }
                }
                table
            }
            ExprKind::Binary(BinOp::Concat, one, other) => of(one).only_text().or(of(other).only_text()),
            ExprKind::Binary(BinOp::Or, one, other) => of(one).or(of(other)),
            ExprKind::Binary(BinOp::And, _, other) => of(other),
            ExprKind::Binary(..) => Given::default(),
            ExprKind::IfElse(parts) => of(&parts[1]).or(of(&parts[2])),
            ExprKind::Let(_, value) | ExprKind::Group(value) => of(value),
            ExprKind::Interp(_, values) => {
                let all = values.iter().map(|value| of(value).only_text());
                all.reduce(Given::or).unwrap_or_default().only_text()
            }
        }
    }

    fn of_variable(&self, id: LocalId, depth: usize) -> Given {
        if self.inside.borrow().contains(&id) {
            return Given::default();
        }
        let name: &Arc<str> = &(*self.ast.locals[id].name).into();
        let gets = self.script.gets.get(&id).map_or(&[][..], Vec::as_slice);
        if gets.is_empty() {
            return if self.script.functions.contains_key(&id) { Given::default() } else { Given::unknown(name) };
        }
        self.inside.borrow_mut().push(id);
        let mut given = gets.iter().map(|get| self.of_get(*get, name, depth)).reduce(Given::or).unwrap_or_default();
        if given.is_table {
            for (name, value) in self.script.fields.get(&id).into_iter().flatten() {
                let value = self.of(value, depth + 1);
                given.put(name.clone(), value);
            }
            // Somebody else can fill it.
            if self.script.looks.get(&id).copied().unwrap_or(0) < self.ast.locals[id].reads.len() {
                given.rest = given.rest.max(Writer::Unknown);
                given.writer = given.writer.max(Writer::Unknown);
            }
        }
        self.inside.borrow_mut().pop();
        // What an unknown function gives is called what the variable says: local message = Input.get()
        let is_from_call = |get: &Get| match get {
            Get::Value(Expr { kind: ExprKind::Call(call), .. }) => {
                let name = call.method.as_ref().map_or_else(|| name_of(&call.func, self.ast), |(name, _)| &**name);
                matches!(&given.names[..], [only] if **only == *name)
            }
            _ => false,
        };
        if gets.iter().any(is_from_call) {
            given.names.push(name.clone());
        }
        given
    }

    fn of_get(&self, get: Get<'t>, name: &str, depth: usize) -> Given {
        let argument = |calls: &[&'t Call], at: usize| {
            let given = |call: &&'t Call| {
                // "ui:send(text)" gives itself first.
                let Some(at) = at.checked_sub(call.method.is_some().into()) else { return Given::unknown(name) };
                match (call.args.get(at), call.args.last()) {
                    (Some(value), _) => self.of(value, depth + 1),
                    (None, Some(last)) if last.is_multi() => Given::unknown(name),
                    _ => Given::default(),
                }
            };
            calls.iter().map(given).reduce(Given::or)
        };
        match get {
            Get::Value(value) => self.of(value, depth + 1),
            Get::Written(Writer::Unknown) => Given::unknown(name),
            Get::Written(writer) => Given::by(writer),
            Get::Each(list, at) => self.of_loop(list, at, name, depth),
            Get::Argument(func, at) => {
                let calls = self.script.calls.get(&func).map_or(&[][..], Vec::as_slice);
                // Somebody else can have the function too, and it can be another one.
                let is_ours = !self.ast.locals[func].is_exported && self.ast.locals[func].reads.len() == calls.len();
                let given = argument(calls, at).unwrap_or_default();
                if is_ours {
                    given
                } else {
                    given.or(Given::unknown(name))
                }
            }
            Get::Shared(function, at) => {
                let calls = self.script.shared_calls.get(function).map_or(&[][..], Vec::as_slice);
                argument(calls, at).unwrap_or_default().or(Given::unknown(name))
            }
        }
    }

    /// The things that a loop goes through: `at` is 0 for the keys.
    fn of_loop(&self, list: &'t Expr, at: usize, name: &str, depth: usize) -> Given {
        let list = list.ungrouped();
        if let ExprKind::Call(call) = &list.kind {
            return match (&call.method, &call.func.kind) {
                (None, ExprKind::Global(name)) if matches!(&**name, "pairs" | "ipairs") && call.args.len() == 1 => {
                    self.of_loop(&call.args[0], at, name, depth)
                }
                (Some((method, _)), _) if gives_objects(method) => Given::default(),
                _ => Given::unknown(name),
            };
        }
        let table = self.of(list, depth + 1);
        match (table.is_table && table.rest == Writer::Game, at) {
            (true, 0) => Given::default(),
            (_, 1) if table.is_table => {
                let all = table.parts.into_iter().map(|(_, part)| part);
                all.reduce(Given::or).unwrap_or_default().or(Given::by(table.rest))
            }
            _ => Given::unknown(name),
        }
    }

    fn of_part(&self, object: &'t Expr, name: &str, depth: usize) -> Given {
        let whole = self.of(object, depth + 1);
        if whole.is_table {
            let part = whole.part(name);
            return if part.writer == Writer::Unknown && part.names.is_empty() { Given::unknown(name) } else { part };
        }
        if matches!(name, "Text" | "ContentText") {
            // The text on a button is the game's, or the one of somebody who typed it before.
            let holder = name_of(object, self.ast).to_ascii_lowercase();
            let is_label = ["label", "button", "btn", "lbl"].iter().any(|word| holder.contains(word));
            return if is_label { Given::unknown(name) } else { Given::by(Writer::Player) };
        }
        let mut root = object.ungrouped();
        while let ExprKind::Field(object, ..) = &root.kind {
            root = object;
        }
        let is_enum = matches!(&root.kind, ExprKind::Global(name) if &**name == "Enum");
        if is_enum || is_of_game(name) {
            return Given::default();
        }
        let mut given = Given::unknown(name);
        if let Some(holder) = Some(name_of(object, self.ast)).filter(|holder| !holder.is_empty()) {
            given.names[0] = format!("{holder}.{name}").into();
        }
        given
    }

    /// One of the things in a table, and nobody knows which.
    fn any_of(&self, object: &'t Expr, depth: usize) -> Given {
        let table = self.of(object, depth + 1);
        if !table.is_table {
            return Given::unknown(name_of(object, self.ast));
        }
        let rest = Given::by(table.rest);
        table.parts.into_iter().map(|(_, part)| part).fold(rest, Given::or)
    }

    fn of_call(&self, call: &'t Call, depth: usize) -> Given {
        let of = |expr: &'t Expr| self.of(expr, depth + 1);
        let given = || call.args.iter().map(|arg| of(arg).only_text()).reduce(Given::or).unwrap_or_default();
        if let Some((method, _)) = &call.method {
            if gives_objects(method) {
                return Given::default();
            }
            if is_of_text(method) {
                return of(&call.func).only_text();
            }
            let is_typed = given().writer == Writer::Player;
            let attribute = || call.args.first().and_then(crate::ways::written).filter(|_| method.starts_with("Get"));
            return if is_typed {
                Given::by(Writer::Player)
            } else {
                Given::unknown(&attribute().unwrap_or_else(|| (**method).into()))
            };
        }
        match &call.func.kind {
            ExprKind::Global(name) => match &**name {
                "tostring" => return given(),
                "tonumber" | "tick" | "time" | "type" | "typeof" | "next" | "select" => return Given::default(),
                _ => {}
            },
            ExprKind::Field(library, name, _) => {
                if let ExprKind::Global(library) = &library.kind {
                    match (&**library, &**name) {
                        ("string", "len" | "byte" | "find") | ("table", "find") => return Given::default(),
                        ("math" | "os" | "Instance" | "Vector3" | "CFrame" | "Color3" | "Vector2" | "UDim2", _) => {
                            return Given::default();
                        }
                        ("string" | "table" | "utf8", _) => return given(),
                        _ => {}
                    }
                }
            }
            ExprKind::Local(id) => {
                if let Some(func) = self.script.functions.get(id).filter(|_| !self.inside.borrow().contains(id)) {
                    let mut all = Given::default();
                    let mut is_first = true;
                    self.inside.borrow_mut().push(*id);
                    func.body.each_return(&mut |values| {
                        let Some(value) = values.first() else { return };
                        let value = self.of(value, depth + 1);
                        all = if is_first { value } else { std::mem::take(&mut all).or(value) };
                        is_first = false;
                    });
                    self.inside.borrow_mut().pop();
                    return all;
                }
            }
            _ => {}
        }
        if given().writer == Writer::Player {
            return Given::by(Writer::Player);
        }
        Given::unknown(name_of(&call.func, self.ast))
    }
}

/// Methods that give an object, or a list of them.
fn gives_objects(method: &str) -> bool {
    matches!(method, "WaitForChild" | "Clone" | "GetService" | "GetMouse" | "GenerateGUID")
        || method.starts_with("FindFirst")
        || matches!(method, "GetChildren" | "GetDescendants" | "GetTagged" | "GetPlayers")
}

/// Methods of a text that give a text.
fn is_of_text(method: &str) -> bool {
    matches!(method, "lower" | "upper" | "sub" | "gsub" | "match" | "gmatch" | "split" | "rep" | "reverse" | "format")
}

/// Properties of objects that nobody types while they play.
fn is_of_game(property: &str) -> bool {
    matches!(property, "Name" | "ClassName" | "UserId" | "DisplayName" | "PlaceId" | "JobId" | "AssetId" | "KeyCode")
}
