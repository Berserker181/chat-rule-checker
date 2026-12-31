//! What a function needs its arguments to be, going by what it certainly does with them.
//!
//! `local function show(text) label.Text = text:upper() end` fails with every call that gives it no text. The mistake is
//! at the call then, so that is where it is told. Only what every run of the function comes to counts: this follows the
//! statements from the top, and ends at the first one that can leave the function or that asks whether an argument is
//! right.

use crate::quick::{Map as HashMap, Set as HashSet};
use std::rc::Rc;

use crate::ast::*;
use crate::diag::Span;
use crate::environment::{self, is_opener};
use crate::flow::Flow;
use crate::possible::{Kinds, Value, What, ANY, FALSE, FUNCTION, NILS, NUMBER, OTHER, TABLE, TEXT, TRUE};

const TEXTS: Kinds = TEXT | NUMBER;
/// Texts such as "5" count as numbers for these.
const NUMBERS: Kinds = NUMBER | TEXT;
const CALLED: Kinds = FUNCTION | OTHER;
/// Has fields that can be read.
const FIELDS: Kinds = TABLE | OTHER | TEXT;
/// A metatable decides what happens to the others.
const COUNTED: Kinds = NUMBER | TEXT | TABLE | OTHER;
/// Functions that call each other further than this aren't followed.
const DEEP: usize = 3;

/// The first argument has to be a table.
pub(crate) const TAKES_TABLE: [&str; 15] = [
    "table.insert",
    "table.remove",
    "table.sort",
    "table.clear",
    "table.freeze",
    "table.clone",
    "table.concat",
    "table.find",
    "table.move",
    "ipairs",
    "pairs",
    "next",
    "rawget",
    "rawset",
    "setmetatable",
];

/// What the arguments of built-in functions can be, one letter for each: `n` is a number, `s` a text, `f` a function or
/// a thread, `b` a buffer, `o` a number that can be left out, `l` the level of an error,
/// `t` a thread, `m` a metatable, `i` a module, and `?` anything.
const TAKES: &[(&str, &str)] = &[
    ("error", "?l"),
    ("math.abs", "n"),
    ("math.ceil", "n"),
    ("math.clamp", "nnn"),
    ("math.cos", "n"),
    ("math.deg", "n"),
    ("math.floor", "n"),
    ("math.max", "nn"),
    ("math.min", "nn"),
    ("math.pow", "nn"),
    ("math.rad", "n"),
    ("math.random", "nn"),
    ("math.round", "n"),
    ("math.sin", "n"),
    ("math.sqrt", "n"),
    ("math.tan", "n"),
    ("string.byte", "so"),
    ("string.find", "ss"),
    ("string.gmatch", "ss"),
    ("string.gsub", "ss"),
    ("string.len", "s"),
    ("string.lower", "s"),
    ("string.match", "ss"),
    ("string.rep", "sn"),
    ("string.reverse", "s"),
    ("string.split", "s"),
    ("string.sub", "sno"),
    ("string.upper", "s"),
    ("table.create", "n"),
    ("task.delay", "of"),
    ("task.wait", "o"),
    ("task.cancel", "t"),
    ("coroutine.close", "t"),
    ("coroutine.resume", "t"),
    ("coroutine.status", "t"),
    ("setmetatable", "?m"),
    ("require", "i"),
    ("buffer.create", "n"),
    ("buffer.fromstring", "s"),
    ("buffer.len", "b"),
    ("buffer.tostring", "b"),
    ("buffer.fill", "bnn"),
    ("buffer.copy", "bnb"),
    ("buffer.readstring", "bnn"),
    ("buffer.writestring", "bns"),
    ("Vector3.new", "ooo"),
    ("Vector2.new", "oo"),
    ("UDim.new", "oo"),
    ("UDim2.fromScale", "oo"),
    ("UDim2.fromOffset", "oo"),
    ("Color3.new", "ooo"),
    ("Color3.fromRGB", "ooo"),
    ("CFrame.Angles", "ooo"),
];

