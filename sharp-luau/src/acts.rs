//! What each function of a script does with tables and with the functions of the script, in the order in which it
//! happens. [`crate::flow`] goes along this list to know what is in a table, and what a function gets.

use crate::quick::{Map as HashMap, Set as HashSet};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::ast::*;
use crate::diag::Span;
use crate::gives::Imports;
use crate::possible::{Key, Shape, Value, NIL, TABLE};

/// How many uses of a table are looked at, with those by others who get it.
const USES: usize = 2000;
/// What is in larger tables isn't looked at.
const MANY: usize = 250;

/// How far a table was followed.
struct Followed<T> {
    /// How many uses may still be looked at.
    left: usize,
    /// Which variables, or results of functions (`true`), are being looked at with what. Following them once more, as
    /// after `a = b` and `b = a`, tells nothing new.
    open: Vec<(LocalId, bool, T)>,
}

impl<T: PartialEq> Followed<T> {
    fn new() -> Self {
        Self { left: USES, open: Vec::new() }
    }
    fn enter(&mut self, id: LocalId, is_result: bool, what: T) -> bool {
        let next = (id, is_result, what);
        let is_new = !self.open.contains(&next);
        if is_new {
            self.open.push(next);
        }
        is_new
    }
}

/// `make(5)` with a function in a variable, or `make(5)()`.
pub fn is_own_call(call: &Call) -> bool {
    call.method.is_none() && matches!(call.func.kind, ExprKind::Local(_) | ExprKind::Call(_))
}

