//! Variables: where one is used, and giving it another name.
//!
//! A variable belongs to one script, and Luau says for each name which variable it means. So nothing here is a guess.
//! A new name can still mean something else in the end: it can hide another variable, or be hidden by one. So the new
//! text is read again, and every name in it has to mean what it meant before.

use std::sync::Arc;

use super::{Does, Given, Sure, Use, Uses};
use crate::ast::{Use as Place, *};
use crate::diag::{LineMap, Span};
use crate::game::Edit;
use crate::lexer::{lex, Tok};
use crate::parser::{parse, Parsed};

/// Longer names aren't names any more.
const LONGEST: usize = 100;

/// The variable at a place of the text.
fn variable_at(ast: &Ast, at: u32) -> Option<LocalId> {
    let is_there = |span: Span| (span.start..span.end).contains(&at);
    // A hidden "self" has the place of what stands around it.
    let has_name = |local: &Local| local.span.end - local.span.start == local.name.len() as u32;
    ast.locals.iter().position(|local| {
        has_name(local)
            && (is_there(local.span) || local.reads.iter().chain(&local.writes).any(|place| is_there(place.span)))
    })
}

/// Where the variable at this place is used. Nothing if no variable stands there.
pub fn uses(script: usize, source: &str, at: u32) -> Option<(Arc<str>, Uses)> {
    let parsed = parse(source.as_bytes());
    if !parsed.errors.is_empty() {
        return None;
    }
    let ast = &parsed.ast;
    let id = variable_at(ast, at)?;
    let local = &ast.locals[id];
    let lines = LineMap::new(source.as_bytes());
    let mut calls: Vec<(u32, Given)> = Vec::new();
    ast.main.body.each_expr(&mut |expr| {
        if let ExprKind::Call(call) = &expr.kind {
            if call.method.is_none() && matches!(call.func.kind, ExprKind::Local(other) if other == id) {
                let is_open = call.args.last().is_some_and(Expr::is_multi);
                calls.push((call.func.span.start, Given { count: call.args.len(), is_open, colon: false }));
            }
        }
    });
    let place = |span: Span, does: Does| {
        let given = calls.iter().find(|(start, _)| *start == span.start).map(|(_, given)| *given);
        Use {
            script,
            at: span,
            line: lines.line(span.start),
            does: if given.is_some() && does == Does::Reads { Does::Calls } else { does },
            sure: Sure::Exact,
            why: None,
            name_at: Some(span),
            given,
            member: None,
            is_careful: false,
            is_built: false,
        }
    };
    let mut places = vec![place(local.span, Does::Defines)];
    places.extend(local.writes.iter().map(|one| place(one.span, Does::Writes)));
    // "x += 1" is both. The writing says more.
    let is_new = |one: &&Place| local.writes.iter().all(|other| other.span != one.span);
    places.extend(local.reads.iter().filter(is_new).map(|one| place(one.span, Does::Reads)));
    places.sort_by_key(|place| place.at.start);
    Some(((&*local.name).into(), Uses { places, ..Uses::default() }))
}

/// Whether Luau takes this as a name.
///
/// # Errors
/// If not. The text says why, as a sentence.
pub fn is_name(name: &str) -> Result<(), String> {
    let tokens = lex(name.as_bytes()).tokens;
    let is_one = matches!(&tokens[..], [one, _] if matches!(&one.tok, Tok::Name(text) if &**text == name));
    if is_one && name.len() <= LONGEST {
        return Ok(());
    }
    Err(if name.is_empty() {
        "Write the new name first.".into()
    } else if name.len() > LONGEST {
        "This name is too long.".into()
    } else if matches!(&tokens[..], [one, _] if matches!(one.tok, Tok::Sym(_)) && name.bytes().all(|byte| byte.is_ascii_lowercase()))
    {
        format!("\"{name}\" is a word of the language, so nothing can be called that.")
    } else {
        "A name has letters, digits and \"_\", and doesn't start with a digit.".into()
    })
}

