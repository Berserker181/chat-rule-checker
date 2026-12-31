//! "self._inital", where the script only ever fills "self._initial". It is nil, and nothing stops the script right there.

use crate::quick::{Map as HashMap, Set as HashSet};

use crate::ast::*;
use crate::diag::Span;

/// Whether the names are the same except for a word that has one letter too many, too few or a wrong one, or two that are
/// swapped. Short words such as those in "tileX" and "tileY" don't count, because one letter makes other words of them.
fn is_misspelled(a: &str, b: &str) -> bool {
    let is_big = |text: &[u8], at: usize| text[at].is_ascii_uppercase() && at > 0 && !text[at - 1].is_ascii_uppercase();
    let word = |name: &str, at: usize| {
        let text = name.as_bytes();
        let is_start = |at: &usize| *at == 0 || text[at - 1] == b'_' || is_big(text, *at);
        let at = at.min(text.len() - 1);
        let first = (0..=at).rev().find(is_start).unwrap_or(0);
        let end = (at + 1..text.len()).find(|at| text[*at] == b'_' || is_big(text, *at)).unwrap_or(text.len());
        end - first
    };
    let same = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
    (is_one_letter_away(a, b) || has_two_swapped(a, b)) && word(a, same).min(word(b, same)) >= 4
}

/// Whether one letter that is added, left out or changed makes one name out of the other.
fn is_one_letter_away(a: &str, b: &str) -> bool {
    let (a, b) = if a.len() < b.len() { (a.as_bytes(), b.as_bytes()) } else { (b.as_bytes(), a.as_bytes()) };
    let same = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    match b.len() - a.len() {
        0 => same < a.len() && a[same + 1..] == b[same + 1..],
        1 => a[same..] == b[same + 1..],
        _ => false,
    }
}

/// "Charcater" and "Character".
fn has_two_swapped(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let same = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    a.len() == b.len()
        && a.len() > same + 1
        && (a[same], a[same + 1]) == (b[same + 1], b[same])
        && a[same + 2..] == b[same + 2..]
}

/// "_Routes" and "routes".
fn is_written_alike(a: &str, b: &str) -> bool {
    a.trim_matches('_').eq_ignore_ascii_case(b.trim_matches('_'))
}

/// Words that say what a function does with the rest of its name: "SetSize" is no misspelled "GetSize".
fn is_a_pair(a: &str, b: &str) -> bool {
    let is_get = |name: &str| name.trim_start_matches('_').to_ascii_lowercase().starts_with("get");
    is_get(a) != is_get(b)
}

/// What the code does with a field that it reads.
#[derive(Clone, Copy, PartialEq)]
enum Use {
    Called,
    /// To a function, which can call it.
    Handed,
    Other,
}

/// "local Door = {} Door.__index = Door" and all its objects.
#[derive(Default)]
struct Class<'t> {
    asked: HashMap<&'t str, Vec<(Span, Use)>>,
    /// What it and its objects certainly get, and whether that is only ever a function.
    given: HashMap<&'t str, bool>,
    /// Somebody else can have put something into it.
    is_open: bool,
}

impl<'t> Class<'t> {
    fn give(&mut self, name: &'t str, is_function: bool) {
        let is_only_function = self.given.entry(name).or_insert(is_function);
        *is_only_function &= is_function;
    }

    fn give_all(&mut self, items: &'t [TableItem]) {
        for item in items {
            match item {
                TableItem::Named(name, _, value) => {
                    self.give(name, matches!(value.kind, ExprKind::Function(_)));
                }
                TableItem::Keyed(key, _) => self.is_open |= !matches!(key.kind, ExprKind::Number(_)),
                TableItem::Positional(_) => {}
            }
        }
    }

    /// The name that was probably meant with one that nothing sets.
    fn meant(&self, name: &str, what: Use) -> Option<&'t str> {
        let is_near = |(other, is_function): &(&&'t str, &bool)| {
            if is_written_alike(name, other) {
                return !**is_function || what == Use::Called;
            }
            name.len() >= 6
                && is_misspelled(name, other)
                && !is_a_pair(name, other)
                && (!**is_function || what != Use::Other)
        };
        self.given.iter().filter(is_near).map(|(other, _)| *other).min()
    }
}

/// The items of "{ ... }".
fn items_of(expr: &Expr) -> Option<&[TableItem]> {
    match &expr.ungrouped().kind {
        ExprKind::Table(items) => Some(items),
        _ => None,
    }
}

/// The two values of "setmetatable(object, meta)".
fn with_meta(expr: &Expr) -> Option<(&Expr, &Expr)> {
    let ExprKind::Call(call) = &expr.ungrouped().kind else { return None };
    match (&call.func.kind, &call.args[..]) {
        (ExprKind::Global(name), [object, meta]) if &**name == "setmetatable" => {
            Some((object.ungrouped(), meta.ungrouped()))
        }
        _ => None,
    }
}

