//! The error finder: looks for mistakes in a script without running it.
//!
//! An `Error` fails whenever the line is reached; a `Warning` runs, but
//! probably not as intended. Rules that Roblox Studio also has go by the same
//! names, so that `--!nolint` comments work in both.

mod calls;
mod declared;
mod infer;
mod itself;
mod lists;
mod meant;
mod near;
mod needs;
mod piling;
mod properties;
mod restricted;
pub(crate) mod roblox;

use crate::quick::{Map as HashMap, Set as HashSet};
use std::cell::{Cell, OnceCell};
use std::rc::Rc;

use crate::ast::*;
use crate::because::{Because, Reason};
use crate::budget::{self, Steps};
use crate::diag::{Diagnostic, LineMap, Severity, Span};
use crate::environment::{self, is_opener};
use crate::flow::Flow;
use crate::loops::{self, Act, Kind};
use crate::parser::{parse, Parsed};
use crate::possible::{What, FALSE, NILS, OTHER};
use crate::simpler::{self, Simpler};
use crate::types::{Book, Meant, Types};
use infer::Type;
use roblox::{api, closest, Api};

/// Every rule with what it is about. `Syntax` cannot be turned off.
pub const RULES: &[(&str, &str)] = &[
    ("Syntax", "the script does not follow the grammar, and cannot start"),
    ("TypeMismatch", "a value is used in a way that its type does not allow"),
    ("UnknownGlobal", "a name that is neither built in nor assigned in the script"),
    (
        "AskedInVain",
        "a condition about a name that only exists in another place of the script, or is spelled in another way there",
    ),
    ("UnknownMember", "a function, property or enum item that does not exist"),
    ("UnknownType", "a class or service name that does not exist"),
    ("ReadOnlyMember", "an assignment to something that cannot be changed"),
    ("ArgumentCount", "too few or too many arguments"),
    ("FormatString", "a malformed format string or string pattern"),
    ("CallbackResult", "a function is called where it should be passed on"),
    ("FailingCall", "a call that always stops with an error, which our interpreter found by trying it"),
    ("MethodCall", "`.` and `:` are mixed up"),
    ("InfiniteLoop", "a loop that never waits nor ends, or a function that only calls itself"),
    ("UninitializedLocal", "a variable that never gets a value"),
    ("AlwaysTrue", "a condition that does not depend on what it compares"),
    ("ImpossibleCondition", "a condition that can't be met, because of what holds on every path to it"),
    ("MisspelledField", "a field of `self` that nothing sets, while one with nearly the same name is set"),
    ("ComparisonPrecedence", "a comparison that is grouped in an unexpected way"),
    ("MisleadingAndOr", "`a and b or c` where b is false or nil"),
    ("DuplicateCondition", "the same condition is checked twice"),
    ("DuplicateFunction", "a function is replaced by another one of the same name"),
    ("DuplicateLocal", "a name is declared twice in one statement"),
    ("LocalShadow", "a new variable hides one that was probably meant"),
    ("TableLiteral", "a table sets the same key twice"),
    ("ForRange", "a numeric loop that does not run as intended"),
    ("UnbalancedAssignment", "the numbers of variables and values differ"),
    ("SelfAssignment", "a variable is assigned to itself"),
    ("UnreachableCode", "code that can never run"),
    ("ImplicitReturn", "a function that gives a value on some paths and nothing on others"),
    ("GlobalUsedAsLocal", "a global that is only used inside one function"),
    ("BuiltinGlobalWrite", "a built-in name is replaced"),
    ("DeprecatedGlobal", "a global that Roblox has deprecated"),
    ("DeprecatedApi", "a function or property that Roblox has deprecated"),
    ("UnusedResult", "a function is called only for a result that is thrown away"),
    ("LocalUnused", "a variable that is never read"),
    ("FunctionUnused", "a local function that is never used"),
    ("ImportUnused", "a module or service that is never used"),
    ("SimplerCode", "the same can be written in a simpler way (only with --tidy)"),
    ("CommentDirective", "a `--!nolint` comment that has no effect"),
];

/// Globals of the test frameworks TestEZ and Jest.
const TEST_GLOBALS: [&str; 19] = [
    "describe",
    "fdescribe",
    "xdescribe",
    "xit",
    "it",
    "expect",
    "beforeAll",
    "afterAll",
    "beforeEach",
    "afterEach",
    "describeFOCUS",
    "describeSKIP",
    "itFOCUS",
    "itSKIP",
    "itFIXME",
    "FOCUS",
    "SKIP",
    "FIXME",
    "jest",
];

/// Globals that other programs that run Luau give to their scripts. Who uses one writes for that program.
const FOREIGN_GLOBALS: [&str; 1] = ["zune"];

/// What means the same in every script, whoever gives it its names. Others can hand out their own "game" or "Instance", and
/// add to the libraries.
const STAY: [&str; 9] = ["string", "table", "math", "bit32", "utf8", "tostring", "tonumber", "type", "typeof"];

/// What Lua has outside of Roblox. Who uses one has many more of them.
const OF_PLAIN_LUA: [&str; 2] = ["io", "arg"];

/// What programs give to a script that run it in the games of others. They have all of these together.
pub(crate) const OF_EXECUTORS: [&str; 38] = [
    "Drawing",
    "appendfile",
    "checkcaller",
    "clonefunction",
    "cloneref",
    "delfile",
    "delfolder",
    "firesignal",
    "getcallbackvalue",
    "getconnections",
    "getcustomasset",
    "getexecutorname",
    "getgc",
    "getgenv",
    "gethiddenproperty",
    "gethui",
    "getnamecallmethod",
    "getrawmetatable",
    "getrenv",
    "getsynasset",
    "hookfunction",
    "hookmetamethod",
    "http_request",
    "identifyexecutor",
    "isfile",
    "isfolder",
    "listfiles",
    "makefolder",
    "newcclosure",
    "protectgui",
    "queue_on_teleport",
    "readfile",
    "setclipboard",
    "sethiddenproperty",
    "setreadonly",
    "syn",
    "toclipboard",
    "writefile",
];

/// Whether a script that names this one was written for another place than a game of Roblox.
fn is_only_elsewhere(name: &str) -> bool {
    OF_PLAIN_LUA.contains(&name) || OF_EXECUTORS.contains(&name)
}

/// Finds the problems in a script, in the order of the source. As long as
/// there are syntax errors, only those are reported.
pub fn check(source: &[u8]) -> Vec<Diagnostic> {
    find(source, &parse(source), false)
}

/// The same without the warnings, and without the work for them: looking for a name that was probably meant takes long
/// in a script with many names.
pub fn check_errors(source: &[u8]) -> Vec<Diagnostic> {
    errors_in(source, &parse(source))
}

/// The same for a script that was read already.
pub fn errors_in(source: &[u8], parsed: &Parsed) -> Vec<Diagnostic> {
    let mut found = find(source, parsed, true);
    found.retain(|d| d.severity == Severity::Error);
    found
}

/// What a check of a game shows: the errors, the code that never runs, and the connections that pile up.
pub fn mistakes_in(source: &[u8], parsed: &Parsed) -> Vec<Diagnostic> {
    if !parsed.errors.is_empty() && describes_types(source) {
        return Vec::new();
    }
    let mut found = find(source, parsed, true);
    found.retain(|d| d.severity == Severity::Error || d.rule == "ImpossibleCondition");
    if parsed.errors.is_empty() {
        found.extend(piling::find(parsed));
        found.sort_by_key(|d| d.span.start);
    }
    found
}

/// Is this a file for editors that only describes types, with lines such as "declare function warn(...any)" and "declare _G: {"? It never
/// runs.
pub(crate) fn describes_types(source: &[u8]) -> bool {
    source.split(|byte| *byte == b'\n').any(|line| {
        let mut words = line.split(u8::is_ascii_whitespace).filter(|word| !word.is_empty());
        if words.next() != Some(b"declare") {
            return false;
        }
        let first = words.next().unwrap_or_default();
        let next = words.next().unwrap_or_default();
        let name = first.iter().take_while(|byte| byte.is_ascii_alphanumeric() || **byte == b'_').count();
        match first {
            b"function" | b"class" => !next.is_empty(),
            b"extern" => next == b"type",
            _ => name > 0 && (first[name..].starts_with(b":") || name == first.len() && next.starts_with(b":")),
        }
    })
}

/// What could be written in a simpler way, if the script doesn't say that it wants to hear nothing of it. Not a part of
/// [`check`], because it is a matter of taste.
pub fn simpler(source: &str, parsed: &Parsed) -> Vec<Simpler> {
    if directives(source.as_bytes()).0.contains("SimplerCode") {
        return Vec::new();
    }
    simpler::find(source, parsed)
}

/// The same as [`check`] for a script that was read already.
pub fn check_parsed(source: &[u8], parsed: &Parsed) -> Vec<Diagnostic> {
    find(source, parsed, false)
}

