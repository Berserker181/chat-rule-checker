//! Reads one script and finds what it does with something of another script, or with a thing in the game.
//!
//! [`Reader::stands_for`] says what an expression stands for, over variables, other modules and objects of a class. It
//! never guesses: what it doesn't know is [`Stand::Unknown`], with the reason.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::local;
use super::{Does, Given, Load, Sure, Text, Use};
use crate::ast::*;
use crate::diag::{LineMap, Span};
use crate::parser;
use crate::ways::{self, Base};

/// Values in values further than this aren't followed.
const DEEP: usize = 40;

/// Where a field of a table is, and where its name stands if it is written as it reads.
type Named = (Span, Option<Span>);

/// Nothing of the game is in these.
const LIBRARIES: [&str; 12] =
    ["table", "math", "coroutine", "debug", "bit32", "buffer", "utf8", "string", "os", "task", "vector", "Enum"];

/// A module, or what it has under this name.
type Part = (usize, Option<Box<str>>);

/// What other modules say about themselves. The scripts are named by their numbers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Links {
    /// Modules that are only another name for one.
    pub same: HashMap<usize, usize>,
    /// What is in a field of a module, if that is another module or something of one.
    pub holds: HashMap<(usize, Box<str>), Part>,
    /// What a function gives, if that is an object of a class.
    pub makes: HashMap<(usize, Box<str>), usize>,
    /// The classes that one is built on.
    pub extends: HashMap<usize, Vec<usize>>,
    /// The names that each module gives.
    pub gives: HashMap<usize, HashSet<Box<str>>>,
}

impl Links {
    pub fn real(&self, module: usize) -> usize {
        let mut now = module;
        for _ in 0..DEEP {
            match self.same.get(&now) {
                Some(next) if *next != module => now = *next,
                _ => break,
            }
        }
        now
    }
    /// The class that has the function: this one, or one that it is built on.
    fn owner(&self, module: usize, name: &str) -> usize {
        let has = |module: usize| self.gives.get(&module).is_some_and(|names| names.contains(name));
        let (mut now, mut seen) = (vec![module], HashSet::new());
        while let Some(next) = now.pop() {
            if has(next) {
                return next;
            }
            if seen.insert(next) {
                now.extend(self.extends.get(&next).into_iter().flatten().rev().map(|base| self.real(*base)));
            }
        }
        module
    }
}

/// Why nobody knows what something is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cause {
    Parameter,
    Loop,
    /// The variable gets several values.
    Several,
    /// A function gives it.
    Result,
    /// It is taken out of something unknown.
    Inside,
    Global,
    /// A "require" that can load anything.
    Load,
}

impl Cause {
    pub fn says(self) -> &'static str {
        match self {
            Self::Parameter => "It is handed over to this function, so it depends on who calls it.",
            Self::Loop => "It comes out of a loop.",
            Self::Several => "The variable gets several values.",
            Self::Result => "Another function gives it.",
            Self::Inside => "It is taken out of a table.",
            Self::Global => "It is a global variable.",
            Self::Load => "Which module this is only turns out while the game runs.",
        }
    }
}

/// A name on the way to a thing.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub name: Arc<str>,
    /// Where it is written, if it is written as it is.
    pub at: Option<Span>,
    /// It can only be a child, and no property.
    pub is_child: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    pub base: Base,
    pub steps: Vec<Step>,
    /// So many of them stand at another place, where a variable gets its value.
    pub before: usize,
    pub sure: Sure,
}

/// What an expression stands for.
#[derive(Clone, Debug, PartialEq)]
pub enum Stand {
    /// What a module gives, as a whole.
    Module(usize),
    /// Something in it.
    Inside(usize, Vec<Arc<str>>),
    /// An object of the class that the module is.
    Object(usize),
    Way(Way),
    /// `_G` and `shared`, or something in there.
    Shared(Vec<Arc<str>>),
    /// Surely nothing of all this.
    Other,
    Unknown(Cause),
    /// One of these modules, or something else.
    OneOf(Vec<usize>),
}

/// What is known, and whether it is written there or follows from other lines.
type Known = (Stand, Sure);

const OTHER: Known = (Stand::Other, Sure::Exact);

fn unknown(cause: Cause) -> Known {
    (Stand::Unknown(cause), Sure::Possible)
}

