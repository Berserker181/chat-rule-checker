//! The fixed ways to things in the game that scripts write, such as `workspace.Door.Handle`. This program doesn't know
//! what is in the game besides the scripts, so the plugin looks whether each way leads somewhere.
//!
//! What may be missing is left out: what is asked for with `FindFirstChild`, what is inside of `pcall`, and every name
//! that some script gives to a thing.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::ast::{Ast, BinOp, Call, Expr, ExprKind, LocalId, Stat, StatKind};
use crate::budget::{self, Budget, Over};
use crate::diag::LineMap;
use crate::game::{on_all_cores, STACK};
use crate::parser::{self, Parsed};
use crate::quick;
use crate::ways::{self, Base};

/// Names for names further than this aren't followed.
const DEEP: usize = 8;
/// A beginning such as "Door" of `"Door" .. number` has to be this long to say anything.
const SHORTEST: usize = 2;

/// The places whose contents don't come from the running game.
const PLACES: [&str; 11] = [
    "Workspace",
    "ReplicatedStorage",
    "ReplicatedFirst",
    "ServerStorage",
    "ServerScriptService",
    "StarterGui",
    "StarterPack",
    "StarterPlayer",
    "Lighting",
    "SoundService",
    "Teams",
];

/// A name on a way.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub name: Arc<str>,
    /// It can only be a child, and no property: `WaitForChild("Door")`.
    pub is_child: bool,
    /// Where in the text the way up to this name ends.
    pub at: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Path {
    pub base: Base,
    pub steps: Vec<Step>,
    /// So many of them are behind a variable, and are asked for where it gets its value.
    pub before: usize,
    pub line: u32,
    /// Written as a text: `require("./Shop")`.
    pub is_text: bool,
}

/// What one script says.
#[derive(Default, Debug, PartialEq)]
pub struct Found {
    pub paths: Vec<Path>,
    /// Names that may be missing, or that a thing may get here: all texts that aren't on a way themselves.
    named: HashSet<Arc<str>>,
    /// The same, for names that begin like this.
    begins: HashSet<Arc<str>>,
    /// Only [`uses`] looks for these.
    pub uses: Uses,
}

/// What a script does with the things that it goes to.
#[derive(Default, Debug, PartialEq)]
pub struct Uses {
    /// What each "require" loads. Errors aren't caught there.
    pub loaded: Vec<Path>,
    /// What a field or method is asked of, with its name: `script.Shop.open`, `script.Shop:Open()`.
    pub asked: Vec<(Path, Arc<str>)>,
    /// What gets another parent, and which one. Nothing for what isn't known.
    pub moved: Vec<(Option<Path>, Option<Path>)>,
    /// Names that a thing gets, `tool.Name = "Sword"`, or that are only looked for: `Tools:FindFirstChild("Sword")`.
    pub names: HashSet<Arc<str>>,
}

/// The names that some script writes as a text, or gives to a thing. Something with such a name can be missing.
#[derive(Default)]
pub struct Named<'f> {
    whole: HashSet<&'f str>,
    begins: HashSet<&'f str>,
}

impl<'f> Named<'f> {
    pub fn new(all: impl Iterator<Item = &'f Found> + Clone) -> Self {
        let whole = all.clone().flat_map(|found| &found.named).map(|name| &**name).collect();
        Self { whole, begins: all.flat_map(|found| &found.begins).map(|name| &**name).collect() }
    }

    pub fn has(&self, name: &str) -> bool {
        let ends = name.char_indices().map(|(at, _)| at).filter(|at| *at >= SHORTEST);
        self.whole.contains(name)
            || !self.begins.is_empty() && ends.chain([name.len()]).any(|at| self.begins.contains(&name[..at]))
    }
}

/// A way that has to lead somewhere.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    pub script: usize,
    pub line: u32,
    /// The steps as a text: "game" or "script", and then each name with "." or ":" in front.
    pub way: String,
    pub steps: Vec<Step>,
    pub base: Base,
    pub before: usize,
}

/// What is known about each script, so that only those that changed are read again.
#[derive(Default)]
pub struct Lookups {
    known: HashMap<usize, (Arc<str>, Arc<Found>)>,
}

