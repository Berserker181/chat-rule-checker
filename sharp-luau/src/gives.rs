//! What a module gives to the scripts that require it, as far as that is certain without running the module, and what
//! each script does with the modules that it requires.
//!
//! [`offer`] looks at one script. [`crate::game`] puts the offers of all scripts together: a value in a module only
//! counts as known if no script anywhere can change it. What is left goes back into the check of the scripts that use
//! it, as [`Imports`].
//!
//! Nothing here can point into a tree, because offers go from one thread to another.

use crate::quick::{Map as HashMap, Set as HashSet};
use std::cell::{Cell, RefCell};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use std::sync::Arc;

use crate::ast::*;
use crate::diag::LineMap;
use crate::effects::{self, Doing};
use crate::flow::Flow;
use crate::needs::{Look as Needs, Plain};
use crate::parser::Parsed;
use crate::possible::{
    Key, Kinds, Shape, Value, What, ANY, FALSE, FUNCTION, NIL, NILS, NUMBER, RESULTS, TABLE, TEXT, TRUE,
};
use crate::room::{is_known, Functions};
use crate::ways;
pub use crate::ways::{Base, Need};

/// A table with more fields than this isn't looked at.
const MANY: usize = 250;
/// Longer texts aren't given to other scripts.
const LONG_TEXT: usize = 1000;
/// Functions that are longer than this aren't small any more, in bytes.
const LONG_FUNCTION: usize = 4000;
/// Functions that give functions, further than this.
const DEEP_FUNCTIONS: usize = 3;
/// Tables in tables further than this.
const DEEP: usize = 8;

/// The name of a field.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Name {
    Text(Arc<str>),
    /// As its bits.
    Number(u64),
    /// Not a field, but what a function gives back: `Shop.get().x` is something of the module at `get`, this, `x`.
    Result,
}

impl Name {
    fn of(expr: &Expr) -> Option<Self> {
        match &expr.ungrouped().kind {
            ExprKind::Str(text) => std::str::from_utf8(text).ok().map(|text| Self::Text(text.into())),
            ExprKind::Number(number) => Self::number(*number),
            _ => None,
        }
    }
    /// Two names that are the same have the same one. If two others have it too, a field counts as changed for nothing.
    pub fn print(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.hash(&mut hasher);
        hasher.finish()
    }
    fn number(number: f64) -> Option<Self> {
        // Zero and minus zero are the same field.
        (!number.is_nan()).then(|| Self::Number((number + 0.0).to_bits()))
    }
}

/// Names on the way to something. One that isn't known can be any.
pub type Path = Vec<Option<Name>>;

/// Something that a module gives.
#[derive(Clone, Debug, PartialEq)]
pub enum Gift {
    /// Only the kinds are known, if at all.
    Some(Kinds),
    Number(f64),
    Text(Arc<[u8]>),
    Table(Arc<Gifts>),
    /// A function that the interpreter can run.
    Function(Arc<Snippet>),
    /// Another function: what its first results are.
    Gives(Arc<Results>),
    /// A table that a function makes anew in every call. Only as one of its results.
    New(Arc<Gifts>),
    /// This table, or something of these other kinds.
    Or(Kinds, Arc<Gift>),
    /// What another module gives: its number in [`Offer::needs`].
    Module(usize),
}

impl Gift {
    pub const ANYTHING: Self = Self::Some(ANY);

    /// Tells the functions of a module what is in its table. This is what the module gives in the end.
    pub fn with_own(self) -> Self {
        match &self {
            Self::Table(all) if all.has_readers => self.with(all),
            _ => self,
        }
    }

    fn with(&self, all: &Gifts) -> Self {
        match self {
            Self::Table(gifts) if gifts.has_readers => {
                let field = |(name, field): &(Name, Field)| {
                    (name.clone(), Field { gift: field.gift.with(all), place: field.place })
                };
                Self::Table(
                    Gifts::new(gifts.fields.iter().map(field).collect(), gifts.is_open, gifts.place)
                        .frozen(gifts.is_frozen)
                        .into(),
                )
            }
            Self::Function(snippet) if snippet.own.is_some() => match snippet.with(all) {
                Some(snippet) => Self::Function(snippet.into()),
                None => snippet.gives.clone().map_or(Self::Some(FUNCTION), Self::Gives).with(all),
            },
            Self::Function(snippet) => match &snippet.gives {
                Some(gives) if gives.has_own => {
                    let gives = gives.with(|gift| gift.with(all)).into();
                    Self::Function(snippet.giving(Some(gives)).into())
                }
                _ => self.clone(),
            },
            Self::Gives(results) if results.has_own => Self::Gives(results.with(|gift| gift.with(all)).into()),
            Self::Or(kinds, gift) => Self::Or(*kinds, gift.with(all).into()),
            Self::New(gifts) => match gifts.class {
                Some(Class::Own) => {
                    let class = Class::Table(all.as_class().into());
                    Self::New(Gifts::new(gifts.fields.clone(), gifts.is_open, gifts.place).behind(Some(class)).into())
                }
                _ => self.clone(),
            },
            _ => self.clone(),
        }
    }

    /// Whether it says more than "anything".
    pub fn is_known(&self) -> bool {
        !matches!(self, Self::Some(ANY) | Self::Module(_))
    }

    pub fn write(&self, to: &mut impl Hasher) {
        match self {
            Self::Some(kinds) => (0, kinds).hash(to),
            Self::Number(number) => (1, number.to_bits()).hash(to),
            Self::Text(text) => (2, text).hash(to),
            Self::Table(gifts) => (3, gifts.print).hash(to),
            Self::Function(snippet) => (4, snippet.print).hash(to),
            Self::Module(need) => (5, need).hash(to),
            Self::Gives(results) => (6, results.print).hash(to),
            Self::New(gifts) => (7, gifts.print).hash(to),
            Self::Or(kinds, gift) => {
                (8, kinds).hash(to);
                gift.write(to);
            }
        }
    }
}

/// What a function gives back.
#[derive(Debug, PartialEq)]
pub struct Results {
    pub first: [Gift; RESULTS],
    /// Every run gives one of these. Nothing in it means that nobody knows what belongs together.
    pub cases: Vec<[Gift; RESULTS]>,
    /// What the function does with the fields of its first parameter, if that is an object of the module. Nothing if it
    /// can do anything else with it.
    pub on_self: Option<Vec<OnSelf>>,
    /// The first result is that object itself, or one of these: `return self`. Nothing if it never is.
    pub gives_self: Option<Kinds>,
    /// What each parameter has to be, or every run of the function stops. Empty if nothing is known about any.
    pub needs: Vec<Kinds>,
    /// Some object in there has the table of the module as its class.
    pub has_own: bool,
    pub print: u64,
}

/// A field of its object that a method uses.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct OnSelf {
    pub name: Arc<str>,
    pub is_written: bool,
}

impl Results {
    /// Whether the function stops with arguments of these kinds: see [`Offer::calls`].
    pub fn refuses(&self, kinds: &[Kinds]) -> bool {
        let Some((rest, given)) = kinds.split_last() else { return false };
        self.needs.iter().enumerate().any(|(at, need)| given.get(at).unwrap_or(rest) & need == 0)
    }
    fn new(
        first: [Gift; RESULTS],
        cases: Vec<[Gift; RESULTS]>,
        on_self: Option<Vec<OnSelf>>,
        gives_self: Option<Kinds>,
        needs: Vec<Kinds>,
    ) -> Self {
        let mut hasher = DefaultHasher::new();
        (cases.len(), &on_self, gives_self, &needs).hash(&mut hasher);
        let all = || first.iter().chain(cases.iter().flatten());
        all().for_each(|gift| gift.write(&mut hasher));
        let has_own = all().any(|gift| match gift {
            Gift::New(gifts) => matches!(gifts.class, Some(Class::Own)),
            Gift::Or(_, gift) => matches!(&**gift, Gift::New(gifts) if matches!(gifts.class, Some(Class::Own))),
            _ => false,
        });
        Self { print: hasher.finish(), has_own, first, cases, on_self, gives_self, needs }
    }
    fn with(&self, change: impl Fn(&Gift) -> Gift) -> Self {
        let one = |case: &[Gift; RESULTS]| case.each_ref().map(&change);
        let cases = self.cases.iter().map(one).collect();
        Self::new(one(&self.first), cases, self.on_self.clone(), self.gives_self, self.needs.clone())
    }
}

/// What stands behind an object.
#[derive(Clone, Debug, PartialEq)]
pub enum Class {
    /// The table that the module gives. Others can change it, so what is in it is only known after a look at all scripts:
    /// see [`Gift::with_own`].
    Own,
    Table(Arc<Gifts>),
}

/// What is in a table.
#[derive(Debug, PartialEq)]
pub struct Gifts {
    /// Sorted by their names.
    pub fields: Vec<(Name, Field)>,
    /// There can be other fields.
    pub is_open: bool,
    /// It comes out of "table.freeze", so nobody can change it.
    pub is_frozen: bool,
    /// Where a field is looked up that isn't in it. Only for new tables.
    pub class: Option<Class>,
    pub place: Place,
    /// Another module is somewhere in there.
    pub has_modules: bool,
    /// So is a function that reads the table of its module.
    pub has_readers: bool,
    /// Two that are the same have the same one.
    pub print: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub gift: Gift,
    pub place: Place,
}

/// A line of a script in the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Place {
    /// The number that the script keeps for as long as it exists.
    pub script: usize,
    pub line: u32,
    /// Changes with what is written there, because the line is shown.
    pub text: u64,
}

