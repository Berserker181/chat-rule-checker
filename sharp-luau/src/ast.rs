//! The syntax tree. Names are already resolved to locals or globals.

use std::cell::RefCell;
use std::rc::Rc;

use crate::diag::Span;
pub use crate::notes::*;
use crate::quick::Map as HashMap;

/// Index into [`Ast::locals`].
pub type LocalId = usize;

/// Index into [`Ast::parents`].
pub type FunctionId = usize;

/// The script itself, which is a function too.
pub const MAIN: FunctionId = 0;

pub struct Ast {
    pub main: Function,
    pub locals: Vec<Local>,
    /// For each function, the one that it is written in. The script is in itself.
    pub parents: Vec<FunctionId>,
    /// `value :: Type`: the types, by where the value is. The values stand in the tree as if there were no type.
    pub casts: HashMap<Span, TypeNote>,
    /// Every place in the text that only says something about types, with the ":" in front of it. From top to bottom.
    pub types: Vec<Span>,
}

impl Ast {
    /// By their numbers. Those in types aren't in the tree.
    pub fn functions(&self) -> Vec<Option<&Function>> {
        let mut functions = vec![None; self.parents.len()];
        functions[MAIN] = Some(&self.main);
        let inner: RefCell<Vec<&Function>> = RefCell::default();
        self.main.body.walk(
            &mut |stat| {
                if let StatKind::LocalFunction { func, .. } | StatKind::Function { func, .. } = &stat.kind {
                    inner.borrow_mut().push(func);
                }
            },
            &mut |expr| {
                if let ExprKind::Function(func) = &expr.kind {
                    inner.borrow_mut().push(func);
                }
            },
        );
        inner.into_inner().into_iter().for_each(|func| functions[func.id] = Some(func));
        functions
    }
}

#[derive(Debug)]
pub struct Local {
    pub name: Rc<str>,
    pub span: Span,
    pub kind: LocalKind,
    /// The type that is written behind its name.
    pub note: Option<Box<TypeNote>>,
    /// The function that declares it.
    pub home: FunctionId,
    /// Where it is assigned to after its declaration, from top to bottom. `x += 1` both reads and writes.
    pub writes: Vec<Use>,
    pub reads: Vec<Use>,
    /// Used by a function nested in the one that declares it. Then there is something in `inner_uses`.
    pub captured: bool,
    /// `export local x`: other scripts get what it has once this one is loaded, and nobody can change it from then on.
    pub is_exported: bool,
}

/// A place where a local is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Use {
    pub span: Span,
    /// The function that the place is in, which can be one inside the function that declares the local.
    pub function: FunctionId,
    /// Only the type checker sees it, as in `type T = typeof(x)`. It isn't in the tree.
    pub in_type: bool,
}

impl Local {
    /// Assigned to after its declaration.
    pub fn assigned(&self) -> bool {
        !self.writes.is_empty()
    }

