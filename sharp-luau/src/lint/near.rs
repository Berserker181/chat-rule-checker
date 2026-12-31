//! "self._inital", where the script only ever fills "self._initial". It is nil, and nothing stops the script right there.

use crate::quick::{Map as HashMap, Set as HashSet};

use crate::ast::*;
use crate::diag::Span;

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

/// Words that say what a function does with the rest of its name: "SetSize" is no misspelled "GetSize".
fn is_a_pair(a: &str, b: &str) -> bool {
    let is_get = |name: &str| name.trim_start_matches('_').to_ascii_lowercase().starts_with("get");
    is_get(a) != is_get(b)
}

struct Names<'t> {
    /// What is only read of "self", with each place.
    asked: HashMap<&'t str, Vec<Span>>,
    /// What "self" or its class certainly gets.
    given: HashSet<&'t str>,
    /// Every other name and text in the script.
    others: HashSet<&'t str>,
    /// Somebody else can have put something into "self".
    is_open: bool,
}

/// Each wrong name with the one that was probably meant.
pub fn near_fields(ast: &Ast) -> Vec<(Span, &str, &str)> {
    let is_self = |expr: &Expr| matches!(expr.kind, ExprKind::Local(id) if &*ast.locals[id].name == "self");
    // "function Door:open()", if "Door.__index = Door" says that its objects have what it has.
    let mut classes = HashSet::default();
    let mut targets = HashSet::default();
    let mut names =
        Names { asked: HashMap::default(), given: HashSet::default(), others: HashSet::default(), is_open: false };
    ast.main.body.each_stat(&mut |stat| {
        let StatKind::Assign { targets, values } = &stat.kind else { return };
        for (target, value) in targets.iter().zip(values) {
            let ExprKind::Field(class, name, _) = &target.kind else { continue };
            if &**name == "__index" {
                match (&class.kind, &value.ungrouped().kind) {
                    (ExprKind::Local(class), ExprKind::Local(same)) if class == same => drop(classes.insert(*class)),
                    _ => names.is_open = true,
                }
            }
        }
    });
    if classes.is_empty() || names.is_open {
        return Vec::new();
    }
    let is_class = |expr: &Expr| matches!(expr.kind, ExprKind::Local(id) if classes.contains(&id));
    let mut give = |target: &'_ Expr| {
        if let ExprKind::Field(..) = &target.kind {
            targets.insert(target.span);
        }
    };
    ast.main.body.each_stat(&mut |stat| match &stat.kind {
        StatKind::Assign { targets, .. } => targets.iter().for_each(&mut give),
        StatKind::Function { target, .. } => give(target),
        _ => {}
    });
    ast.main.body.walk(&mut |_| {}, &mut |expr| match &expr.kind {
        ExprKind::Field(object, name, _) if targets.contains(&expr.span) => {
            let kind = if is_self(object) || is_class(object) { &mut names.given } else { &mut names.others };
            kind.insert(name);
        }
        ExprKind::Field(object, name, at) if is_self(object) => names.asked.entry(name).or_default().push(*at),
        ExprKind::Field(_, name, _) => drop(names.others.insert(name)),
        ExprKind::Index(object, _) if is_self(object) => names.is_open = true,
        ExprKind::Call(call) => {
            match &call.method {
                Some((name, at)) if is_self(&call.func) => names.asked.entry(name).or_default().push(*at),
                Some((name, _)) => drop(names.others.insert(name)),
                None => {}
            }
            // "setmetatable(Base.new(), Door)" has what the other class gives too.
            let is_other = |value: &Expr| !matches!(value.ungrouped().kind, ExprKind::Table(_));
            if matches!(&call.func.kind, ExprKind::Global(name) if &**name == "setmetatable")
                && call.args.first().is_none_or(is_other)
            {
                names.is_open = true;
            }
        }
        ExprKind::Str(text) => names.others.extend(std::str::from_utf8(text).ok()),
        ExprKind::Table(items) => {
            for item in items {
                if let TableItem::Named(name, ..) = item {
                    names.is_open |= &**name == "__index";
                    names.others.insert(name);
                }
            }
        }
        _ => {}
    });
    if names.is_open {
        return Vec::new();
    }
    let mut found = Vec::new();
    for (name, places) in &names.asked {
        if name.len() < 5 || names.given.contains(name) || names.others.contains(name) {
            continue;
        }
        let is_near = |other: &&&str| is_one_letter_away(name, other) && !is_a_pair(name, other);
        if let Some(meant) = names.given.iter().filter(is_near).min() {
            found.extend(places.iter().map(|at| (*at, *name, *meant)));
        }
    }
    found.sort_by_key(|(at, ..)| at.start);
    found
}

#[cfg(test)]
mod tests {
    use super::is_one_letter_away;

    #[test]
    fn one_letter() {
        for (a, b) in [("_inital", "_initial"), ("value", "_value"), ("Status", "status"), ("Change", "Changed")] {
            assert!(is_one_letter_away(a, b) && is_one_letter_away(b, a), "{a} {b}");
        }
        for (a, b) in [("value", "value"), ("value", "__value"), ("ab", "ba"), ("", "ab")] {
            assert!(!is_one_letter_away(a, b) && !is_one_letter_away(b, a), "{a} {b}");
        }
    }
}
