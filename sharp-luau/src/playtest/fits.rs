//! Whether something in the code fits what a playtest left behind.

use std::collections::HashMap;

use crate::ast::{Call, Expr, ExprKind, Function, LocalId, StatKind};
use crate::diag::{LineMap, Span};
use crate::parser::parse;

/// The events that make each kind of mark.
fn events(after: &str) -> &'static [&'static str] {
    match after {
        "character" => &["CharacterAdded", "CharacterAppearanceLoaded"],
        "leave" => &["PlayerRemoving"],
        // Only the person knows what a mark of theirs means.
        _ => &[],
    }
}

fn event(call: &Call) -> Option<&str> {
    let is_connect = call.method.as_ref().is_some_and(|(name, _)| matches!(&**name, "Connect" | "connect"));
    match &call.func.kind {
        ExprKind::Field(_, name, _) if is_connect => Some(name),
        _ => None,
    }
}

fn makes(expr: &Expr, class: &str) -> bool {
    let ExprKind::Call(call) = &expr.kind else { return false };
    let is_new = matches!(&call.func.kind, ExprKind::Field(object, name, _)
        if &**name == "new" && matches!(&object.kind, ExprKind::Global(name) if &**name == "Instance"));
    is_new && matches!(call.args.first().map(|arg| &arg.kind), Some(ExprKind::Str(text)) if **text == *class.as_bytes())
}

/// The line where this class is made, if the event that came before each growth runs that line together with the one of
/// the finding. Two things that only grew at the same time, in different functions, don't count.
#[must_use]
pub fn fits(source: &str, line: u32, class: &str, after: &str) -> Option<u32> {
    let events = events(after);
    if events.is_empty() || !source.contains(class) {
        return None;
    }
    let parsed = parse(source.as_bytes());
    let body = &parsed.ast.main.body;
    let mut handlers: Vec<&Function> = Vec::new();
    let mut names: Vec<LocalId> = Vec::new();
    body.each_expr(&mut |expr| {
        let ExprKind::Call(call) = &expr.kind else { return };
        if event(call).is_some_and(|event| events.contains(&event)) {
            match call.args.first().map(|arg| &arg.kind) {
                Some(ExprKind::Function(func)) => handlers.push(func),
                Some(ExprKind::Local(id)) => names.push(*id),
                _ => {}
            }
        }
    });
    let mut functions: HashMap<LocalId, &Function> = HashMap::new();
    body.each_stat(&mut |stat| {
        if let StatKind::LocalFunction { var, func } = &stat.kind {
            functions.insert(*var, func);
        }
    });
    handlers.extend(names.iter().filter_map(|name| functions.get(name)));
    let lines = LineMap::new(source.as_bytes());
    let holds = |span: Span| (lines.line(span.start)..=lines.line(span.end)).contains(&line);
    handlers.into_iter().filter(|func| holds(func.span)).find_map(|func| {
        let mut made = None;
        func.body.each_expr(&mut |expr| {
            if made.is_none() && makes(expr, class) {
                made = Some(lines.line(expr.span.start));
            }
        });
        made
    })
}