/// The letter for what a built-in function takes at this place, as in `TAKES`.
fn letter(path: &str, at: usize) -> Option<u8> {
    let letters = match TAKES.iter().find(|(name, _)| *name == path) {
        Some((_, letters)) => *letters,
        None => match path.strip_prefix("buffer.")? {
            name if name.starts_with("read") => "bn",
            name if name.starts_with("write") => "bnn",
            _ => return None,
        },
    };
    letters.as_bytes().get(at).copied()
}

/// What a built-in function takes at this place.
pub(crate) fn taken(path: &str, at: usize) -> Kinds {
    if path == "UDim2.new" && at < 4 {
        // Two UDims do too.
        return NUMBERS | NILS | OTHER;
    }
    if at == 0 && TAKES_TABLE.contains(&path) {
        return TABLE;
    }
    match letter(path, at) {
        Some(b'n') => NUMBERS,
        Some(b's') => TEXTS,
        Some(b'f') => CALLED,
        Some(b'b' | b't') => OTHER,
        Some(b'm') => TABLE | NILS,
        Some(b'i') => OTHER | TEXT | NUMBER,
        Some(b'o') => NUMBERS | NILS,
        // A text is what somebody wants to join to the message.
        Some(b'l') => NUMBER | NILS,
        _ => ANY,
    }
}

/// Whether it has to be a number, and a text only does if it is one of a number. For Roblox's own types, nobody promises
/// what happens to texts.
pub(crate) fn counts(path: &str, at: usize) -> bool {
    path.starts_with(|first: char| first.is_ascii_lowercase()) && matches!(letter(path, at), Some(b'n' | b'o'))
}

/// What a built-in function takes at this place, in words.
pub(crate) fn wanted_by(path: &str, at: usize) -> &'static str {
    match letter(path, at) {
        Some(b't') => "a thread",
        Some(b'i') => "a module",
        _ => wanted(taken(path, at)),
    }
}

/// What fits, in words.
pub(crate) fn wanted(kinds: Kinds) -> &'static str {
    match kinds & !NILS {
        COUNTED => "a value that isn't nil",
        FIELDS => "something with members",
        some if some == TABLE | OTHER => "a table or an object",
        some if some == OTHER | TEXT | NUMBER => "a module",
        some if some & NUMBER != 0 => "a number",
        TABLE => "a table",
        FUNCTION | CALLED => "a function",
        OTHER => "a buffer",
        _ => "another value",
    }
}

pub(crate) fn described(kinds: Kinds) -> &'static str {
    match kinds {
        _ if kinds & !NILS == 0 => "nil",
        NUMBER => "a number",
        TEXT => "text",
        TABLE => "a table",
        FUNCTION => "a function",
        OTHER => "an object",
        _ if kinds & !(TRUE | FALSE) == 0 => "true or false",
        _ if kinds & !(TRUE | FALSE | NILS) == 0 => "nil, true or false",
        _ if kinds & !(NUMBER | TEXT) == 0 => "a number or text",
        _ if kinds & NILS != 0 => "nil or something else that doesn't fit",
        _ => "something that doesn't fit",
    }
}

/// What one parameter has to be, and the place that says so.
#[derive(Clone)]
pub(crate) struct Need {
    pub kinds: Kinds,
    pub at: Span,
    /// The first member that it has to have, if the function certainly asks for one: "queue" in "self.queue[1]".
    pub member: Option<Rc<str>>,
    /// How the function calls it, if it certainly does.
    pub called: Option<Rc<Called>>,
}

/// What a function gives to one that it got: "use(item, 1)".
pub(crate) struct Called {
    pub gets: Vec<Kinds>,
    /// Whether more can come after that.
    pub is_open: bool,
}

type Needs = Rc<[Option<Need>]>;

