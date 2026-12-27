//! What a person writes about a library: what it gives, with types written as in Luau.
//!
//! It is a promise that nobody checks while a game runs. So it only makes hints, and takes away false alarms about what
//! the checker couldn't see. It never becomes an error, and never a value for the interpreter: [`Library`] is only used by
//! [`crate::hints`] and by the last step of a check.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::facts::Table;
use super::read::{shown, Reader, Spot};
use crate::ast::{Ast, ExprKind, Function, StatKind, TableItem};
use crate::json::{map, Json};
use crate::lint::roblox::{api, closest};
use crate::notes::{Alias, TypeKey, TypeKind, TypeNote};
use crate::parser::{parse, Parsed};
use crate::types::Book;

/// The name of the type of what the module gives. Nobody else can call a type like this, because it is refused.
const GIVES: &str = "WhatTheModuleGives";
/// Lines of types in one description.
const MOST_LINES: usize = 5000;

#[derive(Clone, Debug)]
pub struct Library {
    /// Its place in the game, or only its name.
    pub module: String,
    /// All types, and then the one of what it gives.
    source: Arc<str>,
    /// The functions that change nothing.
    pure: Vec<String>,
    /// The names that it gives. The list is complete, unless the type says that there can be others.
    pub gives: Vec<String>,
}

impl Library {
    pub fn read(reader: &mut Reader, spot: &Spot) -> Option<Self> {
        let before = reader.problems.len();
        let (mut module, mut gives, mut changes) = (None, None, None);
        let mut source = String::new();
        // For each line of the source, the value that it is from, and how many lines further down in it.
        let mut from: Vec<(Spot, usize)> = Vec::new();
        for (field, value) in reader.fields(spot, &["module", "types", "gives", "changes"]) {
            match field {
                "module" => module = reader.text(&value),
                "gives" => gives = Some(value),
                "changes" => changes = Some(value),
                _ => {
                    let pieces =
                        if value.value.list().is_some() { reader.list(&value, MOST_LINES) } else { vec![value] };
                    for piece in pieces {
                        let Some(text) = piece.value.text() else {
                            reader.wrong(&piece, "Here should be types, as they are written in Luau.");
                            continue;
                        };
                        for (at, line) in text.split('\n').enumerate() {
                            source += line;
                            source.push('\n');
                            from.push((piece.clone(), at));
                        }
                    }
                }
            }
        }
        let missing = if module.is_none() { Some("module") } else { gives.is_none().then_some("gives") };
        if let Some(name) = missing.filter(|_| reader.problems.len() == before) {
            reader.wrong(spot, format!("This description has no \"{name}\"."));
        }
        let (module, gives) = (module?, gives?);
        let Some(text) = gives.value.text() else {
            reader.wrong(&gives, "Here should be the type of what the module gives, as it is written in Luau.");
            return None;
        };
        for (at, line) in text.split('\n').enumerate() {
            if at == 0 {
                source += &format!("type {GIVES} = ");
            }
            source += line;
            source.push('\n');
            from.push((gives.clone(), at));
        }
        let parsed = parse(source.as_bytes());
        let mut tell = |at: u32, says: String| {
            let line = source.as_bytes()[..at as usize].iter().filter(|byte| **byte == b'\n').count();
            let (spot, below) = &from[line.min(from.len() - 1)];
            // An escaped "\n" in JSON is no new line of the file.
            let words = if *below > 0 { format!("In line {} of this text: {says}", below + 1) } else { says };
            reader.wrong(spot, words);
        };
        for error in &parsed.errors {
            tell(error.span.start, format!("{}.", error.message));
        }
        if parsed.errors.is_empty() {
            for (at, says) in mistakes(&parsed.ast) {
                tell(at, says);
            }
        }
        let names = names_of(&parsed.ast);
        let mut pure = Vec::new();
        for (name, value) in changes.map(|spot| reader.entries(&spot)).unwrap_or_default() {
            if parsed.errors.is_empty() && !names.iter().any(|one| one == name) {
                reader.wrong(&value, format!("The module gives no \"{}\", as you describe it.", shown(name)));
            }
            let all = [("nothing", true), ("itself", false), ("anything", false)];
            if reader.choice(&value, &all) == Some(true) {
                pure.push(name.to_owned());
            }
        }
        (reader.problems.len() == before).then(|| Self {
            module: module.into(),
            source: source.into(),
            pure,
            gives: names,
        })
    }