impl Lookups {
    /// The ways in these scripts. Each script has a number, and its text.
    pub fn ask(&mut self, scripts: &[(usize, Arc<str>)], budget: &Arc<Budget>) -> Vec<Asked> {
        self.read(scripts, budget);
        let all = || self.known.values().map(|(_, found)| found);
        let named = Named::new(all().map(|found| &**found));
        let mut asked: Vec<Asked> = Vec::new();
        for (number, _) in scripts {
            // A script often writes the same way in many lines. The first one is enough.
            let mut seen = HashSet::new();
            for path in &self.known.get(number).map(|(_, found)| found.clone()).unwrap_or_default().paths {
                let sure = path.steps.iter().take_while(|step| !named.has(&step.name)).count();
                if sure <= path.before {
                    continue;
                }
                let steps = path.steps[..sure].to_vec();
                let way = steps
                    .iter()
                    .fold(if path.base == Base::Game { "game" } else { "script" }.to_owned(), |way, step| {
                        way + if step.is_child { ":" } else { "." } + &step.name
                    });
                if !seen.insert((way.clone(), path.before)) {
                    continue;
                }
                asked.push(Asked {
                    script: *number,
                    line: path.line,
                    way,
                    steps,
                    base: path.base,
                    before: path.before,
                });
            }
        }
        asked
    }

    /// Reads the scripts that are new or have another text, and forgets those that are gone.
    fn read(&mut self, scripts: &[(usize, Arc<str>)], budget: &Arc<Budget>) {
        let mut before = std::mem::take(&mut self.known);
        let mut new = Vec::new();
        for (number, source) in scripts {
            match before.remove(number) {
                Some((text, found)) if text == *source => _ = self.known.insert(*number, (text, found)),
                _ => new.push((*number, source.clone())),
            }
        }
        // Deeply nested code needs a deep stack, on this thread too.
        let work = || on_all_cores(new, |(number, source)| (number, budget::within(budget, || read(&source)), source));
        let all = std::thread::scope(|scope| {
            let thread = std::thread::Builder::new().stack_size(STACK).spawn_scoped(scope, work);
            thread.ok().and_then(|thread| thread.join().ok())
        });
        for (number, found, source) in all.into_iter().flatten() {
            // One that takes too long asks nothing. If the whole check was stopped, the next one reads it again.
            let source = if matches!(found, Err(Over::Cancelled | Over::Time)) { "".into() } else { source };
            self.known.insert(number, (source, Arc::new(found.unwrap_or_default())));
        }
    }
}

/// Reads the ways in a script. One with a mistake has none.
pub fn read(source: &str) -> Found {
    look(source, &parser::parse(source.as_bytes()), false)
}

/// The same for one that was read already, with what the script does with the things.
pub fn uses(source: &str, parsed: &Parsed) -> Found {
    look(source, parsed, true)
}

fn look(source: &str, parsed: &Parsed, wants_uses: bool) -> Found {
    if !parsed.errors.is_empty() {
        return Found::default();
    }
    let ast = &parsed.ast;
    let mut reader = Reader {
        values: values(ast),
        found: Found::default(),
        quiet: 0,
        on_way: quick::Set::default(),
        texts: Vec::new(),
        keys: quick::Map::default(),
    };
    let lines = LineMap::new(source.as_bytes());
    ast.main.body.each_expr(&mut |expr| {
        if wants_uses {
            reader.uses(expr, &lines);
        }
        reader.see(expr, &lines);
    });
    if wants_uses {
        ast.main.body.each_stat(&mut |stat| reader.moves(stat, &lines));
    }
    reader.finish(ast)
}

/// The value of each variable that only gets one.
fn values(ast: &Ast) -> quick::Map<LocalId, &Expr> {
    let mut all = quick::Map::default();
    ast.main.body.each_stat(&mut |stat| {
        if let StatKind::Local { vars, values } = &stat.kind {
            let once = |id: &LocalId| ast.locals[*id].writes.is_empty();
            all.extend(vars.iter().copied().zip(values).filter(|(id, _)| once(id)));
        }
    });
    all
}

struct Reader<'t> {
    values: quick::Map<LocalId, &'t Expr>,
    found: Found,
    /// Up to here in the text, errors are caught.
    quiet: u32,
    /// Where parts of a way start and end that was seen already.
    on_way: quick::Set<(u32, u32)>,
    /// Texts, with where they are and whether they are only the beginning of a name.
    texts: Vec<(u32, bool, Arc<str>)>,
    /// How often each variable is a name on a way.
    keys: quick::Map<LocalId, usize>,
}