/// One step of a function.
#[derive(Clone, Copy, Debug)]
pub enum Act<'t> {
    /// A field is read.
    Look(&'t Expr),
    /// A function of the script will be called with what is there now.
    Ask(&'t Expr),
    /// The value goes to somebody who isn't followed, and who can change it at any time from here on.
    Leak(&'t Expr),
    /// The same, unless this call of a function of the script leaves it alone.
    Lend(&'t Expr, &'t Expr),
    /// The same for everything in it.
    Spread(&'t Expr),
    /// A function of the script is called, or one that was handed over.
    Call(Calling<'t>),
    /// This function runs right here, because it is given to "pcall".
    Protect(FunctionId, Calling<'t>),
    /// One of Luau's own functions changes what is in a table.
    Edit(Edit, Calling<'t>),
    /// A field gets this value, if it is known which.
    Write(&'t Expr, Option<&'t Expr>),
    Compound(&'t Expr, BinOp, &'t Expr),
    /// A module gives this value to other scripts.
    Give(&'t Expr),
    /// A function in a table is called, or a method: `Door.new()`, `door:open()`.
    Method(Calling<'t>),
    /// `setmetatable(a, b)`
    Class(&'t Call),
    /// A loop came to its end that puts something into every place that it counts through. Here are what it counts
    /// from, to and by, the table, and where the statement ends that does it.
    Fill(&'t Expr, &'t Expr, Option<&'t Expr>, &'t Expr, u32),
    /// Somebody else may run any function of the script now that was made before this place.
    Others(u32),
}

/// A call, with what has to be known about the place where it is.
#[derive(Clone, Copy, Debug)]
pub struct Calling<'t> {
    pub call: &'t Call,
    pub span: Span,
    /// The statement or the condition that it is in. The parts of that are worked out together.
    pub around: Span,
    /// Nothing else there uses a table that somebody here makes. So it doesn't matter who comes first.
    pub is_alone: bool,
    /// It is in "a, b = 1, f()", where Luau can give 'a' its value before it calls 'f'.
    pub is_among_changes: bool,
}

/// What Luau's own functions do to the table that they get first.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edit {
    Insert,
    Remove,
    Sort,
    Clear,
}

impl Edit {
    pub fn of(call: &Call) -> Option<Self> {
        let (None, ExprKind::Field(library, name, _)) = (&call.method, &call.func.kind) else { return None };
        if !matches!(&library.kind, ExprKind::Global(library) if &**library == "table") {
            return None;
        }
        Some(match (&**name, &call.args[..]) {
            // The last argument can be several.
            ("insert", [_, value]) if !value.is_multi() => Self::Insert,
            ("insert", [_, _, value]) if !value.is_multi() => Self::Insert,
            ("remove", [_] | [_, _]) => Self::Remove,
            ("sort", [_]) => Self::Sort,
            ("clear", [_]) => Self::Clear,
            _ => return None,
        })
    }
}

/// How the value of an expression is used.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Use {
    /// Only looked at.
    Looked,
    Spread,
    /// A loop goes through it. The rounds decide who has what is in it.
    Rounds,
    Leaks,
    /// It becomes the value of something that is followed.
    Kept,
    Written,
    /// Some field of it changes, and nobody else gets it.
    Edited,
    /// One of its functions is called with it.
    Called,
    /// Others look up there what they don't have.
    Behind,
}

/// What a script puts into the fields of a table that stands behind others.
#[derive(Clone, Copy, Debug)]
pub enum Put<'t> {
    Function(FunctionId),
    Value(&'t Expr),
    Unknown,
}

/// A table that a variable has from its declaration on, with everything that the script itself does to it.
#[derive(Debug, Default)]
pub struct Base<'t> {
    pub fields: Vec<(Rc<str>, Vec<Put<'t>>)>,
    /// What stands behind it: `setmetatable({}, this)`.
    pub behind: Option<&'t Expr>,
    /// Others have it too, so they can add something.
    pub is_shared: bool,
}

/// A use of something in a table: the variable, and the fields on the way. No name means that it isn't known.
type Path = (LocalId, Vec<Option<Key>>, Use, Goes);

/// Who has the same table from there on, if that is certain.
#[derive(Clone, Copy, Debug, Default)]
enum Goes {
    /// Anybody.
    #[default]
    Anywhere,
    Variable(LocalId),
    /// Whoever calls this function.
    Result(FunctionId),
    /// The parameter with this number, of the function that this variable stands for.
    Argument(LocalId, usize),
    /// This variable of a loop has each part of it in turn. Without one, nobody has any.
    Rounds(Option<LocalId>),
    /// Somebody has a copy, with the same tables in it.
    Copy,
}

pub struct Acts<'t> {
    /// For each function of the tree, with the places.
    pub of: Vec<Vec<(u32, Act<'t>)>>,
    /// The function that each variable always stands for, if it is only ever called. So all calls of it are known.
    pub callee: Vec<Option<FunctionId>>,
    /// The variable that [always stands](Self::callee) for each of these functions.
    names: HashMap<FunctionId, LocalId>,
    /// The functions of which every call is known: they are such a variable, or are handed to one that only calls them.
    pub direct: Vec<bool>,
    /// The functions that are handed to each parameter that is only called, or handed on. There can be others.
    pub handed: Vec<Vec<FunctionId>>,
    /// The parameters of each function.
    pub params: Vec<&'t [LocalId]>,
    pub is_vararg: Vec<bool>,
    /// The globals that the script gives a new meaning.
    pub replaced: HashSet<&'t str>,
    /// Variables that can have a table which somebody here makes.
    holds: Vec<bool>,
    paths: Vec<Path>,
    /// The script changes something that this relies on, such as "pairs". Then no table is followed.
    is_strange: bool,
    /// How often each variable is called.
    called: Vec<u32>,
    /// The same as `paths`, for what comes out of the calls of the function that a variable stands for.
    results: Vec<Path>,
    /// See [`Self::leaves_inside_alone`].
    alone: RefCell<HashMap<LocalId, bool>>,
    /// What inner functions do to the tables of variables around them: the variable, and the field, if somebody knows
    /// which one it is. Nothing at all stands for everything.
    pub later: Vec<(LocalId, Option<Option<Key>>)>,
    /// Who gets the value that is looked at next.
    goes: Goes,
    /// The functions that each variable gets as a value.
    bound: Vec<(LocalId, FunctionId)>,
    ast: &'t Ast,
    /// Somebody wants to know what calls give.
    has_calls: bool,
    /// Something is known about the modules that the script requires.
    has_modules: bool,
    /// The call of a function of the script whose arguments are looked at.
    lends_to: Option<&'t Expr>,
    /// The statement or the condition that is looked at.
    around: Span,
    is_among_changes: bool,
    /// Where the statement ends, if not every run comes there: "a = b or f()".
    loose_end: Option<u32>,
    /// The tables that can stand behind others.
    pub bases: HashMap<LocalId, Base<'t>>,
    /// The table that each "self" is an object of: "function Door:open()", also "function Door.open(self)" if that is a
    /// class.
    objects: HashMap<LocalId, LocalId>,
    /// Every name that something other than "function Door:open()" gives a value to.
    given: HashSet<&'t str>,
    /// The functions of tables that do nothing yet: a class that is built on this one has the real one.
    stubs: HashSet<FunctionId>,
    /// For each variable that inner functions use too, the first place where one of these can run. Before that, nobody
    /// else can do anything with its table. There is none for the other variables.
    pub late: HashMap<LocalId, u32>,
    /// The first of these places in each function.
    first_late: HashMap<FunctionId, u32>,
    /// Where variables are used that can have a table which somebody here makes, and where functions begin that can.
    mentions: Vec<u32>,
}

/// Whether only some of the runs come to the last part of a value.
fn ends_in_choice(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Binary(BinOp::And | BinOp::Or, ..) | ExprKind::IfElse(_) => true,
        ExprKind::Binary(_, _, last) | ExprKind::Unary(_, last) => ends_in_choice(last),
        _ => false,
    }
}

/// Whether this may be a call of a function that a closed room has.
fn is_library(call: &Call) -> bool {
    match (&call.method, &call.func.kind) {
        (Some((name, _)), _) => crate::room::allowed("string", name).is_some(),
        (None, ExprKind::Global(name)) => crate::room::allowed("", name).is_some(),
        (None, ExprKind::Field(library, name, _)) => {
            matches!(&library.kind, ExprKind::Global(library) if crate::room::allowed(library, name).is_some())
        }
        _ => false,
    }
}

/// Whether the tables that this variable has can be followed: nobody else can reach them through it.
pub fn is_followed(local: &Local) -> bool {
    !local.captured && !local.is_exported
}

impl<'t> Acts<'t> {
    /// With `has_calls`, the calls whose results can be worked out are in the list too.
    pub fn new(ast: &'t Ast, changes: &[(LocalId, &'t Expr)], has_calls: bool, imports: Option<&Imports>) -> Self {
        let count = ast.parents.len();
        let mut acts = Self {
            of: vec![Vec::new(); count],
            callee: vec![None; ast.locals.len()],
            direct: vec![false; count],
            names: HashMap::default(),
            handed: vec![Vec::new(); ast.locals.len()],
            params: vec![&[]; count],
            is_vararg: vec![false; count],
            replaced: HashSet::default(),
            holds: vec![false; ast.locals.len()],
            paths: Vec::new(),
            is_strange: false,
            called: vec![0; ast.locals.len()],
            results: Vec::new(),
            later: Vec::new(),
            alone: RefCell::default(),
            goes: Goes::default(),
            bound: Vec::new(),
            ast,
            has_calls,
            has_modules: imports.is_some_and(|imports| !imports.is_empty()),
            lends_to: None,
            around: Span::default(),
            is_among_changes: false,
            loose_end: None,
            mentions: Vec::new(),
            bases: HashMap::default(),
            objects: HashMap::default(),
            given: HashSet::default(),
            stubs: HashSet::default(),
            late: HashMap::default(),
            first_late: HashMap::default(),
        };
        acts.find_bases();
        acts.find_late();
        let calls = Calls::new(ast);
        // In a loop, a variable can have what it only gets further down.
        let mut is_new = true;
        while is_new {
            is_new = false;
            for (id, value) in changes {
                if !acts.holds[*id] && acts.can_hold(value) {
                    acts.holds[*id] = true;
                    is_new = true;
                }
            }
            for (param, value) in &calls.given {
                if !acts.holds[*param] && is_followed(&ast.locals[*param]) && acts.can_hold(value) {
                    acts.holds[*param] = true;
                    is_new = true;
                }
            }
        }
        if has_calls && acts.bases.values().any(|base| base.fields.iter().any(|(name, _)| &**name == "__index")) {
            // An object comes in there.
            let functions = ast.functions();
            let puts = acts.bases.values().flat_map(|base| base.fields.iter().flat_map(|(_, all)| all));
            let of_class = puts.filter_map(|put| if let Put::Function(id) = put { functions[*id] } else { None });
            let of_class: Vec<&Function> = of_class.collect();
            for func in functions.iter().flatten().filter(|func| func.is_method).chain(&of_class) {
                if let Some(id) = func.params.first().filter(|id| is_followed(&ast.locals[**id])) {
                    acts.holds[*id] = true;
                }
            }
        }
        acts.function(&ast.main);
        acts.look_around();
        acts.bound.sort_unstable();
        for (at, (variable, function)) in acts.bound.iter().enumerate() {
            let local = &ast.locals[*variable];
            let reads = local.reads.iter().filter(|place| !place.in_type).count();
            // Sorted, so another function of the same variable is next to this one.
            let is_only_one = [at.wrapping_sub(1), at + 1]
                .iter()
                .all(|next| acts.bound.get(*next).is_none_or(|(other, _)| other != variable));
            if is_only_one && !local.is_exported && reads == acts.called[*variable] as usize {
                acts.direct[*function] = true;
                acts.callee[*variable] = Some(*function);
                acts.names.insert(*function, *variable);
            }
        }
        acts.hand_over(&calls);
        if imports.is_some() {
            let all = crate::gives::leaves(ast);
            acts.of[MAIN].extend(all.into_iter().map(|expr| (expr.span.end.saturating_sub(1), Act::Give(expr))));
        }
        const NEEDED: [&str; 14] = [
            "type", "typeof", "tostring", "tonumber", "print", "warn", "rawlen", "pairs", "ipairs", "next", "unpack",
            "table", "math", "string",
        ];
        acts.is_strange = NEEDED.iter().any(|name| acts.replaced.contains(name));
        if acts.is_strange {
            acts.of
                .iter_mut()
                .for_each(|list| list.retain(|(_, act)| matches!(act, Act::Call(_) | Act::Protect(..) | Act::Give(_))));
        }
        for list in &mut acts.of {
            list.sort_by_key(|(at, _)| *at);
        }
        acts.paths.sort_by_key(|(id, ..)| *id);
        acts.results.sort_by_key(|(id, ..)| *id);
        for (id, base) in &mut acts.bases {
            let first = acts.paths.partition_point(|(other, ..)| other < id);
            for (_, names, how, _) in acts.paths[first..].iter().take_while(|(other, ..)| other == id) {
                match &names[..] {
                    [] if !matches!(how, Use::Looked) => base.is_shared = true,
                    // Any field can be a different one.
                    [None, ..] if matches!(how, Use::Written | Use::Leaks) => {
                        base.fields.iter_mut().for_each(|(_, all)| all.push(Put::Unknown));
                        base.is_shared = true;
                    }
                    _ => {}
                }
            }
        }
        acts
    }

    /// Finds the variables that begin with a table and never have anything else.
    fn find_bases(&mut self) {
        let ast = self.ast;
        let mut bases: HashMap<LocalId, Base<'t>> = HashMap::default();
        let mut strange: HashSet<LocalId> = HashSet::default();
        let mut objects: Vec<(LocalId, LocalId, bool)> = Vec::new();
        ast.main.body.each_stat(&mut |stat| match &stat.kind {
            StatKind::Local { vars, values } => {
                for (id, value) in vars.iter().zip(values) {
                    let (items, behind) = match &value.ungrouped().kind {
                        ExprKind::Table(items) => (items, None),
                        ExprKind::Call(call) => match made_with(call) {
                            Some((items, behind)) => (items, Some(behind)),
                            None => continue,
                        },
                        _ => continue,
                    };
                    let mut base = Base { behind, ..Base::default() };
                    let is_plain = items.len() <= MANY
                        && items.iter().all(|item| match item {
                            TableItem::Named(name, _, value) => {
                                let put = match &value.kind {
                                    ExprKind::Function(func) => Put::Function(func.id),
                                    _ => Put::Value(value),
                                };
                                base.put(name, put);
                                true
                            }
                            _ => false,
                        });
                    if is_plain && !ast.locals[*id].assigned() && !ast.locals[*id].is_exported {
                        bases.insert(*id, base);
                    }
                }
            }
            StatKind::Function { target, func } => {
                if let Some((id, name)) = field_of(target) {
                    bases.get_mut(&id).into_iter().for_each(|base| {
                        base.put(name, Put::Function(func.id));
                    });
                    if is_stub(func) {
                        self.stubs.insert(func.id);
                    }
                    if let Some(first) = func.params.first().filter(|first| !ast.locals[**first].assigned()) {
                        objects.push((*first, id, func.is_method));
                    }
                }
            }
            StatKind::Assign { targets, values } => {
                for (at, target) in targets.iter().enumerate() {
                    if let Some(base) = field_of(target).and_then(|(id, _)| bases.get_mut(&id)) {
                        let (_, name) = field_of(target).expect("it was one");
                        base.put(
                            name,
                            match values.get(at).map(|value| (&value.kind, value)) {
                                Some((ExprKind::Function(func), _)) => Put::Function(func.id),
                                Some((_, value)) => Put::Value(value),
                                None => Put::Unknown,
                            },
                        );
                    }
                }
            }
            StatKind::Compound { target, .. } => {
                if let Some(base) = field_of(target).and_then(|(id, _)| bases.get_mut(&id)) {
                    base.put(field_of(target).expect("it was one").1, Put::Unknown);
                }
            }
            _ => {}
        });
        ast.main.body.each_expr(&mut |expr| {
            let ExprKind::Call(call) = &expr.kind else { return };
            if let (true, [table, behind]) = (is_global(&call.func, "setmetatable"), &call.args[..]) {
                if let ExprKind::Local(id) = table.ungrouped().kind {
                    if let Some(base) = bases.get_mut(&id) {
                        if base.behind.replace(behind).is_some() {
                            strange.insert(id);
                        }
                    }
                }
            }
        });
        bases.retain(|id, _| !strange.contains(id));
        objects.retain(|(object, class, is_method)| {
            let is_class = || {
                let index = bases.get(class).and_then(|base| base.get("__index"));
                matches!(index, Some([Put::Value(value)]) if matches!(value.kind, ExprKind::Local(id) if id == *class))
            };
            bases.contains_key(class) && (*is_method || &*ast.locals[*object].name == "self" && is_class())
        });
        if !objects.is_empty() {
            self.find_given();
        }
        self.objects = objects.into_iter().map(|(object, class, _)| (object, class)).collect();
        self.bases = bases;
    }

    fn find_given(&mut self) {
        let ast = self.ast;
        let mut given: Vec<&'t Expr> = Vec::new();
        let names = Cell::new(HashSet::default());
        let add = |name: &'t str| {
            let mut all = names.take();
            all.insert(name);
            names.set(all);
        };
        ast.main.body.walk(
            &mut |stat| match &stat.kind {
                StatKind::Assign { targets, .. } => given.extend(targets),
                StatKind::Compound { target, .. } => given.push(target),
                StatKind::Function { target, .. } if field_of(target).is_none() => given.push(target),
                _ => {}
            },
            &mut |expr| {
                let ExprKind::Table(items) = &expr.kind else { return };
                for item in items {
                    match item {
                        TableItem::Named(name, ..) => add(name),
                        TableItem::Keyed(key, _) => literal_name(key).into_iter().for_each(add),
                        TableItem::Positional(_) => {}
                    }
                }
            },
        );
        for target in given {
            match &target.kind {
                ExprKind::Field(_, name, _) => add(name),
                ExprKind::Index(_, key) => literal_name(key).into_iter().for_each(add),
                _ => {}
            }
        }
        self.given = names.into_inner();
    }

    /// The function that `self:open()` calls: the one of the class of which "self" is an object, if every object of it
    /// has that one.
    pub fn method_of(&self, object: &Expr, name: &str) -> Option<FunctionId> {
        let ExprKind::Local(id) = object.ungrouped().kind else { return None };
        let class = self.objects.get(&id).copied().unwrap_or(id);
        let [Put::Function(function)] = self.bases.get(&class)?.get(name)? else { return None };
        (!self.given.contains(name) && !self.stubs.contains(function)).then_some(*function)
    }

    /// See [`Self::late`].
    fn find_late(&mut self) {
        let ast = self.ast;
        let functions = ast.functions();
        let mut loops: Vec<Span> = Vec::new();
        ast.main.body.each_stat(&mut |stat| {
            if let StatKind::While { .. }
            | StatKind::Repeat { .. }
            | StatKind::NumericFor { .. }
            | StatKind::GenericFor { .. } = &stat.kind
            {
                loops.push(stat.span);
            }
        });
        let begins = |mut function: FunctionId, home: FunctionId| {
            while ast.parents[function] != home {
                function = ast.parents[function];
            }
            functions[function].map_or(0, |func| func.span.start)
        };
        let mut tables: Vec<LocalId> = Vec::new();
        ast.main.body.each_stat(&mut |stat| {
            if let StatKind::Local { vars, values } = &stat.kind {
                let is_table = |value: &Expr| match &value.ungrouped().kind {
                    ExprKind::Table(_) => true,
                    ExprKind::Call(call) => made_with(call).is_some(),
                    _ => false,
                };
                tables.extend(vars.iter().zip(values).filter(|(_, value)| is_table(value)).map(|(id, _)| *id));
            }
        });
        for id in tables {
            let local = &ast.locals[id];
            if !local.captured || local.assigned() || local.is_exported {
                continue;
            }
            let inner = local.reads.iter().filter(|place| !place.in_type && place.function != local.home);
            let Some(first) = inner.map(|place| begins(place.function, local.home)).min() else { continue };
            // In a loop around it, it is there from the second round on.
            let around = loops.iter().filter(|one| one.start <= first && first < one.end);
            let first = around.filter(|one| local.span.start < one.start).map(|one| one.start).fold(first, u32::min);
            self.late.insert(id, first);
            let one = self.first_late.entry(local.home).or_insert(first);
            *one = first.min(*one);
        }
    }

    fn function(&mut self, func: &'t Function) {
        self.params[func.id] = &func.params;
        self.is_vararg[func.id] = func.is_vararg;
        let around = (self.around, self.is_among_changes, self.loose_end);
        self.block(&func.body, func.id);
        (self.around, self.is_among_changes, self.loose_end) = around;
    }

    /// Finds the calls that nothing else in the same statement interferes with.
    fn look_around(&mut self) {
        self.mentions.sort_unstable();
        let mentions = &self.mentions;
        let count = |span: Span| {
            mentions.partition_point(|at| *at < span.end) - mentions.partition_point(|at| *at < span.start)
        };
        for (_, act) in self.of.iter_mut().flatten() {
            if let Act::Call(calling) | Act::Method(calling) | Act::Protect(_, calling) | Act::Edit(_, calling) = act {
                calling.is_alone = count(calling.around) == count(calling.span);
            }
        }
    }

    /// Follows the functions that are handed over, such as in `each(list, function(value) ... end)`.
    fn hand_over(&mut self, calls: &Calls<'t>) {
        let locals = &self.ast.locals;
        // The variables that are handed to a parameter, and the functions that are written down there.
        let (mut on, mut written) = (Vec::new(), Vec::new());
        for (param, value) in &calls.given {
            match &value.ungrouped().kind {
                ExprKind::Local(id) => on.push((*id, *param)),
                ExprKind::Function(func) => written.push((*param, func.id)),
                _ => {}
            }
        }
        // Nobody does anything with these but calling them, or handing them to another one of these.
        let is_only_got = |(id, local): (usize, &Local)| {
            (local.kind == LocalKind::Parameter || calls.certain[id].is_some())
                && !local.assigned()
                && !local.is_exported
        };
        let mut is_fine: Vec<bool> = locals.iter().enumerate().map(is_only_got).collect();
        let reads: Vec<usize> =
            locals.iter().map(|local| local.reads.iter().filter(|place| !place.in_type).count()).collect();
        let mut is_new = true;
        while is_new {
            is_new = false;
            let mut count = self.called.clone();
            on.iter().filter(|(_, to)| is_fine[*to]).for_each(|(from, _)| count[*from] += 1);
            for id in 0..locals.len() {
                if is_fine[id] && reads[id] != count[id] as usize {
                    is_fine[id] = false;
                    is_new = true;
                }
            }
        }
        for (param, function) in written {
            if is_fine[param] {
                self.handed[param].push(function);
                self.direct[function] = true;
            }
        }
        for (id, function) in calls.certain.iter().enumerate() {
            if let (Some(function), true) = (function, is_fine[id]) {
                self.callee[id] = Some(function.id);
                self.direct[function.id] = true;
                self.handed[id].push(function.id);
            }
        }
        on.retain(|(from, to)| is_fine[*from] && is_fine[*to]);
        let mut is_new = true;
        while is_new {
            is_new = false;
            for (from, to) in &on {
                for function in self.handed[*from].clone() {
                    if !self.handed[*to].contains(&function) {
                        self.handed[*to].push(function);
                        is_new = true;
                    }
                }
            }
        }
    }

    /// The functions of this script that a call may call, if every call of them is known. There can be others.
    pub fn callees(&self, call: &Call) -> &[FunctionId] {
        match call.func.kind {
            ExprKind::Local(id) if call.method.is_none() => {
                self.callee[id].as_ref().map_or(&self.handed[id][..], std::slice::from_ref)
            }
            _ => &[],
        }
    }

    fn block(&mut self, block: &'t Block, f: FunctionId) {
        block.stats.iter().for_each(|stat| self.stat(stat, f));
    }

    /// Whether a value can be a table that is followed.
    fn can_hold(&self, expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Table(_) => true,
            ExprKind::Local(id) => self.holds[*id],
            ExprKind::Field(object, ..) | ExprKind::Index(object, _) => self.can_hold(object),
            ExprKind::Group(inner) | ExprKind::Let(_, inner) => self.can_hold(inner),
            ExprKind::Binary(BinOp::And | BinOp::Or, a, b) => self.can_hold(a) || self.can_hold(b),
            ExprKind::IfElse(parts) => self.can_hold(&parts[1]) || self.can_hold(&parts[2]),
            ExprKind::Call(call) => {
                let is_own = call.method.is_none() && matches!(call.func.kind, ExprKind::Local(_));
                is_own
                    // The values that a loop gets from it.
                    || ["pairs", "ipairs"].iter().any(|name| is_global(&call.func, name))
                        && call.args.first().is_some_and(|table| self.can_hold(table))
                    || is_global(&call.func, "setmetatable")
                        && call.args.first().is_some_and(|table| self.can_hold(table))
                    || self.has_calls && (is_library(call) || self.is_foreign(call) || self.is_method(call))
            }
            _ => false,
        }
    }

    /// Whether this may be a call of a function that a module gives.
    fn is_foreign(&self, call: &Call) -> bool {
        self.has_modules
            && call.method.is_none()
            && match &call.func.kind {
                ExprKind::Field(..) | ExprKind::Index(..) => true,
                ExprKind::Global(name) => &**name == "require",
                _ => false,
            }
    }

    /// Whether this may be a function of a table of the script.
    fn is_method(&self, call: &Call) -> bool {
        match (&call.method, &call.func.kind) {
            (Some(_), _) => self.can_hold(&call.func),
            (None, ExprKind::Field(object, ..)) => {
                matches!(object.kind, ExprKind::Local(id) if self.bases.contains_key(&id) || self.holds[id])
            }
            _ => false,
        }
    }

    /// Whether the table that a variable has can be followed, at least at first.
    fn can_follow(&self, id: LocalId) -> bool {
        is_followed(&self.ast.locals[id]) || self.late.contains_key(&id)
    }

    /// A variable gets a value.
    fn give(&mut self, id: LocalId, value: &'t Expr, f: FunctionId, end: u32) {
        if let ExprKind::Function(func) = &value.ungrouped().kind {
            self.bound.push((id, func.id));
        }
        self.goes = Goes::Variable(id);
        self.value(value, if self.can_follow(id) { Use::Kept } else { Use::Leaks }, f, end);
    }

    fn values(&mut self, values: &'t [Expr], how: Use, f: FunctionId, end: u32) {
        values.iter().for_each(|value| self.value(value, how, f, end));
    }

    fn stat(&mut self, stat: &'t Stat, f: FunctionId) {
        let end = stat.span.end;
        // Leaks happen before the variables of the same statement change.
        let before = end.saturating_sub(1);
        self.around = stat.span;
        self.is_among_changes = matches!(&stat.kind, StatKind::Assign { targets, .. } if targets.len() > 1);
        self.loose_end = match &stat.kind {
            StatKind::Local { values, .. } | StatKind::Assign { values, .. } => values.last(),
            StatKind::Compound { value, .. } => Some(value),
            _ => None,
        }
        .filter(|last| ends_in_choice(last))
        .map(|_| before);
        match &stat.kind {
            StatKind::Local { vars, values } => {
                for (at, value) in values.iter().enumerate() {
                    match vars.get(at) {
                        Some(id) => self.give(*id, value, f, before),
                        None => self.value(value, Use::Looked, f, before),
                    }
                }
            }
            StatKind::LocalFunction { var, func } => {
                self.bound.push((*var, func.id));
                self.function(func);
            }
            StatKind::Function { target, func } => {
                if let ExprKind::Local(id) = target.kind {
                    self.bound.push((id, func.id));
                }
                self.target(target, f, end);
                self.of[f].push((end, Act::Write(target, None)));
                self.function(func);
            }
            StatKind::Assign { targets, values } => {
                targets.iter().for_each(|target| self.target(target, f, end));
                let is_single = targets.len() == 1 && values.len() == 1;
                for (at, value) in values.iter().enumerate() {
                    match targets.get(at).map(|target| &target.kind) {
                        // "Door.__index = Door"
                        Some(ExprKind::Field(_, name, _))
                            if &**name == "__index" && matches!(value.kind, ExprKind::Local(_)) =>
                        {
                            self.value(value, Use::Behind, f, before);
                        }
                        Some(ExprKind::Local(id)) => self.give(*id, value, f, before),
                        Some(ExprKind::Field(object, ..) | ExprKind::Index(object, _))
                            if is_single && self.can_hold(object) =>
                        {
                            self.value(value, Use::Kept, f, before);
                        }
                        Some(_) => self.value(value, Use::Leaks, f, before),
                        None => self.value(value, Use::Looked, f, before),
                    }
                }
                for target in targets.iter().filter(|target| !matches!(target.kind, ExprKind::Local(_))) {
                    self.of[f].push((end, Act::Write(target, values.first().filter(|_| is_single))));
                }
            }
            StatKind::Compound { target, op, value } => {
                self.target(target, f, end);
                self.value(value, Use::Looked, f, before);
                if !matches!(target.kind, ExprKind::Local(_)) {
                    self.of[f].push((end, Act::Compound(target, *op, value)));
                }
            }
            StatKind::Call(call) => self.value(call, Use::Looked, f, end),
            StatKind::Do(block) => self.block(block, f),
            StatKind::While { cond, body } => {
                self.around = cond.span;
                self.value(cond, Use::Looked, f, end);
                self.block(body, f);
            }
            StatKind::Repeat { body, cond } => {
                self.block(body, f);
                self.around = cond.span;
                self.value(cond, Use::Looked, f, end);
            }
            StatKind::If { arms, otherwise } => {
                for (cond, block) in arms {
                    self.around = cond.span;
                    self.value(cond, Use::Looked, f, end);
                    self.block(block, f);
                }
                otherwise.iter().for_each(|block| self.block(block, f));
            }
            StatKind::NumericFor { from, to, step, body, .. } => {
                self.around = Span { start: from.span.start, end: step.as_ref().unwrap_or(to).span.end };
                for value in [Some(from), Some(to), step.as_ref()].into_iter().flatten() {
                    self.value(value, Use::Looked, f, end);
                }
                self.block(body, f);
                self.fills(stat, f);
            }
            StatKind::GenericFor { vars, values, body } => {
                if let [first, ..] = &values[..] {
                    self.around = Span { start: first.span.start, end: values[values.len() - 1].span.end };
                }
                let how = if values.len() == 1 { Use::Rounds } else { Use::Spread };
                for value in values {
                    self.goes = if values.len() == 1 { Goes::Rounds(vars.get(1).copied()) } else { Goes::Anywhere };
                    self.value(value, how, f, value.span.end.saturating_sub(1));
                }
                if let Some(Expr { kind: ExprKind::Local(_) | ExprKind::Field(..), span }) = values.first() {
                    // It can be a function.
                    self.others(f, span.end);
                }
                self.block(body, f);
            }
            StatKind::Return(values) => {
                if let [_] = &values[..] {
                    self.goes = Goes::Result(f);
                }
                self.values(values, Use::Leaks, f, u32::MAX);
            }
            StatKind::Break | StatKind::Continue | StatKind::Type(_) | StatKind::Error => {}
        }
    }

    /// Whether a loop puts something into every place that it counts through: `for i = 1, 5 do list[i] = 0 end`.
    fn fills(&mut self, stat: &'t Stat, f: FunctionId) {
        let StatKind::NumericFor { var, from, to, step, body } = &stat.kind else { return };
        let is_inside = |at: u32| stat.span.start <= at && at < stat.span.end;
        let stays = |id: LocalId| {
            let local = &self.ast.locals[id];
            !local.writes.iter().any(|place| is_inside(place.span.start) || place.function != local.home)
        };
        let is_lasting = |expr: &Expr| {
            let mut is = true;
            expr.walk(&mut |one| {
                is &= match one.kind {
                    ExprKind::Number(_) | ExprKind::Unary(UnOp::Neg, _) | ExprKind::Group(_) => true,
                    ExprKind::Binary(op, ..) => !matches!(op, BinOp::And | BinOp::Or),
                    ExprKind::Local(id) => stays(id),
                    _ => false,
                }
            });
            is
        };
        if !stays(*var) || ![Some(from), Some(to), step.as_ref()].into_iter().flatten().all(is_lasting) {
            return;
        }
        // Every round comes to the end of it.
        let mut is_plain = true;
        body.walk(
            &mut |stat| {
                is_plain &= !matches!(stat.kind, StatKind::Break | StatKind::Continue | StatKind::Return(_));
            },
            &mut |_| {},
        );
        if !is_plain {
            return;
        }
        for one in &body.stats {
            let StatKind::Assign { targets, .. } = &one.kind else { continue };
            let [target @ Expr { kind: ExprKind::Index(table, key), .. }] = &targets[..] else { continue };
            let ExprKind::Local(id) = table.kind else { continue };
            if stays(id) && matches!(key.kind, ExprKind::Local(id) if id == *var) {
                let act = Act::Fill(from, to, step.as_ref(), table, target.span.end);
                self.of[f].push((stat.span.end, act));
            }
        }
    }

    /// Something runs that can lead to any function of the script.
    fn others(&mut self, f: FunctionId, at: u32) {
        if self.first_late.get(&f).is_some_and(|first| *first <= at) {
            self.of[f].push((at, Act::Others(at)));
        }
    }

    /// Something that gets a value.
    fn target(&mut self, target: &'t Expr, f: FunctionId, end: u32) {
        match &target.kind {
            ExprKind::Global(name) => _ = self.replaced.insert(name),
            ExprKind::Field(..) | ExprKind::Index(..) => self.chain(target, Use::Written, Goes::Anywhere, f, end),
            _ => {}
        }
    }

    /// `at` is where the value gets to whoever uses it.
    fn value(&mut self, expr: &'t Expr, how: Use, f: FunctionId, at: u32) {
        let goes = std::mem::take(&mut self.goes);
        match &expr.kind {
            ExprKind::Local(_) | ExprKind::Field(..) | ExprKind::Index(..) => self.chain(expr, how, goes, f, at),
            ExprKind::Group(inner) => {
                self.goes = goes;
                self.value(inner, how, f, at);
            }
            ExprKind::Let(id, inner) => {
                self.goes = Goes::Variable(*id);
                let is_followed = self.can_follow(*id);
                self.value(inner, if is_followed { Use::Kept } else { Use::Leaks }, f, inner.span.end - 1);
            }
            ExprKind::Table(items) => {
                // What is in a table that nobody follows can't be followed either.
                let inner = if how == Use::Kept { Use::Kept } else { Use::Leaks };
                let at = expr.span.end.saturating_sub(1);
                for item in items {
                    match item {
                        TableItem::Positional(value) | TableItem::Named(_, _, value) => self.value(value, inner, f, at),
                        TableItem::Keyed(key, value) => {
                            self.value(key, Use::Leaks, f, at);
                            self.value(value, inner, f, at);
                        }
                    }
                }
            }
            ExprKind::Binary(op, a, b) => {
                let how = if matches!(op, BinOp::And | BinOp::Or) { how } else { Use::Looked };
                // A table that is written down here can't be followed, because it may not be the one that comes out.
                let how = if how == Use::Kept && self.has_table(expr) { Use::Leaks } else { how };
                for one in [a, b] {
                    self.goes = goes;
                    self.value(one, how, f, at);
                }
            }
            ExprKind::IfElse(parts) => {
                let [cond, yes, no] = &**parts;
                let how = if how == Use::Kept && self.has_table(expr) { Use::Leaks } else { how };
                self.value(cond, Use::Looked, f, at);
                for one in [yes, no] {
                    self.goes = goes;
                    self.value(one, how, f, at);
                }
            }
            ExprKind::Unary(_, inner) => self.value(inner, Use::Looked, f, at),
            ExprKind::Interp(_, values) => self.values(values, Use::Looked, f, at),
            ExprKind::Call(call) => {
                let outer = at;
                let at = expr.span.end.saturating_sub(1);
                let is_own = is_own_call(call);
                let is_method = self.has_calls && !is_own && self.is_method(call);
                if self.has_calls && is_own {
                    self.of[f].push((at, Act::Ask(expr)));
                } else if self.has_calls && !is_method && (is_library(call) || self.is_foreign(call)) {
                    self.of[f].push((at, Act::Look(expr)));
                }
                if let (None, ExprKind::Local(id)) = (&call.method, &call.func.kind) {
                    self.results.push((*id, Vec::new(), how, goes));
                }
                if let (true, Use::Kept, [table]) = (is_clone(call), how, &call.args[..]) {
                    self.goes = Goes::Copy;
                    // Whoever gets the copy follows what is in both.
                    if self.has_calls {
                        self.of[f].push((at, Act::Look(expr)));
                    }
                    return self.value(table, Use::Looked, f, at);
                }
                if let (true, [table, behind]) = (is_global(&call.func, "setmetatable"), &call.args[..]) {
                    // It gives back the table itself.
                    if self.can_hold(table) {
                        let how = if table.place().is_some() { how } else { Use::Leaks };
                        self.goes = goes;
                        self.value(table, how, f, outer);
                        if table.place().is_some() {
                            self.value(table, Use::Edited, f, at);
                        }
                        self.behind(behind, f, at);
                        self.of[f].push((at, Act::Class(call)));
                        return;
                    }
                }
                let around = std::mem::replace(&mut self.lends_to, (self.has_calls && is_own).then_some(expr));
                // Whoever comes to the call comes to its end.
                let loose_end = self.loose_end.take();
                self.call(call, expr.span, (how, goes), f, at);
                (self.lends_to, self.loose_end) = (around, loose_end);
                if self.has_calls && (is_own || is_method) {
                    self.of[f].push((at, Act::Look(expr)));
                    // It can give back a table that it got: "return self".
                    let outer = if self.loose_end == Some(outer) { at } else { outer };
                    match how {
                        Use::Leaks if outer != u32::MAX => self.of[f].push((outer, Act::Leak(expr))),
                        Use::Spread => self.of[f].push((outer, Act::Spread(expr))),
                        _ => {}
                    }
                }
                if !is_harmless(call) {
                    self.others(f, at);
                }
            }
            ExprKind::Function(func) => {
                let around = self.lends_to.take();
                self.function(func);
                self.lends_to = around;
            }
            ExprKind::Nil
            | ExprKind::Bool(_)
            | ExprKind::Number(_)
            | ExprKind::Str(_)
            | ExprKind::Vararg
            | ExprKind::Global(_)
            | ExprKind::Error => {}
        }
    }

    /// What stands behind a table: a variable, or `{ __index = variable }`.
    fn behind(&mut self, expr: &'t Expr, f: FunctionId, at: u32) {
        match &expr.kind {
            ExprKind::Local(_) => self.value(expr, Use::Behind, f, at),
            ExprKind::Table(items) => {
                for item in items {
                    match item {
                        TableItem::Named(name, _, value) if &**name == "__index" => self.behind(value, f, at),
                        TableItem::Positional(value) | TableItem::Named(_, _, value) => {
                            self.value(value, Use::Leaks, f, at);
                        }
                        TableItem::Keyed(key, value) => {
                            self.value(key, Use::Leaks, f, at);
                            self.value(value, Use::Leaks, f, at);
                        }
                    }
                }
            }
            _ => self.value(expr, Use::Leaks, f, at),
        }
    }

    fn has_table(&self, expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Table(items) => !items.is_empty(),
            ExprKind::Group(inner) => self.has_table(inner),
            ExprKind::Binary(BinOp::And | BinOp::Or, a, b) => self.has_table(a) || self.has_table(b),
            ExprKind::IfElse(parts) => self.has_table(&parts[1]) || self.has_table(&parts[2]),
            _ => false,
        }
    }

    fn call(&mut self, call: &'t Call, span: Span, given: (Use, Goes), f: FunctionId, at: u32) {
        let calling =
            Calling { call, span, around: self.around, is_alone: false, is_among_changes: self.is_among_changes };
        if let (Some(edit), Some(ExprKind::Local(_) | ExprKind::Field(..) | ExprKind::Index(..))) =
            (Edit::of(call).filter(|_| self.can_hold(&call.args[0])), call.args.first().map(|table| &table.kind))
        {
            self.of[f].push((at, Act::Edit(edit, calling)));
            self.value(&call.args[0], Use::Edited, f, at);
            let last = call.args.len() - 1;
            for (place, arg) in call.args.iter().enumerate().skip(1) {
                let is_kept = edit == Edit::Insert && place == last;
                self.value(arg, if is_kept { Use::Kept } else { Use::Leaks }, f, at);
            }
            return;
        }
        if let (None, ExprKind::Global(name), Some(ExprKind::Function(func))) =
            (&call.method, &call.func.kind, call.args.first().map(|arg| &arg.kind))
        {
            if matches!(&**name, "pcall" | "xpcall") {
                self.of[f].push((at, Act::Protect(func.id, calling)));
            }
        }
        let how = match &call.func.kind {
            _ if call.method.is_some() => Use::Leaks,
            ExprKind::Global(name) => match &**name {
                "type" | "typeof" | "tostring" | "tonumber" | "print" | "warn" | "rawlen" => Use::Looked,
                "next" | "unpack" => Use::Spread,
                // They give back the table itself. In front of a loop, only the loop gets that.
                "pairs" | "ipairs" if matches!(given.0, Use::Spread | Use::Rounds) => given.0,
                _ => Use::Leaks,
            },
            ExprKind::Field(library, name, _) => match &library.kind {
                ExprKind::Global(library) if &**library == "table" => match &**name {
                    "find" | "concat" | "maxn" => Use::Looked,
                    "unpack" | "clone" => Use::Spread,
                    _ => Use::Leaks,
                },
                ExprKind::Global(library) if matches!(&**library, "math" | "string") => Use::Looked,
                _ => Use::Leaks,
            },
            _ => Use::Leaks,
        };
        match (&call.method, &call.func.kind) {
            (Some(_), _) if self.has_calls && self.is_method(call) => {
                self.value(&call.func, Use::Called, f, at);
                self.of[f].push((at, Act::Method(calling)));
            }
            (Some(_), _) => self.value(&call.func, Use::Leaks, f, at),
            (None, ExprKind::Local(id)) => {
                self.called[*id] += 1;
                self.of[f].push((at, Act::Call(calling)));
            }
            (None, _) => {
                self.value(&call.func, Use::Looked, f, at);
                if self.has_calls && self.is_method(call) {
                    self.of[f].push((at, Act::Method(calling)));
                }
            }
        }
        for (place, arg) in call.args.iter().enumerate() {
            self.goes = match call.func.kind {
                ExprKind::Local(id) if call.method.is_none() => Goes::Argument(id, place),
                ExprKind::Global(_) if how == Use::Rounds => given.1,
                _ => Goes::Anywhere,
            };
            self.value(arg, how, f, at);
        }
    }

    /// A variable, or a field of a field of one.
    fn chain(&mut self, expr: &'t Expr, how: Use, goes: Goes, f: FunctionId, at: u32) {
        let mut names = Vec::new();
        let mut object = expr;
        let root = loop {
            match &object.kind {
                ExprKind::Field(inner, name, _) => {
                    names.push(Some(Key::Text(name.as_bytes().into())));
                    object = inner;
                }
                ExprKind::Index(inner, key) => {
                    names.push(match &key.kind {
                        ExprKind::Str(text) => Some(Key::Text(text.clone())),
                        ExprKind::Number(number) => Key::number(*number),
                        _ => None,
                    });
                    self.value(key, Use::Leaks, f, object.span.end.saturating_sub(1));
                    object = inner;
                }
                ExprKind::Group(inner) => object = inner,
                ExprKind::Local(id) => break *id,
                _ => {
                    if matches!(&object.kind, ExprKind::Call(call) if self.is_foreign(call) || self.is_method(call)) {
                        self.look_at(expr, how, f);
                    }
                    // "(if isHidden then hidden else shown)[name] = door" can be in either of them.
                    let is_chosen = matches!(object.kind, ExprKind::IfElse(_) | ExprKind::Binary(..));
                    let is_changed = is_chosen && matches!(how, Use::Written | Use::Edited);
                    self.value(object, if is_changed { Use::Leaks } else { Use::Looked }, f, at);
                    // "find(name).size = 5"
                    if let ExprKind::Call(call) = &object.kind {
                        if let (None, ExprKind::Local(id)) = (&call.method, &call.func.kind) {
                            names.reverse();
                            self.results.push((*id, names, how, goes));
                        }
                    }
                    return;
                }
            }
        };
        if !self.holds[root] {
            return;
        }
        self.mentions.push(object.span.start);
        if f != self.ast.locals[root].home {
            // From the outside to the inside, the last one is the first name.
            match (how, names.last()) {
                (Use::Edited, None) => self.later.push((root, Some(None))),
                (Use::Written, Some(name)) => self.later.push((root, Some(name.clone()))),
                (Use::Leaks, None) => self.later.push((root, None)),
                _ => {}
            }
        }
        // Where it is used, if some runs don't come to the end.
        let at = if self.loose_end == Some(at) { expr.span.end.saturating_sub(1) } else { at };
        self.look_at(expr, how, f);
        match how {
            Use::Leaks if at != u32::MAX => {
                let act = self.lends_to.map_or(Act::Leak(expr), |call| Act::Lend(expr, call));
                self.of[f].push((at, act));
            }
            Use::Spread => self.of[f].push((at, Act::Spread(expr))),
            _ => {}
        }
        if how == Use::Behind {
            return;
        }
        if how == Use::Edited {
            names.reverse();
            names.push(None);
            self.paths.push((root, names, Use::Written, Goes::Anywhere));
        } else if how != Use::Looked || names.is_empty() {
            names.reverse();
            self.paths.push((root, names, how, goes));
        }
    }

    /// Somebody wants to know each part of `a.b.c`.
    fn look_at(&mut self, expr: &'t Expr, how: Use, f: FunctionId) {
        let mut one = expr;
        while let ExprKind::Field(inner, ..) | ExprKind::Index(inner, _) | ExprKind::Group(inner) = &one.kind {
            let is_read = !matches!(one.kind, ExprKind::Group(_)) && (how != Use::Written || !std::ptr::eq(one, expr));
            if is_read {
                self.of[f].push((one.span.end.saturating_sub(1), Act::Look(one)));
            }
            one = inner;
        }
    }

    /// Whether the tables of this variable can be followed: nobody else can reach them through it.
    pub fn is_followed(&self, id: LocalId) -> bool {
        !self.is_strange && self.can_follow(id)
    }

    /// The same for a variable that can have a table which somebody here makes.
    pub fn has_tables(&self, id: LocalId) -> bool {
        self.holds[id] && self.is_followed(id)
    }

    /// What is always in the table that a variable has from the beginning, if only this variable leads to it. `value`
    /// works out what somebody wrote down.
    pub fn fixed(&self, id: LocalId, table: &'t Expr, value: &dyn Fn(&'t Expr) -> Value) -> Option<Shape> {
        if self.is_strange || self.bases.get(&id).is_some_and(|base| base.behind.is_some()) {
            return None;
        }
        let mut tree = Tree::new(table);
        let mut left = Followed::new();
        for (_, names, how, goes) in of_variable(&self.paths, id) {
            self.use_it(&mut tree, names, *how, *goes, &mut left);
        }
        tree.shape(value)
    }

    /// Follows who else gets this table, or a part of it.
    fn use_it(
        &self,
        tree: &mut Tree<'t>,
        names: &[Option<Key>],
        how: Use,
        goes: Goes,
        left: &mut Followed<*const Tree<'t>>,
    ) {
        let Tree::Table(fields, is_whole) = tree else { return };
        if left.left == 0 {
            *tree = Tree::Open(true);
            return;
        }
        left.left -= 1;
        match (names, how) {
            ([], Use::Looked) if matches!(goes, Goes::Copy) => {
                fields.iter_mut().for_each(|(_, one)| self.use_it(one, &[], Use::Leaks, Goes::Anywhere, left));
            }
            (_, Use::Looked) => {}
            ([], Use::Spread | Use::Rounds) => {
                for (_, one) in fields {
                    match goes {
                        Goes::Rounds(None) => {}
                        Goes::Rounds(Some(id)) => self.give_to(one, id, left),
                        _ => self.use_it(one, &[], Use::Leaks, Goes::Anywhere, left),
                    }
                }
            }
            ([], Use::Kept | Use::Leaks) => match goes {
                Goes::Variable(id) => self.give_to(tree, id, left),
                Goes::Argument(id, place) => {
                    match self.callee[id].and_then(|function| self.params[function].get(place)) {
                        Some(param) => self.give_to(tree, *param, left),
                        None => *tree = Tree::Open(true),
                    }
                }
                Goes::Result(function) => match self.names.get(&function) {
                    Some(id) if left.enter(*id, true, tree) => {
                        for (_, names, how, goes) in of_variable(&self.results, *id) {
                            self.use_it(tree, names, *how, *goes, left);
                        }
                        left.open.pop();
                    }
                    Some(_) => {}
                    None => *tree = Tree::Open(true),
                },
                _ => *tree = Tree::Open(true),
            },
            ([], _) => *tree = Tree::Open(true),
            ([name], Use::Written) => match name {
                Some(name) => {
                    fields.retain(|(key, _)| key != name);
                    fields.push((name.clone(), Tree::Open(false)));
                }
                None => {
                    fields.clear();
                    *is_whole = false;
                }
            },
            ([name, rest @ ..], _) => {
                let is_it = |key: &Key| name.as_ref().is_none_or(|name| name == key);
                let parts = fields.iter_mut().filter(|(key, _)| is_it(key));
                parts.for_each(|(_, one)| self.use_it(one, rest, how, goes, left));
            }
        }
    }

    /// Whether nobody who gets a table through this parameter changes something in the tables that are in it, or gives
    /// one of these to somebody else. The table itself can change.
    pub fn leaves_inside_alone(&self, param: LocalId) -> bool {
        if let Some(is) = self.alone.borrow().get(&param) {
            return *is;
        }
        let is = !self.is_strange && !self.can_get_inside(param, 0, &mut Followed::new());
        self.alone.borrow_mut().insert(param, is);
        is
    }

    /// `depth` says how far inside of the table the values of this variable are: 0 is the table itself.
    fn can_get_inside(&self, id: LocalId, depth: usize, left: &mut Followed<usize>) -> bool {
        if !self.holds[id] || self.ast.locals[id].is_exported {
            return true;
        }
        left.enter(id, false, depth.min(2))
            && of_variable(&self.paths, id).any(|path| self.is_inside(path, depth, left))
    }

    fn is_inside(&self, (_, names, how, goes): &Path, depth: usize, left: &mut Followed<usize>) -> bool {
        if left.left == 0 {
            return true;
        }
        left.left -= 1;
        let depth = depth + names.len();
        match (how, goes) {
            (Use::Looked, Goes::Copy) => true,
            (Use::Looked, _) | (Use::Rounds, Goes::Rounds(None)) => false,
            (Use::Written, _) => depth > 1,
            (Use::Rounds, Goes::Rounds(Some(id))) => self.can_get_inside(*id, depth + 1, left),
            (Use::Kept | Use::Leaks, Goes::Variable(id)) => self.can_get_inside(*id, depth, left),
            (Use::Kept | Use::Leaks, Goes::Argument(id, place)) => {
                let param = self.callee[*id].and_then(|function| self.params[function].get(*place));
                param.is_none_or(|param| self.can_get_inside(*param, depth, left))
            }
            (Use::Kept | Use::Leaks, Goes::Result(function)) => self.names.get(function).is_none_or(|id| {
                left.enter(*id, true, depth.min(2))
                    && of_variable(&self.results, *id).any(|path| self.is_inside(path, depth, left))
            }),
            _ => true,
        }
    }

    /// Another variable has this table too.
    fn give_to(&self, tree: &mut Tree<'t>, id: LocalId, left: &mut Followed<*const Tree<'t>>) {
        if !self.holds[id] || self.ast.locals[id].is_exported {
            // Nobody wrote down what happens to it.
            *tree = Tree::Open(true);
        } else if left.enter(id, false, tree) {
            for (_, names, how, goes) in of_variable(&self.paths, id) {
                self.use_it(tree, names, *how, *goes, left);
            }
            left.open.pop();
        }
    }
}

