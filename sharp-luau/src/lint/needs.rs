//! Reports arguments that a function can't use. What it needs is worked out in [`crate::needs`].

use crate::quick::Set as HashSet;
use std::rc::Rc;

use super::infer::Type;
use super::roblox::MemberKind;
use super::{Linter, Use};
use crate::ast::*;
use crate::diag::Span;
use crate::flow::Flow;
use crate::needs::{counts, described, of_module, taken, wanted, wanted_by, Around, Look};
use crate::possible::{Kinds, What, ANY, FALSE, FUNCTION, NILS, NUMBER, OTHER, TABLE, TEXT, TRUE};

fn given_as(got: &Got) -> &'static str {
    match got.kinds {
        NILS => "nothing",
        kinds => described(kinds),
    }
}

impl<'a> Around<'a> for Linter<'a> {
    fn ast(&self) -> &'a Ast {
        self.ast
    }
    fn flow(&self) -> &Flow {
        self.flow
    }
    fn callee(&self, call: &Call) -> Option<(&'a Function, usize)> {
        let Some((name, at)) = &call.method else {
            return Some((self.function_of(&call.func)?, 0));
        };
        // "door:open()" after "local door = Door.new()"
        if let Some(What::Function(id)) = self.flow.method_at(*at).map(|value| &value.what) {
            return Some((self.numbered.get(*id as usize).copied().flatten()?, 1));
        }
        Some((self.method_of(&call.func, name)?, 1))
    }
    fn builtin(&self, func: &Expr) -> Option<String> {
        self.builtin_path(func)
    }
    fn is_signal(&self, expr: &Expr) -> bool {
        matches!(self.infer(expr), Type::Object("RBXScriptSignal", _))
    }
    fn kinds(&self, expr: &Expr) -> Kinds {
        self.kinds_of(expr)
    }
}

/// What a function gets for one of its parameters from somebody who calls it later.
struct Got {
    kinds: Kinds,
    /// The class of the object, if it is one of Roblox.
    class: Option<&'static str>,
}

impl Got {
    const ANYTHING: Self = Self { kinds: ANY, class: None };
    const NOTHING: Self = Self { kinds: NILS, class: None };
    const COUNT: Self = Self { kinds: NUMBER, class: None };
}

/// A function that is handed over to be called later, with what it gets then.
struct Later<'a> {
    function: &'a Expr,
    gets: Vec<Got>,
    /// Whether more can come after that.
    is_open: bool,
    /// Who calls it, in words.
    by: String,
    /// Nobody knows what has the event, only that Roblox has one with this name.
    is_guess: bool,
    /// "pcall" catches the error. People also do that to see that something fails, but then they don't forget the object.
    is_caught: bool,
}

/// Functions of Luau that give exactly one value.
const GIVES_ONE: [&str; 38] = [
    "type",
    "typeof",
    "tostring",
    "tick",
    "time",
    "os.clock",
    "os.date",
    "os.time",
    "math.abs",
    "math.ceil",
    "math.clamp",
    "math.cos",
    "math.floor",
    "math.max",
    "math.min",
    "math.random",
    "math.round",
    "math.sign",
    "math.sin",
    "math.sqrt",
    "string.char",
    "string.format",
    "string.len",
    "string.lower",
    "string.rep",
    "string.reverse",
    "string.split",
    "string.sub",
    "string.upper",
    "table.clone",
    "table.concat",
    "table.create",
    "table.pack",
    "Vector3.new",
    "Vector2.new",
    "CFrame.new",
    "Color3.new",
    "Color3.fromRGB",
];

/// Events that give more than Roblox's list says about them.
const GIVES_MORE: [&str; 38] = [
    "PromptCreateOutfitCompleted",
    "StatusRemoved",
    "StatusReported",
    "Changed",
    "Event",
    "CaptureSaved",
    "UserCaptureSaved",
    "OnRecordingFinished",
    "AssetFetchFailed",
    "ServerRestartScheduled",
    "ServerLifecycleChanged",
    "ReceivedUpdate",
    "TouchTap",
    "EmotesChanged",
    "EquippedEmotesChanged",
    "UploadComplete",
    "StateChanged",
    "OverrideStateChanged",
    "OverridesCleared",
    "MessageOut",
    "PromptBulkPurchaseFinished",
    "Roblox17sEventReceived",
    "PluginDragDropped",
    "PluginDragEntered",
    "PluginDragLeft",
    "PluginDragMoved",
    "OnClientEvent",
    "OnServerEvent",
    "Misprediction",
    "Resumed",
    "TextDocumentDidChange",
    "GameInvitePromptClosed",
    "LocalPlayerArrivedFromTeleport",
    "Ready",
    "SubtitlesChanged",
    "OnStateChanged",
    "TouchLongPress",
    "ThemeChanged",
];