impl Gifts {
    pub fn new(mut fields: Vec<(Name, Field)>, is_open: bool, place: Place) -> Self {
        fields.sort_by(|(a, _), (b, _)| a.cmp(b));
        let mut hasher = DefaultHasher::new();
        (is_open, place, fields.len()).hash(&mut hasher);
        for (name, field) in &fields {
            (name, field.place).hash(&mut hasher);
            field.gift.write(&mut hasher);
        }
        let is_module = |gift: &Gift| match gift {
            Gift::Module(_) => true,
            Gift::Table(gifts) => gifts.has_modules,
            _ => false,
        };
        let has_modules = fields.iter().any(|(_, field)| is_module(&field.gift));
        let has_readers = fields.iter().any(|(_, field)| match &field.gift {
            Gift::Function(snippet) => {
                snippet.own.is_some() || snippet.gives.as_ref().is_some_and(|results| results.has_own)
            }
            Gift::Gives(results) => results.has_own,
            Gift::Table(gifts) => gifts.has_readers,
            _ => false,
        });
        Self { fields, is_open, is_frozen: false, class: None, place, has_modules, has_readers, print: hasher.finish() }
    }
    pub fn frozen(self, is_frozen: bool) -> Self {
        if !is_frozen {
            return self;
        }
        let mut hasher = DefaultHasher::new();
        (self.print, true).hash(&mut hasher);
        Self { is_frozen, print: hasher.finish(), ..self }
    }

    pub fn behind(self, class: Option<Class>) -> Self {
        let mut hasher = DefaultHasher::new();
        match &class {
            None => return self,
            Some(Class::Own) => (self.print, 1).hash(&mut hasher),
            Some(Class::Table(gifts)) => (self.print, 2, gifts.print).hash(&mut hasher),
        }
        Self { class, print: hasher.finish(), ..self }
    }
    /// The same as what stands behind its objects. An object of the same class that one of the functions gives has
    /// nothing behind it here, or there would be no end.
    fn as_class(&self) -> Self {
        let plain = |gift: &Gift| match gift {
            Gift::New(gifts) if matches!(gifts.class, Some(Class::Own)) => Gift::Some(TABLE),
            Gift::Or(kinds, _) => Gift::Some(kinds | TABLE),
            _ => gift.clone(),
        };
        let field = |(name, field): &(Name, Field)| {
            let gift = match &field.gift {
                Gift::Gives(results) if results.has_own => Gift::Gives(results.with(plain).into()),
                Gift::Function(snippet) if snippet.own.is_some() => {
                    let gives = snippet.gives.as_ref().map(|gives| Arc::new(gives.with(plain)));
                    gives.map_or(Gift::Some(FUNCTION), Gift::Gives)
                }
                Gift::Function(snippet) => {
                    let gives = snippet.gives.as_ref().map(|gives| Arc::new(gives.with(plain)));
                    Gift::Function(snippet.giving(gives).into())
                }
                Gift::Table(_) => Gift::Some(TABLE),
                gift => gift.clone(),
            };
            (name.clone(), Field { gift, place: field.place })
        };
        Self::new(self.fields.iter().map(field).collect(), self.is_open, self.place)
    }

    pub fn get(&self, name: &Name) -> Option<&Field> {
        self.fields.binary_search_by(|(other, _)| other.cmp(name)).ok().map(|at| &self.fields[at].1)
    }
}

/// A small function of a module with all that it needs, cut out of the module. A room reads and looks at it anew.
#[derive(Debug, PartialEq)]
pub struct Snippet {
    /// Declares the constants, then the other functions that it calls, and returns the function.
    pub source: Box<str>,
    /// What the constants are.
    pub known: Vec<(Box<str>, Gift)>,
    /// The table that the module gives, if the function reads something in it, and the names of that. Others can change
    /// it, so what is in it is only known after a look at all scripts: see [`Gift::with_own`].
    pub own: Option<(Box<str>, Vec<Name>)>,
    pub script: usize,
    /// Where each part of the source begins, and in which line of the module that is.
    pub lines: Vec<(u32, u32)>,
    /// What it gives in any case, for calls that no room can run.
    pub gives: Option<Arc<Results>>,
    pub print: u64,
}

impl Snippet {
    fn with(&self, all: &Gifts) -> Option<Self> {
        let (table, names) = self.own.as_ref()?;
        // One that isn't there could be put there by somebody.
        let field = |name: &Name| Some((name.clone(), all.get(name).filter(|field| is_constant(&field.gift))?.clone()));
        let fields = Gifts::new(names.iter().map(field).collect::<Option<_>>()?, false, all.place);
        let mut hasher = DefaultHasher::new();
        (self.print, fields.print).hash(&mut hasher);
        let mut known = self.known.clone();
        known.push((table.clone(), Gift::Table(fields.into())));
        let (source, lines) = (self.source.clone(), self.lines.clone());
        let gives = self.gives.clone();
        let one = Self { source, known, own: None, script: self.script, lines, gives: None, print: hasher.finish() };
        let gives = gives.map(|gives| Arc::new(gives.with(|gift| gift.with(all))));
        Some(one.giving(gives))
    }

    fn giving(&self, gives: Option<Arc<Results>>) -> Self {
        let mut hasher = DefaultHasher::new();
        (self.print, gives.as_ref().map(|gives| gives.print)).hash(&mut hasher);
        Self {
            source: self.source.clone(),
            known: self.known.clone(),
            own: self.own.clone(),
            script: self.script,
            lines: self.lines.clone(),
            gives,
            print: hasher.finish(),
        }
    }

    /// The line of the module that this place of the source comes from.
    pub fn line(&self, at: u32) -> Option<u32> {
        let (start, line) = self.lines.iter().rev().find(|(start, _)| *start <= at)?;
        let between = self.source.as_bytes().get(*start as usize..at as usize)?;
        Some(line + between.iter().filter(|byte| **byte == b'\n').count() as u32)
    }
}

/// What a script does with something of a module.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Act {
    /// The field gets another value.
    Writes,
    /// The table goes to somebody who can change it.
    Leaks,
    /// Not the table, but the tables in it.
    Spreads,
    /// The method that is there runs with the table itself as its object: `M:start()`.
    Runs,
}

/// What one script says about modules, its own and those that it requires.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Offer {
    /// What it gives, if it is a module and there is something to say.
    pub gift: Option<Gift>,
    pub needs: Vec<Need>,
    /// What it does with them.
    pub touches: Vec<(usize, Path, Act)>,
    /// What it reads of them.
    pub reads: Vec<(usize, Path)>,
    /// The functions of them that it calls for what they give, and not only for what they do.
    pub results: Vec<(usize, Path)>,
    /// What it gives to their functions: the kinds of each argument, and last what stands for those that are missing.
    pub calls: Vec<(usize, Path, Vec<Kinds>)>,
    /// Where the table that it gives is in itself, as after "M.__index = M". A method that gives back its object gives
    /// back the table if it is called with that.
    pub selves: Vec<Path>,
    /// The methods of that table that nobody in the module calls with the table itself, and what each one would do with
    /// it then. In a class, they are only ever called with its objects.
    pub quiet: Vec<(Path, Vec<(Path, Act)>)>,
    /// The names of all methods that it calls of something that isn't known here, as [`Name::print`] and sorted.
    pub runs: Box<[u64]>,
    /// The names of all fields that it writes, of whatever table, as [`Name::print`] and sorted.
    pub writes: Box<[u64]>,
    /// Its functions that give back something of another module: where the function is, and what of which one.
    pub aliases: Vec<(Path, usize, Path)>,
    /// It does something with what a function gives without knowing the module that this function is in.
    pub is_asker: bool,
    /// It has a module without knowing which, and changes it or gives it to somebody.
    pub is_loader: bool,
    /// It calls a method of a module without knowing which one that is.
    pub is_runner: bool,
    /// It writes fields with any names into a module, and nobody knows into which.
    pub is_wild: bool,
}

/// The same thing done to a table that contains itself at `inner`, seen from its start. Nothing if that is another
/// part of it. Without an act, something is only read.
pub fn through_itself<'p>(
    inner: &[Option<Name>],
    path: &'p [Option<Name>],
    act: Option<Act>,
) -> Option<(&'p [Option<Name>], Option<Act>)> {
    let is_same = |(a, b): (&Option<Name>, &Option<Name>)| a.is_none() || b.is_none() || a == b;
    if !inner.iter().zip(path).all(is_same) {
        return None;
    }
    match act {
        // Another value in its place changes nothing in the table.
        Some(Act::Writes | Act::Runs) if path.len() <= inner.len() => None,
        // Somebody has something that it is in.
        Some(_) if path.len() < inner.len() => Some((&[], Some(Act::Leaks))),
        _ => path.get(inner.len()..).map(|rest| (rest, act)),
    }
}

/// Where what the function at this place gives back is.
fn result_of(place: &[Option<Name>]) -> Path {
    place.iter().cloned().chain([Some(Name::Result)]).collect()
}

/// Nothing in the tree moves.
fn address<T>(one: &T) -> usize {
    std::ptr::from_ref(one) as usize
}

/// Whether somebody who does this with something of a module can change what one of its functions gives back. `place`
/// is where that is.
pub fn changes_result(place: &[Option<Name>], path: &[Option<Name>], act: Act) -> bool {
    let is_same = |(a, b): (&Option<Name>, &Option<Name>)| a.is_none() || b.is_none() || a == b;
    act != Act::Runs && place.iter().zip(path).all(is_same) && (path.len() >= place.len() || act != Act::Writes)
}

/// What is known about the modules that a script requires, by the places of the calls.
pub type Imports = HashMap<u32, Arc<Field>>;

/// What a variable of the script always has, if that is a module, or something in one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Root {
    Need(usize),
    /// The table that this script gives to others.
    Own,
    /// The object of this method of that table. That is the table itself only if somebody calls the method with it.
    This(usize),
}

/// A method of the table that the module gives.
struct Method {
    place: Path,
    /// Its address.
    function: usize,
    /// What it does with its object that changes nothing in the table if the object is another one.
    does: Vec<(Path, Act, u32)>,
    /// Somebody in the module calls it with the table.
    is_run: bool,
}