impl<'t> Base<'t> {
    fn put(&mut self, name: &Rc<str>, put: Put<'t>) {
        match self.fields.iter_mut().find(|(other, _)| other == name) {
            Some((_, all)) => all.push(put),
            None => self.fields.push((name.clone(), vec![put])),
        }
    }
    pub fn get(&self, name: &str) -> Option<&[Put<'t>]> {
        self.fields.iter().find(|(other, _)| &**other == name).map(|(_, all)| &all[..])
    }
}

/// Those of one variable. They are sorted.
fn of_variable(paths: &[Path], id: LocalId) -> impl Iterator<Item = &Path> {
    let first = paths.partition_point(|(other, ..)| *other < id);
    paths[first..].iter().take_while(move |(other, ..)| *other == id)
}

/// `name.field`, where the name is a variable.
fn field_of(target: &Expr) -> Option<(LocalId, &Rc<str>)> {
    let ExprKind::Field(object, name, _) = &target.kind else { return None };
    match object.kind {
        ExprKind::Local(id) => Some((id, name)),
        _ => None,
    }
}

fn literal_name(expr: &Expr) -> Option<&str> {
    match &expr.ungrouped().kind {
        ExprKind::Str(text) => std::str::from_utf8(text).ok(),
        _ => None,
    }
}