impl<'a> Linter<'a> {
    /// The function of this script that a value certainly is: "open", "Door.open", and "self.open" in a function of
    /// "Door".
    fn function_of(&self, value: &Expr) -> Option<&'a Function> {
        // "door.open" after "local door = Door.new()"
        let by_flow = || match self.flow.value(value).filter(|value| value.is(FUNCTION))?.what {
            What::Function(id) => self.numbered.get(id as usize).copied().flatten(),
            _ => None,
        };
        self.named_function(value).or_else(by_flow)
    }

    fn named_function(&self, value: &Expr) -> Option<&'a Function> {
        match &value.ungrouped().kind {
            ExprKind::Local(id) => self.local_functions.get(id).copied(),
            ExprKind::Field(object, name, _) => match object.kind {
                ExprKind::Local(id) if self.objects.contains_key(&id) => self.method_of(object, name),
                ExprKind::Local(id) => Some(self.methods.get(&(id, name.clone()))?.func),
                _ => None,
            },
            _ => None,
        }
    }

    /// The function with this name that an object of a class of this script has, or the class itself.
    fn method_of(&self, object: &Expr, name: &Rc<str>) -> Option<&'a Function> {
        let ExprKind::Local(id) = object.ungrouped().kind else { return None };
        if self.given.contains(name) {
            return None;
        }
        let class = self.objects.get(&id).copied().unwrap_or(id);
        Some(self.methods.get(&(class, name.clone()))?.func)
    }

    /// What an event gives to the functions that are connected to it, and whether more can come after that.
    fn given_by(&self, event: &Expr) -> Option<(Vec<Got>, bool, Rc<str>)> {
        let ExprKind::Field(object, name, _) = &event.ungrouped().kind else { return None };
        let Type::Object(ty, exact) = self.infer(object) else { return None };
        // "Changed" gives the name of a property, but a NumberValue has its own, which gives the new value.
        if !exact && self.api.descendant_has(ty, name) {
            return None;
        }
        let event = self.api.member(ty, name).filter(|member| member.kind == MemberKind::Event)?;
        let gets = event.gives.split(',').filter(|_| !event.gives.is_empty()).map(|ty| self.got(ty)).collect();
        Some((gets, GIVES_MORE.contains(&&**name), name.clone()))
    }

    /// The first thing that an event gives if nobody knows what has it: "instance.Destroying".
    fn first_given_by(&self, event: &Expr) -> Option<(Vec<Got>, bool, Rc<str>)> {
        let ExprKind::Field(object, name, _) = &event.ungrouped().kind else { return None };
        if self.infer(object) != Type::Unknown || self.fields.contains(name) || GIVES_MORE.contains(&&**name) {
            return None;
        }
        let gets = match super::roblox::first_given(name)? {
            "" => Vec::new(),
            first => vec![self.got(first)],
        };
        Some((gets, true, name.clone()))
    }

    /// Something of the type with this name in Roblox's lists.
    fn got(&self, ty: &str) -> Got {
        if ty.ends_with('?') {
            return Got::ANYTHING;
        }
        match self.object(ty) {
            Type::Number => Got::COUNT,
            Type::Str => Got { kinds: TEXT, class: None },
            Type::Bool => Got { kinds: TRUE | FALSE, class: None },
            Type::Object(class, _) => Got { kinds: OTHER, class: Some(class) },
            _ => Got::ANYTHING,
        }
    }

    /// The function that a call hands over to be called later.
    fn later(&self, call: &'a Call) -> Option<Later<'a>> {
        let given = |args: &'a [Expr]| -> (Vec<Got>, bool) {
            let gets = args.iter().map(|arg| Got { kinds: self.kinds_of(arg), class: self.class_given(arg) });
            (gets.collect(), args.last().is_some_and(Expr::is_multi))
        };
        let from = |function: &'a Expr, (gets, is_open): (Vec<Got>, bool), by: &str| {
            Some(Later { function, gets, is_open, by: by.to_owned(), is_guess: false, is_caught: false })
        };
        let args = &call.args[..];
        if let Some((method, _)) = &call.method {
            return match (&**method, args) {
                ("Connect" | "Once" | "ConnectParallel", [function]) => {
                    let known = self.given_by(&call.func);
                    let is_guess = known.is_none();
                    let (gets, is_open, name) = known.or_else(|| self.first_given_by(&call.func))?;
                    let by = format!("the event '{name}'");
                    Some(Later { function, gets, is_open, by, is_guess, is_caught: false })
                }
                ("BindToRenderStep", [_, _, function]) if self.is_object(&call.func, "RunService") => {
                    from(function, (vec![Got::COUNT], false), "'BindToRenderStep'")
                }
                ("BindToClose", [function]) if self.is_object(&call.func, "DataModel") => {
                    let reason = Got { kinds: OTHER, class: Some("EnumItem") };
                    from(function, (vec![reason], false), "'BindToClose'")
                }
                _ => None,
            };
        }
        if let ExprKind::Call(inner) = &call.func.kind {
            // coroutine.wrap(run)(door)
            let is_wrap = self.builtin_path(&inner.func).is_some_and(|path| path == "coroutine.wrap");
            return from(inner.args.first().filter(|_| is_wrap)?, given(args), "this call");
        }
        // Every call comes here, and putting a path together takes longer than a look at its last name.
        let (ExprKind::Global(name) | ExprKind::Field(_, name, _)) = &call.func.kind else { return None };
        if !matches!(&**name, "spawn" | "defer" | "delay" | "pcall" | "xpcall") {
            return None;
        }
        let path = self.builtin_path(&call.func)?;
        // The old ones give the time that they waited and the time since the start.
        let times = || (vec![Got::COUNT, Got::COUNT], false);
        match (&*path, args) {
            ("task.spawn" | "task.defer", [function, rest @ ..]) => from(function, given(rest), &format!("'{path}'")),
            ("task.delay", [_, function, rest @ ..]) => from(function, given(rest), &format!("'{path}'")),
            ("pcall", [function, rest @ ..]) | ("xpcall", [function, _, rest @ ..]) => {
                Some(Later { is_caught: true, ..from(function, given(rest), &format!("'{path}'"))? })
            }
            ("spawn", [function]) | ("delay", [_, function]) => from(function, times(), &format!("'{path}'")),
            _ => None,
        }
    }

    fn is_object(&self, expr: &Expr, class: &str) -> bool {
        matches!(self.infer(expr), Type::Object(ty, _) if ty == class)
    }

    fn class_given(&self, expr: &Expr) -> Option<&'static str> {
        match self.infer(expr) {
            Type::Object(class, _) if self.kinds_of(expr) == OTHER => Some(class),
            _ => None,
        }
    }

    /// Checks a function that is handed over, if it certainly can't work with what it gets.
    fn handed_over(&self, later: &Later<'a>, look: &mut Look<'_, 'a, Self>) -> Option<(Span, String)> {
        let function = match &later.function.ungrouped().kind {
            ExprKind::Function(func) => Some(&**func),
            _ => self.function_of(later.function),
        };
        let gets = |at: usize| match later.gets.get(at) {
            Some(got) => got,
            None if later.is_open && !(at == 0 && later.is_guess) => &Got::ANYTHING,
            None => &Got::NOTHING,
        };
        let name = match &later.function.ungrouped().kind {
            ExprKind::Local(id) => format!("'{}'", self.name(*id)),
            ExprKind::Field(_, name, _) => format!("'{name}'"),
            _ => "This function".to_owned(),
        };
        let Some(function) = function else {
            if later.is_guess || later.is_caught {
                return None;
            }
            // One of another module
            let needs = of_module(self.flow.value(later.function)?);
            let (at, needed) = needs.iter().enumerate().find(|(at, needed)| gets(*at).kinds & **needed == 0)?;
            let which = ["first", "second", "third"].get(at).map_or("next", |which| which);
            let given = given_as(gets(at));
            let by = &later.by;
            let message = format!("{name} needs {} as its {which} value, but {by} gives it {given}", wanted(*needed));
            return Some((later.function.span, message));
        };
        for (at, need) in look.of(function).iter().enumerate() {
            let Some(need) = need else { continue };
            let got = gets(at);
            let param = self.name(function.params[at]);
            let line = self.lines.line(need.at.start);
            let is_object = at == 0 && (function.is_method || &*param == "self");
            if later.is_caught && !is_object {
                continue;
            }
            let is_own = |member: &Rc<str>| self.given.contains(member) || self.fields.contains(member);
            // Something that isn't of Roblox can have such an event too, but hardly gives the right object by itself.
            if later.is_guess && !(is_object && need.member.as_ref().is_some_and(is_own)) {
                return None;
            }
            let by = &later.by;
            if got.kinds & need.kinds == 0 {
                let hint = if is_object { self.with_object(later.function) } else { String::new() };
                let message = format!(
                    "{name} needs {} as its '{param}' because of line {line}, but {by} gives it {}{hint}",
                    wanted(need.kinds),
                    given_as(got)
                );
                return Some((later.function.span, message));
            }
            // "self.queue" of a player: the object of the script is missing.
            let (Some(class), Some(member), true) = (got.class, &need.member, is_object) else { continue };
            let is_there = self.api.member(class, member).is_some() || self.api.descendant_has(class, member);
            if !is_there && is_own(member) {
                let hint = self.with_object(later.function);
                let message = format!(
                    "'{param}' of {name} is {} here, which has no '{member}' for line {line}{hint}",
                    super::infer::with_article(class)
                );
                return Some((later.function.span, message));
            }
        }
        None
    }

    /// "pcall(store.GetAsync, key)": a function of Roblox that gets something else as its object.
    fn lost_object(&self, later: &Later<'a>) -> Option<(Span, String)> {
        let ExprKind::Field(object, name, _) = &later.function.ungrouped().kind else { return None };
        let Type::Object(ty, _) = self.infer(object) else { return None };
        self.api.member(ty, name).filter(|member| member.kind == MemberKind::Method)?;
        let got = match later.gets.first() {
            Some(got) => got,
            None if later.is_open => return None,
            None => &Got::NOTHING,
        };
        (got.kinds & (OTHER | TABLE) == 0).then(|| {
            let (by, given, hint) = (&later.by, given_as(got), self.with_object(later.function));
            (
                later.function.span,
                format!("'{name}' needs its object as its first value, but {by} gives it {given}{hint}"),
            )
        })
    }

    /// "self.Jump:Fire()" where "Jump" is a function of the class, and not the event.
    fn asks_function(&self, call: &Call) -> Option<(Span, String)> {
        let ((method, _), ExprKind::Field(_, name, _)) = (call.method.as_ref()?, &call.func.kind) else { return None };
        let function = self.named_function(&call.func)?;
        let line = self.lines.line(function.span.start);
        let message = format!("'{name}' is the function from line {line}, so getting '{method}' from it fails");
        Some((call.func.span, message))
    }

    /// How to hand over a method together with its object.
    fn with_object(&self, function: &Expr) -> String {
        let ExprKind::Field(object, name, _) = &function.ungrouped().kind else { return String::new() };
        let ExprKind::Local(id) = object.kind else { return String::new() };
        format!("; write 'function(...) {}:{name}(...) end' to keep the object", self.name(id))
    }

    /// All kinds that a value can have, as far as that is known.
    pub(super) fn kinds_of(&self, expr: &Expr) -> Kinds {
        match self.infer(expr) {
            Type::Nil => NILS,
            Type::Bool => TRUE | FALSE,
            Type::Number => NUMBER,
            Type::Str => TEXT,
            Type::Table => TABLE,
            Type::Function => FUNCTION,
            // "it:IsA(...)" says that it is an object. But a table of the script can have a function "IsA" too.
            Type::Object(..) if expr.place().is_some() && !self.is_surely_object(expr) => OTHER | TABLE,
            Type::Object(..) => OTHER,
            Type::Unknown => match self.flow.value(expr) {
                Some(value) if value.kinds != 0 => value.kinds,
                _ => ANY,
            },
        }
    }

    fn is_surely_object(&self, expr: &Expr) -> bool {
        self.flow.value(expr).is_some_and(|value| value.is(OTHER) && matches!(value.what, What::Object(_, true)))
    }

    /// Certainly something of Roblox, and no table of the script that only looks like it.
    pub(super) fn is_no_table(&self, expr: &Expr) -> bool {
        // "for _, player in Players:GetPlayers() do", or what an event gives
        let is_listed =
            matches!(expr.ungrouped().kind, ExprKind::Local(id) if matches!(self.facts[id].ty, Type::Object(..)));
        is_listed && self.declared(expr).is_none() || self.kinds_of(expr) & TABLE == 0
    }

    /// Checks what a built-in function gets.
    pub(super) fn builtin_arguments(&mut self, path: &str, call: &Call, span: Span) {
        for (at, arg) in call.args.iter().enumerate() {
            let takes = taken(path, at);
            if takes == ANY || at + 1 == call.args.len() && arg.is_multi() && !matches!(arg.kind, ExprKind::Call(_)) {
                continue;
            }
            self.has_to_be(arg, takes);
            // Others look at tables already.
            if takes == TABLE {
                continue;
            }
            let kinds = self.kinds_of(arg);
            // Luau turns "5" into a number by itself, but not "five".
            let is_no_number = counts(path, at) && self.is_no_number(arg);
            // error("...", "2")
            if takes & NUMBER != 0 && matches!(arg.kind, ExprKind::Str(_)) && !self.is_no_number(arg) {
                continue;
            }
            // The interpreter says more, if it can run the call.
            if kinds & takes != 0 && !is_no_number || self.flow.failures().iter().any(|(failing, _)| *failing == span) {
                continue;
            }
            let message = format!("'{path}' needs {} here, but this is {}", wanted_by(path, at), described(kinds));
            self.error("TypeMismatch", arg.span, message);
            return;
        }
    }

    fn has_to_be(&mut self, arg: &Expr, takes: Kinds) {
        if takes & NILS == 0 {
            self.has_to_be_there(arg);
        }
    }

    /// A global that isn't there is nil. Here that makes the line fail. The same goes for what a table has under the
    /// name nil.
    pub(super) fn has_to_be_there(&mut self, expr: &Expr) {
        let expr = expr.ungrouped();
        let global = match &expr.kind {
            ExprKind::Global(_) => expr,
            ExprKind::Index(_, key) if matches!(key.ungrouped().kind, ExprKind::Global(_)) => key.ungrouped(),
            _ => return,
        };
        if let Some(global) = self.globals.iter_mut().rev().find(|one| one.span == global.span) {
            global.kind = Use::Needed;
        }
    }

    /// The same for a function of another module.
    fn elsewhere(
        &self,
        call: &'a Call,
        span: Span,
        problems: &mut Vec<(Span, String)>,
        needed: &mut Vec<(&'a Expr, Kinds)>,
    ) {
        let (function, name, skip) = match (&call.method, &call.func.kind) {
            (Some((name, at)), _) => (self.flow.method_at(*at), name.clone(), 1),
            (None, ExprKind::Field(_, name, _)) => (self.flow.value(&call.func), name.clone(), 0),
            (None, ExprKind::Local(id)) => (self.flow.value(&call.func), self.name(*id), 0),
            _ => return,
        };
        let Some(function) = function else { return };
        let given = call.args.iter().zip(of_module(function).iter().skip(skip));
        needed.extend(given.filter(|(_, needs)| **needs != ANY).map(|(arg, needs)| (arg, *needs)));
        // The interpreter says more, if it can run the call.
        if self.flow.failures().iter().any(|(failing, _)| *failing == span) {
            return;
        }
        for (at, needs) in of_module(function).iter().skip(skip).enumerate().filter(|(_, needs)| **needs != ANY) {
            let arg = call.args.get(at);
            let kinds = self.kinds_given(call, at);
            if kinds & needs == 0 {
                let given = arg.map_or("nothing", |_| described(kinds));
                let which = ["first", "second", "third"].get(at).map_or("next", |which| which);
                let message = format!(
                    "'{name}' needs {} as its {which} value, or it stops with an error, but gets {given}",
                    wanted(*needs)
                );
                problems.push((arg.map_or(call.func.span, |arg| arg.span), message));
                return;
            }
        }
    }

    /// The most values that a call can give, if that is certain.
    fn most_given(&self, call: &Call, depth: usize) -> Option<usize> {
        if let Some((callee, _)) = self.callee(call) {
            let mut most = Some(0);
            super::any_return(&callee.body, &mut |values| {
                most = most.zip(self.most_values(values, depth)).map(|(a, b)| a.max(b));
                most.is_none()
            });
            return most;
        }
        let name = match &call.method {
            Some((name, _)) if self.infer(&call.func) == Type::Str => format!("string.{name}"),
            Some(_) => return None,
            None => self.builtin_path(&call.func)?,
        };
        GIVES_ONE.contains(&&*name).then_some(1)
    }

    /// The same for all values in a row.
    fn most_values(&self, values: &[Expr], depth: usize) -> Option<usize> {
        match values.split_last() {
            Some((last, rest)) => match &last.kind {
                ExprKind::Call(call) if depth < 4 => Some(rest.len() + self.most_given(call, depth + 1)?),
                ExprKind::Call(_) | ExprKind::Vararg => None,
                _ => Some(values.len()),
            },
            None => Some(0),
        }
    }

    /// "%s %s" with a call at the end, which can give more than one value but doesn't.
    fn too_few_to_format(&self, call: &Call) -> Option<(Span, String)> {
        let (template, values) = match &call.method {
            Some((name, _)) if &**name == "format" => (&call.func, &call.args[..]),
            None if self.builtin_path(&call.func).is_some_and(|path| path == "string.format") => {
                call.args.split_first()?
            }
            _ => return None,
        };
        if !matches!(values.last()?.kind, ExprKind::Call(_)) {
            return None;
        }
        let ExprKind::Str(text) = &template.ungrouped().kind else { return None };
        let (wanted, given) = (crate::stdlib::format::count_values(text).ok()?, self.most_values(values, 0)?);
        (given < wanted)
            .then(|| (template.span, format!("This format string needs {wanted} values, but gets at most {given}")))
    }

    /// What a call gives at this place.
    fn kinds_given(&self, call: &Call, at: usize) -> Kinds {
        match call.args.get(at) {
            Some(arg) if at + 1 == call.args.len() && matches!(arg.kind, ExprKind::Vararg) => ANY,
            Some(arg) => self.kinds_of(arg),
            None if call.args.last().is_some_and(Expr::is_multi) => ANY,
            None => NILS,
        }
    }

    /// Checks what the functions of the script get.
    pub(super) fn own_arguments(&mut self) {
        if self.is_second {
            return;
        }
        let mut calls: Vec<(&'a Call, Span)> = Vec::new();
        self.ast.main.body.each_expr(&mut |expr| {
            if let ExprKind::Call(call) = &expr.kind {
                calls.push((call, expr.span));
            }
        });
        self.find_local_functions();
        self.numbered = self.ast.functions();
        let mut problems: Vec<(Span, String)> = Vec::new();
        let mut needed: Vec<(&'a Expr, Kinds)> = Vec::new();
        let told: HashSet<u32> = self.found.iter().map(|one| one.span.start).collect();
        let mut look = Look::new(self);
        for (call, span) in calls {
            self.steps.tick();
            if self.excused.contains(&span.start) {
                continue;
            }
            if let Some(later) = self.later(call) {
                problems.extend(self.lost_object(&later).or_else(|| self.handed_over(&later, &mut look)));
            }
            problems.extend(self.asks_function(call));
            problems.extend(self.too_few_to_format(call));
            let Some((callee, skip)) = self.callee(call) else {
                self.elsewhere(call, span, &mut problems, &mut needed);
                continue;
            };
            let needs = look.of(callee);
            for (at, need) in needs.iter().skip(skip).enumerate() {
                let Some(need) = need.as_ref().filter(|need| !told.contains(&need.at.start)) else { continue };
                let arg = call.args.get(at);
                let kinds = self.kinds_given(call, at);
                if let Some(arg) = arg {
                    needed.push((arg, need.kinds));
                }
                let name = match (&call.method, &call.func.kind) {
                    (Some((name, _)), _) | (None, ExprKind::Field(_, name, _)) => name.clone(),
                    (None, ExprKind::Local(id)) => self.name(*id),
                    _ => continue,
                };
                if kinds & need.kinds != 0 {
                    // "self:each(self.open)" where "each" calls it without the object
                    if let (Some(called), Some(function)) = (&need.called, arg) {
                        let gets = called.gets.iter().map(|kinds| Got { kinds: *kinds, class: None }).collect();
                        let (is_open, by) = (called.is_open, format!("'{name}'"));
                        let later = Later { function, gets, is_open, by, is_guess: false, is_caught: false };
                        problems.extend(self.handed_over(&later, &mut look));
                    }
                    continue;
                }
                let param = self.name(callee.params[at + skip]);
                let line = self.lines.line(need.at.start);
                let given = arg.map_or("nothing".into(), |_| described(kinds).to_owned());
                // "door.open()" for "door:open()"
                let is_dot = at + skip == 0 && (callee.is_method || &*param == "self") && call.method.is_none();
                let hint = if is_dot { "; write ':' instead of '.'" } else { "" };
                let message = format!(
                    "'{name}' needs {} as its '{param}' because of line {line}, but gets {given}{hint}",
                    wanted(need.kinds)
                );
                problems.push((arg.map_or(call.func.span, |arg| arg.span), message));
                break;
            }
        }
        for (arg, kinds) in needed {
            self.has_to_be(arg, kinds);
        }
        for (span, message) in problems {
            self.error("TypeMismatch", span, message);
        }
    }
}