    /// Each use of it by a function nested in the one that declares it.
    pub fn inner_uses(&self) -> impl Iterator<Item = &Use> {
        self.writes.iter().chain(&self.reads).filter(|place| place.function != self.home)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalKind {
    Variable,
    Constant,
    Parameter,
    LoopVariable,
    Function,
}

#[derive(Debug, Default)]
pub struct Function {
    pub id: FunctionId,
    pub name: Option<Rc<str>>,
    pub params: Vec<LocalId>,
    /// The method form `function a:b()` declares a hidden `self`.
    pub is_method: bool,
    pub is_vararg: bool,
    pub generics: Vec<Generic>,
    /// The type of each value in `...`
    pub rest: Option<Box<TypeNote>>,
    pub returns: Option<Box<TypeNote>>,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Default)]
pub struct Block {
    pub stats: Vec<Stat>,
    /// Where the block ends, for errors about missing code.
    pub end: Span,
}

#[derive(Debug)]
pub struct Stat {
    pub kind: StatKind,
    pub span: Span,
    /// Whether a function is written in it, at any depth. Only there an expression has statements in it.
    pub has_functions: bool,
}

#[derive(Debug)]
pub enum StatKind {
    Local {
        vars: Vec<LocalId>,
        values: Vec<Expr>,
    },
    LocalFunction {
        var: LocalId,
        func: Function,
    },
    /// `function a.b.c()`; the target is an assignable expression.
    Function {
        target: Expr,
        func: Function,
    },
    Assign {
        targets: Vec<Expr>,
        values: Vec<Expr>,
    },
    Compound {
        target: Expr,
        op: BinOp,
        value: Expr,
    },
    Call(Expr),
    Do(Block),
    While {
        cond: Expr,
        body: Block,
    },
    Repeat {
        body: Block,
        cond: Expr,
    },
    If {
        arms: Vec<(Expr, Block)>,
        otherwise: Option<Block>,
    },
    NumericFor {
        var: LocalId,
        from: Expr,
        to: Expr,
        step: Option<Expr>,
        body: Block,
    },
    GenericFor {
        vars: Vec<LocalId>,
        values: Vec<Expr>,
        body: Block,
    },
    Return(Vec<Expr>),
    Break,
    Continue,
    /// A type declaration, which does nothing at run time.
    Type(Box<Alias>),
    Error,
}

#[derive(Debug)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug)]
pub enum ExprKind {
    Nil,
    Bool(bool),
    Number(f64),
    Str(Rc<[u8]>),
    Vararg,
    Local(LocalId),
    Global(Rc<str>),
    /// `a.b`
    Field(Box<Expr>, Rc<str>, Span),
    /// `a[b]`
    Index(Box<Expr>, Box<Expr>),
    Call(Box<Call>),
    Function(Box<Function>),
    Table(Vec<TableItem>),
    Unary(UnOp, Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    IfElse(Box<[Expr; 3]>),
    /// `local x = value` as the condition of an `if` or `while`. Only what runs when it is true sees the local.
    Let(LocalId, Box<Expr>),
    /// One more string than expressions.
    Interp(Vec<Rc<[u8]>>, Vec<Expr>),
    /// Parentheses cut multiple values to one.
    Group(Box<Expr>),
    Error,
}

#[derive(Debug)]
pub struct Call {
    pub func: Expr,
    pub method: Option<(Rc<str>, Span)>,
    pub args: Vec<Expr>,
}

impl Call {
    /// Whether a name or a path stands in front of the arguments, and not "a[1]" or another call.
    pub fn has_name(&self) -> bool {
        self.method.is_some()
            || matches!(self.func.kind, ExprKind::Local(_) | ExprKind::Global(_) | ExprKind::Field(..))
    }