/// Whether a table with this metatable can answer for names that it doesn't have.
fn has_more(meta: &Expr) -> bool {
    let is_index = |item: &TableItem| !matches!(item, TableItem::Named(name, ..) if &**name != "__index");
    items_of(meta).is_none_or(|items| items.iter().any(is_index))
}

fn local(expr: &Expr) -> Option<LocalId> {
    match expr.ungrouped().kind {
        ExprKind::Local(id) => Some(id),
        _ => None,
    }
}

/// The classes of a script and which local is an object of which.
struct Classes<'t> {
    all: HashMap<LocalId, Class<'t>>,
    class_of: HashMap<LocalId, LocalId>,
    /// The fields that get a function.
    functions: HashSet<Span>,
}

impl<'t> Classes<'t> {
    fn new(ast: &'t Ast) -> Option<Self> {
        let mut all: HashMap<LocalId, Class> = HashMap::default();
        let mut parents = Vec::new();
        ast.main.body.each_stat(&mut |stat| {
            let StatKind::Assign { targets, values } = &stat.kind else { return };
            for (target, value) in targets.iter().zip(values) {
                let ExprKind::Field(class, name, _) = &target.kind else { continue };
                if &**name == "__index" {
                    match local(value) {
                        Some(value) if local(class) == Some(value) => drop(all.entry(value).or_default()),
                        // "Child.__index = Door"
                        value => parents.extend(value),
                    }
                }
            }
        });
        if all.is_empty() {
            return None;
        }
        for parent in parents {
            all.entry(parent).and_modify(|class| class.is_open = true);
        }
        let class_of = all.keys().map(|class| (*class, *class)).collect();
        let mut classes = Self { all, class_of, functions: HashSet::default() };
        // What each local is at first.
        let mut first: HashMap<LocalId, &Expr> = HashMap::default();
        let mut functions = Vec::new();
        ast.main.body.each_stat(&mut |stat| match &stat.kind {
            StatKind::Local { vars, values } => first.extend(vars.iter().copied().zip(values)),
            StatKind::Function { target, func } => functions.push((target, func)),
            StatKind::Assign { targets, values } => {
                for (target, value) in targets.iter().zip(values) {
                    if let ExprKind::Function(func) = &value.kind {
                        functions.push((target, func));
                    }
                }
            }
            _ => {}
        });
        classes.look_at_origins(&first);
        classes.look_at_objects(ast, &first);
        // "self" in "function Door:open()" and in "function Door.open(self)" is an object too.
        for (target, func) in &functions {
            let ExprKind::Field(object, ..) = &target.kind else { continue };
            let Some(class) = classes.id_of(object) else { continue };
            if let Some(first) = func.params.first().filter(|id| &*ast.locals[**id].name == "self") {
                classes.class_of.insert(*first, class);
            }
        }
        classes.functions = functions.iter().map(|(target, _)| target.span).collect();
        Some(classes)
    }

    fn id_of(&self, object: &Expr) -> Option<LocalId> {
        local(object).and_then(|id| self.class_of.get(&id)).copied()
    }