/// Whether a function does nothing by itself yet: it is empty, only calls something ("Log.warn("Monitor has to do this")"),
/// or gives back something fixed.
fn is_stub(func: &Function) -> bool {
    let is_fixed = |value: &Expr| match &value.ungrouped().kind {
        ExprKind::Nil | ExprKind::Bool(_) | ExprKind::Number(_) | ExprKind::Str(_) => true,
        ExprKind::Table(items) => items.is_empty(),
        _ => false,
    };
    func.body.stats.iter().all(|stat| match &stat.kind {
        StatKind::Return(values) => values.iter().all(is_fixed),
        StatKind::Call(_) => true,
        _ => false,
    })
}

fn is_global(expr: &Expr, wanted: &str) -> bool {
    matches!(&expr.kind, ExprKind::Global(name) if &**name == wanted)
}

/// `table.clone(list)`
pub fn is_clone(call: &Call) -> bool {
    match (&call.method, &call.func.kind) {
        (None, ExprKind::Field(library, name, _)) => {
            &**name == "clone" && is_global(library, "table") && call.args.len() == 1 && call.args[0].place().is_some()
        }
        _ => false,
    }
}

/// What is in the new table, and what stands behind it: `setmetatable({ size = 1 }, Door)`.
fn made_with(call: &Call) -> Option<(&Vec<TableItem>, &Expr)> {
    match &call.args[..] {
        [Expr { kind: ExprKind::Table(items), .. }, behind] if is_global(&call.func, "setmetatable") => {
            Some((items, behind))
        }
        _ => None,
    }
}