/// What has to be known about the script around a function.
pub(crate) trait Around<'a> {
    fn ast(&self) -> &'a Ast;
    fn flow(&self) -> &Flow;
    /// The function of this script that a call certainly leads to, and how many of its parameters the call fills before
    /// the ones in its brackets.
    fn callee(&self, call: &Call) -> Option<(&'a Function, usize)>;
    /// The name of a built-in function, if nobody replaces it.
    fn builtin(&self, func: &Expr) -> Option<String>;
    fn is_signal(&self, _: &Expr) -> bool {
        false
    }
    /// All kinds that a value can have.
    fn kinds(&self, _: &Expr) -> Kinds {
        ANY
    }
}

/// What the function of another module needs, by its parameters.
pub(crate) fn of_module(value: &Value) -> &[Kinds] {
    match &value.what {
        What::Gives(gives) if value.is(FUNCTION) => &gives.results.needs,
        What::Foreign(foreign) if value.is(FUNCTION) => {
            foreign.snippet.gives.as_ref().map_or(&[], |gives| &gives.needs)
        }
        _ => &[],
    }
}

pub(crate) struct Look<'l, 'a, A: Around<'a>> {
    script: &'l A,
    done: HashMap<FunctionId, Needs>,
    /// The functions that are looked at now.
    around: Vec<&'a Function>,
}