    /// The class of an object, or of the class itself.
    fn of(&mut self, object: &Expr) -> Option<&mut Class<'t>> {
        self.id_of(object).and_then(|id| self.all.get_mut(&id))
    }

    /// A class that another function makes, or that is built on another one, has more than this script says.
    fn look_at_origins(&mut self, first: &HashMap<LocalId, &'t Expr>) {
        for (id, class) in &mut self.all {
            let value = first.get(id).copied();
            // "local Door = setmetatable({}, { __call = ... })"
            let (value, is_built_on) = match value.and_then(with_meta) {
                Some((table, meta)) => (Some(table), has_more(meta)),
                None => (value, false),
            };
            match value.and_then(items_of).filter(|_| !is_built_on) {
                Some(items) => class.give_all(items),
                None => class.is_open = true,
            }
        }
    }

    fn look_at_objects(&mut self, ast: &'t Ast, first: &HashMap<LocalId, &'t Expr>) {
        let mut results = HashMap::default();
        ast.main.body.each_expr(&mut |expr| {
            let Some((object, meta)) = with_meta(expr) else { return };
            let class = local(meta).filter(|id| self.all.contains_key(id));
            if let Some(child) = local(object).and_then(|id| self.all.get_mut(&id)) {
                // "setmetatable(Child, Door)"
                child.is_open |= has_more(meta);
                if let Some(class) = class.and_then(|id| self.all.get_mut(&id)) {
                    class.is_open = true;
                }
                return;
            }
            let Some((id, class)) = class.and_then(|id| Some((id, self.all.get_mut(&id)?))) else { return };
            results.insert(expr.span, id);
            // "setmetatable(Base.new(), Door)" has what the other class gives too.
            let value = local(object).map_or(Some(object), |id| first.get(&id).copied());
            match value.and_then(items_of) {
                Some(items) => class.give_all(items),
                None => class.is_open = true,
            }
            self.class_of.extend(local(object).map(|object| (object, id)));
        });
        for (id, value) in first {
            if let Some(class) = results.get(&value.ungrouped().span) {
                self.class_of.insert(*id, *class);
            }
        }
    }

    /// Writes down what each class gets and what is asked of it. Gives the names that another part of the script could
    /// set, such as those in texts.
    fn look_at_fields(&mut self, ast: &'t Ast) -> HashSet<&'t str> {
        let mut targets = HashSet::default();
        ast.main.body.each_stat(&mut |stat| match &stat.kind {
            StatKind::Assign { targets: all, .. } => targets.extend(all.iter().map(|target| target.span)),
            StatKind::Function { target, .. } => drop(targets.insert(target.span)),
            _ => {}
        });
        let mut others = HashSet::default();
        let mut uses: HashMap<Span, Use> = HashMap::default();
        ast.main.body.each_expr(&mut |expr| match &expr.kind {
            ExprKind::Field(object, name, at) => {
                let is_function = self.functions.contains(&expr.span);
                match (targets.contains(&expr.span), self.of(object)) {
                    (true, Some(class)) => {
                        // "function Door:__index(name)"
                        class.is_open |= is_function && &**name == "__index";
                        class.give(name, is_function);
                    }
                    (true, None) => drop(others.insert(&**name)),
                    (false, Some(class)) => {
                        let what = uses.get(&expr.span).copied().unwrap_or(Use::Other);
                        class.asked.entry(name).or_default().push((*at, what));
                    }
                    (false, None) => {}
                }
            }
            ExprKind::Index(object, key) if targets.contains(&expr.span) => {
                if let Some(class) = self.of(object) {
                    class.is_open |= !matches!(key.kind, ExprKind::Number(_));
                }
            }
            ExprKind::Call(call) => {
                match (&call.method, self.of(&call.func)) {
                    (Some((name, at)), Some(class)) => {
                        class.asked.entry(name).or_default().push((*at, Use::Called));
                    }
                    (Some(_), None) => {}
                    (None, _) => drop(uses.insert(call.func.span, Use::Called)),
                }
                uses.extend(call.args.iter().map(|arg| (arg.span, Use::Handed)));
            }
            ExprKind::Str(text) => others.extend(std::str::from_utf8(text).ok()),
            ExprKind::Table(items) => {
                for item in items {
                    let TableItem::Named(name, _, value) = item else { continue };
                    others.insert(name);
                    // "setmetatable({}, { __index = Door })"
                    if let Some(parent) = self.of(value).filter(|_| &**name == "__index") {
                        parent.is_open = true;
                    }
                }
            }
            _ => {}
        });
        others
    }
}

/// Each wrong name with the one that was probably meant.
pub fn near_fields(ast: &Ast) -> Vec<(Span, &str, &str)> {
    let Some(mut classes) = Classes::new(ast) else { return Vec::new() };
    let others = classes.look_at_fields(ast);
    let known = || classes.all.values().filter(|class| !class.is_open);
    let mut found = Vec::new();
    for (id, class) in classes.all.iter().filter(|(_, class)| !class.is_open) {
        for (name, places) in &class.asked {
            let is_there = |(other, class): (&LocalId, &Class)| {
                class.given.contains_key(name) || other != id && class.asked.contains_key(name)
            };
            if others.contains(name) || classes.all.iter().any(is_there) {
                continue;
            }
            for (at, what) in places {
                let elsewhere = || known().filter_map(|class| class.meant(name, *what)).min();
                let meant = class.meant(name, *what).or_else(elsewhere);
                found.extend(meant.map(|meant| (*at, *name, meant)));
            }
        }
    }
    found.sort_by_key(|(at, ..)| at.start);
    found
}

#[cfg(test)]
mod tests {
    use super::{has_two_swapped, is_one_letter_away};

    #[test]
    fn one_letter() {
        for (a, b) in [("_inital", "_initial"), ("value", "_value"), ("Status", "status"), ("Change", "Changed")] {
            assert!(is_one_letter_away(a, b) && is_one_letter_away(b, a), "{a} {b}");
        }
        for (a, b) in [("value", "value"), ("value", "__value"), ("ab", "ba"), ("", "ab")] {
            assert!(!is_one_letter_away(a, b) && !is_one_letter_away(b, a), "{a} {b}");
        }
    }

    #[test]
    fn two_letters_swapped() {
        assert!(has_two_swapped("Charcater", "Character") && has_two_swapped("ab", "ba"));
        for (a, b) in [("value", "value"), ("abc", "cba"), ("abcd", "badc"), ("ab", "abc"), ("a", "b")] {
            assert!(!has_two_swapped(a, b), "{a} {b}");
        }
    }
}