    /// Where the last name in front of the arguments starts, or else the last sign there.
    pub fn name_at(&self) -> u32 {
        match (&self.method, &self.func.kind) {
            (Some((_, span)), _) | (None, ExprKind::Field(_, _, span)) => span.start,
            (None, ExprKind::Local(_) | ExprKind::Global(_)) => self.func.span.start,
            _ => self.func.span.end.saturating_sub(1),
        }
    }
}

#[derive(Debug)]
pub enum TableItem {
    Positional(Expr),
    Named(Rc<str>, Span, Expr),
    Keyed(Expr, Expr),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnOp {
    Not,
    Neg,
    Len,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    FloorDiv,
    Mod,
    Pow,
    Concat,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

impl BinOp {
    /// "+", "-" and the like, which give a number, or whatever a metatable says.
    pub fn calculates(self) -> bool {
        use BinOp::*;
        matches!(self, Add | Sub | Mul | Div | FloorDiv | Mod | Pow)
    }
}

impl Expr {
    pub fn is_multi(&self) -> bool {
        matches!(self.kind, ExprKind::Call(_) | ExprKind::Vararg)
    }

    /// The expression inside any parentheses.
    pub fn ungrouped(&self) -> &Expr {
        match &self.kind {
            ExprKind::Group(inner) => inner.ungrouped(),
            _ => self,
        }
    }
}

/// A piece of what a statement or an expression does. [`Stat::parts`] and [`Expr::parts`] give them in the order in which
/// they happen.
#[derive(Clone, Copy, Debug)]
pub enum Part<'t> {
    /// Its value is needed. It has parts of its own.
    Expr(&'t Expr),
    /// The same, but it may be left out, such as `b` in `a and b`.
    Maybe(&'t Expr),
    /// It gets a value later on, and only what is needed to find it runs now. See [`Expr::target_parts`].
    Target(&'t Expr),
    /// It may run once, many times or never. Which of these it is depends on the statement. What it declares ends with
    /// it, except that the condition of `repeat` can still use that.
    Block(&'t Block),
    /// It is made, not called.
    Function(&'t Function),
    Reads(Place<'t>),
    Writes(Place<'t>),
    /// The local starts to exist, with its first value.
    Declares(LocalId),
    Calls(&'t Call),
}

/// What can be read and written.
#[derive(Clone, Copy, Debug)]
pub enum Place<'t> {
    Local(LocalId),
    Global(&'t Rc<str>),
    /// The object, and the name of the field.
    Field(&'t Expr, &'t Rc<str>),
    /// The object, and the key.
    Index(&'t Expr, &'t Expr),
}

impl Stat {
    /// What the statement does. This is the only list of what each kind of statement reads, writes and calls: whoever
    /// wants to know it asks here, so that nothing is forgotten in one of many places.
    ///
    /// Not in it are calls that nobody wrote: metamethods, and the function that a loop asks for the next value.
    pub fn parts<'t>(&'t self, tell: &mut dyn FnMut(Part<'t>)) {
        let each = |values: &'t [Expr], tell: &mut dyn FnMut(Part<'t>)| {
            values.iter().for_each(|value| tell(Part::Expr(value)));
        };
        match &self.kind {
            StatKind::Local { vars, values } => {
                each(values, tell);
                vars.iter().for_each(|var| tell(Part::Declares(*var)));
            }
            StatKind::LocalFunction { var, func } => {
                tell(Part::Declares(*var));
                tell(Part::Function(func));
            }
            StatKind::Function { target, func } => {
                tell(Part::Target(target));
                tell(Part::Function(func));
                target.place().into_iter().for_each(|place| tell(Part::Writes(place)));
            }
            StatKind::Assign { targets, values } => {
                targets.iter().for_each(|target| tell(Part::Target(target)));
                each(values, tell);
                targets.iter().filter_map(Expr::place).for_each(|place| tell(Part::Writes(place)));
            }
            StatKind::Compound { target, value, .. } => {
                tell(Part::Target(target));
                target.place().into_iter().for_each(|place| tell(Part::Reads(place)));
                tell(Part::Expr(value));
                target.place().into_iter().for_each(|place| tell(Part::Writes(place)));
            }
            StatKind::Call(call) => tell(Part::Expr(call)),
            StatKind::Do(block) => tell(Part::Block(block)),
            StatKind::While { cond, body } => {
                tell(Part::Expr(cond));
                tell(Part::Block(body));
            }
            StatKind::Repeat { body, cond } => {
                tell(Part::Block(body));
                tell(Part::Expr(cond));
            }
            StatKind::If { arms, otherwise } => {
                for (cond, block) in arms {
                    tell(Part::Expr(cond));
                    tell(Part::Block(block));
                }
                otherwise.iter().for_each(|block| tell(Part::Block(block)));
            }
            StatKind::NumericFor { var, from, to, step, body } => {
                [Some(from), Some(to), step.as_ref()].into_iter().flatten().for_each(|value| tell(Part::Expr(value)));
                tell(Part::Declares(*var));
                tell(Part::Block(body));
            }
            StatKind::GenericFor { vars, values, body } => {
                each(values, tell);
                vars.iter().for_each(|var| tell(Part::Declares(*var)));
                tell(Part::Block(body));
            }
            StatKind::Return(values) => each(values, tell),
            StatKind::Break | StatKind::Continue | StatKind::Type(_) | StatKind::Error => {}
        }
    }
}

impl Expr {
    /// What the expression does. Like [`Stat::parts`], this is the only list of it.
    pub fn parts<'t>(&'t self, tell: &mut dyn FnMut(Part<'t>)) {
        match &self.kind {
            ExprKind::Local(_) | ExprKind::Global(_) | ExprKind::Field(..) | ExprKind::Index(..) => {
                self.target_parts(tell);
                self.place().into_iter().for_each(|place| tell(Part::Reads(place)));
            }
            ExprKind::Call(call) => {
                tell(Part::Expr(&call.func));
                call.args.iter().for_each(|arg| tell(Part::Expr(arg)));
                tell(Part::Calls(call));
            }
            ExprKind::Function(func) => tell(Part::Function(func)),
            ExprKind::Table(items) => {
                for item in items {
                    match item {
                        TableItem::Positional(value) | TableItem::Named(_, _, value) => tell(Part::Expr(value)),
                        TableItem::Keyed(key, value) => {
                            tell(Part::Expr(key));
                            tell(Part::Expr(value));
                        }
                    }
                }
            }
            ExprKind::Unary(_, inner) | ExprKind::Group(inner) => tell(Part::Expr(inner)),
            ExprKind::Binary(op, a, b) => {
                tell(Part::Expr(a));
                tell(if matches!(op, BinOp::And | BinOp::Or) { Part::Maybe(b) } else { Part::Expr(b) });
            }
            ExprKind::IfElse(parts) => {
                let [cond, yes, no] = &**parts;
                tell(Part::Expr(cond));
                tell(Part::Maybe(yes));
                tell(Part::Maybe(no));
            }
            ExprKind::Let(var, value) => {
                tell(Part::Expr(value));
                tell(Part::Declares(*var));
            }
            ExprKind::Interp(_, values) => values.iter().for_each(|value| tell(Part::Expr(value))),
            ExprKind::Nil
            | ExprKind::Bool(_)
            | ExprKind::Number(_)
            | ExprKind::Str(_)
            | ExprKind::Vararg
            | ExprKind::Error => {}
        }
    }

    /// What has to run before a value can be put here: `a` and `b` of `a[b]`, but not reading what is there now.
    pub fn target_parts<'t>(&'t self, tell: &mut dyn FnMut(Part<'t>)) {
        match &self.kind {
            ExprKind::Field(object, ..) => tell(Part::Expr(object)),
            ExprKind::Index(object, key) => {
                tell(Part::Expr(object));
                tell(Part::Expr(key));
            }
            _ => {}
        }
    }

    /// Visits this and every expression in it, including those of nested functions.
    pub fn walk<'t>(&'t self, visit: &mut dyn FnMut(&'t Expr)) {
        Part::Expr(self).walk(&mut |_| {}, visit);
    }

    /// Visits this and what is in it, in the order of [`Expr::parts`]. The kinds that nearly every line has don't ask
    /// for their parts, because this is done so often that it took a noticeable part of the time.
    fn go_through<'t>(&'t self, on_stat: &mut dyn FnMut(&'t Stat), on_expr: &mut dyn FnMut(&'t Expr)) {
        on_expr(self);
        match &self.kind {
            ExprKind::Local(_)
            | ExprKind::Global(_)
            | ExprKind::Nil
            | ExprKind::Bool(_)
            | ExprKind::Number(_)
            | ExprKind::Str(_) => {}
            ExprKind::Field(inner, ..) | ExprKind::Unary(_, inner) | ExprKind::Group(inner) => {
                inner.go_through(on_stat, on_expr);
            }
            ExprKind::Index(a, b) | ExprKind::Binary(_, a, b) => {
                a.go_through(on_stat, on_expr);
                b.go_through(on_stat, on_expr);
            }
            ExprKind::Call(call) => {
                call.func.go_through(on_stat, on_expr);
                call.args.iter().for_each(|arg| arg.go_through(on_stat, on_expr));
            }
            _ => self.parts(&mut |part| part.walk(on_stat, on_expr)),
        }
    }

    /// What this names, if it is something that can be read and written.
    pub fn place(&self) -> Option<Place<'_>> {
        Some(match &self.kind {
            ExprKind::Local(id) => Place::Local(*id),
            ExprKind::Global(name) => Place::Global(name),
            ExprKind::Field(object, name, _) => Place::Field(object, name),
            ExprKind::Index(object, key) => Place::Index(object, key),
            _ => return None,
        })
    }
}

impl Stat {
    /// Visits every expression in it, including those of nested functions.
    pub fn each_expr<'t>(&'t self, visit: &mut dyn FnMut(&'t Expr)) {
        self.parts(&mut |part| part.walk(&mut |_| {}, visit));
    }
}

impl Block {
    /// Visits every statement, including those of nested functions.
    pub fn each_stat<'t>(&'t self, visit: &mut dyn FnMut(&'t Stat)) {
        for stat in &self.stats {
            visit(stat);
            if stat.has_functions {
                stat.parts(&mut |part| part.each_stat(visit));
            } else {
                stat.parts(&mut |part| {
                    if let Part::Block(block) = part {
                        block.each_stat(visit);
                    }
                });
            }
        }
    }

    /// Visits what is given back at each "return", but not at those of nested functions.
    pub fn each_return<'t>(&'t self, visit: &mut dyn FnMut(&'t [Expr])) {
        for stat in &self.stats {
            if let StatKind::Return(values) = &stat.kind {
                visit(values);
            }
            stat.parts(&mut |part| {
                if let Part::Block(block) = part {
                    block.each_return(visit);
                }
            });
        }
    }

    /// Visits every expression, including those of nested functions.
    pub fn each_expr<'t>(&'t self, visit: &mut dyn FnMut(&'t Expr)) {
        self.walk(&mut |_| {}, visit);
    }

    /// This block and those in it around a place in the text, from the outer one to the inner one.
    pub fn around(&self, place: u32) -> Vec<&Block> {
        let mut found = vec![self];
        let mut next = Some(self);
        while let Some(block) = next.take() {
            if let Some(stat) = block.stats.iter().find(|stat| stat.span.start <= place && place < stat.span.end) {
                stat.parts(&mut |part| next = next.or_else(|| part.block_at(place)));
            }
            found.extend(next);
        }
        found
    }

    /// Visits every statement and every expression, each one before what is inside it.
    pub fn walk<'t>(&'t self, on_stat: &mut dyn FnMut(&'t Stat), on_expr: &mut dyn FnMut(&'t Expr)) {
        for stat in &self.stats {
            on_stat(stat);
            stat.parts(&mut |part| part.walk(on_stat, on_expr));
        }
    }
}

impl<'t> Part<'t> {
    /// The outermost block in it around a place in the text.
    fn block_at(self, place: u32) -> Option<&'t Block> {
        let mut found = None;
        match self {
            Part::Expr(expr) | Part::Maybe(expr) | Part::Target(expr)
                if expr.span.start <= place && place < expr.span.end =>
            {
                expr.parts(&mut |part| found = found.or_else(|| part.block_at(place)));
            }
            Part::Block(block) | Part::Function(Function { body: block, .. }) => {
                let is_in = |stat: &&Stat| stat.span.start <= place && place < stat.span.end;
                found = block.stats.iter().find(is_in).map(|_| block);
            }
            _ => {}
        }
        found
    }

    fn each_stat(self, visit: &mut dyn FnMut(&'t Stat)) {
        match self {
            Part::Expr(expr) | Part::Maybe(expr) => expr.parts(&mut |part| part.each_stat(visit)),
            Part::Target(expr) => expr.target_parts(&mut |part| part.each_stat(visit)),
            Part::Block(block) => block.each_stat(visit),
            Part::Function(func) => func.body.each_stat(visit),
            Part::Reads(_) | Part::Writes(_) | Part::Declares(_) | Part::Calls(_) => {}
        }
    }

    /// Visits every statement and every expression in it, each one before what is inside it.
    pub fn walk(self, on_stat: &mut dyn FnMut(&'t Stat), on_expr: &mut dyn FnMut(&'t Expr)) {
        match self {
            Part::Expr(expr) | Part::Maybe(expr) => expr.go_through(on_stat, on_expr),
            Part::Target(expr) => {
                on_expr(expr);
                expr.target_parts(&mut |part| part.walk(on_stat, on_expr));
            }
            Part::Block(block) => block.walk(on_stat, on_expr),
            Part::Function(func) => func.body.walk(on_stat, on_expr),
            Part::Reads(_) | Part::Writes(_) | Part::Declares(_) | Part::Calls(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Expr, Part};
    use crate::parser::parse;

    /// Each expression, one part after the other.
    fn slow(part: Part<'_>, all: &mut Vec<u32>) {
        match part {
            Part::Expr(expr) | Part::Maybe(expr) => {
                all.push(expr.span.start);
                expr.parts(&mut |part| slow(part, all));
            }
            Part::Target(expr) => {
                all.push(expr.span.start);
                expr.target_parts(&mut |part| slow(part, all));
            }
            Part::Block(block) => block.stats.iter().for_each(|stat| stat.parts(&mut |part| slow(part, all))),
            Part::Function(func) => slow(Part::Block(&func.body), all),
            Part::Reads(_) | Part::Writes(_) | Part::Declares(_) | Part::Calls(_) => {}
        }
    }

    #[test]
    fn the_quick_walk_visits_the_same_in_the_same_order() {
        let source = b"local a, b = { x = 1, [y.z] = -c }, (f(1, g.h[i], ...))
            a.b[c], d = if a then b else c, `{a} and {b.c}`
            function a.b:c(d) return d and self.e:f(d .. 'x') or #d, function() return nil, true end end
            for i, v in pairs(a) do i += v end
            for i = 1, 2, c do repeat local z = a until z == b end";
        let parsed = parse(source);
        assert!(parsed.errors.is_empty());
        let body = &parsed.ast.main.body;
        let (mut quick, mut wanted) = (Vec::new(), Vec::new());
        body.each_expr(&mut |expr: &Expr| quick.push(expr.span.start));
        slow(Part::Block(body), &mut wanted);
        assert_eq!(quick, wanted);
        assert!(quick.len() > 50, "{}", quick.len());
    }
}