impl<'l, 'a, A: Around<'a>> Look<'l, 'a, A> {
    pub fn new(script: &'l A) -> Self {
        Self { script, done: HashMap::default(), around: Vec::new() }
    }

    pub fn of(&mut self, func: &'a Function) -> Needs {
        if let Some(known) = self.done.get(&func.id) {
            return known.clone();
        }
        if self.around.len() >= DEEP || self.around.iter().any(|one| one.id == func.id) {
            return Rc::new([]);
        }
        self.around.push(func);
        let mut needs: Vec<Option<Need>> = vec![None; func.params.len()];
        for stat in &func.body.stats {
            if !self.stat(stat, func, &mut needs) {
                break;
            }
        }
        self.around.pop();
        let needs: Needs = needs.into();
        if self.around.is_empty() {
            self.done.insert(func.id, needs.clone());
        }
        needs
    }

    /// Tells whether every run comes to the next statement.
    fn stat(&mut self, stat: &'a Stat, func: &'a Function, needs: &mut [Option<Need>]) -> bool {
        match &stat.kind {
            StatKind::While { .. } | StatKind::Repeat { .. } | StatKind::Break | StatKind::Continue => return false,
            _ => {}
        }
        let mut goes_on = !matches!(stat.kind, StatKind::Return(_));
        // Of "if a then elseif b", only the first question is always asked.
        let mut is_first = true;
        let is_choice = matches!(stat.kind, StatKind::If { .. });
        stat.parts(&mut |part| match part {
            Part::Expr(expr) if is_first || !is_choice => {
                is_first = false;
                goes_on &= self.expr(expr, func, needs);
            }
            Part::Target(expr) => {
                if let ExprKind::Field(object, ..) | ExprKind::Index(object, _) = &expr.kind {
                    self.note(object, TABLE | OTHER, func, needs);
                    self.note_member(object, expr, func, needs);
                    goes_on &= self.expr(object, func, needs);
                }
            }
            Part::Block(block) => {
                let (mut returns, mut guards) = (false, false);
                block.walk(&mut |stat| returns |= matches!(stat.kind, StatKind::Return(_)), &mut |expr| {
                    guards |= is_guard(expr)
                });
                goes_on &= !returns && !guards;
            }
            _ => {}
        });
        if let StatKind::Compound { target, value, op } = &stat.kind {
            let _ = op;
            self.note(target, COUNTED, func, needs);
            self.note(value, COUNTED, func, needs);
        }
        goes_on
    }

    /// Goes through what is certainly worked out. Tells whether a run goes on after that.
    fn expr(&mut self, expr: &'a Expr, func: &'a Function, needs: &mut [Option<Need>]) -> bool {
        if is_guard(expr) {
            return false;
        }
        match &expr.kind {
            ExprKind::Field(object, ..) | ExprKind::Index(object, _) => {
                self.note(object, FIELDS, func, needs);
                self.note_member(object, expr, func, needs);
            }
            ExprKind::Unary(UnOp::Neg, inner) => self.note(inner, COUNTED, func, needs),
            ExprKind::Unary(UnOp::Len, inner) => self.note(inner, FIELDS, func, needs),
            ExprKind::Binary(op, a, b) if !matches!(op, BinOp::And | BinOp::Or | BinOp::Eq | BinOp::Ne) => {
                self.note(a, COUNTED, func, needs);
                self.note(b, COUNTED, func, needs);
            }
            ExprKind::Call(call) => self.call(call, func, needs),
            _ => {}
        }
        let mut goes_on = true;
        expr.parts(&mut |part| {
            if let Part::Expr(inner) = part {
                goes_on = goes_on && self.expr(inner, func, needs);
            }
        });
        goes_on
    }

    fn call(&mut self, call: &'a Call, func: &'a Function, needs: &mut [Option<Need>]) {
        if let Some((method, _)) = &call.method {
            self.note(&call.func, if is_of_text(method) { FIELDS } else { TABLE | OTHER }, func, needs);
            let is_signal =
                matches!(&**method, "Connect" | "Once" | "ConnectParallel") && self.script.is_signal(&call.func);
            if let (true, Some(callback)) = (is_signal, call.args.first()) {
                self.note(callback, FUNCTION, func, needs);
            }
        } else {
            self.note(&call.func, FUNCTION | TABLE | OTHER, func, needs);
            self.note_call(call, func, needs);
        }
        if let Some(path) = self.script.builtin(&call.func).filter(|_| call.method.is_none()) {
            for (at, arg) in call.args.iter().enumerate() {
                self.note(arg, taken(&path, at), func, needs);
            }
            return;
        }
        if let Some((callee, skip)) = self.script.callee(call) {
            for (arg, need) in call.args.iter().zip(self.of(callee).iter().skip(skip)) {
                if let Some(need) = need {
                    self.note(arg, need.kinds, func, needs);
                }
            }
            return;
        }
        if call.method.is_some() {
            return;
        }
        if let Some(value) = self.script.flow().value(&call.func) {
            for (arg, kinds) in call.args.iter().zip(of_module(value)) {
                self.note(arg, *kinds, func, needs);
            }
        }
    }

    /// Reading this member of a parameter needs one that has it.
    fn note_member(&self, object: &Expr, whole: &Expr, func: &Function, needs: &mut [Option<Need>]) {
        let (ExprKind::Local(id), ExprKind::Field(_, name, _)) = (&object.ungrouped().kind, &whole.kind) else {
            return;
        };
        let at = func.params.iter().position(|param| param == id);
        if let Some(need) = at.and_then(|at| needs[at].as_mut()).filter(|need| need.member.is_none()) {
            need.member = Some(name.clone());
        }
    }

    /// This value has to be one of these, or the run stops.
    fn note(&self, expr: &Expr, kinds: Kinds, func: &Function, needs: &mut [Option<Need>]) {
        if kinds == ANY {
            return;
        }
        // "self.queue[1]": a text has only the functions of "string".
        if let ExprKind::Field(object, name, _) = &expr.ungrouped().kind {
            if kinds & NILS == 0 && !is_of_text(name) {
                self.note(object, TABLE | OTHER, func, needs);
            }
            return;
        }
        let Some(at) = self.param(expr, func) else { return };
        let need = needs[at].get_or_insert(Need { kinds, at: expr.span, member: None, called: None });
        if need.kinds & kinds != 0 {
            need.kinds &= kinds;
        }
    }

    /// What a parameter gets when the function calls it.
    fn note_call(&self, call: &Call, func: &Function, needs: &mut [Option<Need>]) {
        let need = self.param(&call.func, func).and_then(|at| needs[at].as_mut());
        if let Some(need) = need.filter(|need| need.called.is_none()) {
            let is_open = call.args.last().is_some_and(Expr::is_multi);
            // The last one can give nothing at all.
            let sure = call.args.len() - usize::from(is_open);
            let gets = call.args[..sure].iter().map(|arg| self.script.kinds(arg)).collect();
            need.called = Some(Rc::new(Called { gets, is_open }));
        }
    }

    /// Which parameter this is, if it still has the value that the function got.
    fn param(&self, expr: &Expr, func: &Function) -> Option<usize> {
        let ExprKind::Local(id) = expr.ungrouped().kind else { return None };
        let at = func.params.iter().position(|param| *param == id)?;
        // Whoever gives it another value first has a reason for that.
        let is_first = |place: &crate::ast::Use| place.function != func.id || place.span.start < expr.span.start;
        let is_changed = self.script.ast().locals[id].writes.iter().any(is_first);
        (!is_changed && self.script.flow().paths.is_reached(expr.span.start)).then_some(at)
    }
}