/// Whether a call never leads to a function that somebody made in a script, at least not before it is over.
fn is_harmless(call: &Call) -> bool {
    let takes_function = || call.args.iter().any(|arg| matches!(arg.kind, ExprKind::Function(_)));
    match (&call.method, &call.func.kind) {
        (Some((name, _)), _) => &**name == "GetService" && is_global(&call.func, "game"),
        (None, ExprKind::Global(name)) => {
            matches!(
                &**name,
                "print"
                    | "warn"
                    | "type"
                    | "typeof"
                    | "tostring"
                    | "tonumber"
                    | "setmetatable"
                    | "getmetatable"
                    | "rawget"
                    | "rawset"
                    | "rawlen"
                    | "rawequal"
                    | "select"
                    | "pairs"
                    | "ipairs"
                    | "next"
                    | "unpack"
                    | "tick"
                    | "time"
            )
        }
        (None, ExprKind::Field(library, name, _)) => match &library.kind {
            ExprKind::Global(library) => match &**library {
                "math" | "bit32" | "utf8" | "os" | "buffer" | "vector" => true,
                "string" => &**name != "gsub",
                "table" => !matches!(&**name, "sort" | "foreach" | "foreachi"),
                _ => {
                    &**name == "new"
                        && !takes_function()
                        && library.starts_with(|first: char| first.is_ascii_uppercase())
                }
            },
            _ => false,
        },
        _ => false,
    }
}