fn find(source: &[u8], parsed: &Parsed, only_errors: bool) -> Vec<Diagnostic> {
    if !parsed.errors.is_empty() {
        #[cfg(feature = "ulua")]
        return crate::ulua::second_opinion(source, parsed.errors.clone());
        #[cfg(not(feature = "ulua"))]
        return parsed.errors.clone();
    }
    let mut linter = Linter::new(source, parsed);
    linter.only_errors = only_errors;
    linter.look();
    budget::between();
    linter.own_arguments();
    linter.endless_calls();
    linter.failing_calls();
    linter.finish();
    budget::between();
    if !only_errors && !parsed.ast.types.is_empty() {
        add_hints(source, parsed, &mut linter.found);
    }
    if let Some(own) = parsed.with_own_globals(source) {
        budget::between();
        add_errors_of_globals(source, &own, &mut linter.found);
    }
    let (ignored, mut found) = directives(source);
    let errors: HashSet<u32> =
        linter.found.iter().filter(|d| d.severity == Severity::Error).map(|d| d.span.start).collect();
    // What fails there says more.
    linter.found.retain(|d| d.rule != "UninitializedLocal" || !errors.contains(&d.span.start));
    found.extend(linter.found);
    found.retain(|d| !ignored.contains(&d.rule));
    found.sort_by_key(|d| (d.span.start, d.severity));
    found.dedup_by(|b, a| a.span == b.span && a.message == b.message);
    found
}

/// The errors that come from what the globals of the script hold. `parsed` has "local" in front of them.
fn add_errors_of_globals(source: &[u8], parsed: &Parsed, found: &mut Vec<Diagnostic>) {
    let mut linter = Linter::new(source, parsed);
    linter.only_errors = true;
    linter.look();
    linter.own_arguments();
    linter.endless_calls();
    linter.failing_calls();
    let is_told = |one: &Diagnostic| {
        found.iter().any(|told| {
            let is_same = told.span.start <= one.span.end && one.span.start <= told.span.end;
            told.severity == Severity::Error && is_same
        })
    };
    let new: Vec<_> = linter.found.into_iter().filter(|one| one.severity == Severity::Error && !is_told(one)).collect();
    found.extend(new);
}

/// What is only wrong if the types are right that somebody wrote.
fn add_hints(source: &[u8], parsed: &Parsed, found: &mut Vec<Diagnostic>) {
    let mut linter = Linter::new(source, parsed);
    linter.is_second = true;
    linter.written = parsed.ast.functions();
    linter.find_local_functions();
    linter.unknown_types();
    linter.look();
    let known: HashMap<_, _> = found.iter().enumerate().map(|(at, one)| ((one.rule, one.span), at)).collect();
    for hint in linter.found {
        match known.get(&(hint.rule, hint.span)) {
            None => found.push(hint),
            // Without the type it was only a guess.
            Some(at) if found[*at].severity == Severity::Warning && !hint.message.starts_with(&found[*at].message) => {
                found[*at] = hint;
            }
            Some(_) => {}
        }
    }
}

/// What doesn't fit the descriptions that somebody wrote of the modules that this script requires, by the places of the
/// calls. These are hints: nobody knows whether a description is right.
pub fn described<'a>(source: &'a [u8], parsed: &'a Parsed, books: HashMap<u32, &'a Book<'a>>) -> Vec<Diagnostic> {
    if books.is_empty() || !parsed.errors.is_empty() {
        return Vec::new();
    }
    let mut linter = Linter::new(source, parsed);
    linter.is_second = true;
    linter.books = books;
    linter.written = parsed.ast.functions();
    linter.find_local_functions();
    linter.find_books();
    linter.look();
    let (ignored, _) = directives(source);
    let mut found = linter.found;
    found.retain(|one| !ignored.contains(&one.rule));
    found.sort_by_key(|one| one.span.start);
    found.dedup_by(|b, a| a.span == b.span && a.message == b.message);
    found
}

/// Whether a script turns a rule off for itself.
pub fn is_off(source: &[u8], rule: &str) -> bool {
    directives(source).0.contains(rule)
}

/// Reads `--!nolint` comments, with or without the name of a rule.
fn directives(source: &[u8]) -> (HashSet<&'static str>, Vec<Diagnostic>) {
    let mut ignored = HashSet::default();
    let mut found = Vec::new();
    let mut start = 0;
    for line in source.split(|b| *b == b'\n') {
        let text = String::from_utf8_lossy(line);
        let text = text.trim();
        if let Some(rest) = text.strip_prefix("--!nolint") {
            let name = rest.trim();
            match RULES.iter().find(|(rule, _)| *rule == name) {
                _ if name.is_empty() => ignored.extend(RULES.iter().map(|(rule, _)| *rule)),
                Some((rule, _)) => {
                    ignored.insert(*rule);
                }
                // Studio has a few rules that are not needed here.
                None if ["SameLineStatement", "MultiLineStatement", "PlaceholderRead"].contains(&name)
                    || ["IntegerParsing", "TableOperations", "RedundantNativeAttribute"].contains(&name) => {}
                None => {
                    let hint = closest(name, RULES.iter().map(|(rule, _)| *rule));
                    let message = format!("There is no rule named '{name}'{}", did_you_mean(hint));
                    let span = Span { start, end: start + line.len() as u32 };
                    found.push(Diagnostic {
                        severity: Severity::Warning,
                        rule: "CommentDirective",
                        message,
                        span,
                        because: Vec::new(),
                    });
                }
            }
        } else if !text.is_empty() && !text.starts_with("--") {
            break;
        }
        start += line.len() as u32 + 1;
    }
    (ignored, found)
}

fn did_you_mean(hint: Option<&str>) -> String {
    hint.map_or(String::new(), |hint| format!("; did you mean '{hint}'?"))
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Use {
    Write,
    Read,
    /// Called or indexed, which fails if there is no value.
    Needed,
}

/// Whether two names are the same, or differ by one letter or by big and small letters. One and many are different
/// things, and short names look alike anyway.
fn is_nearly(name: &str, other: &str) -> bool {
    let is_same_word = other.trim_end_matches('s') == name.trim_end_matches('s');
    name == other
        || name.len() > 4
            && (other.eq_ignore_ascii_case(name) || !is_same_word && roblox::distance(name, other, 1) == Some(1))
}

struct GlobalUse {
    name: Rc<str>,
    span: Span,
    kind: Use,
    /// Index of the function it is in, counted in source order; 0 is the script.
    function: usize,
    conditional: bool,
}

struct FunctionState {
    /// How many blocks that may not run surround the current position.
    conditional: u32,
}

/// A function of a table, `function table.name()`.
struct Method<'a> {
    func: &'a Function,
    is_method: bool,
    params: Vec<LocalId>,
    span: Span,
}

/// What is known about a local that is only ever assigned at its declaration.
#[derive(Clone, Default)]
struct LocalFacts {
    ty: Type,
    /// Declared without a value and never assigned.
    empty: bool,
    /// Parameter count, for functions that take a fixed number.
    params: Option<usize>,
    /// A function that never returns a value.
    returns_nothing: bool,
    /// The name of one of Roblox's enums, if it always holds that.
    is_enum: Option<&'static str>,
    /// Something inside of an object of Roblox. See [`Linter::is_child`].
    is_child: bool,
    /// Whoever wrote it says that it can be anything. See [`Linter::is_any`].
    is_any: bool,
    /// A function that only says whether this parameter has this type, or doesn't have it.
    asks_type: Option<(usize, Rc<[u8]>, bool)>,
    /// Makes an object out of the name of its class and a table of properties. See [`properties`].
    makes: Option<properties::Maker>,
}

impl LocalFacts {
    fn of_function(func: &Function) -> Self {
        Self {
            ty: Type::Function,
            empty: false,
            params: (!func.is_vararg).then_some(func.params.len()),
            returns_nothing: !returns_value(&func.body),
            is_enum: None,
            is_child: false,
            is_any: false,
            asks_type: None,
            makes: None,
        }
    }
}