/// One name for another at each of these places.
pub fn edits(source: &str, places: impl Iterator<Item = Span>, name: &str) -> Vec<Edit> {
    let lines = LineMap::new(source.as_bytes());
    let mut all: Vec<Span> = places.collect();
    all.sort_by_key(|span| span.start);
    all.dedup();
    let edit = |span: &Span| Edit {
        start: span.start as usize,
        end: span.end as usize,
        text: name.into(),
        line: lines.line(span.start),
        old: source[span.start as usize..span.end as usize].into(),
    };
    all.iter().map(edit).collect()
}

/// The edits that give the variable at this place another name.
///
/// # Errors
/// If that would change what the script does, or can't be done. The text says why, as a sentence.
pub fn rename(script: usize, source: &str, at: u32, name: &str) -> Result<Vec<Edit>, String> {
    is_name(name)?;
    let parsed = parse(source.as_bytes());
    if !parsed.errors.is_empty() {
        return Err("Luau can't read this script. Correct the mistake in it first.".into());
    }
    let Some(id) = variable_at(&parsed.ast, at) else { return Err("No variable stands here.".into()) };
    let local = &parsed.ast.locals[id];
    if &*local.name == name {
        return Err("It has this name already.".into());
    }
    if local.is_exported {
        return Err("Other scripts can use this variable by its name, because it is exported.".into());
    }
    let (_, uses) = uses(script, source, at).ok_or("No variable stands here.")?;
    let edits = edits(source, uses.places.iter().map(|place| place.at), name);
    let new = crate::uses::change::with_edits(source, &edits).ok_or("The script changed since.")?;
    let after = parse(new.as_bytes());
    if !is_same(&parsed, &after, id, name) {
        return Err(clash(&parsed, id, name));
    }
    Ok(edits)
}

/// Whether both texts are the same, except for the name of one variable: the same signs, and each name means the same.
fn is_same(before: &Parsed, after: &Parsed, id: LocalId, name: &str) -> bool {
    let (old, new) = (&before.ast, &after.ast);
    let is_same_place = |(a, b): (&Place, &Place)| (a.function, a.in_type) == (b.function, b.in_type);
    let same_places = |a: &[Place], b: &[Place]| a.len() == b.len() && a.iter().zip(b).all(is_same_place);
    let is_same_local = |(at, (a, b)): (usize, (&Local, &Local))| {
        (a.kind, a.home) == (b.kind, b.home)
            && *b.name == *(if at == id { name } else { &a.name })
            && same_places(&a.reads, &b.reads)
            && same_places(&a.writes, &b.writes)
    };
    after.errors.is_empty()
        && old.parents == new.parents
        && old.locals.len() == new.locals.len()
        && old.locals.iter().zip(&new.locals).enumerate().all(is_same_local)
        && meant(old) == meant(new)
}

/// What each name in the tree means, in order: a variable by its number, or another name by its text.
fn meant(ast: &Ast) -> Vec<Result<LocalId, String>> {
    let mut all = Vec::new();
    ast.main.body.each_expr(&mut |expr| match &expr.kind {
        ExprKind::Local(id) => all.push(Ok(*id)),
        ExprKind::Global(name) => all.push(Err(name.to_string())),
        ExprKind::Field(_, name, _) => all.push(Err(format!(".{name}"))),
        ExprKind::Str(text) => all.push(Err(format!("{text:?}"))),
        _ => {}
    });
    all
}

/// Why the new name doesn't work.
fn clash(parsed: &Parsed, id: LocalId, name: &str) -> String {
    let ast = &parsed.ast;
    let is_other = |(other, local): (usize, &Local)| other != id && &*local.name == name;
    let mut is_global = false;
    ast.main.body.each_expr(&mut |expr| {
        is_global |= matches!(&expr.kind, ExprKind::Global(other) if &**other == name);
    });
    if ast.locals.iter().enumerate().any(is_other) {
        format!("Another variable is called \"{name}\" there, so a line would mean the wrong one.")
    } else if is_global {
        format!("The script uses \"{name}\" for something else, and would get this variable instead.")
    } else {
        "With this name the script would mean something else.".into()
    }
}