/// The values of a variable.
#[derive(Clone, Copy)]
enum Values<'t> {
    One(&'t Expr),
    /// It is empty first, and gets one value later.
    Later(&'t Expr),
    Unknown(Cause),
    /// A function of this script.
    Function,
    /// The `self` of a function, with what the function is put into.
    Itself(&'t Expr),
}

/// The part of a call that matters here.
#[derive(Clone, Copy)]
enum Role {
    Writes,
    Defines,
    Calls(Given),
}

pub struct Reader<'t> {
    pub text: &'t Text,
    ast: &'t Ast,
    lines: LineMap,
    links: &'t Links,
    values: Vec<Values<'t>>,
    /// The variable with the table that the script gives.
    own: Option<LocalId>,
    /// The table itself, if it is written down.
    own_tables: Vec<&'t Expr>,
    /// Variables that are put into the own table as they are.
    put: HashMap<LocalId, Vec<Arc<str>>>,
    known: RefCell<HashMap<LocalId, Known>>,
    /// Fields of tables in variables that get a value somewhere.
    set: HashSet<(LocalId, &'t str)>,
    /// Variables that count: `for i = 1, 5 do`.
    counts: HashSet<LocalId>,
}

fn key(span: Span) -> (u32, u32) {
    (span.start, span.end)
}

/// What only stops others from changing a table, or gives it a metatable, still is the same table.
fn unwrapped(expr: &Expr) -> &Expr {
    match &expr.kind {
        ExprKind::Group(inner) => unwrapped(inner),
        ExprKind::Call(call) if call.method.is_none() && !call.args.is_empty() => {
            let is_same = match &call.func.kind {
                ExprKind::Global(name) => &**name == "setmetatable",
                ExprKind::Field(library, name, _) => {
                    &**name == "freeze" && matches!(&library.kind, ExprKind::Global(name) if &**name == "table")
                }
                _ => false,
            };
            if is_same {
                unwrapped(&call.args[0])
            } else {
                expr
            }
        }
        _ => expr,
    }
}

/// The text that stands there, and where, without the quotes. No place if it is written in another way than it reads.
fn literal(expr: &Expr, source: &str) -> Option<(Arc<str>, Option<Span>)> {
    let text = ways::written(expr)?;
    let span = expr.ungrouped().span;
    let raw = source.get(span.start as usize..span.end as usize)?;
    let is_plain = raw.len() == text.len() + 2 && raw.get(1..raw.len() - 1) == Some(&*text);
    Some((text, is_plain.then_some(Span { start: span.start + 1, end: span.end - 1 })))
}

impl<'t> Reader<'t> {
    pub fn new(text: &'t Text, parsed: &'t parser::Parsed, links: &'t Links) -> Self {
        let ast = &parsed.ast;
        let mut reader = Self {
            text,
            ast,
            lines: LineMap::new(text.source.as_bytes()),
            links,
            values: values(ast),
            own: None,
            own_tables: Vec::new(),
            put: HashMap::new(),
            known: RefCell::default(),
            set: HashSet::new(),
            counts: HashSet::new(),
        };
        let (set, counts) = (&mut reader.set, &mut reader.counts);
        ast.main.body.each_stat(&mut |stat| {
            let targets = match &stat.kind {
                StatKind::Assign { targets, .. } => &targets[..],
                StatKind::Function { target, .. } => std::slice::from_ref(target),
                StatKind::NumericFor { var, .. } => {
                    counts.insert(*var);
                    return;
                }
                _ => return,
            };
            for target in targets {
                if let ExprKind::Field(object, name, _) = &target.kind {
                    if let ExprKind::Local(id) = object.ungrouped().kind {
                        set.insert((id, name));
                    }
                }
            }
        });
        reader.find_own();
        reader
    }

    /// The table that the script gives, and what is put into it from variables.
    fn find_own(&mut self) {
        let Some(StatKind::Return(values)) = self.ast.main.body.stats.last().map(|stat| &stat.kind) else { return };
        let [value] = &values[..] else { return };
        let value = unwrapped(value);
        match &value.kind {
            ExprKind::Local(id) => {
                if let Values::One(first) | Values::Later(first) = self.values[*id] {
                    self.own = Some(*id);
                    let first = unwrapped(first);
                    if matches!(first.kind, ExprKind::Table(_)) {
                        self.own_tables.push(first);
                    }
                }
            }
            ExprKind::Table(_) => self.own_tables.push(value),
            _ => return,
        }
        let mut put = HashMap::new();
        for table in self.own_tables.clone() {
            self.each_field(table, &mut Vec::new(), &mut |path, _, value| {
                if let ExprKind::Local(id) = value.ungrouped().kind {
                    put.insert(id, path.to_vec());
                }
            });
        }
        // Shop.buy = buy
        let own = self.own;
        self.ast.main.body.each_stat(&mut |stat| {
            let StatKind::Assign { targets, values } = &stat.kind else { return };
            for (target, value) in targets.iter().zip(values) {
                let (ExprKind::Field(object, name, _), ExprKind::Local(id)) = (&target.kind, &value.ungrouped().kind)
                else {
                    continue;
                };
                if matches!(object.ungrouped().kind, ExprKind::Local(object) if Some(object) == own) {
                    put.insert(*id, vec![(&**name).into()]);
                }
            }
        });
        // Only what never gets another value stays the same.
        put.retain(|id, _| self.ast.locals[*id].writes.is_empty() && Some(*id) != own);
        self.put = put;
    }

    /// Tells every field of a table that is written down, also of the tables in it: its way, where its name is, and
    /// its value.
    #[allow(clippy::type_complexity)]
    fn each_field(
        &self,
        table: &'t Expr,
        path: &mut Vec<Arc<str>>,
        tell: &mut dyn FnMut(&[Arc<str>], Named, &'t Expr),
    ) {
        let ExprKind::Table(items) = &unwrapped(table).kind else { return };
        for item in items {
            let (name, span, at, value) = match item {
                TableItem::Named(name, span, value) => ((&**name).into(), *span, Some(*span), value),
                TableItem::Keyed(name, value) => match self.name(name) {
                    Some((text, at)) => (text, name.span, at, value),
                    None => continue,
                },
                TableItem::Positional(_) => continue,
            };
            path.push(name);
            tell(path, (span, at), value);
            if path.len() < DEEP {
                self.each_field(value, path, tell);
            }
            path.pop();
        }
    }

    /// The one text that something can be, and where it stands if it is written right here.
    fn name(&self, expr: &'t Expr) -> Option<(Arc<str>, Option<Span>)> {
        literal(expr, &self.text.source).or_else(|| Some((self.joined(expr, 0)?, None)))
    }

    fn joined(&self, expr: &'t Expr, depth: usize) -> Option<Arc<str>> {
        let part = |expr| if depth < DEEP { self.joined(expr, depth + 1) } else { None };
        match &expr.kind {
            ExprKind::Str(_) => ways::written(expr),
            ExprKind::Group(inner) => part(inner),
            ExprKind::Local(id) => match self.values[*id] {
                Values::One(value) => part(value),
                _ => None,
            },
            ExprKind::Binary(BinOp::Concat, first, second) => Some((part(first)?.to_string() + &part(second)?).into()),
            ExprKind::Interp(texts, values) => {
                let mut whole = String::new();
                for (at, text) in texts.iter().enumerate() {
                    whole += std::str::from_utf8(text).ok()?;
                    if let Some(value) = values.get(at) {
                        whole += &part(value)?;
                    }
                }
                Some(whole.into())
            }
            _ => None,
        }
    }

    /// What is in a field of a table that is written down in the script, such as `{ go = Shop.buy }`.
    fn held(&self, object: &'t Expr, name: &str) -> Option<&'t Expr> {
        let ExprKind::Local(id) = object.ungrouped().kind else { return None };
        let Values::One(table) = self.values[id] else { return None };
        if self.set.contains(&(id, name)) || Some(id) == self.own {
            return None;
        }
        let ExprKind::Table(items) = &unwrapped(table).kind else { return None };
        items.iter().rev().find_map(|item| match item {
            TableItem::Named(own, _, value) if &**own == name => Some(value),
            _ => None,
        })
    }

    /// Whether this is a table of the script that has the name itself.
    fn has_key(&self, object: &'t Expr, name: &str) -> bool {
        let table = match object.ungrouped().kind {
            ExprKind::Local(id) => match self.values[id] {
                Values::One(value) => value,
                _ => return false,
            },
            _ => object.ungrouped(),
        };
        let ExprKind::Table(items) = &unwrapped(table).kind else { return false };
        items.iter().any(|item| matches!(item, TableItem::Named(own, ..) if &**own == name))
    }

    /// A key that is no text, such as `list[1]`, is no name.
    fn is_no_name(&self, key: &'t Expr) -> bool {
        match &key.ungrouped().kind {
            ExprKind::Number(_) | ExprKind::Bool(_) | ExprKind::Unary(..) | ExprKind::Table(_) => true,
            ExprKind::Field(_, name, _) => &**name == "UserId",
            ExprKind::Binary(op, ..) => !matches!(op, BinOp::Concat | BinOp::And | BinOp::Or),
            ExprKind::Local(id) if self.counts.contains(id) => true,
            ExprKind::Local(id) => match self.values[*id] {
                Values::One(value) => !matches!(value.kind, ExprKind::Local(_)) && self.is_no_name(value),
                _ => false,
            },
            _ => false,
        }
    }

    // What something stands for ------------------------------------------------------------------

    pub fn stands_for(&self, expr: &'t Expr) -> Known {
        self.stand(expr, 0)
    }

    fn stand(&self, expr: &'t Expr, depth: usize) -> Known {
        if depth > DEEP {
            return unknown(Cause::Load);
        }
        let next = depth + 1;
        match &expr.kind {
            ExprKind::Group(inner) | ExprKind::Let(_, inner) => self.stand(inner, next),
            ExprKind::Table(_) => {
                if self.own_tables.iter().any(|own| std::ptr::eq(*own, expr)) {
                    return (Stand::Module(self.text.number), Sure::Exact);
                }
                OTHER
            }
            ExprKind::Global(name) => match &**name {
                "game" => (self.begin(Base::Game), Sure::Exact),
                "script" => (self.begin(Base::Script), Sure::Exact),
                "workspace" => {
                    let step = Step { name: "Workspace".into(), at: None, is_child: true };
                    let way = Way { base: Base::Game, steps: vec![step], before: 0, sure: Sure::Exact };
                    (Stand::Way(way), Sure::Exact)
                }
                "_G" | "shared" => (Stand::Shared(Vec::new()), Sure::Exact),
                name if LIBRARIES.contains(&name) => OTHER,
                _ => unknown(Cause::Global),
            },
            ExprKind::Local(id) => self.variable(*id, next),
            ExprKind::Field(object, name, span) => {
                if let Some(value) = self.held(object, name) {
                    let (stand, sure) = self.stand(value, next);
                    return (stand, sure.max(Sure::WorkedOut));
                }
                let object = self.stand(object, next);
                self.take(object, &(&**name).into(), Some(*span), false)
            }
            ExprKind::Index(object, key) => {
                let from = self.stand(object, next);
                match self.name(key) {
                    Some((name, at)) => self.take(from, &name, at, false),
                    None if from.0 == Stand::Unknown(Cause::Load) => from,
                    None => unknown(Cause::Inside),
                }
            }
            ExprKind::Call(call) => self.result(call, next),
            ExprKind::Binary(BinOp::And | BinOp::Or, first, second) => self.either(first, second, next),
            ExprKind::IfElse(parts) => self.either(&parts[1], &parts[2], next),
            ExprKind::Vararg => unknown(Cause::Parameter),
            _ => OTHER,
        }
    }

    fn begin(&self, base: Base) -> Stand {
        Stand::Way(Way { base, steps: Vec::new(), before: 0, sure: Sure::Exact })
    }

    /// Both are the same thing, or nobody knows which one it is.
    fn either(&self, first: &'t Expr, second: &'t Expr, depth: usize) -> Known {
        let (first, second) = (self.stand(first, depth), self.stand(second, depth));
        if first.0 == second.0 {
            (first.0, first.1.max(second.1).max(Sure::WorkedOut))
        } else {
            unknown(Cause::Several)
        }
    }

    fn variable(&self, id: LocalId, depth: usize) -> Known {
        if Some(id) == self.own {
            return (Stand::Module(self.text.number), Sure::Exact);
        }
        if let Some(path) = self.put.get(&id) {
            // A module that is only handed on stays what it is.
            let itself = match self.values[id] {
                Values::One(value) => self.stand(value, depth),
                _ => OTHER,
            };
            return match itself.0 {
                Stand::Other | Stand::Unknown(_) => (Stand::Inside(self.text.number, path.clone()), Sure::WorkedOut),
                _ => itself,
            };
        }
        if let Some(known) = self.known.borrow().get(&id) {
            return known.clone();
        }
        let mut known = match self.values[id] {
            Values::One(value) => self.stand(value, depth),
            Values::Later(value) => {
                let (stand, sure) = self.stand(value, depth);
                (stand, sure.max(Sure::WorkedOut))
            }
            Values::Function => OTHER,
            Values::Unknown(cause) => unknown(cause),
            Values::Itself(target) => {
                let object = match &target.kind {
                    ExprKind::Field(object, ..) => self.stand(object, depth).0,
                    _ => Stand::Other,
                };
                match object {
                    Stand::Module(module) => (Stand::Object(module), Sure::WorkedOut),
                    _ => unknown(Cause::Parameter),
                }
            }
        };
        match &mut known.0 {
            Stand::Way(way) => way.before = way.steps.len(),
            Stand::Inside(..) | Stand::Object(_) => known.1 = known.1.max(Sure::WorkedOut),
            _ => {}
        }
        // Far down it can be cut off, and would be another answer than from the top.
        if depth < DEEP / 2 {
            self.known.borrow_mut().insert(id, known.clone());
        }
        known
    }

    /// What is behind a name in something.
    fn take(&self, (object, sure): Known, name: &Arc<str>, at: Option<Span>, is_child: bool) -> Known {
        let sure = if at.is_some() { sure } else { sure.max(Sure::WorkedOut) };
        match object {
            Stand::Module(module) => {
                let module = self.links.real(module);
                if &**name == "__index" {
                    return (Stand::Module(module), Sure::WorkedOut);
                }
                match self.links.holds.get(&(module, (&**name).into())) {
                    Some((other, None)) => (Stand::Module(self.links.real(*other)), Sure::WorkedOut),
                    Some((other, Some(part))) => {
                        (Stand::Inside(self.links.real(*other), vec![(&**part).into()]), Sure::WorkedOut)
                    }
                    None => {
                        let owner = self.links.owner(module, name);
                        let sure = if owner == module { sure } else { sure.max(Sure::WorkedOut) };
                        (Stand::Inside(owner, vec![name.clone()]), sure)
                    }
                }
            }
            Stand::Object(module) => {
                let owner = self.links.owner(self.links.real(module), name);
                (Stand::Inside(owner, vec![name.clone()]), Sure::WorkedOut)
            }
            Stand::Inside(module, mut path) => {
                path.push(name.clone());
                (Stand::Inside(module, path), sure)
            }
            Stand::Shared(mut path) => {
                path.push(name.clone());
                (Stand::Shared(path), sure)
            }
            Stand::Way(mut way) => {
                if &**name == "Parent" && way.base == Base::Unknown {
                    way.steps.clear();
                    return (Stand::Unknown(Cause::Inside), Sure::Possible);
                }
                way.steps.push(Step { name: name.clone(), at, is_child });
                way.sure = way.sure.max(sure);
                (Stand::Way(way), sure)
            }
            Stand::Other => unknown(Cause::Inside),
            Stand::Unknown(Cause::Load) => unknown(Cause::Load),
            Stand::Unknown(_) => unknown(Cause::Inside),
            Stand::OneOf(_) => unknown(Cause::Load),
        }
    }

    /// What a call gives.
    fn result(&self, call: &'t Call, depth: usize) -> Known {
        let first = call.args.first();
        if let Some((method, _)) = &call.method {
            let object = self.stand(&call.func, depth);
            if let Stand::Way(_) | Stand::Unknown(_) = object.0 {
                let name = first.and_then(|first| self.name(first));
                return match (&**method, name) {
                    ("WaitForChild" | "GetService" | "FindService", Some((name, at))) => self.child(object, &name, at),
                    ("FindFirstChild", Some((name, at))) if call.args.len() == 1 => self.child(object, &name, at),
                    _ => unknown(Cause::Result),
                };
            }
            let made = self.take(object, &(&**method).into(), Some(Span::default()), false);
            return self.made(made.0);
        }
        match &call.func.kind {
            ExprKind::Global(name) => match (&**name, first) {
                ("require", _) => {
                    let at = call.func.span.start;
                    match self.text.loads.iter().find(|(place, _)| *place == at) {
                        Some((_, Load::Is(module))) => {
                            let real = self.links.real(*module);
                            let sure = if real == *module { Sure::Exact } else { Sure::WorkedOut };
                            (Stand::Module(real), sure)
                        }
                        Some((_, Load::Maybe(all))) => (Stand::OneOf(all.clone()), Sure::Possible),
                        Some((_, Load::Nothing)) => OTHER,
                        None => unknown(Cause::Load),
                    }
                }
                ("setmetatable", Some(table)) => {
                    let own = self.stand(table, depth);
                    if matches!(own.0, Stand::Module(_)) {
                        return own;
                    }
                    match call.args.get(1).and_then(|class| self.class(class, depth)) {
                        Some(module) => (Stand::Object(module), Sure::WorkedOut),
                        None => unknown(Cause::Result),
                    }
                }
                ("assert", Some(value)) => self.stand(value, depth),
                ("tostring" | "tonumber" | "type" | "typeof" | "select" | "rawequal" | "rawlen", _) => OTHER,
                _ => unknown(Cause::Result),
            },
            ExprKind::Field(library, name, _) => {
                let is_table = matches!(&library.kind, ExprKind::Global(name) if &**name == "table");
                match first {
                    Some(table) if is_table && &**name == "freeze" => self.stand(table, depth),
                    _ => self.made(self.stand(&call.func, depth).0),
                }
            }
            _ => self.made(self.stand(&call.func, depth).0),
        }
    }

    fn child(&self, object: Known, name: &Arc<str>, at: Option<Span>) -> Known {
        if let Stand::Unknown(cause) = object.0 {
            let step = Step { name: name.clone(), at, is_child: true };
            let way = Way { base: Base::Unknown, steps: vec![step], before: 0, sure: Sure::Possible };
            // One that a "require" gives is no thing in the game.
            return if cause == Cause::Load { unknown(cause) } else { (Stand::Way(way), Sure::Possible) };
        }
        self.take(object, name, at, true)
    }

    /// The object that a function makes.
    fn made(&self, function: Stand) -> Known {
        if let Stand::Inside(module, path) = &function {
            if let [name] = &path[..] {
                if let Some(class) = self.links.makes.get(&(*module, (&**name).into())) {
                    return (Stand::Object(self.links.real(*class)), Sure::WorkedOut);
                }
            }
        }
        unknown(Cause::Result)
    }

    /// The module that is the class of a metatable: `Cart` or `{ __index = Cart }`.
    fn class(&self, table: &'t Expr, depth: usize) -> Option<usize> {
        if let ExprKind::Table(items) = &table.ungrouped().kind {
            return items.iter().find_map(|item| match item {
                TableItem::Named(name, _, value) if &**name == "__index" => self.class(value, depth + 1),
                _ => None,
            });
        }
        match self.stand(table, depth + 1).0 {
            Stand::Module(module) => Some(module),
            _ => None,
        }
    }

    /// The modules that this one hands on: as a whole, and in fields.
    pub fn hands_on(&self) -> (Option<usize>, Vec<(Box<str>, usize)>) {
        let own = self.text.number;
        let mut fields = Vec::new();
        for table in &self.own_tables {
            self.each_field(table, &mut Vec::new(), &mut |path, _, value| {
                if let ([name], Stand::Module(other)) = (path, self.stands_for(value).0) {
                    fields.push(((&**name).into(), other));
                }
            });
        }
        self.ast.main.body.each_stat(&mut |stat| {
            let StatKind::Assign { targets, values } = &stat.kind else { return };
            for (target, value) in targets.iter().zip(values) {
                let ExprKind::Field(object, name, _) = &target.kind else { continue };
                if let (Stand::Module(module), Stand::Module(other)) =
                    (self.stands_for(object).0, self.stands_for(value).0)
                {
                    if module == own {
                        fields.push(((&**name).into(), other));
                    }
                }
            }
        });
        fields.retain(|(_, other)| *other != own);
        let is = match self.ast.main.body.stats.last().map(|stat| &stat.kind) {
            Some(StatKind::Return(values)) if values.len() == 1 => match self.stands_for(&values[0]).0 {
                Stand::Module(other) if other != own => Some(other),
                _ => None,
            },
            _ => None,
        };
        (is, fields)
    }

    // Reading -----------------------------------------------------------------------------------

    fn place(&self, at: Span, does: Does, sure: Sure) -> Use {
        Use {
            script: self.text.number,
            at,
            line: self.lines.line(at.start),
            does,
            sure,
            why: None,
            name_at: None,
            given: None,
            member: None,
            is_careful: false,
            is_built: false,
        }
    }
}

/// Where each variable gets its value.
fn values(ast: &Ast) -> Vec<Values<'_>> {
    let mut all: Vec<Values> = ast
        .locals
        .iter()
        .map(|local| {
            Values::Unknown(match local.kind {
                LocalKind::Parameter => Cause::Parameter,
                LocalKind::LoopVariable => Cause::Loop,
                _ => Cause::Several,
            })
        })
        .collect();
    let mut later: HashMap<LocalId, Vec<&Expr>> = HashMap::new();
    let mut empty: HashSet<LocalId> = HashSet::new();
    ast.main.body.walk(
        &mut |stat| match &stat.kind {
            StatKind::Local { vars, values } => {
                for (at, id) in vars.iter().enumerate() {
                    all[*id] = match values.get(at) {
                        Some(value) => {
                            if matches!(value.kind, ExprKind::Nil) {
                                empty.insert(*id);
                            }
                            Values::One(value)
                        }
                        _ if values.last().is_some_and(Expr::is_multi) => Values::Unknown(Cause::Result),
                        _ => {
                            empty.insert(*id);
                            Values::Unknown(Cause::Several)
                        }
                    };
                }
            }
            StatKind::LocalFunction { var, .. } => all[*var] = Values::Function,
            StatKind::Function { target, func } => {
                if let Some(first) = func.params.first().filter(|id| &*ast.locals[**id].name == "self") {
                    all[*first] = Values::Itself(target);
                }
                if let ExprKind::Local(id) = target.kind {
                    later.entry(id).or_default().push(target);
                }
            }
            StatKind::Assign { targets, values } => {
                for (at, target) in targets.iter().enumerate() {
                    if let ExprKind::Local(id) = target.kind {
                        // Without a value of its own it can be anything.
                        later.entry(id).or_default().push(values.get(at).unwrap_or(target));
                    }
                    if let (ExprKind::Field(..), Some(ExprKind::Function(func))) =
                        (&target.kind, values.get(at).map(|value| &value.kind))
                    {
                        if let Some(first) = func.params.first().filter(|id| &*ast.locals[**id].name == "self") {
                            all[*first] = Values::Itself(target);
                        }
                    }
                }
            }
            _ => {}
        },
        &mut |_| {},
    );
    ast.main.body.each_expr(&mut |expr| {
        if let ExprKind::Let(id, value) = &expr.kind {
            all[*id] = Values::One(value);
        }
    });
    for (id, local) in ast.locals.iter().enumerate() {
        if local.writes.is_empty() {
            continue;
        }
        let one = later.get(&id).map(Vec::as_slice);
        all[id] = match one {
            Some([value]) if local.writes.len() == 1 && empty.contains(&id) => match value.kind {
                // "function name() end" and "a, b = f()" stand for themselves in the list.
                ExprKind::Local(other) if other == id => Values::Unknown(Cause::Several),
                _ => Values::Later(value),
            },
            _ => Values::Unknown(Cause::Several),
        };
    }
    all
}

/// What a script does with something that a module gives, or that is shared by all.
#[derive(Clone, Debug, PartialEq)]
pub enum Wanted {
    Field(usize, Vec<Arc<str>>),
    Shared(Vec<Arc<str>>),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fields {
    pub places: Vec<Use>,
    /// Places with this name on something that nobody knows. They only matter if the thing can get there.
    pub maybe: Vec<Use>,
    /// The thing, or something that it is in, goes to somebody who isn't followed.
    pub is_loose: bool,
    /// How often a name that isn't known is taken out of something that nobody knows. That only matters then too.
    pub picks: usize,
    /// How many of them can get a function that is called. Nobody looks for something in a function, or counts with it.
    pub picks_of_functions: usize,
    /// The script says itself what it is, and that is no function.
    pub is_data: bool,
}

/// Stands for every name that a module gives.
pub const ANY: &str = "*";

const PICKED: &str = "The name is only known while the game runs.";
const ALL_OF_IT: &str = "This goes through everything that is in there.";

/// These only look at what they get.
const LOOKERS: [&str; 6] = ["type", "typeof", "assert", "tostring", "print", "warn"];

struct Look<'r, 't> {
    reader: &'r Reader<'t>,
    wanted: &'r Wanted,
    last: &'r str,
    found: Fields,
    /// Expressions that were a part of something that is understood.
    done: HashSet<(u32, u32)>,
    roles: HashMap<(u32, u32), Role>,
    /// Expressions that can't be a function here.
    data: HashSet<(u32, u32)>,
    /// The variables that some expressions are put into.
    into: HashMap<(u32, u32), LocalId>,
    /// Where a name that isn't known is taken out of something that nobody knows.
    picks: Vec<(u32, u32)>,
    /// Up to here in the text, errors are caught.
    quiet: u32,
    /// The functions around the place where it is now, and others before.
    homes: Vec<Span>,
    /// From here to there, the script has looked whether it is there.
    asked: Vec<(u32, u32)>,
}

impl Reader<'_> {
    /// Every place that has to do with it.
    pub fn fields(&self, wanted: &Wanted) -> Fields {
        let (Wanted::Field(_, path) | Wanted::Shared(path)) = wanted;
        let Some(last) = path.last() else { return Fields::default() };
        let look = RefCell::new(Look {
            reader: self,
            wanted,
            last,
            found: Fields::default(),
            done: HashSet::new(),
            roles: HashMap::new(),
            data: HashSet::new(),
            into: HashMap::new(),
            picks: Vec::new(),
            quiet: 0,
            homes: Vec::new(),
            asked: Vec::new(),
        });
        look.borrow_mut().own();
        self.ast.main.body.walk(&mut |stat| look.borrow_mut().stat(stat), &mut |expr| look.borrow_mut().expr(expr));
        let mut look = look.into_inner();
        look.types();
        look.found.picks = look.picks.len();
        look.found.picks_of_functions = look.picks.iter().filter(|pick| look.can_be_called(**pick)).count();
        let mut found = look.found;
        for place in found.places.iter_mut().chain(&mut found.maybe) {
            place.is_careful |= look.asked.iter().any(|(from, to)| (*from..*to).contains(&place.at.start));
        }
        for places in [&mut found.places, &mut found.maybe] {
            places.sort_by_key(|place| (place.at.start, place.at.end));
            places.dedup();
        }
        found
    }
}

impl<'t> Look<'_, 't> {
    /// Whether this is what was asked for.
    fn is_it(&self, stand: &Stand) -> bool {
        match (stand, self.wanted) {
            (Stand::Inside(module, path), Wanted::Field(wanted, all)) => {
                module == wanted && (path == all || &*all[0] == ANY && path.len() == 1)
            }
            (Stand::Shared(path), Wanted::Shared(all)) => path == all,
            _ => false,
        }
    }
    /// Whether what a place gets is more than looked at, or goes on to somebody else.
    fn can_be_called(&self, expr: (u32, u32)) -> bool {
        if self.data.contains(&expr) {
            return false;
        }
        let Some(id) = self.into.get(&expr) else { return true };
        self.reader.ast.locals[*id].reads.iter().any(|read| !read.in_type && !self.data.contains(&key(read.span)))
    }

    /// `if handlers[name] and not isBusy then` only looks whether something is there.
    fn only_asked(&mut self, condition: &'t Expr) {
        match &condition.kind {
            ExprKind::Group(inner) | ExprKind::Unary(UnOp::Not, inner) => self.only_asked(inner),
            ExprKind::Binary(BinOp::And | BinOp::Or, first, second) => {
                self.only_asked(first);
                self.only_asked(second);
            }
            _ => _ = self.data.insert(key(condition.span)),
        }
    }

    /// Whether what was asked for is in this. `is_direct` if it is right in it.
    fn has_it(&self, stand: &Stand) -> Option<bool> {
        let below = |path: &[Arc<str>], all: &[Arc<str>]| all.starts_with(path).then_some(path.len() + 1 == all.len());
        match (stand, self.wanted) {
            (Stand::Module(module) | Stand::Object(module), Wanted::Field(wanted, all)) => {
                let real = self.reader.links.real(*module);
                (real == *wanted || self.reader.links.owner(real, &all[0]) == *wanted).then_some(all.len() == 1)
            }
            (Stand::Inside(module, path), Wanted::Field(wanted, all)) if module == wanted && path != all => {
                below(path, all)
            }
            (Stand::Shared(path), Wanted::Shared(all)) if path != all => below(path, all),
            _ => None,
        }
    }

    fn put(&mut self, at: Span, does: Does, sure: Sure, more: impl FnOnce(&mut Use)) {
        let mut place = self.reader.place(at, does, sure);
        place.is_careful = at.start < self.quiet;
        more(&mut place);
        if place.sure == Sure::Possible {
            self.found.maybe.push(place);
        } else {
            self.found.places.push(place);
        }
    }

    /// The names in the table that the script gives itself.
    fn own(&mut self) {
        let Wanted::Field(module, _) = self.wanted else { return };
        if *module != self.reader.text.number {
            return;
        }
        for table in self.reader.own_tables.clone() {
            self.table(table, &mut Vec::new());
        }
    }

    /// The names in a table that is written down, which begins at this way.
    fn table(&mut self, table: &'t Expr, path: &mut Vec<Arc<str>>) {
        let (Wanted::Field(_, all) | Wanted::Shared(all)) = self.wanted;
        let mut found = Vec::new();
        self.reader.each_field(table, path, &mut |path, (span, at), value| {
            if path == all {
                found.push((span, at, value));
            }
        });
        for (span, at, value) in found {
            self.found.is_data |= !matches!(value.kind, ExprKind::Function(_));
            self.done.insert(key(value.span));
            self.put(span, Does::Defines, Sure::Exact, |place| {
                (place.name_at, place.is_built) = (at, at.is_none());
            });
        }
    }

    fn stat(&mut self, stat: &'t Stat) {
        match &stat.kind {
            StatKind::Assign { targets, values } => {
                for (at, target) in targets.iter().enumerate() {
                    self.roles.insert(key(target.span), Role::Writes);
                    let Some(value) = values.get(at) else { continue };
                    if matches!(unwrapped(value).kind, ExprKind::Table(_)) {
                        self.table_at(target, value);
                    }
                    if let ExprKind::Local(id) = target.kind {
                        if matches!(self.reader.values[id], Values::Later(_)) {
                            self.done.insert(key(value.span));
                        }
                    }
                    self.hands_on(target, value);
                    if !matches!(value.kind, ExprKind::Function(_)) && self.is_it(&self.reader.stands_for(target).0) {
                        self.found.is_data = true;
                    }
                }
            }
            StatKind::Compound { target, .. } => _ = self.roles.insert(key(target.span), Role::Writes),
            StatKind::Function { target, .. } => {
                self.homes.push(stat.span);
                self.roles.insert(key(target.span), Role::Defines);
            }
            StatKind::LocalFunction { .. } => self.homes.push(stat.span),
            StatKind::Local { vars, values } => {
                for (id, value) in vars.iter().zip(values) {
                    self.into.insert(key(value.ungrouped().span), *id);
                    if matches!(self.reader.values[*id], Values::One(_)) {
                        self.done.insert(key(value.span));
                    }
                }
            }
            StatKind::GenericFor { values, .. } => {
                if let [value] = &values[..] {
                    let inner = match &value.kind {
                        ExprKind::Call(call) if is_named(&call.func, &["pairs", "ipairs"]) => call.args.first(),
                        _ => Some(value),
                    };
                    if let Some(inner) = inner {
                        self.goes_through(inner);
                    }
                }
                if let [step, value, ..] = &values[..] {
                    if is_named(step, &["next"]) {
                        self.goes_through(value);
                    }
                }
            }
            StatKind::If { arms, .. } => {
                for (condition, body) in arms {
                    self.only_asked(condition);
                    // "if not Shop.buy then return end" is about everything that follows.
                    let end = if leaves(body) { self.home(condition.span.start) } else { stat.span.end };
                    self.asked(condition, end);
                }
            }
            StatKind::While { cond, .. } => {
                self.only_asked(cond);
                self.asked(cond, stat.span.end);
            }
            _ => {}
        }
    }

    /// `Shop.Prices = { Sword = 5 }`
    fn table_at(&mut self, target: &'t Expr, value: &'t Expr) {
        let stand = self.reader.stands_for(target).0;
        let (Stand::Inside(_, path) | Stand::Shared(path)) = &stand else { return };
        if self.has_it(&stand).is_some() {
            self.table(value, &mut path.clone());
        }
    }

    /// `All.Shop = Shop` in a module that is known to hand it on.
    fn hands_on(&mut self, target: &'t Expr, value: &'t Expr) {
        if let ExprKind::Field(object, name, _) = &target.kind {
            if let Stand::Module(module) = self.reader.stands_for(object).0 {
                if self.reader.links.holds.contains_key(&(module, (&**name).into())) {
                    self.done.insert(key(value.span));
                }
            }
        }
    }

    /// Where the function around a place ends.
    fn home(&self, at: u32) -> u32 {
        let around = self.homes.iter().rev().find(|home| (home.start..home.end).contains(&at));
        around.map_or(u32::MAX, |home| home.end)
    }

    /// Something is only asked whether it is there. Up to `end` the script knows the answer.
    fn asked(&mut self, condition: &'t Expr, end: u32) {
        match &condition.kind {
            ExprKind::Group(inner) | ExprKind::Unary(UnOp::Not, inner) => self.asked(inner, end),
            ExprKind::Binary(op, first, second) => {
                if matches!(op, BinOp::And | BinOp::Or) || matches!(second.kind, ExprKind::Nil) {
                    self.asked(first, end);
                }
                if matches!(op, BinOp::And | BinOp::Or) {
                    self.asked(second, end);
                }
            }
            ExprKind::Field(..) | ExprKind::Index(..) | ExprKind::Local(_) => {
                let stand = self.reader.stands_for(condition).0;
                if self.is_it(&stand) {
                    self.asked.push((condition.span.start, end));
                }
                if self.has_it(&stand).is_some() {
                    self.done.insert(key(condition.span));
                }
            }
            _ => {}
        }
    }

    fn goes_through(&mut self, value: &'t Expr) {
        let (stand, _) = self.reader.stands_for(value);
        if self.has_it(&stand) == Some(true) {
            self.done.insert(key(value.span));
            self.put(value.span, Does::Reads, Sure::Unknown, |place| place.why = Some(ALL_OF_IT));
        }
    }

    fn expr(&mut self, expr: &'t Expr) {
        match &expr.kind {
            ExprKind::Function(_) => {
                self.homes.push(expr.span);
                return;
            }
            ExprKind::Field(object, name, span) => self.access(expr, object, name, (*span, Some(*span)), None),
            ExprKind::Index(object, name) => match self.reader.name(name) {
                Some((text, at)) => self.access(expr, object, &text, (name.span, at), None),
                None => self.picks(expr, object, name),
            },
            ExprKind::Call(call) => {
                self.call(expr, call);
                return;
            }
            ExprKind::Table(items) => {
                if self.reader.own_tables.iter().any(|own| std::ptr::eq(*own, expr)) {
                    self.own_values(items);
                }
                return;
            }
            ExprKind::Local(_) => {}
            ExprKind::Binary(op, first, second) => {
                if matches!(op, BinOp::Eq | BinOp::Ne) {
                    self.done.extend([key(first.span), key(second.span)]);
                } else if matches!(op, BinOp::And) {
                    self.asked(first, expr.span.end);
                }
                if !matches!(op, BinOp::And | BinOp::Or) {
                    self.data.extend([first, second].map(|one| key(one.ungrouped().span)));
                }
                return;
            }
            ExprKind::Unary(_, inner) => {
                self.done.insert(key(inner.span));
                self.only_asked(inner);
                return;
            }
            ExprKind::Group(inner) => {
                if self.done.contains(&key(expr.span)) {
                    self.done.insert(key(inner.span));
                }
                return;
            }
            _ => return,
        }
        if let ExprKind::Local(_) = expr.kind {
            let (stand, _) = self.reader.stands_for(expr);
            let is_called = matches!(self.roles.get(&key(expr.span)), Some(Role::Calls(_)));
            let is_whole =
                matches!((&stand, self.wanted), (Stand::Module(one), Wanted::Field(other, _)) if one == other);
            if self.is_it(&stand) || self.last == ANY && is_called && is_whole {
                let (does, given) = self.role(expr);
                if !matches!(does, Does::Writes | Does::Defines) {
                    self.put(expr.span, does, Sure::WorkedOut, |place| place.given = given);
                }
                return;
            }
        }
        self.leaks(expr);
    }

    /// Whether it goes to where nobody follows it.
    fn leaks(&mut self, expr: &'t Expr) {
        if self.found.is_loose || self.done.contains(&key(expr.span)) || self.roles.contains_key(&key(expr.span)) {
            return;
        }
        // What the script gives in the end is what others get with "require".
        let stats = &self.reader.ast.main.body.stats;
        if let Some(StatKind::Return(values)) = stats.last().map(|stat| &stat.kind) {
            if values.len() == 1 && std::ptr::eq(unwrapped(&values[0]), expr) {
                return;
            }
        }
        let (stand, _) = self.reader.stands_for(expr);
        self.found.is_loose = self.has_it(&stand).is_some();
    }

    /// The values in the own table: a module that is known to be handed on is still followed.
    fn own_values(&mut self, items: &'t [TableItem]) {
        for item in items {
            if let TableItem::Named(name, _, value) = item {
                if self.reader.links.holds.contains_key(&(self.reader.text.number, (&**name).into())) {
                    self.done.insert(key(value.span));
                }
            }
        }
    }

    fn role(&self, expr: &Expr) -> (Does, Option<Given>) {
        match self.roles.get(&key(expr.span)) {
            Some(Role::Writes) => (Does::Writes, None),
            Some(Role::Defines) => (Does::Defines, None),
            Some(Role::Calls(given)) => (Does::Calls, Some(*given)),
            None => (Does::Reads, None),
        }
    }

    /// A name is taken out of something.
    fn access(
        &mut self,
        expr: &'t Expr,
        object: &'t Expr,
        name: &str,
        (at, name_at): (Span, Option<Span>),
        called: Option<Given>,
    ) {
        self.done.insert(key(object.span));
        self.data.insert(key(object.ungrouped().span));
        let (does, given) = called.map_or_else(|| self.role(expr), |given| (Does::Calls, Some(given)));
        let from = self.reader.stands_for(object);
        if (name == self.last || self.last == ANY) && self.has_it(&from.0) == Some(true) {
            let is_object = matches!(from.0, Stand::Object(_));
            // What is put into one object isn't what all of them have.
            if is_object && does == Does::Writes {
                self.put(at, does, Sure::Possible, |place| {
                    place.why = Some("This gives one object something of its own with this name.");
                });
                return;
            }
            let sure = if name_at.is_some() { from.1 } else { from.1.max(Sure::WorkedOut) };
            let does = match (does, &from.0) {
                (Does::Writes, _) if self.is_first(expr) => Does::Defines,
                (does, _) => does,
            };
            self.put(at, does, sure, |place| {
                (place.name_at, place.given, place.is_built) = (name_at, given, name_at.is_none());
            });
            return;
        }
        let taken = match self.reader.held(object, name) {
            Some(value) => self.reader.stands_for(value),
            None => self.reader.take(from.clone(), &name.into(), name_at, false),
        };
        if self.is_it(&taken.0) {
            self.put(at, does, Sure::WorkedOut, |place| place.given = given);
            return;
        }
        if name != self.last && !self.is_one_of_all(name) {
            return;
        }
        let why = match from.0 {
            Stand::Unknown(cause) => cause.says(),
            // A table that is written down can have it from somewhere.
            Stand::Other if matches!(object.ungrouped().kind, ExprKind::Str(_) | ExprKind::Global(_)) => return,
            Stand::Other if self.reader.has_key(object, name) => return,
            Stand::Other => Cause::Inside.says(),
            Stand::OneOf(modules) => {
                let Wanted::Field(wanted, _) = self.wanted else { return };
                let is_one = modules.iter().any(|one| self.reader.links.real(*one) == *wanted);
                if is_one {
                    self.found.is_loose = true;
                }
                "Several modules have this name, and nothing says which one is meant."
            }
            // What others put into a module or an object can be anything.
            Stand::Inside(module, _) if !self.is_own(module) => Cause::Inside.says(),
            Stand::Inside(module, path) if self.is_filled(module, &path) => Cause::Inside.says(),
            _ => return,
        };
        self.put(at, does, Sure::Possible, |place| {
            (place.why, place.given, place.name_at) = (Some(why), given, name_at)
        });
    }

    /// Everything is asked about, and the module gives something with this name.
    fn is_one_of_all(&self, name: &str) -> bool {
        let Wanted::Field(module, _) = self.wanted else { return false };
        self.last == ANY && self.reader.links.gives.get(module).is_some_and(|names| names.contains(name))
    }

    /// Whether this is where a module gets the field, and not where it is changed later on.
    fn is_first(&self, expr: &Expr) -> bool {
        let is_own = matches!(self.wanted, Wanted::Field(module, _) if *module == self.reader.text.number);
        let is_it = |target: &Expr| std::ptr::eq(target, expr);
        let stats = &self.reader.ast.main.body.stats;
        is_own
            && stats.iter().any(|stat| match &stat.kind {
                StatKind::Assign { targets, .. } => targets.iter().any(is_it),
                _ => false,
            })
    }

    fn is_own(&self, module: usize) -> bool {
        matches!(self.wanted, Wanted::Field(wanted, _) if *wanted == module)
    }

    /// Whether a module doesn't say itself what is there.
    fn is_filled(&self, module: usize, path: &[Arc<str>]) -> bool {
        !self.reader.links.gives.get(&module).is_some_and(|names| names.contains(&*path[0]))
    }

    fn is_open(&self, stand: &Stand) -> bool {
        match stand {
            Stand::Unknown(_) | Stand::OneOf(_) => true,
            Stand::Inside(module, path) => self.is_filled(*module, path),
            _ => false,
        }
    }

    /// A name that isn't known is taken out of something.
    fn picks(&mut self, expr: &'t Expr, object: &'t Expr, name: &'t Expr) {
        self.done.insert(key(object.span));
        self.data.insert(key(object.ungrouped().span));
        let (stand, _) = self.reader.stands_for(object);
        if self.has_it(&stand) == Some(true) && !self.reader.is_no_name(name) {
            self.put(name.span, Does::Reads, Sure::Unknown, |place| place.why = Some(PICKED));
        } else if self.has_it(&stand) == Some(false) {
            self.found.is_loose = true;
        } else if self.is_open(&stand)
            && !self.reader.is_no_name(name)
            && !matches!(self.roles.get(&key(expr.span)), Some(Role::Writes | Role::Defines))
        {
            self.picks.push(key(expr.span));
        }
    }

    fn call(&mut self, expr: &'t Expr, call: &'t Call) {
        let given = Given {
            count: call.args.len(),
            is_open: call.args.last().is_some_and(Expr::is_multi),
            colon: call.method.is_some(),
        };
        if let Some((name, span)) = &call.method {
            self.access(expr, &call.func, name, (*span, Some(*span)), Some(given));
        } else {
            self.roles.insert(key(call.func.span), Role::Calls(given));
        }
        if is_named(&call.func, &["setmetatable"]) {
            // Whoever gets an object of the class can call what the class has.
            let class = call.args.get(1).and_then(|class| self.reader.class(class, 0));
            self.found.is_loose |= class.is_some_and(|class| self.has_it(&Stand::Module(class)).is_some());
        }
        if is_named(&call.func, &["pcall", "xpcall"]) {
            self.quiet = self.quiet.max(call.args.iter().map(|arg| arg.span.end).max().unwrap_or(0));
        } else if is_named(&call.func, &LOOKERS) {
            if !is_named(&call.func, &["assert"]) {
                self.data.extend(call.args.iter().map(|arg| key(arg.ungrouped().span)));
            }
            self.done.extend(call.args.iter().map(|arg| key(arg.span)));
        } else if is_named(&call.func, &["pairs", "ipairs", "next"]) {
            if let Some(first) = call.args.first().filter(|first| !self.done.contains(&key(first.span))) {
                self.goes_through(first);
            }
        } else if is_named(&call.func, &["setmetatable"]) {
            // What it is now is followed. But the objects of a class go everywhere.
            if let Some(first) = call.args.first() {
                self.done.insert(key(first.span));
            }
        } else if let ExprKind::Field(library, name, _) = &call.func.kind {
            if &**name == "freeze" && is_named(library, &["table"]) {
                self.done.extend(call.args.iter().map(|arg| key(arg.span)));
            }
        } else if is_named(&call.func, &["rawget", "rawset"]) {
            if let [object, name, ..] = &call.args[..] {
                match self.reader.name(name) {
                    Some((text, at)) => {
                        let from = self.reader.stands_for(object);
                        if *text == *self.last && self.has_it(&from.0) == Some(true) {
                            let does = if is_named(&call.func, &["rawset"]) { Does::Writes } else { Does::Reads };
                            self.done.insert(key(object.span));
                            self.put(name.span, does, from.1, |one| {
                                (one.name_at, one.is_built) = (at, at.is_none());
                            });
                        }
                    }
                    None => {
                        if is_named(&call.func, &["rawset"]) {
                            self.roles.insert(key(expr.span), Role::Writes);
                        }
                        self.picks(expr, object, name);
                    }
                }
            }
        }
        self.leaks(expr);
    }

    /// `typeof(Shop.buy)` in a type isn't in the tree, but the variable knows that it is used there.
    fn types(&mut self) {
        let source = &self.reader.text.source;
        for (id, local) in self.reader.ast.locals.iter().enumerate() {
            for place in local.reads.iter().filter(|place| place.in_type) {
                let (stand, _) = self.reader.variable(id, 0);
                if self.has_it(&stand) != Some(true) {
                    continue;
                }
                let rest = &source[place.span.end as usize..];
                let after = rest.trim_start();
                let Some(name) = after.strip_prefix('.').map(str::trim_start) else { continue };
                let Some(rest) = name.strip_prefix(self.last) else { continue };
                if rest.starts_with(|next: char| next.is_ascii_alphanumeric() || next == '_') {
                    continue;
                }
                let start = (source.len() - name.len()) as u32;
                let at = Span { start, end: start + self.last.len() as u32 };
                self.put(at, Does::Reads, Sure::Exact, |place| (place.name_at, place.is_careful) = (Some(at), true));
            }
        }
    }
}

fn is_tag_service(stand: &Stand) -> bool {
    matches!(stand, Stand::Way(way) if way.base == Base::Game
        && matches!(&way.steps[..], [only] if &*only.name == "CollectionService"))
}

/// Whether a block ends with going away.
fn leaves(block: &Block) -> bool {
    match block.stats.last().map(|stat| &stat.kind) {
        Some(StatKind::Return(_) | StatKind::Break | StatKind::Continue) => true,
        Some(StatKind::Call(call)) => matches!(&call.kind, ExprKind::Call(call) if is_named(&call.func, &["error"])),
        _ => false,
    }
}

fn is_named(expr: &Expr, names: &[&str]) -> bool {
    matches!(&expr.ungrouped().kind, ExprKind::Global(name) if names.contains(&&**name))
}

/// What stands at a place, for somebody who asks about it.
#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    Variable,
    Field(usize, Vec<Arc<str>>),
    Shared(Arc<str>),
    /// The names on the way, as far as the script itself says.
    Way(Way),
    Attribute(Arc<str>),
    Tag(Arc<str>),
}

impl Reader<'_> {
    pub fn found_at(&self, at: u32) -> Option<Found> {
        let is_here = |span: Span| (span.start..=span.end).contains(&at);
        let marks = self.things().marks;
        if let Some(mark) = marks.into_iter().find(|mark| is_here(mark.place.at)) {
            let name = mark.name?;
            return Some(if mark.is_tag { Found::Tag(name) } else { Found::Attribute(name) });
        }
        let mut found = None;
        let mut see = |stand: Stand| {
            let one = match stand {
                Stand::Inside(module, path) => Found::Field(module, path),
                Stand::Shared(path) if path.len() == 1 => Found::Shared(path[0].clone()),
                Stand::Way(way) => Found::Way(way),
                _ => return,
            };
            found = Some(one);
        };
        for table in &self.own_tables {
            self.each_field(table, &mut Vec::new(), &mut |path, (span, _), _| {
                if is_here(span) {
                    see(Stand::Inside(self.text.number, path.to_vec()));
                }
            });
        }
        self.ast.main.body.each_expr(&mut |expr| match &expr.kind {
            ExprKind::Field(_, _, span) if is_here(*span) => see(self.stands_for(expr).0),
            ExprKind::Index(_, name) if is_here(name.span) && !matches!(name.kind, ExprKind::Local(_)) => {
                see(self.stands_for(expr).0);
            }
            ExprKind::Call(call) => match (&call.method, call.args.first()) {
                (Some((name, span)), _) if is_here(*span) => {
                    let object = self.stands_for(&call.func);
                    if !matches!(object.0, Stand::Way(_)) {
                        see(self.take(object, &(&**name).into(), Some(*span), false).0);
                    }
                }
                (Some(_), Some(first)) if is_here(first.span) && matches!(first.kind, ExprKind::Str(_)) => {
                    see(self.stands_for(expr).0);
                }
                _ => {}
            },
            _ => {}
        });
        // Several names can touch each other, as in "Shop.buy". A variable is only asked about if nothing else is there.
        found.or_else(|| local::uses(self.text.number, &self.text.source, at).map(|_| Found::Variable))
    }
}