    pub fn is_same(&self, other: &Self) -> bool {
        (&self.module, &self.source, &self.pure) == (&other.module, &other.source, &other.pure)
    }

    /// What people call it.
    pub fn name(&self) -> &str {
        self.module.rsplit('.').next().unwrap_or_default()
    }

    /// Reads the types, for [`Self::book`].
    pub fn parsed(&self) -> Parsed {
        parse(self.source.as_bytes())
    }

    pub fn book<'a>(&'a self, parsed: &'a Parsed) -> Book<'a> {
        Book::new(self.name(), &parsed.ast, GIVES, self.pure.iter().map(String::as_str).collect())
    }

    /// The names that the description promises and the module surely doesn't have.
    pub fn missing_in<'a>(&'a self, module: &'a Table) -> impl Iterator<Item = &'a str> {
        let has = |name: &&str| module.is_open || module.fields.iter().any(|field| field.name == **name);
        self.gives.iter().map(String::as_str).filter(move |name| !has(name))
    }
}

fn aliases(ast: &Ast) -> impl Iterator<Item = (&Alias, u32)> {
    ast.main.body.stats.iter().filter_map(|stat| match &stat.kind {
        StatKind::Type(alias) => Some((&**alias, stat.span.start)),
        _ => None,
    })
}

fn names_of(ast: &Ast) -> Vec<String> {
    let gives = aliases(ast).find(|(alias, _)| &*alias.name == GIVES).and_then(|(alias, _)| alias.value.as_ref());
    let Some(TypeNote { kind: TypeKind::Table(fields), .. }) = gives else { return Vec::new() };
    let name = |key: &TypeKey| if let TypeKey::Name(name) = key { Some(name.to_string()) } else { None };
    fields.iter().filter_map(|field| name(&field.key)).collect()
}

/// What is wrong with types that can be read, and where.
fn mistakes(ast: &Ast) -> Vec<(u32, String)> {
    let mut found = Vec::new();
    let mut known: HashMap<&str, &Alias> = HashMap::new();
    for stat in &ast.main.body.stats {
        let at = stat.span.start;
        match &stat.kind {
            StatKind::Type(alias) if alias.value.is_none() => {
                found.push((at, format!("\"{}\" is a function that makes a type, and nothing runs here.", alias.name)));
            }
            StatKind::Type(alias) => {
                if &*alias.name == GIVES && !std::ptr::eq(stat, ast.main.body.stats.last().unwrap_or(stat)) {
                    found.push((at, format!("No type can have the name \"{GIVES}\".")));
                } else if known.insert(&alias.name, alias).is_some() {
                    found.push((at, format!("The type \"{}\" is there twice.", alias.name)));
                }
            }
            _ => found.push((at, "Only types can stand here, and no code.".into())),
        }
    }
    for (alias, at) in aliases(ast) {
        let Some(value) = &alias.value else { continue };
        let mut own: HashSet<&str> = alias.generics.iter().map(|one| &*one.name).collect();
        value.each(&mut |note| {
            if let TypeKind::Function { generics, .. } = &note.kind {
                own.extend(generics.iter().map(|one| &*one.name));
            }
        });
        value.each(&mut |note| match &note.kind {
            TypeKind::Typeof(_) => {
                found.push((note.span.start, "\"typeof\" needs code, and there is none here.".into()));
            }
            TypeKind::Name { module: Some(module), name, .. } => {
                if &**module != "Enum" || !api().enums.contains_key(&**name) {
                    let says =
                        format!("Nobody knows the type \"{module}.{name}\" here. \"any\" stands for all of them.");
                    found.push((note.span.start, says));
                }
            }
            TypeKind::Name { module: None, name, .. } => {
                const BUILT_IN: [&str; 9] =
                    ["nil", "boolean", "number", "string", "any", "unknown", "never", "thread", "buffer"];
                let is_known = BUILT_IN.contains(&&**name)
                    || &**name == "vector"
                    || own.contains(&**name)
                    || known.contains_key(&**name)
                    || api().types.contains_key(&**name);
                if !is_known {
                    let names =
                        BUILT_IN.iter().copied().chain(known.keys().copied()).chain(api().types.keys().copied());
                    let hint = closest(name, names);
                    let hint = hint.map_or(String::new(), |hint| format!(" Did you mean \"{hint}\"?"));
                    found.push((note.span.start, format!("There is no type \"{name}\".{hint}")));
                }
            }
            _ => {}
        });
        if goes_round(alias, &known) {
            found.push((at, format!("The type \"{}\" is only another name for itself.", alias.name)));
        }
    }
    found.sort();
    found.dedup();
    found
}