/// What the script gives to its own functions.
struct Calls<'t> {
    /// The function of each variable that never has anything else.
    certain: Vec<Option<&'t Function>>,
    /// Each parameter of these with an argument for it.
    given: Vec<(LocalId, &'t Expr)>,
}

impl<'t> Calls<'t> {
    fn new(ast: &'t Ast) -> Self {
        let mut calls: Vec<(LocalId, &'t Call)> = Vec::new();
        // How many values each variable gets, and the last function among them.
        let mut gets: Vec<(u32, Option<&'t Function>)> = vec![(0, None); ast.locals.len()];
        let mut give = |id: LocalId, func: Option<&'t Function>| {
            gets[id].0 += 1;
            gets[id].1 = func;
        };
        let function = |value: Option<&'t Expr>| match value.map(|value| &value.ungrouped().kind) {
            Some(ExprKind::Function(func)) => Some(&**func),
            _ => None,
        };
        ast.main.body.walk(
            &mut |stat| match &stat.kind {
                StatKind::LocalFunction { var, func } => give(*var, Some(func)),
                StatKind::Function { target: Expr { kind: ExprKind::Local(id), .. }, func } => give(*id, Some(func)),
                StatKind::Local { vars, values } if !values.is_empty() => {
                    vars.iter().enumerate().for_each(|(at, id)| give(*id, function(values.get(at))));
                }
                StatKind::Assign { targets, values } => {
                    for (at, target) in targets.iter().enumerate() {
                        if let ExprKind::Local(id) = target.kind {
                            give(id, function(values.get(at)));
                        }
                    }
                }
                StatKind::Compound { target: Expr { kind: ExprKind::Local(id), .. }, .. } => give(*id, None),
                StatKind::GenericFor { vars, .. } => vars.iter().for_each(|id| give(*id, None)),
                _ => {}
            },
            &mut |expr| {
                if let ExprKind::Call(call) = &expr.kind {
                    if let (None, ExprKind::Local(id)) = (&call.method, &call.func.kind) {
                        calls.push((*id, call));
                    }
                }
            },
        );
        let certain: Vec<_> = gets.iter().map(|(count, func)| func.filter(|_| *count == 1)).collect();
        let mut given = Vec::new();
        for (id, call) in calls {
            if let Some(function) = certain[id] {
                given.extend(function.params.iter().copied().zip(&call.args));
            }
        }
        Self { certain, given }
    }
}