// Things in the game ------------------------------------------------------------------------------

/// A place that goes to a thing in the game.
#[derive(Clone, Debug, PartialEq)]
pub struct Going {
    pub way: Way,
    /// Something in there that isn't known, or all of it.
    pub open: Option<Open>,
    pub at: Span,
    pub line: u32,
    pub does: Does,
    pub given: Option<Given>,
    pub is_careful: bool,
    /// It only gets into a variable, which is followed, or something else gets a place in there.
    pub is_kept: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Open {
    /// A name that is only known while the game runs.
    Picked,
    /// `GetChildren`
    Children,
    /// `GetDescendants`, or a search further down.
    All,
}

/// A place that has to do with an attribute or a tag.
#[derive(Clone, Debug, PartialEq)]
pub struct Marked {
    pub is_tag: bool,
    /// Nothing if it isn't known, or if it is about all of them.
    pub name: Option<Arc<str>>,
    pub of: Option<Way>,
    pub is_of_known: bool,
    pub place: Use,
}

/// A "require" that can load different modules.
#[derive(Clone, Debug, PartialEq)]
pub struct Loose {
    /// All of them are in here: `require(folder:WaitForChild(name))`. Without [`Open`] it is this very thing. Without
    /// both it can be any module.
    pub within: Option<(Way, Option<Open>)>,
    pub place: Use,
}

/// What a script does with things in the game.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Things {
    pub ways: Vec<Going>,
    /// `thing.Name == "Door"`, and `thing.Name = "Door"`.
    pub names: Vec<(Arc<str>, Use)>,
    pub marks: Vec<Marked>,
    pub loads: Vec<Loose>,
    /// How often a name that isn't known is taken out of something that isn't known either.
    pub picks: usize,
}