/// `type A = B?` and `type B = A`. In a table or a function a type can be there again: `type Node = { next: Node? }`.
fn goes_round(alias: &Alias, known: &HashMap<&str, &Alias>) -> bool {
    let (mut seen, mut left) = (HashSet::new(), Vec::new());
    left.extend(&alias.value);
    while let Some(note) = left.pop() {
        match &note.kind {
            TypeKind::Name { module: None, name, .. } if *name == alias.name => return true,
            TypeKind::Name { module: None, name, .. } if seen.insert(&**name) => {
                left.extend(known.get(&**name).and_then(|alias| alias.value.as_ref()));
            }
            TypeKind::Optional(inner) => left.push(inner),
            TypeKind::Union(all) | TypeKind::Both(all) => left.extend(all),
            _ => {}
        }
    }
    false
}

/// A first description of a module, from the types that are written in it. A person has to look at it: where nobody wrote
/// a type, it says "any". Nothing if the module can't be read, or gives something else than a table.
pub fn draft(place: &str, source: &str) -> Option<Json> {
    let parsed = parse(source.as_bytes());
    if !parsed.errors.is_empty() {
        return None;
    }
    let ast = &parsed.ast;
    let StatKind::Return(values) = &ast.main.body.stats.last()?.kind else { return None };
    let [value] = &values[..] else { return None };
    let mut fields: Vec<(String, String)> = Vec::new();
    let mut add = |name: &str, ty: String| {
        fields.retain(|(known, _)| known != name);
        fields.push((name.to_owned(), ty));
    };
    let mut table = |items: &[TableItem]| {
        for item in items {
            if let TableItem::Named(name, _, value) = item {
                let func = if let ExprKind::Function(func) = &value.kind { Some(func) } else { None };
                add(name, func.map_or_else(|| kind_of(&value.kind), |func| signature(ast, func)));
            }
        }
    };
    match &value.ungrouped().kind {
        ExprKind::Table(items) => table(items),
        ExprKind::Local(id) => {
            let is_it = |kind: &ExprKind| matches!(kind, ExprKind::Local(one) if one == id);
            for stat in &ast.main.body.stats {
                let StatKind::Local { vars, values } = &stat.kind else { continue };
                let value = vars.iter().position(|var| var == id).and_then(|at| values.get(at));
                if let Some(ExprKind::Table(items)) = value.map(|value| &value.kind) {
                    table(items);
                }
            }
            for stat in &ast.main.body.stats {
                match &stat.kind {
                    StatKind::Function { target, func } => {
                        if let ExprKind::Field(object, name, _) = &target.kind {
                            if is_it(&object.kind) {
                                add(name, signature(ast, func));
                            }
                        }
                    }
                    StatKind::Assign { targets, values } => {
                        for (target, value) in targets.iter().zip(values) {
                            let ExprKind::Field(object, name, _) = &target.kind else { continue };
                            // "Module.__index = Module" is for the objects.
                            if is_it(&object.kind) && !name.starts_with("__") {
                                let func = if let ExprKind::Function(func) = &value.kind { Some(func) } else { None };
                                add(name, func.map_or_else(|| kind_of(&value.kind), |func| signature(ast, func)));
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        _ => return None,
    }
    let known: HashSet<&str> = aliases(ast).map(|(alias, _)| &*alias.name).collect();
    let types = aliases(ast).filter_map(|(alias, _)| {
        let value = alias.value.as_ref()?;
        let own: Vec<_> = alias.generics.iter().map(ToString::to_string).collect();
        let generics = if own.is_empty() { String::new() } else { format!("<{}>", own.join(", ")) };
        Some(Json::Text(format!("type {}{generics} = {}", alias.name, plain(value, &known, &own)).replace('\n', " ")))
    });
    let types: Vec<Json> = types.collect();
    let gives: Vec<_> = fields.iter().map(|(name, ty)| format!("{name}: {ty}")).collect();
    let gives = format!("{{ {} }}", gives.join(", "));
    let mut entries = vec![("module".to_owned(), place.into())];
    if !types.is_empty() {
        entries.push(("types".to_owned(), Json::List(types)));
    }
    entries.push(("gives".to_owned(), gives.as_str().into()));
    Some(Json::Map(entries))
}

fn kind_of(kind: &ExprKind) -> String {
    match kind {
        ExprKind::Str(_) => "string",
        ExprKind::Number(_) => "number",
        ExprKind::Bool(_) => "boolean",
        _ => "any",
    }
    .into()
}

fn signature(ast: &Ast, func: &Function) -> String {
    let known: HashSet<&str> = aliases(ast).map(|(alias, _)| &*alias.name).collect();
    let own: Vec<_> = func.generics.iter().map(ToString::to_string).collect();
    let generics = if own.is_empty() { String::new() } else { format!("<{}>", own.join(", ")) };
    let note = |note: Option<&TypeNote>| note.map_or_else(|| "any".into(), |note| plain(note, &known, &own));
    let mut params: Vec<String> = func.params.iter().map(|id| note(ast.locals[*id].note.as_deref())).collect();
    if func.is_vararg {
        params.push(format!("...{}", note(func.rest.as_deref())));
    }
    let returns = func.returns.as_deref().map_or_else(|| "...any".into(), |one| plain(one, &known, &own));
    format!("{generics}({}) -> {returns}", params.join(", "))
}

/// The type as it is written, or "any" if it needs something that a description can't have.
fn plain(note: &TypeNote, known: &HashSet<&str>, own: &[String]) -> String {
    let mut inner: Vec<String> = own.iter().map(|one| one.trim_end_matches("...").to_owned()).collect();
    note.each(&mut |note| {
        if let TypeKind::Function { generics, .. } = &note.kind {
            inner.extend(generics.iter().map(|one| one.name.to_string()));
        }
    });
    let mut is_plain = true;
    note.each(&mut |note| {
        is_plain &= match &note.kind {
            TypeKind::Typeof(_) => false,
            TypeKind::Name { module: Some(module), .. } => &**module == "Enum",
            TypeKind::Name { module: None, name, .. } => {
                known.contains(&**name)
                    || inner.iter().any(|one| **one == **name)
                    || api().types.contains_key(&**name)
                    || ["nil", "boolean", "number", "string", "any", "unknown", "never", "thread", "buffer", "vector"]
                        .contains(&&**name)
            }
            _ => true,
        };
    });
    if is_plain {
        note.to_string()
    } else {
        "any".into()
    }
}

/// A file with nothing but this description, for somebody who wants to begin with it.
pub fn file(description: Json) -> Json {
    let game = map([("libraries", Json::List(vec![description]))]);
    map([("chatRuleChecker", super::settings::FORMAT.into()), ("game", game)])
}