/// Whether a text has this: "name:upper()".
fn is_of_text(name: &str) -> bool {
    matches!(
        name,
        "byte"
            | "char"
            | "find"
            | "format"
            | "gmatch"
            | "gsub"
            | "len"
            | "lower"
            | "match"
            | "pack"
            | "packsize"
            | "rep"
    ) || matches!(name, "reverse" | "split" | "sub" | "unpack" | "upper")
}

/// "assert(...)" and "error(...)", which people use to tell what a function needs.
fn is_guard(expr: &Expr) -> bool {
    let ExprKind::Call(call) = &expr.kind else { return false };
    matches!(&call.func.kind, ExprKind::Global(name) if matches!(&**name, "assert" | "error"))
}

/// A script that nobody has looked at for mistakes yet.
pub(crate) struct Plain<'a> {
    ast: &'a Ast,
    flow: &'a Flow,
    pub functions: Vec<Option<&'a Function>>,
    locals: HashMap<LocalId, FunctionId>,
    /// Globals that the script gives a value.
    replaced: HashSet<&'a str>,
    /// Something can change any global.
    is_strange: bool,
}

impl<'a> Plain<'a> {
    pub fn new(ast: &'a Ast, flow: &'a Flow) -> Self {
        let mut one = Self {
            ast,
            flow,
            functions: ast.functions(),
            locals: HashMap::default(),
            replaced: HashSet::default(),
            is_strange: false,
        };
        let mut is_strange = false;
        ast.main.body.walk(
            &mut |stat| match &stat.kind {
                StatKind::LocalFunction { var, func } if !ast.locals[*var].assigned() => {
                    one.locals.insert(*var, func.id);
                }
                StatKind::Assign { targets, .. } => targets.iter().for_each(|target| {
                    if let ExprKind::Global(name) = &target.kind {
                        one.replaced.insert(name);
                    }
                }),
                StatKind::Function { target: Expr { kind: ExprKind::Global(name), .. }, .. } => {
                    one.replaced.insert(name);
                }
                _ => {}
            },
            &mut |expr| {
                is_strange |= matches!(&expr.kind, ExprKind::Global(name) if is_opener(name));
            },
        );
        Self { is_strange: is_strange && environment::is_open(ast), ..one }
    }
}

impl<'a> Around<'a> for Plain<'a> {
    fn ast(&self) -> &'a Ast {
        self.ast
    }
    fn flow(&self) -> &Flow {
        self.flow
    }
    fn callee(&self, call: &Call) -> Option<(&'a Function, usize)> {
        let id = match (&call.method, &call.func.kind) {
            (None, ExprKind::Local(id)) => *self.locals.get(id)?,
            _ => return None,
        };
        Some((self.functions[id]?, 0))
    }
    fn builtin(&self, func: &Expr) -> Option<String> {
        let global = |expr: &Expr| match &expr.kind {
            ExprKind::Global(name) if !self.is_strange && !self.replaced.contains(&**name) => Some(name.to_string()),
            _ => None,
        };
        match &func.kind {
            ExprKind::Field(library, name, _) => Some(format!("{}.{name}", global(library)?)),
            _ => global(func),
        }
    }
}