/// A table as it is written down, with what the script does to it.
enum Tree<'t> {
    Value(&'t Expr),
    Table(Vec<(Key, Tree<'t>)>, bool),
    /// Anybody can do anything with it.
    Open(bool),
}

impl<'t> Tree<'t> {
    fn new(expr: &'t Expr) -> Self {
        let ExprKind::Table(items) = &expr.ungrouped().kind else { return Self::Value(expr) };
        if items.len() > MANY {
            return Self::Open(true);
        }
        let (mut fields, mut is_whole, mut count) = (Vec::<(Key, Tree)>::new(), true, 0.0);
        for (at, item) in items.iter().enumerate() {
            let (key, value) = match item {
                TableItem::Positional(value) => {
                    count += 1.0;
                    is_whole &= at + 1 < items.len() || !value.is_multi();
                    (Key::number(count), value)
                }
                TableItem::Named(name, _, value) => (Some(Key::Text(name.as_bytes().into())), value),
                TableItem::Keyed(key, value) => match &key.kind {
                    ExprKind::Str(text) => (Some(Key::Text(text.clone())), value),
                    ExprKind::Number(number) => (Key::number(*number), value),
                    _ => (None, value),
                },
            };
            match key {
                Some(key) => {
                    fields.retain(|(name, _)| *name != key);
                    fields.push((key, Self::new(value)));
                }
                None => is_whole = false,
            }
        }
        if !is_whole {
            // The field without a known name may be any of them.
            fields.clear();
        }
        Self::Table(fields, is_whole)
    }

    fn shape(&self, value: &dyn Fn(&'t Expr) -> Value) -> Option<Shape> {
        let Self::Table(fields, is_whole) = self else { return None };
        let mut shape = Shape { rest: if *is_whole { Value::kinds(NIL) } else { Value::ALL }, ..Shape::empty() };
        for (key, tree) in fields {
            let value = match tree {
                Self::Value(expr) => value(expr),
                Self::Open(is_table) => {
                    if *is_table {
                        Value::kinds(TABLE)
                    } else {
                        Value::ALL
                    }
                }
                Self::Table(..) => {
                    let shape = tree.shape(value).expect("it is a table");
                    Value::new(crate::possible::What::Fixed(shape.into()))
                }
            };
            shape.set(key.clone(), value);
        }
        Some(shape)
    }
}