struct Linter<'a> {
    source: &'a [u8],
    steps: Steps,
    /// Nobody will see the warnings.
    only_errors: bool,
    ast: &'a Ast,
    api: &'static Api,
    lines: LineMap,
    flow: &'a Flow,
    parsed: &'a Parsed,
    /// Only made once there is something to explain.
    because: OnceCell<Because<'a>>,
    found: Vec<Diagnostic>,
    facts: Vec<LocalFacts>,
    /// The locals in scope, with the number of the function that has them.
    scope: Vec<(LocalId, usize)>,
    functions: Vec<FunctionState>,
    /// Numbers of the functions around the current position.
    nesting: Vec<usize>,
    function_count: usize,
    globals: Vec<GlobalUse>,
    /// Where a global in an open script has nearly the name of a variable that can be used there.
    nearly: HashSet<u32>,
    /// Globals that the script itself assigns.
    assigned: HashSet<Rc<str>>,
    /// Globals that the script calls inside a `pcall`, to see whether they are there.
    tried: HashSet<Rc<str>>,
    /// What only runs if a global has a value: "if __LEMUR__ then os.exit(1) end".
    behind: Vec<(Rc<str>, Span)>,
    /// Blocks that only run with something that a test gives in place of a thing of Roblox.
    stand_ins: Vec<Span>,
    /// Members that Roblox's libraries lack, such as "debug.getcoverage", and whether the code there only asks for one.
    lacking: Vec<(String, Span, bool)>,
    /// The functions that a `pcall` gets, and whether the script is for Studio itself.
    caught: OnceCell<Vec<Span>>,
    searched: OnceCell<HashSet<LocalId>>,
    for_studio: OnceCell<bool>,
    /// The tables that are only ever lists.
    lists: OnceCell<HashSet<LocalId>>,
    /// What "self" keeps in each field, if that is always a new object of Roblox.
    kept: OnceCell<HashMap<Rc<str>, Type>>,
    /// The same for variables that are assigned to later.
    kept_in_locals: OnceCell<HashMap<LocalId, Type>>,
    /// Every name that the script uses for a field.
    fields: HashSet<Rc<str>>,
    methods: HashMap<(LocalId, Rc<str>), Method<'a>>,
    /// Every name that something other than "function table.name()" gives a value to.
    given: HashSet<Rc<str>>,
    /// The variables that hold an object of a class, with the class: "self" in "function Door:open()".
    objects: HashMap<LocalId, LocalId>,
    /// The tables that have "Door.__index = Door".
    classes: HashSet<LocalId>,
    /// The local functions that nobody replaces.
    local_functions: HashMap<LocalId, &'a Function>,
    /// All functions by their numbers, once the script was gone through.
    numbered: Vec<Option<&'a Function>>,
    /// The same, but only in the second look.
    written: Vec<Option<&'a Function>>,
    /// This look also believes the types that somebody wrote. Everything that it finds is only a hint.
    is_second: bool,
    types: Types<'a>,
    /// For each local, its type, as far as somebody wrote it down.
    meant: Vec<Option<Meant<'a>>>,
    /// What the functions around the current position give back.
    returns: Vec<Option<&'a TypeNote>>,
    /// Where the type is written that led to what is looked at now.
    leans_on: Cell<Option<declared::Lean<'a>>>,
    /// Descriptions of modules, by the places of the calls that require them. With any, only what follows from these is
    /// told.
    books: HashMap<u32, &'a Book<'a>>,
    /// Each variable and field that some condition asks about, and those that get a value, with the first place. Only
    /// made in the second look.
    asked: OnceCell<HashMap<String, u32>>,
    /// Variables that got a value after somebody asked whether it is there.
    are_there: HashSet<LocalId>,
    /// What was already said to be nil perhaps, for each function.
    told: HashSet<(u32, String)>,
    /// Facts about the global functions of the script.
    global_functions: HashMap<Rc<str>, LocalFacts>,
    /// Other names can come into the script than those that it sets.
    is_open: bool,
    /// How many calls around the current position want an error, as in `expect(function() ... end).to.throw()`.
    meant_to_fail: u32,
    /// The calls there, by where they begin.
    excused: HashSet<u32>,
}

impl<'a> Linter<'a> {
    fn new(source: &'a [u8], parsed: &'a Parsed) -> Self {
        let ast = &parsed.ast;
        let mut linter = Self {
            source,
            steps: Steps::default(),
            only_errors: false,
            ast,
            api: api(),
            lines: LineMap::new(source),
            flow: parsed.flow(),
            parsed,
            because: OnceCell::new(),
            found: Vec::new(),
            facts: vec![LocalFacts::default(); ast.locals.len()],
            scope: Vec::new(),
            functions: Vec::new(),
            nesting: vec![0],
            function_count: 0,
            globals: Vec::new(),
            nearly: HashSet::default(),
            assigned: HashSet::default(),
            tried: HashSet::default(),
            behind: Vec::new(),
            stand_ins: Vec::new(),
            lacking: Vec::new(),
            caught: OnceCell::new(),
            searched: OnceCell::new(),
            for_studio: OnceCell::new(),
            lists: OnceCell::new(),
            kept: OnceCell::new(),
            kept_in_locals: OnceCell::new(),
            fields: HashSet::default(),
            methods: HashMap::default(),
            given: HashSet::default(),
            objects: HashMap::default(),
            classes: HashSet::default(),
            local_functions: HashMap::default(),
            numbered: Vec::new(),
            written: Vec::new(),
            is_second: false,
            types: Types::new(ast),
            meant: vec![None; ast.locals.len()],
            returns: vec![None],
            leans_on: Cell::new(None),
            books: HashMap::default(),
            asked: OnceCell::new(),
            are_there: HashSet::default(),
            told: HashSet::default(),
            global_functions: HashMap::default(),
            is_open: false,
            meant_to_fail: 0,
            excused: HashSet::default(),
        };
        budget::between();
        linter.survey(&ast.main.body);
        budget::between();
        linter
    }