struct Walk<'r, 't> {
    reader: &'r Reader<'t>,
    found: Things,
    /// Variables of loops, with what gives their values: `folder:GetChildren()`.
    each: HashMap<LocalId, &'t Expr>,
    /// See [`Going::is_kept`].
    kept: HashSet<(u32, u32)>,
    done: HashSet<(u32, u32)>,
    roles: HashMap<(u32, u32), Role>,
    quiet: u32,
}

impl Reader<'_> {
    pub fn things(&self) -> Things {
        let walk = RefCell::new(Walk {
            reader: self,
            found: Things::default(),
            each: HashMap::new(),
            kept: HashSet::new(),
            done: HashSet::new(),
            roles: HashMap::new(),
            quiet: 0,
        });
        self.ast.main.body.walk(&mut |stat| walk.borrow_mut().stat(stat), &mut |expr| walk.borrow_mut().expr(expr));
        let mut found = walk.into_inner().found;
        self.text_requires(&mut found);
        found
    }

    /// `require("./Shop")` goes to a thing with a text.
    fn text_requires(&self, found: &mut Things) {
        for need in &self.text.needs {
            for at in &need.at {
                let is_told = found.ways.iter().any(|going| going.does == Does::Loads && going.at.start == *at);
                if is_told {
                    continue;
                }
                let step = |name: &Arc<str>| Step { name: name.clone(), at: None, is_child: &**name != "Parent" };
                let steps = need.steps.iter().map(step);
                let mut steps: Vec<Step> = steps.collect();
                self.find_names(*at, &mut steps);
                let sure = if need.base == Base::Unknown { Sure::Possible } else { Sure::Exact };
                let way = Way { base: need.base, steps, before: 0, sure };
                let at = Span { start: *at, end: *at + "require".len() as u32 };
                let line = self.lines.line(at.start);
                let (does, open) = (Does::Loads, None);
                found.ways.push(Going { way, open, at, line, does, given: None, is_careful: false, is_kept: false });
            }
        }
    }

    /// Where the parts of a text such as "./Shop/Items" stand.
    fn find_names(&self, at: u32, steps: &mut [Step]) {
        let mut text = None;
        self.ast.main.body.each_expr(&mut |expr| {
            if let ExprKind::Call(call) = &expr.kind {
                if call.func.span.start == at {
                    text = call.args.first().and_then(|first| literal(first, &self.text.source));
                }
            }
        });
        let Some((text, Some(span))) = text else { return };
        let mut parts = Vec::new();
        let mut start = span.start;
        for part in text.split('/') {
            let end = start + part.len() as u32;
            parts.push((part, Span { start, end }));
            start = end + 1;
        }
        let mut left = parts.into_iter().rev();
        for step in steps.iter_mut().rev() {
            if &*step.name == "Parent" {
                break;
            }
            match left.next() {
                Some((part, span)) if part == &*step.name => step.at = Some(span),
                _ => break,
            }
        }
    }
}