/// A value as it is written in the module.
#[derive(Debug)]
enum Node<'t> {
    Value(&'t Expr),
    Function(&'t Function),
    /// Its fields, whether these are all, where it is, and whether nobody can change it.
    Table(Vec<(Name, u32, Node<'t>)>, bool, u32, bool),
    Module(usize),
    /// The whole table that the module gives.
    Own,
    /// It can be anything.
    Open,
}

/// How a value is used.
#[derive(Clone, Copy, PartialEq, Eq)]
enum How {
    Reads,
    Spreads,
    Leaks,
}

/// What the main function of a module gives back at its end, if that is the only way out.
fn returned(ast: &Ast) -> Option<&Expr> {
    let StatKind::Return(values) = &ast.main.body.stats.last()?.kind else { return None };
    let [value] = &values[..] else { return None };
    let mut count = 0;
    count_returns(&ast.main.body, &mut count);
    (count == 1).then(|| unfrozen(value))
}

/// The same table without what only stops others from changing it.
fn unfrozen(expr: &Expr) -> &Expr {
    match &expr.kind {
        ExprKind::Group(inner) => unfrozen(inner),
        ExprKind::Call(call) if call.method.is_none() && call.args.len() == 1 => match &call.func.kind {
            ExprKind::Field(library, name, _)
                if &**name == "freeze"
                    && matches!(&library.kind, ExprKind::Global(library) if &**library == "table") =>
            {
                unfrozen(&call.args[0])
            }
            _ => expr,
        },
        _ => expr,
    }
}

fn is_frozen(expr: &Expr) -> bool {
    !std::ptr::eq(unfrozen(expr), expr.ungrouped())
}

fn count_returns(block: &Block, count: &mut usize) {
    for stat in &block.stats {
        *count += usize::from(matches!(stat.kind, StatKind::Return(_)));
        stat.parts(&mut |part| {
            if let Part::Block(inner) = part {
                count_returns(inner, count);
            }
        });
    }
}

/// The values that a module gives, and the names of modules, that have to be worked out where they are written.
pub fn leaves(ast: &Ast) -> Vec<&Expr> {
    if !is_worth_it(ast) {
        return Vec::new();
    }
    let mut look = Look::new(ast, None);
    look.all();
    let mut all = look.names.take();
    if let Some(node) = look.own_node() {
        node.each_value(&mut |expr| all.push(expr));
    }
    all
}

/// Whether there is anything to say about the modules of a script at all.
fn is_worth_it(ast: &Ast) -> bool {
    returned(ast).is_some() || {
        let mut requires = false;
        ast.main.body.each_expr(&mut |expr| requires |= is_name(expr, ast, "require"));
        requires
    }
}

fn is_name(expr: &Expr, ast: &Ast, wanted: &str) -> bool {
    match &expr.kind {
        ExprKind::Global(name) => &**name == wanted,
        ExprKind::Local(id) => &*ast.locals[*id].name == wanted,
        _ => false,
    }
}

/// What this script says about modules. `script` is its number.
pub fn offer(source: &[u8], parsed: &Parsed, script: usize) -> Offer {
    let ast = &parsed.ast;
    if !parsed.errors.is_empty() || !is_worth_it(ast) {
        return Offer { writes: prints(&written(ast)), runs: prints(&run(ast, &|_| false)), ..Offer::default() };
    }
    let mut look = Look::new(ast, Some(parsed.flow()));
    look.all();
    let gift = look.own_node().map(|node| {
        let table = match returned(ast).map(|expr| &expr.kind) {
            Some(ExprKind::Local(id)) => Some(*id),
            _ => None,
        };
        let lines = LineMap::new(source);
        let make = Make {
            source: std::str::from_utf8(source).unwrap_or_default(),
            hashed: RefCell::default(),
            ast,
            flow: parsed.flow(),
            lines,
            script,
            table,
            functions: None,
            methods: None,
            plain: None,
            depth: 0,
        };
        let is_frozen = matches!(ast.main.body.stats.last().map(|last| &last.kind),
            Some(StatKind::Return(values)) if values.first().is_some_and(is_frozen));
        match make.all(&node) {
            // "return table.freeze(M)"
            Gift::Table(gifts) if is_frozen => {
                let gifts = Gifts::new(gifts.fields.clone(), gifts.is_open, gifts.place).frozen(true);
                Gift::Table(gifts.into())
            }
            gift => gift,
        }
    });
    Offer {
        gift: gift.filter(|gift| *gift != Gift::ANYTHING),
        touches: look.touches,
        reads: look.reads,
        results: look.results,
        calls: look.calls,
        selves: look.selves,
        quiet: look.quiet,
        runs: prints(&run(ast, &|id| match &look.has[id] {
            Some((Root::Need(need), path)) => path.is_empty() && !look.needs[*need].steps.is_empty(),
            Some((_, path)) => path.is_empty(),
            None => false,
        })),
        needs: look.needs,
        aliases: look.aliases,
        is_asker: look.is_asker,
        writes: prints(&look.writes),
        is_loader: look.is_loader,
        is_runner: look.is_runner,
        is_wild: look.is_wild,
    }
}

fn prints(names: &HashSet<Name>) -> Box<[u64]> {
    let mut all: Vec<u64> = names.iter().map(Name::print).collect();
    all.sort_unstable();
    all.into()
}

/// Whether somebody makes a table here, so it is none that another script gave to anybody.
fn is_new_table(value: &Expr) -> bool {
    match &value.ungrouped().kind {
        ExprKind::Table(_) => true,
        ExprKind::Call(call) => {
            matches!(&call.func.kind, ExprKind::Global(name) if &**name == "setmetatable")
                && call.args.first().is_some_and(is_new_table)
        }
        _ => false,
    }
}

/// Whether a field gets a value that is in the table of one of these variables.
fn of_new_table(target: &Expr, is_new: &dyn Fn(LocalId) -> bool) -> bool {
    let (ExprKind::Field(object, ..) | ExprKind::Index(object, _)) = &target.kind else { return false };
    matches!(object.kind, ExprKind::Local(id) if is_new(id))
}

/// The names of all fields that get a value, except in tables that the script makes itself.
fn written(ast: &Ast) -> HashSet<Name> {
    let mut names = HashSet::default();
    if ast.main.body.stats.is_empty() {
        return names;
    }
    let mut new = HashSet::default();
    ast.main.body.each_stat(&mut |stat| {
        if let StatKind::Local { vars, values } = &stat.kind {
            let made =
                vars.iter().zip(values).filter(|(id, value)| !ast.locals[**id].assigned() && is_new_table(value));
            new.extend(made.map(|(id, _)| *id));
        }
        let mut target = |target: &Expr| {
            if !of_new_table(target, &|id| new.contains(&id)) {
                names.extend(last_name(target));
            }
        };
        match &stat.kind {
            StatKind::Function { target: one, .. } | StatKind::Compound { target: one, .. } => target(one),
            StatKind::Assign { targets, .. } => targets.iter().for_each(target),
            _ => {}
        }
    });
    names
}

/// The names of all methods that are called, except those of a variable with a table that somebody knows.
fn run(ast: &Ast, is_known: &dyn Fn(LocalId) -> bool) -> HashSet<Name> {
    let mut names = HashSet::default();
    ast.main.body.each_expr(&mut |expr| {
        let ExprKind::Call(call) = &expr.kind else { return };
        if !matches!(call.func.kind, ExprKind::Local(id) if is_known(id)) {
            names.extend(call.method.as_ref().map(|(name, _)| Name::Text((&**name).into())));
        }
    });
    names
}

fn last_name(target: &Expr) -> Option<Name> {
    match &target.kind {
        ExprKind::Field(_, name, _) => Some(Name::Text((&**name).into())),
        ExprKind::Index(_, key) => Name::of(key),
        _ => None,
    }
}

struct Look<'t> {
    ast: &'t Ast,
    /// Knows the names that are worked out, as in `Modules["Shop" .. "Data"]`.
    flow: Option<&'t Flow>,
    /// These names, if there is no flow yet.
    names: RefCell<Vec<&'t Expr>>,
    /// What each variable always has.
    has: Vec<Option<(Root, Path)>>,
    /// The value that a variable gets when it is declared, if it is the only one.
    values: Vec<Option<&'t Expr>>,
    /// The variable or the table that the module returns.
    own: Option<&'t Expr>,
    node: Option<Node<'t>>,
    /// What this script itself reads of it.
    own_reads: Vec<Path>,
    /// The modules that were in there at some time.
    inner: Vec<usize>,
    /// Where it was in itself at some time.
    selves: Vec<Path>,
    /// What it gets while the module loads.
    own_writes: Vec<(Path, u32)>,
    /// What can happen to that at any time. It counts after everything that happens while the module loads.
    later: Vec<(Path, Act, u32)>,
    methods: Vec<Method>,
    quiet: Vec<(Path, Vec<(Path, Act)>)>,
    /// What the methods do with what others of them give: "self:list()[1] = 5".
    with_results: Vec<(Path, Act)>,
    /// The methods that give back what another one gives, as in "return self:with(part)".
    passes: Vec<(usize, Path, u32)>,
    needs: Vec<Need>,
    touches: Vec<(usize, Path, Act)>,
    reads: Vec<(usize, Path)>,
    results: Vec<(usize, Path)>,
    calls: Vec<(usize, Path, Vec<Kinds>)>,
    /// The call that is a statement of its own, so nobody wants what it gives.
    only_done: Option<&'t Expr>,
    writes: HashSet<Name>,
    /// The function that this is in, if it is one inside of the module.
    inside: Option<&'t Function>,
    /// The functions that give back something of a module, and the values that are that, by their address, and what.
    backs: Vec<(usize, usize, Path)>,
    aliases: Vec<(Path, usize, Path)>,
    is_asker: bool,
    is_loader: bool,
    is_runner: bool,
    is_wild: bool,
}

impl<'t> Look<'t> {
    fn new(ast: &'t Ast, flow: Option<&'t Flow>) -> Self {
        let count = ast.locals.len();
        Self {
            ast,
            flow,
            names: RefCell::default(),
            has: vec![None; count],
            values: vec![None; count],
            own: returned(ast),
            node: None,
            own_reads: Vec::new(),
            inner: Vec::new(),
            selves: Vec::new(),
            own_writes: Vec::new(),
            later: Vec::new(),
            methods: Vec::new(),
            quiet: Vec::new(),
            with_results: Vec::new(),
            passes: Vec::new(),
            needs: Vec::new(),
            touches: Vec::new(),
            reads: Vec::new(),
            results: Vec::new(),
            calls: Vec::new(),
            only_done: None,
            writes: HashSet::default(),
            inside: None,
            backs: Vec::new(),
            aliases: Vec::new(),
            is_asker: false,
            is_loader: false,
            is_runner: false,
            is_wild: false,
        }
    }

    fn all(&mut self) {
        self.block(&self.ast.main.body, true);
    }

    fn function(&mut self, func: &'t Function) {
        let around = self.inside.replace(func);
        self.block(&func.body, false);
        self.inside = around;
    }

    /// Whoever calls one of these functions of the module has something of another module.
    fn find_aliases(&mut self, node: Option<&Node<'t>>, own: &[(Path, Act)]) {
        let mut places = Vec::new();
        if let Some(node) = node {
            // An object whose class this is has its functions too, and nobody knows who has such an object.
            let is_class = matches!(node, Node::Table(fields, ..)
                if fields.iter().any(|(name, ..)| matches!(name, Name::Text(name) if name.starts_with("__"))));
            if !is_class {
                node.each_place(&mut Path::new(), &mut |path, at| places.push((path, at)));
            }
        }
        for (at, need, path) in std::mem::take(&mut self.backs) {
            let Some((place, _)) = places.iter().find(|(_, other)| *other == at) else {
                self.touch(need, path, Act::Leaks);
                continue;
            };
            let place = place.clone();
            if own.iter().any(|(path, act)| changes_result(&place, path, *act)) {
                self.touch(need, path.clone(), Act::Leaks);
            }
            self.aliases.push((place, need, path));
        }
    }

    fn own_node(&mut self) -> Option<Node<'t>> {
        self.follow_methods();
        let own = if self.backs.is_empty() {
            Vec::new()
        } else {
            let later = self.later.iter().map(|(path, act, _)| (path.clone(), *act)).chain(self.with_results.clone());
            later.chain(self.own_writes.iter().map(|(path, _)| (path.clone(), Act::Writes))).collect()
        };
        let node = self.last_node();
        self.find_aliases(node.as_ref(), &own);
        let mut left = HashSet::default();
        if let Some(node) = &node {
            node.each_module(&mut |need| _ = left.insert(need));
        }
        // Others can still get these from here, but nobody will see that any more.
        for need in std::mem::take(&mut self.inner) {
            if !left.contains(&need) {
                self.touch(need, Path::new(), Act::Leaks);
                self.read(&(Root::Need(need), vec![None]));
            }
        }
        // "M.Config.Speed" is something of the module Config.
        let mut reads = Vec::new();
        for path in std::mem::take(&mut self.own_reads) {
            if let Some(node) = &node {
                node.through(&path, None, &mut |need, path, _| reads.push((Root::Need(need), path)));
            }
        }
        reads.iter().for_each(|read| self.read(read));
        node
    }

    fn last_node(&mut self) -> Option<Node<'t>> {
        let mut node = self.node.take()?;
        for (path, act, at) in &std::mem::take(&mut self.later) {
            self.touch_inner(&node, path, *act);
            match act {
                Act::Writes => node.put(path, *at, Node::Open),
                _ => node.touch(path, *act),
            }
        }
        Some(node).filter(|node| !matches!(node, Node::Open))
    }

    /// What a method does with its object, it only does with the table if somebody calls it with that.
    fn follow_methods(&mut self) {
        let mut passes = std::mem::take(&mut self.passes);
        loop {
            let count = passes.len();
            passes.retain(|(method, path, _)| {
                let is_table = self.is_itself(path);
                if is_table {
                    self.selves.push(result_of(&self.methods[*method].place));
                }
                !is_table
            });
            if passes.len() == count {
                break;
            }
        }
        for (method, path, at) in passes {
            self.do_later(Root::This(method), path, Act::Leaks, at);
        }
        loop {
            self.follow_itself();
            let mut more = Vec::new();
            for method in self.methods.iter_mut().filter(|method| !method.is_run) {
                let is_it = |(path, act, _): &(Path, Act, u32)| *act == Act::Runs && *path == method.place;
                // Luau itself calls those that begin like this.
                let is_meta = matches!(method.place.last(), Some(Some(Name::Text(name))) if name.starts_with("__"));
                if is_meta || self.later.iter().any(is_it) {
                    method.is_run = true;
                    more.append(&mut method.does);
                }
            }
            if more.is_empty() {
                break;
            }
            self.later.append(&mut more);
        }
        self.later.retain(|(_, act, _)| *act != Act::Runs);
        for method in std::mem::take(&mut self.methods) {
            if !method.does.is_empty() {
                let does = method.does.into_iter().map(|(path, act, _)| (path, act)).collect();
                self.quiet.push((method.place, does));
            }
        }
    }

    /// Whether this can be the table itself, because it is in itself.
    fn is_itself(&self, path: &[Option<Name>]) -> bool {
        path.is_empty()
            || self.selves.iter().any(|inner| {
                !inner.is_empty() && path.strip_prefix(&inner[..]).is_some_and(|rest| self.is_itself(rest))
            })
    }

    /// Something happens to the table, or to the object of one of its methods, at any time from now on.
    fn do_later(&mut self, root: Root, path: Path, act: Act, at: u32) {
        let Root::This(method) = root else { return self.later.push((path, act, at)) };
        let is_of_result = path.contains(&Some(Name::Result));
        let is_only_object = match act {
            // Whoever writes a field by its name can have done that with the class before.
            Act::Writes => matches!(path[..], [] | [None]),
            Act::Leaks | Act::Spreads => path.is_empty(),
            Act::Runs => true,
        };
        if !is_of_result && !is_only_object {
            // An object of a class finds the tables of the class in itself.
            return self.later.push((path, act, at));
        }
        if is_of_result {
            self.with_results.push((path.clone(), act));
        }
        let does = &mut self.methods[method].does;
        if !does.iter().any(|(other, same, _)| *other == path && *same == act) {
            does.push((path, act, at));
        }
    }

    /// If the table is in itself, "M.Me.Speed = 1" writes "M.Speed".
    fn follow_itself(&mut self) {
        if self.selves.is_empty() {
            return;
        }
        let writes = self.own_writes.iter().map(|(path, at)| (path.clone(), Act::Writes, *at));
        let mut open: Vec<(Path, Act, u32)> = writes.chain(self.later.iter().cloned()).collect();
        while let Some((path, act, at)) = open.pop() {
            for inner in &self.selves {
                let Some((rest, Some(act))) = through_itself(inner, &path, Some(act)) else { continue };
                let one = (rest.to_vec(), act, at);
                if !self.later.contains(&one) {
                    self.later.push(one.clone());
                    open.push(one);
                }
            }
        }
    }

    fn block(&mut self, block: &'t Block, is_top: bool) {
        block.stats.iter().for_each(|stat| self.stat(stat, is_top));
    }

    /// Whether this variable is the table that the module returns.
    fn is_own(&self, id: LocalId) -> bool {
        matches!(self.own, Some(Expr { kind: ExprKind::Local(own), .. }) if *own == id)
    }

    fn stat(&mut self, stat: &'t Stat, is_top: bool) {
        match &stat.kind {
            StatKind::Local { vars, values } => {
                for (at, value) in values.iter().enumerate() {
                    match vars.get(at) {
                        Some(id) => self.declare(*id, value),
                        None => self.value(value, How::Reads),
                    }
                }
            }
            StatKind::LocalFunction { var, func } => {
                if self.is_own(*var) && !self.ast.locals[*var].assigned() {
                    self.node = Some(Node::Function(func));
                }
                self.function(func);
            }
            StatKind::Function { target, func } => {
                // "function M:add()" can be called with M itself, so what it does with "self" it does with M.
                let this = func.params.first().filter(|this| &*self.ast.locals[**this].name == "self");
                if let (ExprKind::Field(object, ..), Some(this)) = (&target.kind, this) {
                    if !self.ast.locals[*this].assigned() {
                        self.has[*this] = match self.chain(object) {
                            Some((Root::Own, path)) if path.is_empty() => {
                                let place = vec![last_name(target)];
                                let function = address(func);
                                self.methods.push(Method { place, function, does: Vec::new(), is_run: false });
                                Some((Root::This(self.methods.len() - 1), path))
                            }
                            object => object,
                        };
                    }
                }
                self.write(target, Some(Node::Function(func)), is_top);
                self.function(func);
            }
            StatKind::Assign { targets, values } => {
                let is_single = targets.len() == 1 && values.len() == 1;
                for (at, target) in targets.iter().enumerate() {
                    let is_own = matches!(self.chain(target), Some((Root::Own | Root::This(_), _)));
                    let node = values.first().filter(|_| is_single && is_own).map(|value| self.node(value, 0));
                    if node.is_none() {
                        if let Some(value) = values.get(at) {
                            self.value(value, How::Leaks);
                        }
                    }
                    self.write(target, node, is_top);
                }
                values.iter().skip(targets.len()).for_each(|value| self.value(value, How::Reads));
            }
            StatKind::Compound { target, value, .. } => {
                self.value(value, How::Reads);
                self.write(target, None, is_top);
            }
            StatKind::GenericFor { vars, values, body } => {
                let list = match &values[..] {
                    [value] => self.list_of(value),
                    _ => None,
                };
                match (list, vars.get(1)) {
                    // "for _, item in Config.Items": each round has one of them.
                    (Some((list, (root, mut path))), Some(var)) if !self.ast.locals[*var].assigned() => {
                        self.keys(list);
                        self.read(&(root, path.clone()));
                        path.push(None);
                        self.read(&(root, path.clone()));
                        self.has[*var] = Some((root, path));
                    }
                    _ => values.iter().for_each(|value| self.value(value, How::Spreads)),
                }
                self.block(body, false);
            }
            StatKind::Do(body) => self.block(body, is_top),
            StatKind::Call(expr) => {
                self.only_done = Some(expr);
                self.value(expr, How::Reads);
            }
            StatKind::Return(values) => {
                if let (Some(function), [value]) = (self.inside, &values[..]) {
                    if let Some((Root::Need(need), path)) = self.chain(value) {
                        self.keys(value);
                        self.read(&(Root::Need(need), path.clone()));
                        return self.backs.push((address(function), need, path));
                    }
                }
                let inside = self.inside.map(address);
                for value in values {
                    match (self.own, self.chain(value)) {
                        (Some(own), _) if std::ptr::eq(own, unfrozen(value)) => self.give(own),
                        (_, Some((Root::This(method), path))) if inside == Some(self.methods[method].function) => {
                            self.returns(method, path, value);
                        }
                        _ => self.value(value, How::Leaks),
                    }
                }
            }
            _ => stat.parts(&mut |part| match part {
                Part::Expr(expr) | Part::Maybe(expr) => self.value(expr, How::Reads),
                Part::Block(block) => self.block(block, false),
                _ => {}
            }),
        }
    }

    /// A method gives back its object, or something of it.
    fn returns(&mut self, method: usize, path: Path, value: &'t Expr) {
        if path.is_empty() {
            self.read(&(Root::Own, Path::new()));
            self.selves.push(result_of(&self.methods[method].place));
        } else if path.last() == Some(&Some(Name::Result)) {
            self.value(value, How::Reads);
            self.with_results.push((path.clone(), Act::Leaks));
            self.passes.push((method, path, value.span.start));
        } else {
            self.value(value, How::Leaks);
        }
    }

    /// The module gives this, and nobody inside of it can change it later.
    fn give(&mut self, value: &'t Expr) {
        if !matches!(value.kind, ExprKind::Local(id) if self.has[id].is_some() || self.node.is_some()) {
            self.node = Some(self.node(value, 0));
        }
    }

    fn declare(&mut self, id: LocalId, value: &'t Expr) {
        if self.ast.locals[id].assigned() {
            return self.value(value, How::Leaks);
        }
        self.values[id] = Some(value);
        if self.is_own(id) {
            let node = self.node(value, 0);
            match node {
                Node::Table(..) => self.has[id] = Some((Root::Own, Path::new())),
                // It gives another module on, and what it does with that, it does with that one.
                Node::Module(_) => self.has[id] = self.chain(value),
                _ => {}
            }
            self.node = Some(node);
            return;
        }
        match self.chain(value) {
            Some(chain) => {
                self.keys(value);
                self.read(&chain);
                self.has[id] = Some(chain);
            }
            None => self.value(value, How::Leaks),
        }
    }

    /// A value that the module gives. What others have too, such as a variable, can still be a number or a text.
    fn node(&mut self, value: &'t Expr, depth: usize) -> Node<'t> {
        match &unfrozen(value).kind {
            ExprKind::Table(items) if items.len() <= MANY && depth < DEEP => {
                let (mut fields, mut is_whole, mut count) = (Vec::<(Name, u32, Node)>::new(), true, 0.0);
                let mut has_own = false;
                for (at, item) in items.iter().enumerate() {
                    let (name, value) = match item {
                        TableItem::Positional(value) => {
                            count += 1.0;
                            is_whole &= at + 1 < items.len() || !value.is_multi();
                            (Name::number(count), value)
                        }
                        TableItem::Named(name, _, value) => (Some(Name::Text((&**name).into())), value),
                        TableItem::Keyed(key, value) => {
                            self.value(key, How::Leaks);
                            (Name::of(key), value)
                        }
                    };
                    let node = self.node(value, depth + 1);
                    match name {
                        Some(name) => {
                            fields.retain(|(other, ..)| *other != name);
                            fields.push((name, value.span.start, node));
                        }
                        None => {
                            node.each_self(&mut Path::new(), &mut |_| has_own = true);
                            is_whole = false;
                        }
                    }
                }
                if !is_whole {
                    // The field without a known name may be any of them.
                    fields.iter().for_each(|(_, _, node)| node.each_self(&mut Path::new(), &mut |_| has_own = true));
                    if has_own {
                        self.later.push((Path::new(), Act::Leaks, value.span.start));
                    }
                    fields.clear();
                }
                Node::Table(fields, is_whole, value.span.start, is_frozen(value))
            }
            ExprKind::Function(func) => {
                self.function(func);
                Node::Function(func)
            }
            _ => match self.chain(value) {
                Some((Root::Need(need), path)) if path.is_empty() => {
                    self.read(&(Root::Need(need), path));
                    self.inner.push(need);
                    Node::Module(need)
                }
                // "M.__index = M" is in many modules.
                Some((Root::Own, path)) if path.is_empty() => Node::Own,
                Some((root @ Root::Need(need), path)) => {
                    self.keys(value);
                    self.read(&(root, path.clone()));
                    self.backs.push((address(unfrozen(value)), need, path));
                    Node::Value(unfrozen(value))
                }
                _ => {
                    self.value(value, How::Leaks);
                    Node::Value(value)
                }
            },
        }
    }

    /// A field gets a value.
    fn write(&mut self, target: &'t Expr, node: Option<Node<'t>>, is_top: bool) {
        self.keys(target);
        let chain = self.chain(target);
        let is_known = match &chain {
            // What happens to these is written down apart from this.
            Some((Root::Own, path)) => !path.contains(&Some(Name::Result)),
            Some((Root::Need(need), path)) => {
                !self.needs[*need].steps.is_empty() && !path.contains(&Some(Name::Result))
            }
            Some((Root::This(_), _)) | None => false,
        };
        let is_new = |id: LocalId| !self.ast.locals[id].assigned() && self.values[id].is_some_and(is_new_table);
        if !is_known && !of_new_table(target, &is_new) {
            self.writes.extend(last_name(target));
        }
        match chain {
            Some((Root::Need(need), path)) => self.touch(need, path, Act::Writes),
            Some((root, path)) => {
                let at = target.span.start;
                if let Some(node) = &node {
                    node.each_self(&mut path.clone(), &mut |path| self.selves.push(path));
                }
                match (node, self.node.take()) {
                    (Some(node), Some(mut own)) if is_top && root == Root::Own => {
                        self.touch_inner(&own, &path, Act::Writes);
                        own.put(&path, at, node);
                        self.node = Some(own);
                        self.own_writes.push((path, at));
                    }
                    (_, own) => {
                        self.node = own;
                        self.do_later(root, path, Act::Writes, at);
                    }
                }
            }
            None => {
                if let ExprKind::Field(object, ..) | ExprKind::Index(object, _) = &target.kind {
                    self.value(object, How::Reads);
                }
            }
        }
    }

    fn touch(&mut self, need: usize, mut path: Path, mut act: Act) {
        // Only where such a result comes from matters, not what of it changes.
        if let Some(at) = path.iter().position(|name| *name == Some(Name::Result)) {
            path.truncate(at + 1);
            act = Act::Leaks;
            if self.needs[need].steps.is_empty() {
                self.is_asker = true;
                return;
            }
        }
        if self.needs[need].steps.is_empty() && act == Act::Runs {
            self.is_runner = true;
        } else if self.needs[need].steps.is_empty() {
            self.is_loader = true;
            self.is_wild |= act == Act::Writes && path.contains(&None);
        } else if !self.touches.contains(&(need, path.clone(), act)) {
            self.touches.push((need, path, act));
        }
    }

    /// The same for the modules that are in what this module gives.
    fn touch_inner(&mut self, node: &Node, path: &[Option<Name>], act: Act) {
        let mut all = Vec::new();
        node.through(path, Some(act), &mut |need, path, act| all.extend(act.map(|act| (need, path, act))));
        all.into_iter().for_each(|(need, path, act)| self.touch(need, path, act));
    }

    fn read(&mut self, (root, path): &(Root, Path)) {
        if let Root::Need(need) = root {
            let read = (*need, path.clone());
            if !self.needs[*need].steps.is_empty() && !self.reads.contains(&read) {
                self.reads.push(read);
            }
        } else if !self.own_reads.contains(path) {
            self.own_reads.push(path.clone());
        }
    }

    /// What is in the brackets on the way to a field.
    fn keys(&mut self, expr: &'t Expr) {
        match &expr.kind {
            ExprKind::Field(object, ..) | ExprKind::Group(object) => self.keys(object),
            ExprKind::Index(object, key) => {
                self.keys(object);
                self.value(key, How::Leaks);
            }
            ExprKind::Call(call) if !is_name(&call.func, self.ast, "require") => self.called(expr, call, How::Leaks),
            _ => {}
        }
    }

    /// The table that a loop goes through.
    fn list_of(&mut self, value: &'t Expr) -> Option<(&'t Expr, (Root, Path))> {
        let mut list = value;
        if let ExprKind::Call(call) = &value.ungrouped().kind {
            if let (ExprKind::Global(name), [inner]) = (&call.func.kind, &call.args[..]) {
                list = if matches!(&**name, "pairs" | "ipairs") { inner } else { return None };
            }
        }
        Some((list, self.chain(list)?))
    }

    fn called(&mut self, expr: &'t Expr, call: &'t Call, how: How) {
        let is_only_done = self.only_done.take().is_some_and(|only_done| std::ptr::eq(only_done, expr));
        // "Tools(1)" is wrong for a module that gives a table, whatever becomes of the result.
        let is_whole = matches!(call.func.kind, ExprKind::Local(_) | ExprKind::Call(_)) && call.method.is_none();
        if !is_only_done || is_whole {
            self.asks(call);
        }
        self.call(call, how);
    }

    /// If this is something of a module, what it is.
    fn chain(&mut self, expr: &'t Expr) -> Option<(Root, Path)> {
        let (object, name) = match &expr.kind {
            ExprKind::Local(id) => return self.has[*id].clone(),
            ExprKind::Group(inner) => return self.chain(inner),
            ExprKind::Call(call) if call.method.is_none() && is_name(&call.func, self.ast, "require") => {
                let module = call.args.first()?;
                return Some((Root::Need(self.need(module, &call.func)), Path::new()));
            }
            ExprKind::Call(call) => {
                let (root, mut path) = self.chain(&call.func)?;
                path.extend(call.method.as_ref().map(|(name, _)| Some(Name::Text((&**name).into()))));
                path.push(Some(Name::Result));
                return Some((root, path));
            }
            ExprKind::Field(object, name, _) => (object, Some(Name::Text((&**name).into()))),
            ExprKind::Index(object, key) => (object, Name::of(key)),
            _ => return None,
        };
        let (root, mut path) = self.chain(object)?;
        path.push(name);
        Some((root, path))
    }

    fn need(&mut self, module: &'t Expr, func: &Expr) -> usize {
        let (at, is_certain) = (func.span, matches!(func.kind, ExprKind::Global(_)));
        let mut steps = Vec::new();
        let base = self.way(module, &mut steps);
        if ways::is_nobody(&steps) {
            steps.clear();
        }
        ways::add_need(&mut self.needs, Need { base, steps, is_certain, is_folder: false, at: vec![at.start] })
    }

    /// The one name that this can be.
    fn name(&self, expr: &'t Expr) -> Option<Arc<str>> {
        let Some(flow) = self.flow else {
            if ways::is_made(expr) {
                self.names.borrow_mut().push(expr);
            }
            return ways::written(expr);
        };
        ways::name(expr, flow)
    }

    /// The names on the way to an object of the game.
    fn way(&self, expr: &'t Expr, steps: &mut Vec<Arc<str>>) -> Base {
        ways::Ways { value: &|id| self.values[id], name: &|expr| self.name(expr) }.to(expr, steps, 0)
    }

    fn value(&mut self, expr: &'t Expr, how: How) {
        if let Some((root, path)) = self.chain(expr) {
            let is_only_done = self.only_done.is_some_and(|only_done| std::ptr::eq(only_done, expr));
            self.keys(expr);
            if is_only_done {
                return;
            }
            self.read(&(root, path.clone()));
            let act = match how {
                How::Reads => return,
                How::Spreads => Act::Spreads,
                How::Leaks => Act::Leaks,
            };
            match root {
                Root::Need(need) => self.touch(need, path, act),
                _ => self.do_later(root, path, act, expr.span.start),
            }
            return;
        }
        match &expr.kind {
            ExprKind::Group(inner) => self.value(inner, how),
            ExprKind::Let(id, inner) => self.declare(*id, inner),
            ExprKind::Field(object, ..) => self.value(object, How::Reads),
            ExprKind::Index(object, key) => {
                self.value(object, How::Reads);
                self.value(key, How::Leaks);
            }
            ExprKind::Binary(BinOp::And | BinOp::Or, a, b) => {
                self.value(a, how);
                self.value(b, how);
            }
            ExprKind::IfElse(parts) => {
                let [cond, yes, no] = &**parts;
                self.value(cond, How::Reads);
                self.value(yes, how);
                self.value(no, how);
            }
            ExprKind::Function(func) => self.function(func),
            ExprKind::Table(items) => {
                for item in items {
                    match item {
                        TableItem::Positional(value) | TableItem::Named(_, _, value) => self.value(value, How::Leaks),
                        TableItem::Keyed(key, value) => {
                            self.value(key, How::Leaks);
                            self.value(value, How::Leaks);
                        }
                    }
                }
            }
            ExprKind::Call(call) => self.called(expr, call, how),
            ExprKind::Global(name) if &**name == "require" => {
                // "pcall(require, module)": whoever has it can load anything.
                self.is_loader |= how == How::Leaks;
            }
            _ => expr.parts(&mut |part| {
                if let Part::Expr(inner) | Part::Maybe(inner) = part {
                    self.value(inner, How::Reads);
                }
            }),
        }
    }

    /// A call whose result somebody wants.
    fn asks(&mut self, call: &'t Call) {
        let Some((Root::Need(need), mut path)) = self.chain(&call.func) else { return };
        path.extend(call.method.as_ref().map(|(name, _)| Some(Name::Text((&**name).into()))));
        if !self.results.iter().any(|(other, same)| *other == need && *same == path) {
            self.results.push((need, path));
        }
    }

    /// What a function of another module gets here.
    fn gives_to(&mut self, call: &'t Call) {
        let (Some(flow), Some((Root::Need(need), mut path))) = (self.flow, self.chain(&call.func)) else { return };
        let mut kinds = Vec::new();
        if let Some((name, _)) = &call.method {
            path.push(Some(Name::Text((&**name).into())));
            // The object.
            kinds.push(ANY);
        }
        // Somebody looks at the module anyway if it gives this function first.
        if path.contains(&Some(Name::Result)) {
            return;
        }
        kinds.extend(call.args.iter().map(|arg| match &arg.ungrouped().kind {
            ExprKind::Nil => NIL,
            ExprKind::Bool(_) => TRUE | FALSE,
            ExprKind::Number(_) => NUMBER,
            ExprKind::Str(_) | ExprKind::Interp(..) => TEXT,
            ExprKind::Table(_) => TABLE,
            ExprKind::Function(_) => FUNCTION,
            _ => flow.value(arg).map(|value| value.kinds).filter(|kinds| *kinds != 0).unwrap_or(ANY),
        }));
        kinds.push(if call.args.last().is_some_and(Expr::is_multi) { ANY } else { NILS });
        let one = (need, path, kinds);
        if !self.calls.contains(&one) {
            self.calls.push(one);
        }
    }

    fn call(&mut self, call: &'t Call, how: How) {
        self.gives_to(call);
        if call.method.is_some() {
            // A method of the module itself is looked at there. Anything else can change what is in front of it.
            let whole = self.chain(&call.func).filter(|(_, path)| path.is_empty());
            let is_whole = whole.is_some();
            if let (Some((root, _)), Some((name, _))) = (whole, &call.method) {
                let method = vec![Some(Name::Text((&**name).into()))];
                self.read(&(root, method.clone()));
                match root {
                    Root::Need(need) => self.touch(need, method, Act::Runs),
                    _ => self.do_later(root, method, Act::Runs, call.func.span.start),
                }
            }
            self.value(&call.func, if is_whole { How::Reads } else { How::Leaks });
            return call.args.iter().for_each(|arg| self.value(arg, How::Leaks));
        }
        self.value(&call.func, How::Reads);
        let library = match &call.func.kind {
            ExprKind::Global(name) => name.to_string(),
            ExprKind::Field(library, name, _) => match &library.kind {
                ExprKind::Global(library) => format!("{library}.{name}"),
                _ => String::new(),
            },
            _ => String::new(),
        };
        if library == "rawset" {
            self.writes.extend(call.args.get(1).and_then(Name::of));
        }
        for (at, arg) in call.args.iter().enumerate() {
            let how = match (&*library, at) {
                (
                    "type" | "typeof" | "tostring" | "tonumber" | "print" | "warn" | "rawlen" | "rawget" | "rawequal"
                    | "require" | "wait" | "task.wait" | "table.find" | "table.concat" | "table.maxn"
                    | "table.isfrozen",
                    _,
                ) => How::Reads,
                // They give back the first argument.
                ("assert" | "table.freeze", 0) => how,
                ("assert", _) => How::Reads,
                ("pairs" | "ipairs" | "next" | "unpack" | "table.unpack" | "table.clone", 0) => How::Spreads,
                // "setmetatable({}, M)" makes an object of the class M.
                ("setmetatable", 1) => How::Reads,
                (name, _) if name.starts_with("math.") || name.starts_with("string.") => How::Reads,
                _ => How::Leaks,
            };
            self.value(arg, how);
        }
    }
}

impl<'t> Node<'t> {
    fn each_value(&self, tell: &mut dyn FnMut(&'t Expr)) {
        match self {
            Self::Value(expr) => tell(expr),
            Self::Table(fields, ..) => fields.iter().for_each(|(_, _, node)| node.each_value(tell)),
            Self::Function(_) | Self::Module(_) | Self::Own | Self::Open => {}
        }
    }

    /// Where each value is, by its address, and what each function gives back.
    fn each_place(&self, path: &mut Path, tell: &mut dyn FnMut(Path, usize)) {
        match self {
            Self::Function(func) => tell(result_of(path), address(*func)),
            Self::Value(value) => tell(path.clone(), address(*value)),
            Self::Table(fields, ..) => {
                for (name, _, node) in fields {
                    path.push(Some(name.clone()));
                    node.each_place(path, tell);
                    path.pop();
                }
            }
            _ => {}
        }
    }

    fn each_module(&self, tell: &mut dyn FnMut(usize)) {
        match self {
            Self::Module(need) => tell(*need),
            Self::Table(fields, ..) => fields.iter().for_each(|(_, _, node)| node.each_module(tell)),
            _ => {}
        }
    }

    /// Tells where the whole table is in here. `path` leads here.
    fn each_self(&self, path: &mut Path, tell: &mut dyn FnMut(Path)) {
        match self {
            Self::Own => tell(path.clone()),
            Self::Table(fields, ..) => {
                for (name, _, node) in fields {
                    path.push(Some(name.clone()));
                    node.each_self(path, tell);
                    path.pop();
                }
            }
            _ => {}
        }
    }

    /// Tells what happens to the modules in here, if this happens to it. Without an act, something is only read.
    fn through(&self, path: &[Option<Name>], act: Option<Act>, tell: &mut dyn FnMut(usize, Path, Option<Act>)) {
        match (self, path) {
            // Another value in the place of a module changes nothing in the module.
            (Self::Module(_), []) if act == Some(Act::Writes) => {}
            (Self::Module(need), _) => tell(*need, path.to_vec(), act),
            (Self::Table(fields, ..), []) if matches!(act, Some(Act::Leaks | Act::Spreads)) => {
                fields.iter().for_each(|(_, _, inner)| inner.through(&[], Some(Act::Leaks), tell));
            }
            (Self::Table(fields, ..), [name, rest @ ..]) => {
                let is_it = |other: &Name| name.as_ref().is_none_or(|name| name == other);
                for (_, _, inner) in fields.iter().filter(|(other, ..)| is_it(other)) {
                    inner.through(rest, act, tell);
                }
            }
            _ => {}
        }
    }

    fn put(&mut self, path: &[Option<Name>], at: u32, node: Self) {
        let Self::Table(fields, is_whole, ..) = self else { return };
        match path {
            [] => *self = Self::Open,
            [Some(name)] => match fields.iter().position(|(other, ..)| other == name) {
                Some(field) => (fields[field].1, fields[field].2) = (at, node),
                None if fields.len() < MANY => fields.push((name.clone(), at, node)),
                None => {
                    fields.clear();
                    *is_whole = false;
                }
            },
            [None] => {
                fields.clear();
                *is_whole = false;
            }
            [name, rest @ ..] => {
                let is_it = |other: &Name| name.as_ref().is_none_or(|name| name == other);
                match fields.iter_mut().find(|(other, ..)| is_it(other)) {
                    Some((_, _, inner)) if name.is_some() => inner.put(rest, at, node),
                    _ if name.is_none() => {
                        fields.iter_mut().for_each(|(_, _, inner)| inner.put(rest, at, Self::Open));
                    }
                    _ => {}
                }
            }
        }
    }

    fn touch(&mut self, path: &[Option<Name>], act: Act) {
        if let [name, rest @ ..] = path {
            let Self::Table(fields, ..) = self else { return };
            let is_it = |other: &Name| name.as_ref().is_none_or(|name| name == other);
            fields.iter_mut().filter(|(other, ..)| is_it(other)).for_each(|(_, _, inner)| inner.touch(rest, act));
            return;
        }
        match (self, act) {
            (this @ Self::Table(..), Act::Leaks) => *this = Self::Open,
            (Self::Table(fields, ..), Act::Spreads) => {
                fields.iter_mut().for_each(|(_, _, inner)| inner.touch(&[], Act::Leaks));
            }
            _ => {}
        }
    }
}

/// The functions that the script puts into tables of its variables, as in `function Door:open()`.
#[derive(Default)]
struct Methods<'t> {
    /// The table of each one.
    classes: HashMap<FunctionId, (LocalId, &'t Function)>,
    /// Nothing for a name that is there twice.
    by_name: HashMap<(LocalId, Rc<str>), Option<FunctionId>>,
}

impl<'t> Methods<'t> {
    fn of(ast: &'t Ast) -> Self {
        let mut all = Self::default();
        ast.main.body.each_stat(&mut |stat| {
            let StatKind::Function { target, func } = &stat.kind else { return };
            let ExprKind::Field(object, name, _) = &target.kind else { return };
            let ExprKind::Local(id) = object.kind else { return };
            all.classes.insert(func.id, (id, func));
            all.by_name.entry((id, name.clone())).and_modify(|one| *one = None).or_insert(Some(func.id));
        });
        all
    }
}

/// Makes what other scripts can have out of the tree.
struct Make<'t> {
    /// Nothing if it isn't text.
    source: &'t str,
    /// What the text of each line comes to, once somebody asked.
    hashed: RefCell<HashMap<u32, u64>>,
    ast: &'t Ast,
    flow: &'t Flow,
    lines: LineMap,
    script: usize,
    /// The variable with the table that the module gives, if there is one.
    table: Option<LocalId>,
    functions: Option<(Functions<'t>, Doing<'t>)>,
    methods: Option<Methods<'t>>,
    plain: Option<Plain<'t>>,
    /// How many functions this is in: one can give another one.
    depth: usize,
}

impl<'t> Make<'t> {
    fn all(mut self, node: &Node<'t>) -> Gift {
        self.gift(node)
    }

    fn place(&self, at: u32) -> Place {
        let line = self.lines.line(at);
        // A line can have a whole game in it, and thousands of fields.
        let text = *self.hashed.borrow_mut().entry(line).or_insert_with(|| {
            let mut hasher = DefaultHasher::new();
            self.lines.text(self.source, line).trim().hash(&mut hasher);
            hasher.finish()
        });
        Place { script: self.script, line, text }
    }

    fn gift(&mut self, node: &Node<'t>) -> Gift {
        match node {
            Node::Value(expr) => self.value(expr),
            Node::Function(function) => self.function(function.id),
            Node::Module(need) => Gift::Module(*need),
            Node::Own | Node::Open => Gift::ANYTHING,
            Node::Table(fields, is_whole, at, is_frozen) => {
                let fields = fields
                    .iter()
                    .map(|(name, at, node)| (name.clone(), Field { gift: self.gift(node), place: self.place(*at) }));
                let fields = fields.collect();
                Gift::Table(Gifts::new(fields, !is_whole, self.place(*at)).frozen(*is_frozen).into())
            }
        }
    }

    fn value(&mut self, expr: &Expr) -> Gift {
        let value = match &expr.ungrouped().kind {
            // "render = nil :: any" says that somebody else fills this in, also if nobody here does.
            ExprKind::Nil if self.ast.casts.contains_key(&expr.ungrouped().span) => Value::ALL,
            ExprKind::Nil => Value::kinds(NIL),
            ExprKind::Bool(is) => Value::bool(*is),
            ExprKind::Number(number) => Value::number(*number),
            ExprKind::Str(text) => Value::text(text.clone()),
            ExprKind::Global(_) | ExprKind::Field(..) if self.flow.is_builtin_function(expr) => Value::kinds(FUNCTION),
            _ => self.flow.gives(expr).cloned().unwrap_or(Value::ALL),
        };
        self.known(&value.given())
    }

    fn known(&mut self, value: &Value) -> Gift {
        if value.is_none() {
            return Gift::ANYTHING;
        }
        if let Some(number) = value.single_number() {
            return Gift::Number(number);
        }
        if let Some(text) = value.single_text().filter(|text| text.len() <= LONG_TEXT) {
            return Gift::Text((&**text).into());
        }
        match &value.what {
            What::Function(id) if value.is(FUNCTION) => self.function(*id as usize),
            What::Import(import) if value.is(TABLE) => Gift::Table(import.gifts.clone()),
            What::Foreign(foreign) if value.is(FUNCTION) => Gift::Function(foreign.snippet.clone()),
            What::Gives(gives) if value.is(FUNCTION) => Gift::Gives(gives.results.clone()),
            What::Fresh(shape) if value.is(TABLE) => self.new_table(shape),
            What::Fresh(_) | What::Import(_) if value.can(TABLE) => {
                let table = Value { kinds: TABLE, what: value.what.clone() };
                match self.known(&table) {
                    Gift::Some(_) => Gift::Some(value.kinds),
                    gift => Gift::Or(value.kinds & !TABLE, gift.into()),
                }
            }
            _ => Gift::Some(value.kinds),
        }
    }

    /// A table that a function made for whoever called it.
    fn new_table(&mut self, shape: &Shape) -> Gift {
        let place = Place { script: self.script, line: 0, text: 0 };
        let class = match &shape.class {
            None => None,
            Some(class) if class.of.is_some() && class.of == self.table.map(|id| id as u32) => Some(Class::Own),
            Some(class) => match self.new_table(class) {
                Gift::New(gifts) => Some(Class::Table(gifts)),
                _ => return Gift::Some(TABLE),
            },
        };
        if shape.fields.len() > MANY || self.depth >= DEEP_FUNCTIONS {
            return Gift::Some(TABLE);
        }
        self.depth += 1;
        let mut fields = Vec::new();
        for (key, value) in &shape.fields {
            let name = match key {
                Key::Text(text) => std::str::from_utf8(text).ok().map(|text| Name::Text(text.into())),
                Key::Number(bits) => Some(Name::Number(*bits)),
            };
            if let Some(name) = name {
                fields.push((name, Field { gift: self.known(value), place }));
            }
        }
        self.depth -= 1;
        let is_open = !shape.rest.is(NILS) || shape.list.is_some() || fields.len() < shape.fields.len();
        Gift::New(Gifts::new(fields, is_open, place).behind(class).into())
    }

    fn function(&mut self, id: FunctionId) -> Gift {
        if self.depth >= DEEP_FUNCTIONS {
            return Gift::Some(FUNCTION);
        }
        self.depth += 1;
        let gives = self.results(id).map(Arc::new);
        let gift = match (self.snippet(id), gives) {
            (Some(snippet), gives) => Gift::Function(snippet.giving(gives).into()),
            (None, Some(gives)) => Gift::Gives(gives),
            _ => Gift::Some(FUNCTION),
        };
        self.depth -= 1;
        gift
    }

    /// What a function gives back, and what it does with its object.
    fn results(&mut self, id: FunctionId) -> Option<Results> {
        let flow = self.flow;
        let returns = flow.returns(id)?;
        let mut names = Vec::new();
        let on_self = self.on_self(id, &mut names, &mut Vec::new()).then(|| {
            names.sort_unstable();
            names.dedup();
            names
        });
        let gives_self = on_self.as_ref().and_then(|_| self.gives_self(id, &mut Vec::new()).ok().flatten());
        let plain = self.plain.get_or_insert_with(|| Plain::new(self.ast, self.flow));
        let needs = plain.functions[id].map_or(Vec::new(), |func| {
            let needs = Needs::new(&*plain).of(func);
            let count = needs.iter().rposition(Option::is_some).map_or(0, |last| last + 1);
            needs[..count].iter().map(|need| need.as_ref().map_or(ANY, |need| need.kinds)).collect()
        });
        if needs.is_empty() && on_self.is_none() && returns.first.iter().all(Value::is_any) {
            return None;
        }
        let mut case = |case: &[Value; RESULTS]| case.each_ref().map(|value| self.known(value));
        let first = case(&returns.first);
        // One case says no more than all of them.
        let cases = if returns.cases.len() > 1 { returns.cases.iter().map(case).collect() } else { Vec::new() };
        Some(Results::new(first, cases, on_self, gives_self, needs))
    }

    /// Collects the fields that a method uses of its object. Tells whether it does nothing else with it.
    fn on_self(&mut self, id: FunctionId, names: &mut Vec<OnSelf>, seen: &mut Vec<FunctionId>) -> bool {
        if seen.contains(&id) {
            return true;
        }
        seen.push(id);
        let methods = self.methods.get_or_insert_with(|| Methods::of(self.ast));
        let Some(&(class, func)) = methods.classes.get(&id) else { return false };
        let Some(this) = func.params.first().copied() else { return false };
        let local = &self.ast.locals[this];
        if local.assigned() || local.reads.iter().any(|read| read.in_type) {
            return false;
        }
        // What a function inside of it does can happen at any later time.
        let is_later = |expr: &Expr| local.reads.iter().any(|read| read.function != id && read.span == expr.span);
        let is_this = |expr: &Expr| matches!(expr.kind, ExprKind::Local(id) if id == this);
        // The places where only a field of it is used, or where it goes back to whoever called.
        let fine = Cell::new(0);
        let mut called: Vec<Rc<str>> = Vec::new();
        // Those of them whose result somebody uses.
        let mut kept: Vec<Rc<str>> = Vec::new();
        // Whoever gets the result of these does nothing with it.
        let ends = RefCell::new(HashSet::default());
        func.body.each_return(&mut |values| match values {
            [Expr { kind: ExprKind::Call(_), span }] => _ = ends.borrow_mut().insert(*span),
            [first, ..] if is_this(first) => fine.set(fine.get() + 1),
            _ => {}
        });
        let is_known = Cell::new(true);
        let written = RefCell::new(HashSet::default());
        func.body.walk(
            &mut |stat| {
                let target = |target: &Expr| match &target.kind {
                    ExprKind::Field(object, name, _) if is_this(object) => {
                        written.borrow_mut().insert(name.clone());
                        is_known.set(is_known.get() && !is_later(object));
                    }
                    ExprKind::Index(object, _) if is_this(object) => is_known.set(false),
                    _ => {}
                };
                match &stat.kind {
                    StatKind::Function { target: one, .. } | StatKind::Compound { target: one, .. } => target(one),
                    StatKind::Assign { targets, .. } => targets.iter().for_each(target),
                    StatKind::Call(expr) => _ = ends.borrow_mut().insert(expr.span),
                    _ => {}
                }
                stat.parts(&mut |part| {
                    if let Part::Target(Expr { kind: ExprKind::Field(object, ..), .. }) = part {
                        fine.set(fine.get() + usize::from(is_this(object)));
                    }
                });
            },
            &mut |expr| match &expr.kind {
                ExprKind::Field(object, name, _) if is_this(object) => {
                    fine.set(fine.get() + 1);
                    names.push(OnSelf { name: (&**name).into(), is_written: false });
                }
                ExprKind::Call(call) if is_this(&call.func) => {
                    fine.set(fine.get() + 1);
                    if let Some((name, _)) = &call.method {
                        called.push(name.clone());
                        if !ends.borrow().contains(&expr.span) {
                            kept.push(name.clone());
                        }
                    }
                    is_known.set(is_known.get() && call.method.is_some() && !is_later(&call.func));
                }
                _ => {}
            },
        );
        let written = written.into_inner();
        names.extend(written.into_iter().map(|name| OnSelf { name: (&*name).into(), is_written: true }));
        let find = |name: &Rc<str>| methods.by_name.get(&(class, name.clone())).copied().flatten();
        let inner: Option<Vec<FunctionId>> = called.iter().map(find).collect();
        let kept: Vec<FunctionId> = kept.iter().filter_map(find).collect();
        // In "self.count += 1", it is read and written at once.
        let is_all = fine.get() >= local.reads.len() && is_known.get();
        is_all
            && inner.is_some_and(|inner| inner.into_iter().all(|id| self.on_self(id, names, seen)))
            && self.gives_self(id, &mut Vec::new()).is_ok()
            && kept.into_iter().all(|id| self.gives_self(id, &mut Vec::new()) == Ok(None))
    }

    /// Whether a method gives back its own object, and what else it can give then: see [`Results::gives_self`]. An error
    /// if nobody can tell what comes out.
    fn gives_self(&mut self, id: FunctionId, seen: &mut Vec<FunctionId>) -> Result<Option<Kinds>, ()> {
        if seen.contains(&id) {
            return Err(());
        }
        seen.push(id);
        let methods = self.methods.get_or_insert_with(|| Methods::of(self.ast));
        let &(class, func) = methods.classes.get(&id).ok_or(())?;
        let this = func.params.first().copied().ok_or(())?;
        let is_this = |expr: &Expr| matches!(expr.kind, ExprKind::Local(id) if id == this);
        let is_last = matches!(func.body.stats.last(), Some(Stat { kind: StatKind::Return(_), .. }));
        let (mut is_given, mut others, mut is_open) = (false, if is_last { 0 } else { NIL }, false);
        let mut called = Vec::new();
        func.body.each_return(&mut |values| {
            let Some(first) = values.first() else { return others |= NIL };
            match &first.kind {
                _ if is_this(first) => is_given = true,
                ExprKind::Nil => others |= NIL,
                ExprKind::Bool(is) => others |= if *is { TRUE } else { FALSE },
                ExprKind::Number(_) => others |= NUMBER,
                ExprKind::Str(_) => others |= TEXT,
                ExprKind::Call(call) if is_this(&call.func) && values.len() == 1 => match &call.method {
                    Some((name, _)) => called.push(methods.by_name.get(&(class, name.clone())).copied().flatten()),
                    None => is_open = true,
                },
                _ => is_open = true,
            }
        });
        for inner in called {
            match self.gives_self(inner.ok_or(())?, seen)? {
                Some(more) => {
                    is_given = true;
                    others |= more;
                }
                None => is_open = true,
            }
        }
        match (is_given, is_open) {
            (true, true) => Err(()),
            (true, false) => Ok(Some(others)),
            (false, _) => Ok(None),
        }
    }

    /// Cuts out a function, if it is one that a closed room would run.
    fn snippet(&mut self, id: FunctionId) -> Option<Snippet> {
        let functions =
            self.functions.get_or_insert_with(|| (Functions::new(self.ast), Doing::with(self.ast, self.flow)));
        let piece = functions.0.piece(id)?;
        let is_small = piece.functions.iter().all(|(_, one)| (one.span.end - one.span.start) as usize <= LONG_FUNCTION);
        let effects = if is_small && piece.operations.iter().all(|name| is_known(name)) {
            functions.1.function(id)
        } else {
            return None;
        };
        if effects & !(effects::FAILS | effects::HIDDEN) != 0 {
            return None;
        }
        let mut names: HashSet<&str> = HashSet::default();
        let mut source = String::new();
        let mut known = Vec::new();
        let mut own = None;
        for local in &piece.known {
            let name = &*self.ast.locals[*local].name;
            // Two variables with one name would be one here.
            if !names.insert(name) {
                return None;
            }
            source += &format!("local {name}\n");
            if self.table == Some(*local) {
                let fields = piece.fields_of(*local)?;
                own = Some((name.into(), fields.into_iter().map(|name| Name::Text(name.into())).collect()));
                continue;
            }
            let value = self.flow.always(*local)?.clone();
            let value = value.given();
            let gift = self.constant(&value).or_else(|| self.part(&value, &piece.fields_of(*local)?))?;
            known.push((name.into(), gift));
        }
        let mut lines = Vec::new();
        for (local, function) in &piece.functions {
            let text = self.source.get(function.span.start as usize..function.span.end as usize)?;
            let rest = &text[text.find('(')? + 1..];
            let name = match local {
                Some(local) => &*self.ast.locals[*local].name,
                None => "",
            };
            if local.is_some() && !names.insert(name) {
                return None;
            }
            let head = if local.is_some() { format!("local function {name}(") } else { "return function(".into() };
            source += &head;
            if function.is_method {
                source += if function.params.len() > 1 { "self, " } else { "self" };
            }
            let start = function.span.start + (text.len() - rest.len()) as u32;
            lines.push((source.len() as u32, self.lines.line(start)));
            source += rest;
            source.push('\n');
        }
        if let Some((Some(local), _)) = piece.functions.last() {
            source += &format!("return {}", self.ast.locals[*local].name);
        }
        let mut hasher = DefaultHasher::new();
        (&source, &lines, self.script, &own).hash(&mut hasher);
        for (_, gift) in &known {
            gift.write(&mut hasher);
        }
        let (source, script, print) = (source.into(), self.script, hasher.finish());
        Some(Snippet { source, known, own, script, lines, gives: None, print })
    }

    /// A table that only has these fields, for a function that needs no others.
    fn part(&mut self, value: &Value, names: &[&str]) -> Option<Gift> {
        let What::Fixed(shape) = &value.what else { return None };
        if !value.is(TABLE) || !shape.rest.is(NILS) {
            return None;
        }
        let place = Place { script: self.script, line: 0, text: 0 };
        let mut fields = Vec::new();
        for name in names {
            let key = Key::Text(name.as_bytes().into());
            if let Some((_, value)) = shape.fields.iter().find(|(other, _)| *other == key) {
                fields.push((Name::Text((*name).into()), Field { gift: self.constant(value)?, place }));
            }
        }
        Some(Gift::Table(Gifts::new(fields, false, place).into()))
    }

    /// The same as [`Self::known`], if there is exactly one such value.
    fn constant(&mut self, value: &Value) -> Option<Gift> {
        match &value.what {
            _ if value.is(NILS) => Some(Gift::Some(NIL)),
            _ if value.is(TRUE) || value.is(FALSE) => Some(Gift::Some(value.kinds)),
            What::Fixed(shape) if value.is(TABLE) && shape.rest.is(NILS) => {
                let place = Place { script: self.script, line: 0, text: 0 };
                let mut fields = Vec::new();
                for (key, value) in &shape.fields {
                    let name = match key {
                        Key::Text(text) => Name::Text(std::str::from_utf8(text).ok()?.into()),
                        Key::Number(bits) => Name::Number(*bits),
                    };
                    fields.push((name, Field { gift: self.constant(value)?, place }));
                }
                Some(Gift::Table(Gifts::new(fields, false, place).into()))
            }
            What::Import(import) if value.is(TABLE) => {
                is_constant(&Gift::Table(import.gifts.clone())).then(|| Gift::Table(import.gifts.clone()))
            }
            _ => match self.known(value) {
                gift @ (Gift::Number(_) | Gift::Text(_)) => Some(gift),
                _ => None,
            },
        }
    }
}

/// Whether there is exactly one such value, and it has no functions in it.
fn is_constant(gift: &Gift) -> bool {
    match gift {
        Gift::Some(kinds) => matches!(*kinds, NIL | TRUE | FALSE),
        Gift::Number(_) | Gift::Text(_) => true,
        Gift::Table(gifts) => !gifts.is_open && gifts.fields.iter().all(|(_, field)| is_constant(&field.gift)),
        Gift::Function(_) | Gift::Gives(_) | Gift::New(_) | Gift::Or(..) | Gift::Module(_) => false,
    }
}