    fn find_local_functions(&mut self) {
        let ast = self.ast;
        let mut add = |id: LocalId, func: &'a Function| {
            if !ast.locals[id].assigned() {
                self.local_functions.insert(id, func);
            }
        };
        ast.main.body.each_stat(&mut |stat| match &stat.kind {
            StatKind::LocalFunction { var, func } => add(*var, func),
            StatKind::Local { vars, values } => {
                for (var, value) in vars.iter().zip(values) {
                    if let ExprKind::Function(func) = &value.kind {
                        add(*var, func);
                    }
                }
            }
            _ => {}
        });
        self.find_objects();
    }

    /// Which variables hold objects of a class of this script: "function Door:open()", "function Door.open(self)" and
    /// "local self = setmetatable({}, Door)".
    fn find_objects(&mut self) {
        let ast = self.ast;
        let mut found = HashMap::default();
        // The tables that have "Door.__index = Door". Another table of functions can be for something that calls them in
        // its own way.
        let mut classes = HashSet::default();
        ast.main.body.each_stat(&mut |stat| match &stat.kind {
            StatKind::Assign { targets, values } => {
                let (Some(target), Some(value)) = (targets.first(), values.first()) else { return };
                let ExprKind::Field(class, name, _) = &target.kind else { return };
                if let (ExprKind::Local(class), "__index", true) =
                    (&class.kind, &**name, infer::same(class, value.ungrouped()))
                {
                    classes.insert(*class);
                }
            }
            StatKind::Function { target, func } => {
                let ExprKind::Field(class, ..) = &target.kind else { return };
                let (ExprKind::Local(class), Some(first)) = (&class.kind, func.params.first()) else { return };
                if func.is_method || &*ast.locals[*first].name == "self" {
                    found.insert(*first, (*class, func.is_method));
                }
            }
            StatKind::Local { vars, values } => {
                let (Some(var), Some(ExprKind::Call(call))) =
                    (vars.first(), values.first().map(|value| &value.ungrouped().kind))
                else {
                    return;
                };
                let is_made = matches!(&call.func.kind, ExprKind::Global(name) if &**name == "setmetatable");
                if let (true, Some(ExprKind::Local(class))) = (is_made, call.args.get(1).map(|class| &class.kind)) {
                    found.insert(*var, (*class, false));
                }
            }
            _ => {}
        });
        found.retain(|object, (class, is_method)| {
            let is_changed = ast.locals[*object].assigned() || ast.locals[*class].assigned();
            !is_changed && (*is_method || classes.contains(class))
        });
        self.objects = found.into_iter().map(|(object, (class, _))| (object, class)).collect();
        self.classes = classes;
    }

    /// Goes through the script.
    fn look(&mut self) {
        self.functions.push(FunctionState { conditional: 0 });
        self.body(&self.ast.main.body);
    }

    fn report(&mut self, severity: Severity, rule: &'static str, span: Span, message: impl Into<String>) {
        let (mut severity, mut message) = (severity, message.into());
        if self.is_second {
            let Some(at) = self.leans_on.get() else { return }; // The first look finds it too.
            severity = Severity::Warning;
            message += &match at {
                declared::Lean::Here(_) if !self.books.is_empty() => return,
                declared::Lean::Here(at) => format!(" (According to the type on line {})", self.lines.line(at)),
                declared::Lean::Book(name) => format!(" (According to your description of {name})"),
            };
        }
        self.found.push(Diagnostic { severity, rule, message, span, because: Vec::new() });
    }

    fn error(&mut self, rule: &'static str, span: Span, message: impl Into<String>) {
        if self.meant_to_fail > 0 || !self.flow.paths.is_reached(span.start) {
            return; // Code that never runs never fails.
        }
        self.report(Severity::Error, rule, span, message);
        if !self.is_second {
            self.give_reasons(span);
        }
    }

    /// Gives the last problem its reasons, if it is about a value that comes from somewhere else.
    fn give_reasons(&mut self, span: Span) {
        let mut asked = None;
        if self.flow.has_value(span) {
            self.ast.main.body.each_expr(&mut |expr| {
                if expr.span == span && self.flow.value(expr).is_some() {
                    asked = Some(expr);
                }
            });
        }
        if let (Some(expr), Some(last)) = (asked, self.found.last_mut()) {
            last.because = self.because.get_or_init(|| Because::new(self.parsed)).of(expr);
        }
    }

    fn warn(&mut self, rule: &'static str, span: Span, message: impl Into<String>) {
        self.report(Severity::Warning, rule, span, message);
    }

    fn name(&self, id: LocalId) -> Rc<str> {
        self.ast.locals[id].name.clone()
    }

    /// Collects the names that are defined anywhere in the script.
    fn survey(&mut self, block: &'a Block) {
        let mut replaced = Vec::new();
        let mut writes: HashMap<Rc<str>, u32> = HashMap::default();
        block.each_stat(&mut |stat| match &stat.kind {
            StatKind::Assign { targets, .. } => {
                for target in targets {
                    self.survey_target(target);
                    if let ExprKind::Field(_, name, _) = &target.kind {
                        self.given.insert(name.clone());
                    }
                    if let ExprKind::Global(name) = &target.kind {
                        *writes.entry(name.clone()).or_default() += 1;
                    }
                }
            }
            StatKind::Function { target, func } => {
                self.survey_target(target);
                if let ExprKind::Global(name) = &target.kind {
                    *writes.entry(name.clone()).or_default() += 1;
                    self.global_functions.insert(name.clone(), LocalFacts::of_function(func));
                }
                if let ExprKind::Field(object, name, _) = &target.kind {
                    if let ExprKind::Local(id) = object.kind {
                        let method =
                            Method { func, is_method: func.is_method, params: func.params.clone(), span: target.span };
                        if self.methods.insert((id, name.clone()), method).is_some() {
                            replaced.push((id, name.clone()));
                        }
                    }
                }
            }
            _ => {}
        });
        budget::between();
        block.each_expr(&mut |expr| match &expr.kind {
            ExprKind::Table(items) => {
                for item in items {
                    if let TableItem::Named(name, ..) = item {
                        self.given.insert(name.clone());
                        self.fields.insert(name.clone());
                    }
                }
            }
            ExprKind::Global(name) if is_opener(name) => self.is_open = true,
            _ => {}
        });
        self.is_open = self.is_open && environment::is_open(self.ast);
        self.global_functions.retain(|name, _| writes[name] == 1);
        for key in replaced {
            self.methods.remove(&key);
        }
    }

    fn survey_target(&mut self, target: &Expr) {
        match &target.kind {
            ExprKind::Global(name) => {
                self.assigned.insert(name.clone());
            }
            ExprKind::Field(object, name, _) => {
                self.fields.insert(name.clone());
                // A replaced function may take anything.
                if let ExprKind::Local(id) = object.kind {
                    if self.methods.contains_key(&(id, name.clone())) {
                        self.methods.remove(&(id, name.clone()));
                    }
                }
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------ statements

    /// A block whose locals go out of scope at its end.
    fn body(&mut self, block: &Block) {
        let depth = self.scope.len();
        self.statements(block);
        self.scope.truncate(depth);
    }

    /// A block that may not run, or not exactly once.
    fn conditional(&mut self, block: &Block) {
        self.functions.last_mut().expect("in a function").conditional += 1;
        self.body(block);
        self.functions.last_mut().expect("in a function").conditional -= 1;
    }

    fn statements(&mut self, block: &Block) {
        let mut defined: HashMap<String, Span> = HashMap::default();
        let mut reported = false;
        for (index, stat) in block.stats.iter().enumerate() {
            self.stat(stat);
            if !reported && self.ends(stat, block.stats.get(index + 1)) {
                // A `return` after `error()` keeps type checkers happy.
                let pointless =
                    |s: &&Stat| !matches!(s.kind, StatKind::Type(_) | StatKind::Error | StatKind::Return(_));
                let next = block.stats[index + 1..].iter().find(pointless);
                if let Some(next) = next {
                    reported = true;
                    let line = self.lines.line(stat.span.start);
                    let reason = match stat.kind {
                        StatKind::While { .. } | StatKind::Repeat { .. } => "the loop above never ends",
                        StatKind::Call(_) => "'error' stops the function",
                        _ => "the code above always leaves this block",
                    };
                    self.warn("UnreachableCode", next.span, format!("This never runs: {reason} (line {line})"));
                }
            }
            let function = match &stat.kind {
                StatKind::Function { target, .. } => infer::path(self, target).map(|path| (path, target.span)),
                StatKind::LocalFunction { var, .. } => Some((format!("local {var}"), stat.span)),
                _ => None,
            };
            if let Some((path, span)) = function {
                if let Some(first) = defined.insert(path.clone(), span) {
                    let line = self.lines.line(first.start);
                    self.warn("DuplicateFunction", span, format!("This replaces '{path}' from line {line}"));
                }
            }
        }
    }

    /// Whether a run can come to the statement, but never gets past it to the next one.
    fn ends(&self, stat: &Stat, next: Option<&Stat>) -> bool {
        next.is_some_and(|next| self.flow.is_cut_off(next.span.start) && !self.flow.is_cut_off(stat.span.start))
    }

    fn declare(&mut self, id: LocalId) {
        let function = *self.nesting.last().expect("in a function");
        let local = &self.ast.locals[id];
        let hidden = self.scope.iter().rev().find(|(other, _)| self.ast.locals[*other].name == local.name);
        if let Some((other, owner)) = hidden {
            let outer = &self.ast.locals[*other];
            if *owner == function
                && self.facts[*other].empty
                && local.kind == LocalKind::Variable
                && !outer.reads.is_empty()
            {
                let line = self.lines.line(outer.span.start);
                let message = format!(
                    "This creates a second '{name}', and the one from line {line} stays nil; remove 'local' to set that one",
                    name = local.name
                );
                self.warn("LocalShadow", local.span, message);
            }
        }
        self.scope.push((id, function));
    }

    fn declare_all(&mut self, ids: &[LocalId]) {
        for (index, id) in ids.iter().enumerate() {
            let local = &self.ast.locals[*id];
            let twice = ids[..index].iter().any(|other| self.ast.locals[*other].name == local.name);
            if twice && !local.name.starts_with('_') {
                self.warn("DuplicateLocal", local.span, format!("'{}' is already declared in this list", local.name));
            }
            self.declare(*id);
        }
    }

    fn stat(&mut self, stat: &Stat) {
        self.steps.tick();
        match &stat.kind {
            StatKind::Local { vars, values } => {
                values.iter().for_each(|value| self.expr(value));
                values.iter().for_each(|value| self.sets_instead(value));
                vars.iter().zip(values).for_each(|(var, value)| self.asks_for_other_side(*var, value));
                self.balance(vars.len(), values, stat.span);
                self.note_types(vars, values);
                for (index, var) in vars.iter().enumerate() {
                    self.facts[*var] = self.initial_facts(*var, values, index);
                    if let Some(value) = values.get(index) {
                        self.declared_values(*var, value);
                    }
                }
                self.declare_all(vars);
                for (index, var) in vars.iter().enumerate() {
                    self.check_unused(*var, values.get(index));
                }
            }
            StatKind::LocalFunction { var, func } => {
                self.facts[*var] = self.function_facts(*var, func);
                self.declare(*var);
                self.function(func);
                let local = &self.ast.locals[*var];
                if local.reads.is_empty() && !local.is_exported && !local.name.starts_with('_') {
                    let message = format!("The function '{}' is never used; name it '_{0}' to silence", local.name);
                    self.warn("FunctionUnused", local.span, message);
                }
            }
            StatKind::Function { target, func } => {
                self.target(target);
                self.function(func);
            }
            StatKind::Assign { targets, values } => {
                values.iter().for_each(|value| self.expr(value));
                values.iter().for_each(|value| self.sets_instead(value));
                self.balance(targets.len(), values, stat.span);
                for (target, value) in targets.iter().zip(values) {
                    self.assigned_value(target, value);
                    // Assigning a member to itself can have an effect, e.g. to clamp it.
                    let plain = matches!(target.kind, ExprKind::Local(_) | ExprKind::Global(_));
                    if plain && infer::same(target, value) {
                        self.warn("SelfAssignment", stat.span, "This assigns a variable to itself, which does nothing");
                    }
                }
                for (index, target) in targets.iter().enumerate() {
                    if targets[..index].iter().any(|other| infer::same(other, target)) {
                        self.warn("DuplicateLocal", target.span, "This is already assigned in the same statement");
                    }
                    self.target(target);
                }
            }
            StatKind::Compound { target, op, value } => {
                self.expr(target);
                self.expr(value);
                self.operands(*op, target, value, stat.span);
                self.target(target);
            }
            StatKind::Call(call) => {
                self.expr(call);
                self.unused_result(call);
            }
            StatKind::Do(block) => self.body(block),
            StatKind::While { cond, body } => {
                self.with_condition(cond, |lint| lint.conditional(body));
                self.impossible(cond, body, true);
                self.endless(stat);
            }
            StatKind::Repeat { body, cond } => {
                // The condition can see the locals of the body.
                let depth = self.scope.len();
                self.statements(body);
                self.condition(cond);
                self.scope.truncate(depth);
                self.endless(stat);
            }
            StatKind::If { arms, otherwise } => {
                for (index, (cond, block)) in arms.iter().enumerate() {
                    self.with_condition(cond, |lint| lint.conditional(block));
                    self.note_behind(cond, block);
                    self.note_stand_in(cond, block);
                    if let Some((first, _)) = arms[..index].iter().find(|(other, _)| infer::same(other, cond)) {
                        let line = self.lines.line(first.span.start);
                        let message = format!("This was already checked on line {line}, so this branch never runs");
                        self.warn("DuplicateCondition", cond.span, message);
                    }
                    self.impossible(cond, block, true);
                }
                if let Some(block) = otherwise {
                    self.conditional(block);
                    let (cond, _) = arms.last().expect("an if has a condition");
                    self.impossible(cond, block, false);
                }
            }
            StatKind::NumericFor { var, from, to, step, body } => {
                self.note_types(&[*var], &[]);
                for value in [Some(from), Some(to), step.as_ref()].into_iter().flatten() {
                    self.expr(value);
                    self.has_to_be_there(value);
                }
                self.for_range(from, to, step.as_ref());
                let depth = self.scope.len();
                if !self.ast.locals[*var].assigned() {
                    self.facts[*var].ty = Type::Number;
                }
                self.declare(*var);
                self.conditional(body);
                self.scope.truncate(depth);
            }
            StatKind::GenericFor { vars, values, body } => {
                values.iter().for_each(|value| self.expr(value));
                if let [value] = values.as_slice() {
                    self.has_to_be_there(value);
                    self.iterated(value);
                }
                self.note_items(vars, values);
                self.listed(vars, values);
                let depth = self.scope.len();
                self.declare_all(vars);
                self.conditional(body);
                self.scope.truncate(depth);
            }
            StatKind::Return(values) => {
                values.iter().for_each(|value| self.expr(value));
                self.declared_results(values, stat.span);
            }
            StatKind::Break | StatKind::Continue | StatKind::Type(_) | StatKind::Error => {}
        }
    }

    /// Looks at a condition and at what runs when it is true, which can use the local of the condition.
    fn with_condition(&mut self, cond: &Expr, look: impl FnOnce(&mut Self)) {
        let ExprKind::Let(var, value) = &cond.kind else {
            self.condition(cond);
            return look(self);
        };
        self.expr(value);
        let depth = self.scope.len();
        self.note_types(&[*var], std::slice::from_ref(&**value));
        self.declare(*var);
        look(self);
        self.check_unused(*var, Some(value));
        self.scope.truncate(depth);
    }

    /// Reports a condition after which code comes that no run gets to, because of what holds on every path to it.
    fn impossible(&mut self, cond: &Expr, block: &Block, answer: bool) {
        if self.is_second {
            return; // It has nothing to do with types.
        }
        let Some(first) = block.stats.first() else { return };
        let (cond_at, at) = (cond.span.start, first.span.start);
        let reaches = |at: u32| self.flow.paths.is_reached(at);
        if !reaches(cond_at) || reaches(at) || self.flow.is_cut_off(at) {
            return;
        }
        // "local DEBUG = false" is a switch, and those who wrote it know what it turns off.
        let mut is_switch = false;
        cond.walk(&mut |expr| {
            is_switch |= matches!(expr.kind, ExprKind::Local(id) if self.flow.is_fixed(id));
        });
        let is_explained = |one: &Diagnostic| cond.span.start <= one.span.start && one.span.end <= cond.span.end;
        if is_switch || self.found.iter().rev().take(20).any(is_explained) {
            return;
        }
        // The first value that says something by itself, such as 25 or "above 5".
        let mut known = None;
        cond.walk(&mut |expr| {
            let name = match &expr.kind {
                ExprKind::Local(id) => self.name(*id),
                ExprKind::Field(_, name, _) => name.clone(),
                // "if data == nil" after "local data = load()", where load gives false if it fails.
                ExprKind::Binary(BinOp::Eq | BinOp::Ne, a, b) if matches!(b.kind, ExprKind::Nil) => {
                    let ExprKind::Local(id) = a.kind else { return };
                    if known.is_none() && self.flow.value(a).is_some_and(|value| !value.can(NILS) && value.can(FALSE)) {
                        known = Some(format!("'{}' can be false here, but never nil", self.name(id)));
                    }
                    return;
                }
                _ => return,
            };
            let Some(value) = self.flow.value(expr) else { return };
            if known.is_none()
                && (value.is_constant() || value.is(NILS | FALSE) || matches!(value.what, What::Numbers(_)))
            {
                known = Some(format!("'{name}' is {} here", value.describe()));
            }
        });
        // A game has many checks that aren't needed right now, such as "if not part then return end" where every call
        // gives a part. They are there to be safe. What can only be one certain value is another matter.
        if self.only_errors && known.is_none() {
            return;
        }
        let because = self.because.get_or_init(|| Because::new(self.parsed));
        if self.only_errors && !because.is_by_itself(cond) {
            return;
        }
        let because = because.of(cond);
        let message = match (known, answer) {
            (Some(known), true) => format!("{known}, so this can't be true, and the code below it never runs"),
            (Some(known), false) => format!("{known}, so this is always true, and the code after 'else' never runs"),
            (None, true) => {
                "This can't be true here after what was checked above, so the code below it never runs".into()
            }
            (None, false) => {
                "This is always true here after what was checked above, so the code after 'else' never runs".into()
            }
        };
        self.warn("ImpossibleCondition", cond.span, message);
        self.found.last_mut().expect("the one from above").because = because;
    }

    /// Reports a function that gives a value on some paths, and comes to its end without one on others.
    fn implicit_return(&mut self, func: &Function) {
        if self.only_errors || !self.flow.paths.ends_by_itself(self.flow.paths.function_at(func.span.start)) {
            return;
        }
        let Some(given) = value_returned(&func.body) else { return };
        let line = self.lines.line(given.start);
        let name = func.name.as_ref().map_or("This function".into(), |name| format!("'{name}'"));
        let message = format!(
            "{name} gives a value on line {line}, but can also come to its end without one; add a 'return' there"
        );
        self.warn("ImplicitReturn", Span { start: func.span.start, end: func.span.start + 8 }, message);
    }

    fn function(&mut self, func: &Function) {
        self.function_count += 1;
        self.nesting.push(self.function_count);
        self.functions.push(FunctionState { conditional: 0 });
        let depth = self.scope.len();
        self.note_types(&func.params, &[]);
        self.returns.push(self.written.get(func.id).copied().flatten().and_then(|func| func.returns.as_deref()));
        self.declare_all(&func.params);
        self.statements(&func.body);
        self.returns.pop();
        self.implicit_return(func);
        self.scope.truncate(depth);
        self.functions.pop();
        self.nesting.pop();
    }

    fn initial_facts(&self, var: LocalId, values: &[Expr], index: usize) -> LocalFacts {
        if self.meant[var].is_some() {
            return LocalFacts::default(); // The type says what it is.
        }
        // Something from another script can be different one day, so the place where it is used decides.
        let is_unsure = self.flow.is_borrowed(var) && !values.get(index).is_some_and(|value| self.is_of_roblox(value));
        if self.ast.locals[var].assigned() {
            return LocalFacts::default();
        }
        if is_unsure {
            // The name of a function of a library says enough.
            return LocalFacts {
                makes: values.get(index).and_then(|value| self.maker(value)),
                ..LocalFacts::default()
            };
        }
        match values.get(index) {
            Some(value) => match &value.ungrouped().kind {
                ExprKind::Function(func) => self.function_facts(var, func),
                // A table may get a metatable later on.
                ExprKind::Table(_) => LocalFacts::default(),
                ExprKind::Nil => LocalFacts { ty: Type::Nil, ..LocalFacts::default() },
                _ => LocalFacts {
                    ty: self.infer(value),
                    is_enum: self.enum_of(value),
                    is_child: self.is_child(value),
                    is_any: self.is_any(value),
                    makes: self.maker(value),
                    ..LocalFacts::default()
                },
            },
            None if values.last().is_none_or(|last| !last.is_multi()) => {
                LocalFacts { ty: Type::Nil, empty: values.is_empty(), ..LocalFacts::default() }
            }
            _ => LocalFacts::default(),
        }
    }

    /// Is this a member of something of Roblox, such as "camera.ViewportSize.X", or made by it, such as
    /// "Vector3.new(x, y, z)"? Roblox says what kind of value that is, whatever other scripts put into it.
    fn is_of_roblox(&self, value: &Expr) -> bool {
        match &value.ungrouped().kind {
            ExprKind::Global(name) => self.is_builtin(name),
            ExprKind::Local(id) => matches!(self.facts[*id].ty, Type::Object(..)),
            ExprKind::Field(object, ..) => self.is_of_roblox(object),
            ExprKind::Call(call) if call.method.is_none() => self.builtin_path(&call.func).is_some(),
            ExprKind::Call(call) => self.is_of_roblox(&call.func),
            _ => false,
        }
    }

    fn function_facts(&self, var: LocalId, func: &Function) -> LocalFacts {
        if self.ast.locals[var].assigned() {
            return LocalFacts::default();
        }
        let asks_type = match &func.body.stats[..] {
            [Stat { kind: StatKind::Return(values), .. }] if values.len() == 1 => {
                self.asks_type(&values[0]).and_then(|(asked, name, is_it)| {
                    let is_it_asked = |param: &LocalId| matches!(asked.kind, ExprKind::Local(id) if id == *param);
                    Some((func.params.iter().position(is_it_asked)?, name.clone(), is_it))
                })
            }
            _ => None,
        };
        LocalFacts { asks_type, ..LocalFacts::of_function(func) }
    }

    fn check_unused(&mut self, var: LocalId, value: Option<&Expr>) {
        let local = &self.ast.locals[var];
        let name = &local.name;
        if !local.reads.is_empty() {
            if self.facts[var].empty {
                let message = format!("'{name}' never gets a value, so it is always nil");
                self.warn("UninitializedLocal", local.span, message);
            } else if let (Some(first), false) = (local.writes.first(), self.only_errors) {
                let line = self.lines.line(first.span.start);
                let message = format!("'{name}' has no value yet here, the first one comes on line {line}");
                let unset = local.reads.iter().filter(|place| !place.in_type && self.flow.is_unset(place.span.start));
                // Only once: the others have the same reason.
                if let Some(place) = unset.min_by_key(|place| place.span.start) {
                    self.warn("UninitializedLocal", place.span, message);
                }
            }
            return;
        }
        if name.starts_with('_') || local.is_exported {
            return;
        }
        let import = value.is_some_and(|value| match &value.ungrouped().kind {
            ExprKind::Call(call) => match &call.method {
                Some((method, _)) => &**method == "GetService",
                None => match &call.func.kind {
                    ExprKind::Global(name) => &**name == "require",
                    ExprKind::Local(id) => &*self.name(*id) == "require",
                    _ => false,
                },
            },
            _ => false,
        });
        let (rule, message) = if import {
            ("ImportUnused", format!("'{name}' is never used"))
        } else if local.assigned() {
            ("LocalUnused", format!("'{name}' is assigned but never read"))
        } else {
            ("LocalUnused", format!("'{name}' is never used; name it '_{name}' to silence"))
        };
        self.warn(rule, local.span, message);
    }

    fn balance(&mut self, targets: usize, values: &[Expr], span: Span) {
        let Some(last) = values.last() else { return };
        if values.len() > targets {
            let message =
                format!("This has more values ({}) than variables ({targets}); the rest is ignored", values.len());
            self.warn("UnbalancedAssignment", span, message);
        } else if values.len() < targets && !last.is_multi() && !matches!(last.kind, ExprKind::Nil) {
            let message =
                format!("This has more variables ({targets}) than values ({}); the rest becomes nil", values.len());
            self.warn("UnbalancedAssignment", span, message);
        }
    }

    /// Reports a loop that does nothing but keep the game busy.
    fn endless(&mut self, stat: &Stat) {
        let paths = &self.flow.paths;
        let Some(one) = paths.loop_at(stat.span.start).filter(|one| !paths.can_leave(one)) else { return };
        // Any call may wait, and operators may call metamethods; the latter
        // is so rare here that it is left out.
        let mut acts = Vec::new();
        stat.each_expr(&mut |expr| {
            if let ExprKind::Call(_) = expr.kind {
                acts.push((expr.span.start, Act::MayWait));
            }
        });
        if loops::kind(paths, one, &acts) == Kind::Freezes {
            let message = "This loop never waits or ends, so the game freezes here; add task.wait() inside";
            self.error("InfiniteLoop", Span { start: stat.span.start, end: stat.span.start + 5 }, message);
        }
    }

    fn for_range(&mut self, from: &Expr, to: &Expr, step: Option<&Expr>) {
        let span = from.span.to(to.span);
        let is_length = |e: &Expr| matches!(e.ungrouped().kind, ExprKind::Unary(UnOp::Len, _));
        match (infer::constant(from), infer::constant(to), step) {
            (_, _, Some(step)) if infer::constant(step) == Some(0.0) => {
                self.error("ForRange", step.span, "The step is 0, so this loop never ends");
            }
            (Some(from), Some(to), None) if from > to => {
                self.warn(
                    "ForRange",
                    span,
                    format!("This loop never runs: {from} is above {to}; add ', -1' to count down"),
                );
            }
            (None, Some(_), None) if is_length(from) => {
                self.warn("ForRange", span, "This loop counts up from the length of a table; add ', -1' to count down");
            }
            (Some(from), None, None) if from == 0.0 && is_length(to) => {
                self.warn("ForRange", span, "Tables start at index 1, but this loop starts at 0");
            }
            _ => {}
        }
    }

    /// Checks what a `for ... in` loop goes through.
    fn iterated(&mut self, value: &Expr) {
        let ty = self.infer_used(value);
        let hint = match ty {
            Type::Nil | Type::Bool | Type::Number | Type::Str => "",
            Type::Object(name, _) if self.api.types[name].is_class => "; did you mean to add ':GetChildren()'?",
            _ => return,
        };
        self.error(
            "TypeMismatch",
            value.span,
            format!("This loop goes through {}, which is not possible{hint}", ty.describe()),
        );
    }

    // ------------------------------------------------------------- globals

    fn use_global(&mut self, name: &Rc<str>, span: Span, kind: Use) {
        if self.is_open && self.is_nearly_here(name) {
            self.nearly.insert(span.start);
        }
        self.globals.push(GlobalUse {
            name: name.clone(),
            span,
            kind,
            function: *self.nesting.last().expect("in a function"),
            conditional: self.functions.last().expect("in a function").conditional > 0,
        });
    }

    /// Whether a global has its built-in meaning.
    fn is_builtin(&self, name: &str) -> bool {
        self.api.globals.contains_key(name) && !self.assigned.contains(name) && (!self.is_open || STAY.contains(&name))
    }

    /// Reports the calls that the interpreter saw stop with an error, unless the place inside is reported already.
    fn failing_calls(&mut self) {
        for (span, failure) in self.flow.failures() {
            let is_told = self.found.iter().any(|one| {
                // Luau names the place behind the dot, and the problem is what stands before it.
                let is_inside = |at: u32| one.span.start <= at && at <= one.span.end + 1;
                one.severity == Severity::Error
                    && (failure.at.is_some_and(is_inside) || span.start <= one.span.start && one.span.end <= span.end)
            });
            if is_told {
                continue;
            }
            let before = self.found.len();
            self.error("FailingCall", *span, format!("This call always fails: {}", failure.says));
            if self.found.len() > before && (failure.at.is_some() || failure.there.is_some()) {
                let last = self.found.last_mut().expect("the one from above");
                let says = "It stops here with what is given to it".into();
                last.because.push(Reason { at: failure.at.unwrap_or(span.start), says, there: failure.there });
            }
        }
    }

    /// Does the code around a name only ask whether there is such a thing: "if name then", "name and", "typeof(name)"?
    /// With `can_stop`, an assert about its type is no such question.
    fn asks_if_there(&self, span: Span, can_stop: bool) -> bool {
        let before = self.source[..span.start as usize].trim_ascii_end();
        let after = self.source[span.end as usize..].trim_ascii_start();
        let is_word =
            |rest: Option<&[u8]>| rest.is_some_and(|rest| !rest.first().is_some_and(u8::is_ascii_alphanumeric));
        // "assert(typeof(name) == 'table')" stops then. In a function it is about a parameter. At the beginning of a
        // script it says what somebody else puts there.
        let stops = can_stop
            && [&b"assert(type("[..], b"assert(typeof("].iter().any(|call| before.ends_with(call))
            && after.starts_with(b")")
            && after[1..].trim_ascii_start().strip_prefix(b"==").is_some_and(|rest| {
                let text = rest.trim_ascii_start();
                matches!(text.first(), Some(b'"' | b'\'')) && !text[1..].starts_with(b"nil")
            });
        if stops {
            return false;
        }
        let follows = |word: &str| is_word(after.strip_prefix(word.as_bytes()));
        follows("then")
            || follows("and")
            || follows("or")
            || after.starts_with(b"~= nil")
            || after.starts_with(b"== nil")
            || [&b"type("[..], b"typeof(", b"pcall("].iter().any(|call| before.ends_with(call))
                && after.starts_with(b")")
    }

    /// Remembers the globals without which a block never runs.
    fn note_behind(&mut self, cond: &Expr, block: &Block) {
        match &cond.ungrouped().kind {
            ExprKind::Global(name) => {
                if let (Some(first), Some(last)) = (block.stats.first(), block.stats.last()) {
                    let span = Span { start: first.span.start, end: last.span.end };
                    self.behind.push((name.clone(), span));
                }
            }
            ExprKind::Binary(BinOp::And, a, b) => {
                self.note_behind(a, block);
                self.note_behind(b, block);
            }
            _ => {}
        }
    }

    /// Remembers a block that only runs if something isn't what Roblox gives, but what a test puts there instead:
    /// "if typeof(signal) ~= "RBXScriptSignal" then signal:Fire() end"
    fn note_stand_in(&mut self, cond: &Expr, block: &Block) {
        if let ExprKind::Binary(BinOp::And, a, b) = &cond.ungrouped().kind {
            self.note_stand_in(a, block);
            self.note_stand_in(b, block);
        } else if let (Some(first), Some(last)) = (block.stats.first(), block.stats.last()) {
            if self.is_only_for_stand_in(cond) {
                self.stand_ins.push(Span { start: first.span.start, end: last.span.end });
            }
        }
    }

    /// Whether a condition is only true if a value of Roblox isn't what it always is there. The script can have a function
    /// that asks: "if isMock(Store) then".
    fn is_only_for_stand_in(&self, cond: &Expr) -> bool {
        let (cond, is_yes) = match &cond.ungrouped().kind {
            ExprKind::Unary(UnOp::Not, inner) => (inner.ungrouped(), false),
            _ => (cond.ungrouped(), true),
        };
        let asked = match &cond.kind {
            ExprKind::Call(call) if call.method.is_none() => {
                let ExprKind::Local(id) = &call.func.kind else { return false };
                let Some((at, name, is_it)) = &self.facts[*id].asks_type else { return false };
                call.args.get(*at).map(|value| (value, name, *is_it))
            }
            _ => self.asks_type(cond),
        };
        let Some((value, name, is_it)) = asked else { return false };
        // Where it can be missing, "nil" is another type too.
        if is_it == is_yes || !self.flow.value(value).is_some_and(|value| value.is(OTHER)) {
            return false;
        }
        let Type::Object(class, _) = self.infer(value) else { return false };
        **name == *if self.api.types[class].is_class { "Instance" } else { class }.as_bytes()
    }

    /// What is asked for its type, and whether it shall be this one: `typeof(signal) ~= "RBXScriptSignal"`.
    fn asks_type<'e>(&self, cond: &'e Expr) -> Option<(&'e Expr, &'e Rc<[u8]>, bool)> {
        let ExprKind::Binary(op @ (BinOp::Eq | BinOp::Ne), a, b) = &cond.ungrouped().kind else { return None };
        let (a, b) = (a.ungrouped(), b.ungrouped());
        let (asks, name) = if matches!(a.kind, ExprKind::Call(_)) { (a, b) } else { (b, a) };
        let (ExprKind::Call(asks), ExprKind::Str(name)) = (&asks.kind, &name.kind) else { return None };
        let [value] = &asks.args[..] else { return None };
        self.builtin_path(&asks.func).filter(|path| path == "typeof").map(|_| (value, name, *op == BinOp::Eq))
    }

    /// Takes back what was found in code that only runs in another program, because Roblox doesn't have the global that it
    /// asks for, or never gives such a value.
    fn forget_other_programs(&mut self) {
        let behind = std::mem::take(&mut self.behind);
        let is_missing = |name: &Rc<str>| !self.api.globals.contains_key(&**name) && !self.assigned.contains(name);
        let mut never = std::mem::take(&mut self.stand_ins);
        never.extend(behind.into_iter().filter(|(name, _)| is_missing(name)).map(|(_, span)| span));
        if !never.is_empty() {
            self.found.retain(|one| !never.iter().any(|at| at.start <= one.span.start && one.span.end <= at.end));
        }
    }

    /// "if debug.getcoverage then debug.getcoverage() end" knows that it may not exist.
    fn forget_asked_members(&mut self) {
        let lacking = std::mem::take(&mut self.lacking);
        let asked: HashSet<&str> = lacking.iter().filter(|one| one.2).map(|one| &*one.0).collect();
        if !asked.is_empty() {
            let known: HashSet<Span> = lacking.iter().filter(|one| asked.contains(&*one.0)).map(|one| one.1).collect();
            self.found.retain(|one| one.rule != "UnknownMember" || !known.contains(&one.span));
        }
    }

    /// The checks that need to have seen every use of a global.
    fn finish(&mut self) {
        self.forget_asked_members();
        let uses = std::mem::take(&mut self.globals);
        if self.is_open {
            return self.finish_open(&uses);
        }
        if !self.only_errors && !self.is_second {
            for (span, name, meant) in near::near_fields(self.ast) {
                let message = format!("Nothing in this script sets '{name}', so it is nil; did you mean '{meant}'?");
                self.warn("MisspelledField", span, message);
            }
        }
        let mut first: HashMap<&str, &GlobalUse> = HashMap::default();
        let mut shared: HashSet<&str> = HashSet::default();
        for global in &uses {
            let start = *first.entry(&global.name).or_insert(global);
            if start.function != global.function {
                shared.insert(&global.name);
            }
        }
        // TestEZ also has "fail", but only in its tests.
        let is_test = first.contains_key("it") || first.contains_key("describe");
        // "if saveinstance then saveinstance() end" knows that it may not exist.
        let asked: HashSet<&str> = uses
            .iter()
            .filter(|global| self.asks_if_there(global.span, global.function != 0))
            .map(|global| &*global.name)
            .collect();
        let in_vain = self.asked_in_vain(&asked);
        // Whoever asks for one knows that the others can be missing too.
        let asks_executor = asked.iter().any(|name| OF_EXECUTORS.contains(name));
        let mut unknown = Unknown::default();
        for global in &uses {
            self.steps.tick();
            let name = &*global.name;
            let builtin = self.api.globals.get(name);
            if let Some(deprecated) = builtin {
                if global.kind == Use::Write {
                    let message = format!(
                        "This replaces the built-in '{name}' for the whole script; use another name or 'local'"
                    );
                    self.warn("BuiltinGlobalWrite", global.span, message);
                } else if let (Some(replacement), false) = (deprecated, self.assigned.contains(name) || is_opener(name))
                {
                    self.warn("DeprecatedGlobal", global.span, deprecation(name, replacement));
                }
            } else if !self.assigned.contains(name)
                && !TEST_GLOBALS.contains(&name)
                && !FOREIGN_GLOBALS.contains(&name)
                && !(name == "fail" && is_test)
                && !asked.contains(name)
                && !self.tried.contains(name)
                && !(asks_executor && OF_EXECUTORS.contains(&name))
            {
                self.unknown_global(global, &mut unknown);
            } else if in_vain.contains(name) && self.asks_if_there(global.span, false) {
                self.never_there(global, &mut unknown);
            }
        }
        for (name, start) in first {
            let written = name != "_" && start.kind == Use::Write && !start.conditional && start.function != 0;
            if written && !shared.contains(name) && !self.api.globals.contains_key(name) {
                let message = format!("The global '{name}' is only used in this function; add 'local' in front");
                self.warn("GlobalUsedAsLocal", start.span, message);
            }
        }
        self.forget_other_programs();
    }

    /// The names that a script only asks for, although it has a variable with that name, or nearly that name, in another
    /// place: "if humanoid then" outside of the function that gets the humanoid. Who looks for something of another
    /// program has no such variable, or makes it from there: "local request = request or http_request".
    fn asked_in_vain<'n>(&self, asked: &HashSet<&'n str>) -> HashSet<&'n str> {
        if self.only_errors || self.is_second {
            return HashSet::default();
        }
        let is_known = |name: &str| {
            self.api.globals.contains_key(name)
                || self.assigned.contains(name)
                || self.tried.contains(name)
                || [&TEST_GLOBALS[..], &FOREIGN_GLOBALS].iter().any(|names| names.contains(&name))
                || is_only_elsewhere(name)
        };
        let is_service = |name: &str| self.api.types.get(name).is_some_and(|ty| ty.service);
        // "if not levels then" next to a "level" is a mistake too, but not "if Players then" next to a "Player".
        let is_plural = |name: &str, other: &str| {
            name.len() > 4 && name.trim_end_matches('s') == other.trim_end_matches('s') && !is_service(name)
        };
        let is_near = |name: &str, other: &str| is_nearly(name, other) || is_plural(name, other);
        let has = |name: &str| self.ast.locals.iter().any(|local| is_near(name, &local.name));
        let found: HashSet<&str> = asked.iter().copied().filter(|name| !is_known(name) && has(name)).collect();
        if found.is_empty() {
            return found;
        }
        let mut taken: HashSet<Rc<str>> = HashSet::default();
        let mut take = |vars: &[LocalId], value: Part| {
            // "local connection = event:Connect(function() connection:Disconnect() end)" makes nothing from it: the
            // function can't see the variable yet.
            let (mut functions, mut names) = (Vec::new(), Vec::new());
            value.walk(&mut |_| {}, &mut |expr| match &expr.kind {
                ExprKind::Function(_) => functions.push(expr.span),
                ExprKind::Global(name) if found.contains(&**name) => names.push((name, expr.span)),
                _ => {}
            });
            for (name, at) in names {
                let is_inside = functions.iter().any(|func| func.start <= at.start && at.end <= func.end);
                let mut vars = vars.iter().map(|var| &*self.ast.locals[*var].name);
                if vars.any(|var| is_near(name, var) && !(is_inside && var == &**name)) {
                    taken.insert(name.clone());
                }
            }
        };
        self.ast.main.body.each_stat(&mut |stat| match &stat.kind {
            StatKind::Local { vars, values } => values.iter().for_each(|value| take(vars, Part::Expr(value))),
            StatKind::LocalFunction { var, func } => take(&[*var], Part::Function(func)),
            _ => {}
        });
        found.into_iter().filter(|name| !taken.contains(*name)).collect()
    }

    /// The same for a script that gets names from somewhere else. One that it only has as a variable in another place was
    /// hardly meant to come from there, and neither was one with a wrong letter in it.
    fn finish_open(&mut self, uses: &[GlobalUse]) {
        if uses.iter().any(|global| is_only_elsewhere(&global.name)) {
            return;
        }
        let taken = self.taken_from_elsewhere();
        let locals: HashSet<&str> = self.ast.locals.iter().map(|local| &*local.name).collect();
        let asked: HashSet<&str> =
            uses.iter().filter(|one| self.asks_if_there(one.span, false)).map(|one| &*one.name).collect();
        let mut unknown = Unknown::default();
        for global in uses {
            self.steps.tick();
            let name = &*global.name;
            let is_known = self.api.globals.contains_key(name)
                || TEST_GLOBALS.contains(&name)
                || FOREIGN_GLOBALS.contains(&name)
                || [&self.assigned, &self.tried, &taken].iter().any(|names| names.contains(name))
                || asked.contains(name);
            if !is_known
                && (locals.contains(name)
                    || self.nearly.contains(&global.span.start)
                    || self.is_called(global) && self.is_misspelled(name))
            {
                self.unknown_global(global, &mut unknown);
            }
        }
    }

    /// The names that the script hands on as they are: "local service = service", "{ service = service }".
    fn taken_from_elsewhere(&self) -> HashSet<Rc<str>> {
        let taken = std::cell::RefCell::new(HashSet::default());
        let take = |value: &Expr| {
            if let ExprKind::Global(name) = &value.ungrouped().kind {
                taken.borrow_mut().insert(name.clone());
            }
        };
        self.ast.main.body.walk(
            &mut |stat| {
                if let StatKind::Local { values, .. } | StatKind::Assign { values, .. } = &stat.kind {
                    values.iter().for_each(take);
                }
            },
            &mut |expr| match &expr.kind {
                ExprKind::Table(items) => items.iter().for_each(|item| match item {
                    TableItem::Positional(value) | TableItem::Named(_, _, value) | TableItem::Keyed(_, value) => {
                        take(value);
                    }
                }),
                ExprKind::Binary(BinOp::And | BinOp::Or, a, b) => [a, b].into_iter().for_each(|side| take(side)),
                _ => {}
            },
        );
        taken.into_inner()
    }

    /// Does a variable that can be used right here have nearly the same name, such as "service" for "sevrice"?
    fn is_nearly_here(&self, name: &str) -> bool {
        let is_near = |(id, _): &(LocalId, usize)| is_nearly(name, &self.ast.locals[*id].name);
        name.len() > 4 && !self.api.globals.contains_key(name) && self.scope.iter().any(is_near)
    }

    fn is_called(&self, global: &GlobalUse) -> bool {
        global.kind == Use::Needed && self.source[global.span.end as usize..].trim_ascii_start().starts_with(b"(")
    }

    /// Is this a built-in function with one wrong letter, such as "prit"? A name with a bigger or another letter in front,
    /// or with a number behind it, is somebody's own version of it.
    fn is_misspelled(&self, name: &str) -> bool {
        let is_meant = |meant: &str| {
            meant.len() > 3
                && !meant.eq_ignore_ascii_case(name)
                && name.as_bytes()[0] == meant.as_bytes()[0]
                && name.bytes().all(|byte| byte.is_ascii_alphabetic())
                && roblox::distance(name, meant, 1) == Some(1)
        };
        name.len() > 3 && crate::flow::GLOBAL_FUNCTIONS.iter().any(|meant| is_meant(meant))
    }

    fn unknown_global(&mut self, global: &GlobalUse, seen: &mut Unknown<'a>) {
        let severity = if global.kind == Use::Needed { Severity::Error } else { Severity::Warning };
        if self.only_errors && severity == Severity::Warning {
            return;
        }
        let message = format!("'{}' does not exist here: {}", global.name, self.why_unknown(global, seen));
        self.report(severity, "UnknownGlobal", global.span, message);
    }

    /// The same for a place that asks whether there is such a thing. It doesn't stop there.
    fn never_there(&mut self, global: &GlobalUse, seen: &mut Unknown<'a>) {
        let why = self.why_unknown(global, seen);
        self.warn(
            "AskedInVain",
            global.span,
            format!("'{}' does not exist here, so it is always nil: {why}", global.name),
        );
    }

    fn why_unknown(&self, global: &GlobalUse, seen: &mut Unknown<'a>) -> String {
        let name = &*global.name;
        if seen.locals.is_empty() {
            for local in &self.ast.locals {
                seen.locals.entry(&local.name).or_default().push(local);
            }
            seen.locals.values_mut().for_each(|locals| locals.sort_by_key(|local| local.span.start));
            self.ast.main.body.each_stat(&mut |stat| {
                if let (StatKind::Local { vars, .. }, true) = (&stat.kind, stat.has_functions) {
                    seen.makes.extend(vars.iter().map(|var| (self.ast.locals[*var].span.start, stat.span)));
                }
            });
        }
        // The closest declaration, one above if possible.
        let local = seen.locals.get(name).map(|locals| {
            let above = locals.partition_point(|local| local.span.start <= global.span.start);
            locals[above.saturating_sub(1)]
        });
        // One in the same block that only comes later says more than one that ended before.
        let later = || {
            let blocks = self.ast.main.body.around(global.span.start);
            blocks.into_iter().rev().find_map(|block| {
                block.stats.iter().filter(|stat| stat.span.start > global.span.start).find_map(|stat| {
                    match &stat.kind {
                        StatKind::Local { vars, .. } => {
                            vars.iter().map(|var| &self.ast.locals[*var]).find(|local| *local.name == *name)
                        }
                        StatKind::LocalFunction { var, .. } => {
                            Some(&self.ast.locals[*var]).filter(|local| *local.name == *name)
                        }
                        _ => None,
                    }
                })
            })
        };
        let is_other = |local: &&'a Local| {
            local.span.start < global.span.start
                && seen.makes.get(&local.span.start).is_none_or(|stat| global.span.end > stat.end)
        };
        let local = if local.is_some_and(|local| is_other(&local)) { later().or(local) } else { local };
        match local {
            Some(local) => {
                let line = self.lines.line(local.span.start);
                match local.kind {
                    LocalKind::Parameter => {
                        format!("it is a parameter of the function on line {line} and only exists there")
                    }
                    _ if local.span.start > global.span.start => {
                        format!("its declaration on line {line} comes later; move that above this line")
                    }
                    // "local touched = part.Touched:Connect(function() touched:Disconnect() end)"
                    _ if seen.makes.get(&local.span.start).is_some_and(|stat| global.span.end <= stat.end) => {
                        format!("the one from line {line} only exists after that statement; declare it in a line above")
                    }
                    _ => format!("the one declared on line {line} only exists inside its own block"),
                }
            }
            None => match seen.explanations.get(name) {
                Some(explanation) => explanation.clone(),
                None => {
                    let explanation = self.explain(global, seen.locals.keys().copied());
                    seen.explanations.insert(name.to_owned(), explanation.clone());
                    explanation
                }
            },
        }
    }

    /// What somebody who wrote a name that nothing declares may have meant.
    fn explain<'n>(&'n self, global: &GlobalUse, locals: impl Iterator<Item = &'n str>) -> String {
        let name = &*global.name;
        // The functions of the libraries have no methods: angle:map(turn)
        let has_method = self.source[global.span.end as usize..].trim_ascii_start().starts_with(b":");
        let known = self.api.globals.iter().filter(|(_, old)| old.is_none()).map(|(name, _)| *name);
        match closest(name, locals.chain(known).chain(self.assigned.iter().map(|name| &**name))) {
            Some(hint) => format!("did you mean '{hint}'?"),
            None if self.api.enums.contains_key(name) => format!("did you mean 'Enum.{name}'?"),
            None if self.api.types.get(name).is_some_and(|ty| ty.service) => {
                format!("get the service with game:GetService(\"{name}\") first")
            }
            None => {
                let libraries = self.api.libraries.iter().filter(|(library, members)| {
                    !self.api.types.contains_key(*library)
                        && members.contains_key(name)
                        && name.len() > 2
                        && !has_method
                });
                // Several can have the name, and they are in no order.
                let mut fitting: Vec<_> = libraries.map(|(library, _)| format!("'{library}.{name}'")).collect();
                fitting.sort_unstable();
                match fitting.split_last() {
                    Some((only, [])) => format!("did you mean {only}?"),
                    Some((last, others)) => format!("did you mean {} or {last}?", others.join(", ")),
                    None => "nothing in this script sets it".into(),
                }
            }
        }
    }
}

