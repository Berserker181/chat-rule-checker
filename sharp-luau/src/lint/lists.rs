//! Tables that are only ever lists: `local items = {}`, filled by its numbers and with `table.insert`, and never given
//! to anybody. They have no methods, so `items:insert(5)` fails wherever it stands.

use crate::quick::Set as HashSet;

use crate::ast::*;

fn local(expr: &Expr) -> Option<LocalId> {
    match expr.ungrouped().kind {
        ExprKind::Local(id) => Some(id),
        _ => None,
    }
}

/// Does the function only look at its first argument, or change what is in the list?
fn keeps_list(func: &Expr) -> bool {
    match &func.kind {
        ExprKind::Global(name) => matches!(&**name, "pairs" | "ipairs" | "next" | "print" | "unpack"),
        ExprKind::Field(library, ..) => matches!(&library.kind, ExprKind::Global(name) if &**name == "table"),
        _ => false,
    }
}

/// Whether "items[key] = value" can only fill a number: "items[5]", "items[#items + 1]"
fn is_number(key: &Expr) -> bool {
    match &key.ungrouped().kind {
        ExprKind::Number(_) | ExprKind::Unary(UnOp::Len | UnOp::Neg, _) => true,
        ExprKind::Binary(op, ..) => matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul),
        _ => false,
    }
}

pub fn plain_lists(ast: &Ast) -> HashSet<LocalId> {
    let mut lists = HashSet::default();
    ast.main.body.each_stat(&mut |stat| {
        let StatKind::Local { vars, values } = &stat.kind else { return };
        for (var, value) in vars.iter().zip(values) {
            let is_list = matches!(&value.ungrouped().kind,
                ExprKind::Table(items) if items.iter().all(|item| matches!(item, TableItem::Positional(_))));
            if is_list && !ast.locals[*var].assigned() && !ast.locals[*var].is_exported {
                lists.insert(*var);
            }
        }
    });
    if lists.is_empty() {
        return lists;
    }
    // How often each one stands where only what is in it is used.
    let mut known = vec![0; ast.locals.len()];
    let mut count = |list: Option<LocalId>| {
        if let Some(list) = list {
            known[list] += 1;
        }
    };
    let mut filled: Vec<LocalId> = Vec::new();
    let mut fills = |target: &Expr| {
        if let ExprKind::Index(list, key) = &target.kind {
            filled.extend(local(list).filter(|_| !is_number(key)));
        }
    };
    let mut gone_through: Vec<LocalId> = Vec::new();
    ast.main.body.walk(
        &mut |stat| match &stat.kind {
            StatKind::Assign { targets, .. } => targets.iter().for_each(&mut fills),
            StatKind::Compound { target, .. } => fills(target),
            StatKind::GenericFor { values, .. } => gone_through.extend(values.iter().filter_map(local)),
            _ => {}
        },
        &mut |expr| match &expr.kind {
            ExprKind::Unary(UnOp::Len, list) | ExprKind::Index(list, _) => count(local(list)),
            ExprKind::Call(call) if call.method.is_some() => count(local(&call.func)),
            ExprKind::Call(call) if keeps_list(&call.func) => count(call.args.first().and_then(local)),
            _ => {}
        },
    );
    gone_through.into_iter().for_each(|list| known[list] += 1);
    lists.retain(|list| known[*list] == ast.locals[*list].reads.len() && !filled.contains(list));
    lists
}