impl<'t> Walk<'_, 't> {
    fn stat(&mut self, stat: &'t Stat) {
        match &stat.kind {
            StatKind::Assign { targets, values } => {
                for (at, target) in targets.iter().enumerate() {
                    self.roles.insert(key(target.span), Role::Writes);
                    // thing.Name = "Door"
                    if let (ExprKind::Field(object, name, _), Some(value)) = (&target.kind, values.get(at)) {
                        if &**name == "Parent" {
                            self.kept.insert(key(value.ungrouped().span));
                        }
                        if &**name == "Name" {
                            self.named(object, value, Does::Writes);
                        }
                    }
                }
            }
            StatKind::Compound { target, .. } => _ = self.roles.insert(key(target.span), Role::Writes),
            StatKind::Function { target, .. } => _ = self.roles.insert(key(target.span), Role::Defines),
            StatKind::Local { values, .. } => self.kept.extend(values.iter().map(|value| key(value.ungrouped().span))),
            StatKind::GenericFor { vars, values, .. } => {
                let [value] = &values[..] else { return };
                let all = match &value.ungrouped().kind {
                    ExprKind::Call(call) if is_named(&call.func, &["pairs", "ipairs"]) => call.args.first(),
                    _ => Some(value),
                };
                self.each.extend(vars.get(1).copied().zip(all));
            }
            _ => {}
        }
    }

    /// The name of a thing is compared with a text, or is set to one.
    fn named(&mut self, _object: &'t Expr, value: &'t Expr, does: Does) {
        let Some((name, at)) = self.reader.name(value) else { return };
        let why = if does == Does::Writes {
            "A thing gets this name while the game runs."
        } else {
            "The name of a thing is compared with this one."
        };
        let place = self.reader.place(value.span, does, Sure::Possible);
        self.found.names.push((name, Use { why: Some(why), name_at: at, ..place }));
    }

    fn go(&mut self, way: Way, open: Option<Open>, at: Span, (does, given): (Does, Option<Given>)) {
        let line = self.reader.lines.line(at.start);
        let is_careful = at.start < self.quiet;
        self.found.ways.push(Going { way, open, at, line, does, given, is_careful, is_kept: false });
    }

    fn role(&self, expr: &Expr) -> (Does, Option<Given>) {
        match self.roles.get(&key(expr.span)) {
            Some(Role::Writes | Role::Defines) => (Does::Writes, None),
            Some(Role::Calls(given)) => (Does::Calls, Some(*given)),
            None => (Does::Reads, None),
        }
    }

    fn expr(&mut self, expr: &'t Expr) {
        match &expr.kind {
            ExprKind::Field(object, ..) => {
                self.done.insert(key(object.span));
                self.end(expr);
            }
            ExprKind::Index(object, name) => {
                self.done.insert(key(object.span));
                if self.reader.name(name).is_some() {
                    self.end(expr);
                } else if !self.reader.is_no_name(name) {
                    match self.reader.stands_for(object).0 {
                        Stand::Way(way) if way.base != Base::Unknown => {
                            self.go(way, Some(Open::Picked), name.span, self.role(expr));
                        }
                        Stand::Way(_) | Stand::Unknown(_) => self.found.picks += 1,
                        _ => {}
                    }
                }
            }
            ExprKind::Local(_) => {
                if let Stand::Way(way) = self.reader.stands_for(expr).0 {
                    if !way.steps.is_empty() {
                        self.end(expr);
                    }
                }
            }
            ExprKind::Global(name) if matches!(&**name, "workspace" | "script") => self.end(expr),
            ExprKind::Global(name) if &**name == "require" && !self.done.contains(&key(expr.span)) => {
                self.loads_later(expr.span, None);
            }
            ExprKind::Call(call) => self.call(expr, call),
            ExprKind::Group(inner) => {
                if self.done.contains(&key(expr.span)) {
                    self.done.insert(key(inner.span));
                }
            }
            ExprKind::Binary(BinOp::Eq | BinOp::Ne, first, second) => {
                for (one, other) in [(first, second), (second, first)] {
                    if let ExprKind::Field(object, name, _) = &one.ungrouped().kind {
                        if &**name == "Name" {
                            self.named(object, other, Does::Reads);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// A way that ends here, if it isn't a part of a longer one.
    fn end(&mut self, expr: &'t Expr) {
        if self.done.contains(&key(expr.span)) {
            return;
        }
        let at = match &expr.kind {
            ExprKind::Field(_, _, span) => *span,
            ExprKind::Index(_, name) => name.span,
            _ => expr.span,
        };
        match self.reader.stands_for(expr).0 {
            Stand::Way(way) => {
                self.go(way, None, at, self.role(expr));
                if let Some(going) = self.found.ways.last_mut() {
                    going.is_kept = self.kept.contains(&key(expr.span));
                }
            }
            // "door.Handle", and nobody knows what door is.
            Stand::Unknown(cause) if cause != Cause::Load => {
                let way = Way { base: Base::Unknown, steps: self.names_after(expr), before: 0, sure: Sure::Possible };
                if !way.steps.is_empty() {
                    self.go(way, None, at, self.role(expr));
                }
            }
            _ => {}
        }
    }

    /// The names behind something that nobody knows.
    fn names_after(&self, expr: &'t Expr) -> Vec<Step> {
        let (mut now, mut steps) = (expr.ungrouped(), Vec::new());
        while let Stand::Unknown(_) = self.reader.stands_for(now).0 {
            let (object, name, at) = match &now.kind {
                ExprKind::Field(object, name, span) => (object, (&**name).into(), Some(*span)),
                ExprKind::Index(object, name) => match self.reader.name(name) {
                    Some((name, at)) => (object, name, at),
                    None => break,
                },
                _ => break,
            };
            steps.push(Step { name, at, is_child: false });
            now = object.ungrouped();
        }
        steps.reverse();
        steps
    }

    fn call(&mut self, expr: &'t Expr, call: &'t Call) {
        let given = Given {
            count: call.args.len(),
            is_open: call.args.last().is_some_and(Expr::is_multi),
            colon: call.method.is_some(),
        };
        if is_named(&call.func, &["pcall", "xpcall"]) {
            self.quiet = self.quiet.max(call.args.iter().map(|arg| arg.span.end).max().unwrap_or(0));
        }
        let Some((method, method_at)) = &call.method else {
            self.roles.insert(key(call.func.span), Role::Calls(given));
            if is_named(&call.func, &["require"]) {
                self.done.insert(key(call.func.ungrouped().span));
                self.loads(call);
            }
            for (at, arg) in call.args.iter().enumerate() {
                if is_named(arg, &["require"]) {
                    self.done.insert(key(arg.ungrouped().span));
                    let given = if is_named(&call.func, &["pcall"]) && at == 0 { call.args.get(1) } else { None };
                    self.loads_later(arg.span, given);
                }
            }
            return;
        };
        let object = self.reader.stands_for(&call.func).0;
        let is_mark = self.mark(call, method, &object);
        if is_mark && is_tag_service(&object) {
            return;
        }
        let first = call.args.first();
        let is_known = first.is_some_and(|first| self.reader.name(first).is_some());
        let looks = matches!(&**method, "WaitForChild" | "FindFirstChild" | "GetService" | "FindService");
        if looks && is_known {
            let is_deep = &**method == "FindFirstChild" && call.args.len() > 1;
            if !is_deep || matches!(call.args[1].kind, ExprKind::Bool(false)) {
                self.done.insert(key(call.func.span));
                self.end(expr);
                return;
            }
        }
        let open = match &**method {
            "WaitForChild" | "FindFirstChild" if is_known => Some(Open::All),
            "WaitForChild" | "FindFirstChild" => Some(Open::Picked),
            "GetChildren" | "FindFirstChildOfClass" | "FindFirstChildWhichIsA" => Some(Open::Children),
            "GetDescendants" | "QueryDescendants" => Some(Open::All),
            _ => None,
        };
        match object {
            Stand::Way(way) if way.base != Base::Unknown || open.is_none() => {
                self.done.insert(key(call.func.span));
                if open.is_some() {
                    self.go(way, open, *method_at, (Does::Reads, None));
                } else {
                    let mut way = way;
                    way.steps.push(Step { name: (&**method).into(), at: None, is_child: false });
                    let is_event = matches!(&**method, "Connect" | "Once" | "ConnectParallel" | "Wait");
                    let does = if is_event { Does::Listens } else { Does::Calls };
                    self.go(way, None, *method_at, (does, Some(given)));
                }
            }
            Stand::Way(_) | Stand::Unknown(_) if open == Some(Open::Picked) => self.found.picks += 1,
            _ => {}
        }
    }

    /// The thing around what `require` gets here, if that is known.
    fn within(&self, asked: &'t Expr) -> Option<(Way, Option<Open>)> {
        if let Stand::Way(way) = self.reader.stands_for(asked).0 {
            return (way.base != Base::Unknown).then_some((way, None));
        }
        let asked = unwrapped(asked);
        let (object, open) = match &asked.kind {
            ExprKind::Index(object, _) => (&**object, Open::Picked),
            ExprKind::Call(call) => match &call.method.as_ref()?.0[..] {
                "WaitForChild" => (&call.func, Open::Picked),
                "FindFirstChild" if call.args.len() == 1 => (&call.func, Open::Picked),
                _ => return None,
            },
            ExprKind::Local(id) if self.reader.ast.locals[*id].writes.is_empty() => {
                let Some(all) = self.each.get(id) else {
                    let Values::One(value) = self.reader.values[*id] else { return None };
                    return self.within(value);
                };
                let ExprKind::Call(call) = &unwrapped(all).kind else { return None };
                match &call.method.as_ref()?.0[..] {
                    "GetChildren" => (&call.func, Open::Children),
                    "GetDescendants" => (&call.func, Open::All),
                    _ => return None,
                }
            }
            _ => return None,
        };
        match self.reader.stands_for(object).0 {
            Stand::Way(way) if way.base != Base::Unknown => Some((way, Some(open))),
            _ => None,
        }
    }

    /// `pcall(require, module)`, or "require" goes to somebody else.
    fn loads_later(&mut self, at: Span, given: Option<&'t Expr>) {
        let within = given.and_then(|given| self.within(given));
        let place = self.reader.place(at, Does::Loads, Sure::Unknown);
        self.found.loads.push(Loose { within, place: Use { why: Some(Cause::Load.says()), ..place } });
    }

    /// `require(script.Parent.Shop)`
    fn loads(&mut self, call: &'t Call) {
        let Some(first) = call.args.first() else { return };
        let start = call.func.span.start;
        let is_known = self.reader.text.loads.iter().any(|(at, _)| *at == start);
        let is_number = matches!(first.ungrouped().kind, ExprKind::Number(_));
        if !is_known && !is_number && !matches!(ways::written(first), Some(text) if ways::is_foreign(&text)) {
            let at = Span { start, end: first.span.end };
            let place = self.reader.place(at, Does::Loads, Sure::Unknown);
            let place = Use { why: Some(Cause::Load.says()), ..place };
            self.found.loads.push(Loose { within: self.within(first), place });
        }
        if let Stand::Way(way) = self.reader.stands_for(first).0 {
            let end = first.span.end;
            self.done.insert(key(first.span));
            let mut inner = first;
            while let ExprKind::Group(next) = &inner.kind {
                self.done.insert(key(next.span));
                inner = next;
            }
            self.go(way, None, Span { start, end }, (Does::Loads, None));
        }
    }

    /// Attributes and tags. Says whether it is one of these.
    fn mark(&mut self, call: &'t Call, method: &str, object: &Stand) -> bool {
        let from_service = is_tag_service(object);
        // Which argument has the name, and what is done.
        let (is_tag, argument, does) = match method {
            "GetAttribute" => (false, Some(0), Does::Reads),
            "SetAttribute" => (false, Some(0), Does::Writes),
            "GetAttributeChangedSignal" => (false, Some(0), Does::Listens),
            "GetAttributes" => (false, None, Does::Reads),
            "HasTag" => (true, Some(usize::from(from_service)), Does::Reads),
            "AddTag" | "RemoveTag" => (true, Some(usize::from(from_service)), Does::Writes),
            "GetTagged" => (true, Some(0), Does::Reads),
            "GetInstanceAddedSignal" | "GetInstanceRemovedSignal" => (true, Some(0), Does::Listens),
            "GetTags" => (true, None, Does::Reads),
            _ => return false,
        };
        self.done.insert(key(call.func.span));
        let value = argument.and_then(|at| call.args.get(at));
        let name = value.and_then(|value| self.reader.name(value));
        let of = if from_service {
            let first = call.args.first().filter(|_| argument == Some(1));
            first.map(|first| self.reader.stands_for(first).0)
        } else {
            Some(object.clone())
        };
        let of = match of {
            Some(Stand::Way(way)) if way.base != Base::Unknown => Some(way),
            _ => None,
        };
        let at = value.map_or_else(|| call.method.as_ref().map_or(call.func.span, |(_, at)| *at), |value| value.span);
        let sure = match &name {
            Some((_, Some(_))) => Sure::Exact,
            Some((_, None)) => Sure::WorkedOut,
            None => Sure::Unknown,
        };
        let mut place = self.reader.place(at, does, sure);
        place.name_at = name.as_ref().and_then(|(_, at)| *at);
        place.is_built = name.is_some() && place.name_at.is_none();
        if name.is_none() {
            place.why = Some(if value.is_some() { PICKED } else { ALL_OF_IT });
        }
        let is_of_known = of.is_some();
        self.found.marks.push(Marked { is_tag, name: name.map(|(name, _)| name), of, is_of_known, place });
        true
    }
}

/// Reads a script. Nothing if Luau can't read it.
pub fn read<T>(text: &Text, links: &Links, work: impl FnOnce(&Reader) -> T) -> Option<T> {
    let parsed = parser::parse(text.source.as_bytes());
    parsed.errors.is_empty().then(|| work(&Reader::new(text, &parsed, links)))
}