/// What the messages about unknown globals share, so that a script with thousands of them stays quick.
#[derive(Default)]
struct Unknown<'a> {
    /// Every local by its name, from top to bottom.
    locals: HashMap<&'a str, Vec<&'a Local>>,
    /// The statements that make locals, by the place of the local, if a function is written in them.
    makes: HashMap<u32, Span>,
    explanations: HashMap<String, String>,
}

/// Writes out a number of arguments.
fn arguments(count: usize) -> String {
    format!("{count} argument{}", if count == 1 { "" } else { "s" })
}

fn deprecation(name: &str, replacement: &str) -> String {
    match replacement {
        "" => format!("'{name}' is deprecated"),
        _ => format!("'{name}' is deprecated, use '{replacement}' instead"),
    }
}

/// Whether a function body returns anything, not counting nested functions.
fn returns_value(block: &Block) -> bool {
    any_return(block, &mut |values| !values.is_empty()).is_some()
}

/// The first `return` with a value that isn't just `nil`.
fn value_returned(block: &Block) -> Option<Span> {
    any_return(block, &mut |values| values.iter().any(|value| !matches!(value.ungrouped().kind, ExprKind::Nil)))
}

/// The first `return` of a function body, not counting nested functions, whose values are the wanted ones.
fn any_return(block: &Block, is_wanted: &mut dyn FnMut(&[Expr]) -> bool) -> Option<Span> {
    block.stats.iter().find_map(|stat| match &stat.kind {
        StatKind::Return(values) => is_wanted(values).then_some(stat.span),
        _ => {
            let mut found = None;
            stat.parts(&mut |part| {
                if let (Part::Block(block), None) = (part, found) {
                    found = any_return(block, is_wanted);
                }
            });
            found
        }
    })
}