/// What a link of a way is.
enum Link<'t> {
    Step(&'t Expr, Step),
    /// It can be missing, so only what is taken out of it is a way.
    Maybe(&'t Expr, Arc<str>),
}

impl<'t> Reader<'t> {
    fn see(&mut self, expr: &'t Expr, lines: &LineMap) {
        let place = (expr.span.start, expr.span.end);
        match &expr.kind {
            ExprKind::Str(_) if !self.on_way.contains(&place) => {
                self.texts.extend(ways::written(expr).map(|text| (place.0, false, text)));
            }
            ExprKind::Interp(parts, _) => {
                self.texts.extend(parts.first().and_then(|part| beginning(part)).map(|text| (place.0, true, text)));
            }
            ExprKind::Binary(BinOp::Concat, first, _) => {
                let text = ways::written(first).and_then(|text| beginning(text.as_bytes()));
                self.texts.extend(text.map(|text| (place.0, true, text)));
            }
            ExprKind::Call(call) if catches(call) => {
                self.quiet = self.quiet.max(call.args.iter().map(|arg| arg.span.end).max().unwrap_or(0));
            }
            _ => {}
        }
        let Some(link) = self.link(expr) else { return };
        let key = match &expr.kind {
            ExprKind::Index(_, key) => Some(&**key),
            ExprKind::Call(call) => call.args.first(),
            _ => None,
        };
        if let Some(key) = key {
            self.on_way.insert((key.span.start, key.span.end));
            if let ExprKind::Local(id) = key.kind {
                *self.keys.entry(id).or_default() += 1;
            }
        }
        let object = match &link {
            Link::Step(object, _) => object,
            Link::Maybe(object, name) => {
                if !self.on_way.contains(&place) {
                    self.found.named.insert(name.clone());
                    self.found.uses.names.insert(name.clone());
                }
                object
            }
        };
        self.on_way.insert((object.span.start, object.span.end));
        if self.on_way.contains(&place) || matches!(link, Link::Maybe(..)) || place.0 < self.quiet {
            return;
        }
        let mut steps = Vec::new();
        let (base, before) = self.follow(expr, &mut steps, 0);
        let is_fixed = match base {
            Base::Game => steps.first().is_some_and(|place| PLACES.contains(&&*place.name)) && steps.len() > 1,
            Base::Script => true,
            Base::Alias | Base::Unknown => false,
        };
        if is_fixed && steps.len() > before {
            self.found.paths.push(Path { base, steps, before, line: lines.line(place.0), is_text: false });
        }
    }

    /// The way to a thing, if it begins at the game or the script.
    fn path(&self, expr: &'t Expr, lines: &LineMap) -> Option<Path> {
        let mut steps = Vec::new();
        let (base, before) = match self.follow(expr, &mut steps, 0) {
            (Base::Unknown | Base::Alias, _) => return None,
            found => found,
        };
        Some(Path { base, steps, before, line: lines.line(expr.span.start), is_text: false })
    }

    fn uses(&mut self, expr: &'t Expr, lines: &LineMap) {
        if expr.span.start < self.quiet {
            return;
        }
        let (object, name) = match &expr.kind {
            ExprKind::Call(call) if loads(call) => {
                let loaded = call.args.first().and_then(|module| self.loaded(module, lines));
                self.found.uses.loaded.extend(loaded);
                return;
            }
            ExprKind::Call(call) => match &call.method {
                Some((name, _)) => (&call.func, name),
                None => return,
            },
            ExprKind::Field(object, name, _) => (&**object, name),
            _ => return,
        };
        let asked = self.path(object, lines).filter(|path| !path.steps.is_empty());
        self.found.uses.asked.extend(asked.map(|path| (path, (&**name).into())));
    }

    /// What `require` gets: a thing, or a text such as "./Shop".
    fn loaded(&self, module: &'t Expr, lines: &LineMap) -> Option<Path> {
        let Some(text) = self.text(module, 0) else { return self.path(module, lines) };
        let mut names = Vec::new();
        let base = ways::to_text(&text, &mut names);
        let at = module.span.end;
        let steps = names.into_iter().map(|name| Step { name, is_child: false, at }).collect();
        let line = lines.line(module.span.start);
        matches!(base, Base::Game | Base::Script).then_some(Path { base, steps, before: 0, line, is_text: true })
    }

    /// `shop.Parent = workspace`, `shop.Name = "Shop"`
    fn moves(&mut self, stat: &'t Stat, lines: &LineMap) {
        let StatKind::Assign { targets, values } = &stat.kind else { return };
        for (target, value) in targets.iter().zip(values) {
            let ExprKind::Field(object, name, _) = &target.kind else { continue };
            let original = self.original(object, 0);
            match &**name {
                "Parent" if !self.is_new(original) => {
                    self.found.uses.moved.push((self.path(original, lines), self.path(value, lines)));
                }
                "Name" => self.found.uses.names.extend(self.text(value, 0)),
                _ => {}
            }
        }
    }

    /// `Instance.new("Folder")`
    fn is_new(&self, expr: &'t Expr) -> bool {
        let value = if let ExprKind::Local(id) = expr.kind { self.values.get(&id).copied() } else { Some(expr) };
        let Some(ExprKind::Call(call)) = value.map(|value| &value.kind) else { return false };
        matches!(&call.func.kind, ExprKind::Field(object, name, _)
            if &**name == "new" && matches!(&object.kind, ExprKind::Global(name) if &**name == "Instance"))
    }

    /// What this is a copy of, or else the thing itself.
    fn original(&self, expr: &'t Expr, depth: usize) -> &'t Expr {
        match &expr.kind {
            ExprKind::Group(inner) => self.original(inner, depth),
            ExprKind::Call(call) if call.method.as_ref().is_some_and(|(name, _)| &**name == "Clone") => &call.func,
            ExprKind::Local(id) if depth < DEEP => match self.values.get(id) {
                Some(value) => match self.original(value, depth + 1) {
                    same if std::ptr::eq(same, *value) => expr,
                    original => original,
                },
                None => expr,
            },
            _ => expr,
        }
    }

    fn finish(mut self, ast: &Ast) -> Found {
        // "local NAME = 'Door'" gives nothing that name if NAME is only there to look for it.
        let is_only_key = |(id, count): (&LocalId, &usize)| (ast.locals[*id].reads.len() == *count).then_some(*id);
        let keys = self.keys.iter().filter_map(is_only_key);
        let places: Vec<_> = keys.filter_map(|id| self.values.get(&id)).map(|value| value.span).collect();
        for (at, is_beginning, text) in self.texts {
            if !places.iter().any(|place| (place.start..place.end).contains(&at)) {
                (if is_beginning { &mut self.found.begins } else { &mut self.found.named }).insert(text);
            }
        }
        self.found
    }

    /// A text that is written down, or put together from such texts.
    fn text(&self, expr: &'t Expr, depth: usize) -> Option<Arc<str>> {
        let part = |expr| if depth < DEEP { self.text(expr, depth + 1) } else { None };
        match &expr.kind {
            ExprKind::Str(_) => ways::written(expr),
            ExprKind::Group(inner) => part(inner),
            ExprKind::Local(id) => part(self.values.get(id)?),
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

    fn link(&self, expr: &'t Expr) -> Option<Link<'t>> {
        let at = expr.span.end;
        Some(match &expr.kind {
            ExprKind::Field(object, name, _) => {
                Link::Step(object, Step { name: (&**name).into(), is_child: false, at })
            }
            ExprKind::Index(object, key) => Link::Step(object, Step { name: self.text(key, 0)?, is_child: false, at }),
            ExprKind::Call(call) => {
                let (method, _) = call.method.as_ref()?;
                let name = self.text(call.args.first()?, 0)?;
                match (&**method, call.args.len()) {
                    ("GetService" | "FindService", 1) => Link::Step(&call.func, Step { name, is_child: false, at }),
                    ("WaitForChild", 1) => Link::Step(&call.func, Step { name, is_child: true, at }),
                    ("WaitForChild" | "FindFirstChild", _) => Link::Maybe(&call.func, name),
                    _ => return None,
                }
            }
            _ => return None,
        })
    }

    /// Adds the names on the way, and says where it begins and how many of them are behind a variable.
    fn follow(&self, expr: &'t Expr, steps: &mut Vec<Step>, depth: usize) -> (Base, usize) {
        match &expr.kind {
            ExprKind::Group(inner) => self.follow(inner, steps, depth),
            ExprKind::Global(name) => match &**name {
                "game" => (Base::Game, 0),
                "script" => (Base::Script, 0),
                "workspace" => {
                    steps.push(Step { name: "Workspace".into(), is_child: false, at: expr.span.end });
                    (Base::Game, 1)
                }
                _ => (Base::Unknown, 0),
            },
            ExprKind::Local(id) => match self.values.get(id) {
                Some(value) if depth < DEEP => {
                    let (base, _) = self.follow(value, steps, depth + 1);
                    (base, steps.len())
                }
                _ => (Base::Unknown, 0),
            },
            _ => {
                let (object, step) = match self.link(expr) {
                    Some(Link::Step(object, step)) => (object, step),
                    Some(Link::Maybe(object, name)) => (object, Step { name, is_child: true, at: expr.span.end }),
                    None => return (Base::Unknown, 0),
                };
                let result = self.follow(object, steps, depth);
                steps.push(step);
                result
            }
        }
    }
}

/// `pcall(function() ... end)`
fn catches(call: &Call) -> bool {
    call.method.is_none() && matches!(&call.func.kind, ExprKind::Global(name) if matches!(&**name, "pcall" | "xpcall"))
}

/// `require(module)`
fn loads(call: &Call) -> bool {
    call.method.is_none() && matches!(&call.func.kind, ExprKind::Global(name) if &**name == "require")
}

fn beginning(text: &[u8]) -> Option<Arc<str>> {
    std::str::from_utf8(text).ok().filter(|text| text.len() >= SHORTEST).map(Into::into)
}
