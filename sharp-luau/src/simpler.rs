//! Simpler ways to write something, and the new text for those that do the same as before.
//!
//! None of this is a mistake. There is a short list of kinds ([`Kind`]), and each one has its own conditions: in what
//! order things happen, what they do besides giving a value, errors, the number of results, and values such as nil, "not a
//! number" and minus zero. If a condition doesn't hold, there is no suggestion, or one without a new text and the reason.
//!
//! [`holds`] then compares the two scripts, and [`tried`] runs small pieces of both in the closed room. "The same" always
//! means "as far as we can check". The lines of errors can move, and nothing here is about code that asks for its own line.

mod alike;
mod same;
mod tried;

use std::cell::OnceCell;

pub use alike::{exprs, functions, same_blocks, Alike, Judge, Slot};
use alike::{same, slots, ASKED, ONE};
pub use same::holds;
pub use tried::{tried, Tried};

use crate::ast::*;
use crate::budget::Steps;
use crate::diag::{LineMap, Span};
use crate::effects::{Doing, FAILS};
use crate::game::Edit;
use crate::lexer::{lex, Tok, Token};
use crate::parser::Parsed;
use crate::possible::{FALSE, TEXT, TRUE};
use crate::room::Functions;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    /// `x == true`, where x is always true or false.
    Truth,
    /// `not (a == b)`. The same with "<" isn't on the list, because of "not a number".
    NotEqual,
    /// `not not x`, where only yes or no counts.
    NotNot,
    /// `tostring(tostring(x))`
    Again,
    /// `x or x`, and `if a then x else x`.
    SameSides,
    /// The same for whole branches.
    SameBranches,
    /// An `if` that is all there is in another one.
    Nested,
    /// `if a == b then return true end return false`
    Answer,
}

impl Kind {
    pub const ALL: [Self; 8] = [
        Self::Truth,
        Self::NotEqual,
        Self::NotNot,
        Self::Again,
        Self::SameSides,
        Self::SameBranches,
        Self::Nested,
        Self::Answer,
    ];

    pub fn is_statement(self) -> bool {
        matches!(self, Self::SameBranches | Self::Nested | Self::Answer)
    }

    /// The switch for each kind. One that ever changes what a script does is turned off here.
    fn is_on(self) -> bool {
        true
    }
}

#[derive(Clone, Debug)]
pub struct Simpler {
    pub kind: Kind,
    /// The expression, or the first statement.
    pub span: Span,
    pub message: String,
    /// The changes, or why there are none, as the end of a sentence.
    pub rewrite: Result<Vec<Edit>, String>,
}

/// Where the comments are.
pub(crate) fn comments(source: &str, tokens: &[Token]) -> Vec<Span> {
    let bytes = source.as_bytes();
    let (mut found, mut from) = (Vec::new(), 0);
    for token in tokens {
        let to = token.span.start as usize;
        while let Some(at) = source.get(from..to).and_then(|gap| gap.find("--")).map(|at| at + from) {
            let level = bytes[at + 2..].strip_prefix(b"[").and_then(|rest| {
                let level = rest.iter().take_while(|byte| **byte == b'=').count();
                (rest.get(level) == Some(&b'[')).then_some(level)
            });
            let end = match level {
                Some(level) => {
                    let close = format!("]{}]", "=".repeat(level));
                    source[at..].find(&close).map_or(source.len(), |end| at + end + close.len())
                }
                None => source[at..].find('\n').map_or(source.len(), |end| at + end),
            };
            found.push(Span { start: at as u32, end: end as u32 });
            from = end;
        }
        from = token.span.end as usize;
    }
    found
}

/// Everything in this script that could be written in a simpler way, from top to bottom.
pub fn find(source: &str, parsed: &Parsed) -> Vec<Simpler> {
    if !parsed.errors.is_empty() {
        return Vec::new();
    }
    let tokens = lex(source.as_bytes()).tokens;
    let mut finder = Finder {
        source,
        parsed,
        comments: comments(source, &tokens),
        tokens,
        lines: LineMap::new(source.as_bytes()),
        steps: Steps::default(),
        doing: OnceCell::new(),
        functions: OnceCell::new(),
        found: Vec::new(),
    };
    finder.block(&parsed.ast.main.body, MAIN);
    let mut found = finder.found;
    found.retain(|one| one.kind.is_on());
    found.sort_by_key(|one| (one.span.start, std::cmp::Reverse(one.span.end)));
    found
}

/// Whether this new text may take the place of the old one. Works everything out again, because the script could be another
/// one by now. Says why not, as the end of a sentence.
pub fn check(before: &str, after: &str, edits: &[Edit]) -> Result<(), String> {
    let parsed = crate::parser::parse(before.as_bytes());
    let found = find(before, &parsed);
    let one = found.iter().find(|one| one.rewrite.as_deref() == Ok(edits));
    let one = one.ok_or("the script changed, and this no longer fits it")?;
    holds(before, after, one)?;
    match tried(&parsed, one) {
        Tried::Differs(_) => Err("with some values it would give something else".into()),
        Tried::Same(_) | Tried::NotTried => Ok(()),
    }
}

/// How tightly the surroundings of an expression hold it.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Hold {
    Free,
    /// Next to `and` or `or`.
    Logic,
    /// Next to any other operator.
    Operator,
    /// In front of ".", ":", "[" or "(".
    Prefix,
}

struct Finder<'t> {
    source: &'t str,
    parsed: &'t Parsed,
    tokens: Vec<Token>,
    comments: Vec<Span>,
    lines: LineMap,
    steps: Steps,
    doing: OnceCell<Doing<'t>>,
    functions: OnceCell<Functions<'t>>,
    found: Vec<Simpler>,
}

/// Why something isn't done. `None`: it isn't even worth a word.
type Rewrite<T> = Result<T, Option<String>>;

/// Two conditions that don't fit into a line of this length stay apart.
const LONGEST: usize = 100;

const HAS_COMMENT: &str = "there is a comment in the part that would go away";

/// For words to people: one line, and not too long.
fn brief(code: &str) -> String {
    let words: Vec<&str> = code.split_whitespace().collect();
    let text = words.join(" ");
    match text.char_indices().nth(60) {
        Some((at, _)) => format!("{}...", &text[..at]),
        None => text,
    }
}

impl<'t> Finder<'t> {
    fn doing(&self) -> &Doing<'t> {
        self.doing.get_or_init(|| Doing::new(self.parsed))
    }

    fn text(&self, span: Span) -> &'t str {
        &self.source[span.start as usize..span.end as usize]
    }

    /// Whether these are the only words from here to there. A type, for example, would be one more.
    fn has_only(&self, from: u32, to: u32, words: &[&str]) -> bool {
        let start = self.tokens.partition_point(|token| token.span.start < from);
        let tokens = self.tokens[start..].iter().take_while(|token| token.span.start < to);
        let mut words = words.iter();
        tokens
            .filter(|token| token.tok != Tok::Sym(";"))
            .all(|token| self.text(token.span) == *words.next().unwrap_or(&""))
            && words.next().is_none()
    }

    fn has_comment(&self, from: u32, to: u32) -> bool {
        self.comments.iter().any(|at| at.start < to && at.end > from)
    }

    /// Something that would go away: only these words, and no comment.
    fn drops(&self, from: u32, to: u32, words: &[&str]) -> Rewrite<()> {
        match () {
            _ if !self.has_only(from, to, words) => Err(None),
            _ if self.has_comment(from, to) => Err(Some(HAS_COMMENT.into())),
            _ => Ok(()),
        }
    }

    fn edit(&self, span: Span, text: &str) -> Vec<Edit> {
        let (start, end) = (span.start as usize, span.end as usize);
        // "return(a)==false" must not become "returnnot (a)".
        let is_word = |byte: Option<&u8>| byte.is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_');
        let (bytes, new) = (self.source.as_bytes(), text.as_bytes());
        let before = if start > 0 && is_word(bytes.get(start - 1)) && is_word(new.first()) { " " } else { "" };
        let after = if is_word(new.last()) && is_word(bytes.get(end)) { " " } else { "" };
        let text = format!("{before}{text}{after}");
        vec![Edit { start, end, text, line: self.lines.line(span.start), old: self.text(span).into() }]
    }

    /// `new` is the text that takes the place of `span`, unless something is against it.
    fn tell(&mut self, kind: Kind, span: Span, new: Rewrite<String>, say: impl FnOnce(&str) -> String) {
        let rewrite = match new {
            Err(None) => return,
            Err(Some(why)) => Err(why),
            Ok(text) => Ok((self.edit(span, &text), text)),
        };
        let mut message = say(rewrite.as_ref().map_or("", |(_, text)| text));
        if let Err(why) = &rewrite {
            message += &format!(". I can't change it for you, because {why}");
        }
        self.found.push(Simpler { kind, span, message, rewrite: rewrite.map(|(edits, _)| edits) });
    }

    /// The text of an expression, with parentheses if this place needs them.
    fn fit(&self, expr: &'t Expr, hold: Hold, slot: Slot) -> String {
        let text = self.text(expr.span);
        let is_loose = match (&expr.kind, hold) {
            (_, Hold::Free) => false,
            _ if self.parsed.ast.casts.contains_key(&expr.span) => true,
            (ExprKind::Binary(op, ..), Hold::Logic) => matches!(op, BinOp::And | BinOp::Or),
            _ if goes_on(expr) => true,
            (_, Hold::Logic) => false,
            (kind, Hold::Operator) => matches!(kind, ExprKind::Binary(..) | ExprKind::Unary(..)),
            (kind, Hold::Prefix) => !matches!(
                kind,
                ExprKind::Local(_)
                    | ExprKind::Global(_)
                    | ExprKind::Field(..)
                    | ExprKind::Index(..)
                    | ExprKind::Call(_)
                    | ExprKind::Group(_)
            ),
        };
        if is_loose || slot.is_open && expr.is_multi() {
            format!("({text})")
        } else {
            text.to_owned()
        }
    }

    /// Whether it is always true or false, and nothing else. Types that people write don't count: they are a promise.
    fn is_yes_or_no(&self, expr: &'t Expr) -> bool {
        let kinds = self.doing().kinds(expr);
        kinds != 0 && kinds & !(TRUE | FALSE) == 0
    }

    /// The name of a function of Luau that gives exactly one value for exactly one, and what it gets here.
    fn single(&self, expr: &'t Expr) -> Option<(&'t str, &'t Expr)> {
        const ALL: [&str; 9] = ["tostring", "tonumber", "type", "typeof", "abs", "ceil", "floor", "round", "sign"];
        let ExprKind::Call(call) = &expr.kind else { return None };
        let (library, name) = match &call.func.kind {
            ExprKind::Global(name) => (&**name, &**name),
            ExprKind::Field(object, name, _) => match &object.kind {
                ExprKind::Global(library) if &**library == "math" => ("math", &**name),
                _ => return None,
            },
            _ => return None,
        };
        let functions = self.functions.get_or_init(|| Functions::new(&self.parsed.ast));
        let is_known = ALL.contains(&name) && (library == "math") == ALL[4..].contains(&name);
        match &call.args[..] {
            [arg] if call.method.is_none() && is_known && functions.is_builtin(library) => Some((name, arg)),
            _ => None,
        }
    }

    // ---------------------------------------------------------------- walking

    fn block(&mut self, block: &'t Block, function: FunctionId) {
        for (at, stat) in block.stats.iter().enumerate() {
            self.steps.tick();
            self.statement(stat, &block.stats[..at], block.stats.get(at + 1), function);
            self.inside(stat, function);
        }
    }

    fn list(&mut self, values: &'t [Expr], function: FunctionId) {
        for (value, slot) in slots(values) {
            self.expr(value, slot, Hold::Free, function);
        }
    }

    fn inside(&mut self, stat: &'t Stat, function: FunctionId) {
        let one = |this: &mut Self, expr| this.expr(expr, ONE, Hold::Free, function);
        let asked = |this: &mut Self, expr| this.expr(expr, ASKED, Hold::Free, function);
        match &stat.kind {
            StatKind::Local { values, .. } | StatKind::Return(values) => self.list(values, function),
            StatKind::LocalFunction { func, .. } => self.block(&func.body, func.id),
            StatKind::Function { target, func } => {
                one(self, target);
                self.block(&func.body, func.id);
            }
            StatKind::Assign { targets, values } => {
                targets.iter().for_each(|target| one(self, target));
                self.list(values, function);
            }
            StatKind::Compound { target, value, .. } => {
                one(self, target);
                one(self, value);
            }
            StatKind::Call(call) => one(self, call),
            StatKind::Do(body) => self.block(body, function),
            StatKind::While { cond, body } | StatKind::Repeat { cond, body } => {
                asked(self, cond);
                self.block(body, function);
            }
            StatKind::If { arms, otherwise } => {
                for (cond, body) in arms {
                    asked(self, cond);
                    self.block(body, function);
                }
                otherwise.iter().for_each(|body| self.block(body, function));
            }
            StatKind::NumericFor { from, to, step, body, .. } => {
                [Some(from), Some(to), step.as_ref()].into_iter().flatten().for_each(|value| one(self, value));
                self.block(body, function);
            }
            StatKind::GenericFor { values, body, .. } => {
                self.list(values, function);
                self.block(body, function);
            }
            StatKind::Break | StatKind::Continue | StatKind::Type(_) | StatKind::Error => {}
        }
    }

    fn expr(&mut self, expr: &'t Expr, slot: Slot, hold: Hold, function: FunctionId) {
        self.steps.tick();
        self.expression(expr, slot, hold, function);
        let part = |this: &mut Self, expr, hold| this.expr(expr, ONE, hold, function);
        match &expr.kind {
            ExprKind::Field(object, ..) => part(self, object, Hold::Prefix),
            ExprKind::Index(object, key) => {
                part(self, object, Hold::Prefix);
                part(self, key, Hold::Free);
            }
            ExprKind::Call(call) => {
                part(self, &call.func, Hold::Prefix);
                self.list(&call.args, function);
            }
            ExprKind::Function(func) => self.block(&func.body, func.id),
            ExprKind::Table(items) => {
                for (at, item) in items.iter().enumerate() {
                    match item {
                        TableItem::Positional(value) => {
                            let slot = Slot { is_open: at + 1 == items.len(), is_asked: false };
                            self.expr(value, slot, Hold::Free, function);
                        }
                        TableItem::Named(_, _, value) => part(self, value, Hold::Free),
                        TableItem::Keyed(key, value) => {
                            part(self, key, Hold::Free);
                            part(self, value, Hold::Free);
                        }
                    }
                }
            }
            ExprKind::Unary(UnOp::Not, inner) => self.expr(inner, ASKED, Hold::Operator, function),
            ExprKind::Unary(_, inner) => part(self, inner, Hold::Operator),
            ExprKind::Binary(BinOp::And | BinOp::Or, a, b) => {
                let slot = Slot { is_open: false, ..slot };
                self.expr(a, slot, Hold::Logic, function);
                self.expr(b, slot, Hold::Logic, function);
            }
            ExprKind::Binary(_, a, b) => {
                part(self, a, Hold::Operator);
                part(self, b, Hold::Operator);
            }
            ExprKind::IfElse(parts) => {
                let slot = Slot { is_open: false, ..slot };
                self.expr(&parts[0], ASKED, Hold::Free, function);
                self.expr(&parts[1], slot, Hold::Free, function);
                // Whatever comes behind it belongs to it.
                self.expr(&parts[2], slot, hold.behind_else(), function);
            }
            // The variable gets the value itself.
            ExprKind::Let(_, value) => part(self, value, Hold::Free),
            ExprKind::Interp(_, values) => values.iter().for_each(|value| part(self, value, Hold::Free)),
            ExprKind::Group(inner) => self.expr(inner, Slot { is_open: false, ..slot }, Hold::Free, function),
            ExprKind::Nil
            | ExprKind::Bool(_)
            | ExprKind::Number(_)
            | ExprKind::Str(_)
            | ExprKind::Vararg
            | ExprKind::Local(_)
            | ExprKind::Global(_)
            | ExprKind::Error => {}
        }
    }

    // ------------------------------------------------------------- expressions

    fn expression(&mut self, expr: &'t Expr, slot: Slot, hold: Hold, function: FunctionId) {
        let old = brief(self.text(expr.span));
        match &expr.kind {
            ExprKind::Binary(op @ (BinOp::Eq | BinOp::Ne), a, b) => {
                let (value, with) = match (&a.kind, &b.kind) {
                    (_, ExprKind::Bool(with)) => (&**a, *with),
                    (ExprKind::Bool(with), _) => (&**b, *with),
                    _ => return,
                };
                if matches!(value.kind, ExprKind::Bool(_)) || !self.is_yes_or_no(value) {
                    return;
                }
                let is_same = (*op == BinOp::Eq) == with;
                let new = self.drops(a.span.end, b.span.start, &[if *op == BinOp::Eq { "==" } else { "~=" }]);
                let new = new.map(|()| {
                    if is_same {
                        // It was next to "==", so whatever surrounds it can't tear it apart.
                        self.fit(value, Hold::Free, slot)
                    } else {
                        format!("not {}", self.fit(value, Hold::Operator, ONE))
                    }
                });
                let is_always = brief(self.text(value.span));
                self.tell(Kind::Truth, expr.span, new, |new| match new {
                    "" => format!("'{is_always}' is always true or false, so comparing it with '{with}' isn't needed"),
                    _ => format!(
                        "'{old}' is the same as '{}', because '{is_always}' is always true or false",
                        brief(new)
                    ),
                });
            }
            ExprKind::Unary(UnOp::Not, outer) => {
                let inner = outer.ungrouped();
                match &inner.kind {
                    ExprKind::Binary(BinOp::Eq | BinOp::Ne, a, b) => {
                        // "not (yes == true)" has a better way, and gets it in the next step.
                        // And "not (x == x)" asks for "not a number", or is a trick.
                        if [a, b].iter().any(|side| matches!(side.kind, ExprKind::Bool(_))) || same(a, b) {
                            return;
                        }
                        let new = self.turned(expr.span, outer, a, b, inner);
                        let new = new.map(|text| if hold >= Hold::Operator { format!("({text})") } else { text });
                        self.tell(Kind::NotEqual, expr.span, new, |new| match new {
                            "" => format!("'{old}' can be one comparison without 'not'"),
                            _ => format!("'{old}' is the same as '{}'", brief(new)),
                        });
                    }
                    ExprKind::Unary(UnOp::Not, value) if slot.is_asked || self.is_yes_or_no(value) => {
                        let (from, to) = (expr.span.start, value.span.start);
                        let words = ["not", "not"];
                        // "not (not x)" has parentheses to lose as well: too rare to care.
                        let new = self.drops(from, to, &words).map(|()| self.fit(value, hold, slot));
                        self.tell(Kind::NotNot, expr.span, new, |new| match new {
                            "" => format!("'{old}' has two 'not' that cancel each other out"),
                            _ => format!("'{old}' is the same as '{}' here", brief(new)),
                        });
                    }
                    _ => {}
                }
            }
            ExprKind::Call(_) => {
                let Some((name, arg)) = self.single(expr) else { return };
                let is_again = match name {
                    "tostring" => {
                        let kinds = self.doing().kinds(arg);
                        kinds != 0 && kinds & !TEXT == 0
                    }
                    "type" | "typeof" => false,
                    _ => self.single(arg).is_some_and(|(inner, _)| inner == name),
                };
                if !is_again {
                    return;
                }
                let ExprKind::Call(call) = &expr.kind else { return };
                let is_plain = self.has_only(call.func.span.end, arg.span.start, &["("])
                    && self.has_only(arg.span.end, expr.span.end, &[")"]);
                let new = match self.has_comment(expr.span.start, arg.span.start)
                    || self.has_comment(arg.span.end, expr.span.end)
                {
                    _ if !is_plain => Err(None),
                    true => Err(Some(HAS_COMMENT.into())),
                    // Luau's own functions give one value here, and need no parentheses for that.
                    false if self.single(arg).is_some() => Ok(self.fit(arg, hold, Slot { is_open: false, ..slot })),
                    false => Ok(self.fit(arg, hold, slot)),
                };
                self.tell(Kind::Again, expr.span, new, |_| match name {
                    "tostring" => format!(
                        "'{}' is already a text, so 'tostring' changes nothing",
                        brief(self_text(self.source, arg.span))
                    ),
                    _ => format!("The second '{name}' changes nothing"),
                });
            }
            ExprKind::Binary(op @ (BinOp::And | BinOp::Or), a, b) if same(a, b) => {
                if self.silent(a, function).is_err() {
                    return; // It may be another value the second time.
                }
                let word = if *op == BinOp::And { "and" } else { "or" };
                let new = self.drops(a.span.end, b.span.end, &{
                    let mut words = vec![word];
                    let start = self.tokens.partition_point(|token| token.span.start < b.span.start);
                    let rest = self.tokens[start..].iter().take_while(|token| token.span.start < b.span.end);
                    words.extend(rest.map(|token| self_text(self.source, token.span)));
                    words
                });
                let new = new.map(|()| self.fit(a, hold, slot));
                self.tell(Kind::SameSides, expr.span, new, |_| format!("Both sides of '{word}' are the same here: '{old}'. If one of them should be something else, that is a mistake"));
            }
            ExprKind::IfElse(parts) if same(&parts[1], &parts[2]) => {
                let new = self.silent(&parts[0], function).map_err(Some).and_then(|()| {
                    let [_, yes, no] = &**parts;
                    let is_lost = self.has_comment(expr.span.start, yes.span.start)
                        || self.has_comment(yes.span.end, no.span.end);
                    if is_lost {
                        Err(Some(HAS_COMMENT.into()))
                    } else {
                        Ok(self.fit(yes, hold, slot))
                    }
                });
                self.tell(Kind::SameSides, expr.span, new, |_| "This gives the same after 'then' and after 'else'. If one of them should be something else, that is a mistake".into());
            }
            _ => {}
        }
    }

    /// `a ~= b` for `a == b`. `whole` goes away except for that.
    fn turned(&self, whole: Span, outer: &Expr, a: &Expr, b: &Expr, inner: &Expr) -> Rewrite<String> {
        let ExprKind::Binary(op, ..) = &inner.kind else { return Err(None) };
        let (old, new) = if *op == BinOp::Eq { ("==", "~=") } else { ("~=", "==") };
        // As many parentheses as there are.
        let (mut around, mut depth) = (outer, 0);
        while let ExprKind::Group(next) = &around.kind {
            (around, depth) = (next, depth + 1);
        }
        let words = if whole == outer.span { vec![] } else { vec!["not"] };
        let words: Vec<&str> = words.into_iter().chain(std::iter::repeat_n("(", depth)).collect();
        self.drops(whole.start, a.span.start, &words)?;
        self.drops(b.span.end, whole.end, &vec![")"; depth])?;
        self.drops(a.span.end, b.span.start, &[old])?;
        let between = self.text(Span { start: a.span.end, end: b.span.start }).replacen(old, new, 1);
        Ok(format!("{}{between}{}", self.text(a.span), self.text(b.span)))
    }

    /// Whether nobody would notice if this was left out. If not, why, as the end of a sentence.
    fn silent(&self, expr: &'t Expr, function: FunctionId) -> Result<(), String> {
        let mut calls = None;
        expr.walk(&mut |part| {
            // It may also never end, which is no effect.
            if let ExprKind::Call(call) = &part.kind {
                let is_library = match &call.func.kind {
                    ExprKind::Global(_) => true,
                    ExprKind::Field(object, ..) => matches!(object.kind, ExprKind::Global(_)),
                    _ => false,
                };
                if !is_library || call.method.is_some() || self.doing().expr(part, function) & !FAILS != 0 {
                    calls.get_or_insert(part.span);
                }
            }
        });
        if let Some(span) = calls {
            return Err(format!(
                "the condition calls something, '{}', that can do more than answer",
                brief(self.text(span))
            ));
        }
        match self.doing().expr(expr, function) {
            0 => Ok(()),
            some if some & FAILS != 0 => {
                Err("the condition can stop with an error, and without it that would no longer happen".into())
            }
            _ => Err("the condition can run a function of a metatable".into()),
        }
    }

    // -------------------------------------------------------------- statements

    fn statement(&mut self, stat: &'t Stat, before: &'t [Stat], next: Option<&'t Stat>, function: FunctionId) {
        match &stat.kind {
            StatKind::If { arms, otherwise } => {
                if let [(cond, body)] = &arms[..] {
                    // The last one of a row of "if ... then return false end" would only be harder to read.
                    let is_row = before.last().is_some_and(|stat| match &stat.kind {
                        StatKind::If { arms, otherwise: None } => only_answer(&arms[0].1).is_some(),
                        _ => false,
                    });
                    if !is_row && self.answer(stat, cond, body, otherwise.as_ref(), next) {
                        return;
                    }
                    if otherwise.is_none() {
                        return self.nested(stat, cond, body);
                    }
                }
                if let Some(last) = otherwise {
                    self.same_branches(stat, arms, last, function);
                }
            }
            _ => {}
        }
    }

    /// The same for changes that go on after the first statement.
    fn tell_stats(
        &mut self,
        kind: Kind,
        first: Span,
        all: Span,
        new: Rewrite<String>,
        say: impl FnOnce(&str) -> String,
    ) {
        let count = self.found.len();
        self.tell(kind, all, new, say);
        self.found[count..].iter_mut().for_each(|one| one.span = first);
    }

    fn answer(
        &mut self,
        stat: &'t Stat,
        cond: &'t Expr,
        yes: &'t Block,
        no: Option<&'t Block>,
        next: Option<&'t Stat>,
    ) -> bool {
        let other = match no {
            Some(block) => only_answer(block),
            None => next.and_then(gives_answer),
        };
        let (Some((first, _)), Some((second, end))) = (only_answer(yes), other) else { return false };
        if first == second || !self.is_yes_or_no(cond) || matches!(cond.kind, ExprKind::Let(..) | ExprKind::Bool(_)) {
            return false;
        }
        // "return not (a < b)" isn't simpler than what is there. Only what can be said without a new "not" is.
        let turned = match &cond.ungrouped().kind {
            _ if first => Ok(self.fit(cond, Hold::Free, Slot { is_open: true, is_asked: false })),
            ExprKind::Binary(BinOp::Eq | BinOp::Ne, a, b) => self.turned(cond.span, cond, a, b, cond.ungrouped()),
            ExprKind::Unary(UnOp::Not, inner)
                if self.is_yes_or_no(inner)
                    && (self.has_comment(cond.span.start, inner.span.start)
                        || self.has_comment(inner.span.end, cond.span.end)) =>
            {
                Err(Some(HAS_COMMENT.into()))
            }
            ExprKind::Unary(UnOp::Not, inner) if self.is_yes_or_no(inner) => {
                Ok(self.fit(inner, Hold::Free, Slot { is_open: true, is_asked: false }))
            }
            ExprKind::Local(_) => Ok(format!("not {}", self.text(cond.span))),
            _ => Err(None),
        };
        let (word, last) = (if first { "true" } else { "false" }, if first { "false" } else { "true" });
        let end = if no.is_some() { stat.span.end } else { end };
        let words: &[&str] = match no {
            Some(_) => &["then", "return", word, "else", "return", last, "end"],
            None => &["then", "return", word, "end", "return", last],
        };
        let new = self
            .drops(stat.span.start, cond.span.start, &["if"])
            .and_then(|()| self.drops(cond.span.end, end, words))
            .and(turned)
            .map(|text| format!("return {text}"));
        let whole = Span { start: stat.span.start, end };
        self.tell_stats(Kind::Answer, stat.span, whole, new, |new| match new {
            "" => "The condition is always true or false, so it can be given back itself".into(),
            _ => format!("This is the same as '{}', because the condition is always true or false", brief(new)),
        });
        true
    }

    fn same_branches(&mut self, stat: &'t Stat, arms: &'t [(Expr, Block)], last: &'t Block, function: FunctionId) {
        let (first, others) = (&arms[0].1, arms[1..].iter().map(|(_, block)| block).chain([last]));
        if first.stats.is_empty() || !others.into_iter().all(|other| same_blocks(first, other)) {
            return;
        }
        let new = arms.iter().try_for_each(|(cond, _)| self.silent(cond, function)).map_err(Some).and_then(|()| {
            let start = first.stats[0].span.start;
            // Comments in the first branch stay where they are.
            let then = self.tokens.partition_point(|token| token.span.start < arms[0].0.span.end);
            let then = self.tokens[then..].iter().find(|token| token.tok == Tok::Sym("then")).ok_or(None)?;
            let is_lost =
                self.has_comment(stat.span.start, then.span.end) || self.has_comment(first.end.start, stat.span.end);
            if is_lost || then.span.end > start {
                return Err(Some(HAS_COMMENT.into()));
            }
            let body = self.text(Span { start: then.span.end, end: first.end.start });
            let kept = body.trim_end();
            // How the last "end" stands there.
            let tail = self.text(Span { start: stat.span.start, end: last.end.start });
            let mut space = &tail[tail.trim_end().len()..];
            if !space.contains('\n') {
                space = &body[kept.len()..];
            }
            Ok(format!("do{kept}{space}end"))
        });
        self.tell(Kind::SameBranches, stat.span, new, |_| {
            "All branches do the same, so the condition doesn't matter. If it should, a change was only made in one of them".into()
        });
    }

    fn nested(&mut self, stat: &'t Stat, first: &'t Expr, outer: &'t Block) {
        let [inside @ Stat { kind: StatKind::If { arms, otherwise: None }, .. }] = &outer.stats[..] else { return };
        let [(second, body)] = &arms[..] else { return };
        if matches!(first.kind, ExprKind::Let(..))
            || matches!(second.kind, ExprKind::Let(..))
            || body.stats.is_empty()
            || self.is_flag(first)
            || self.is_long(stat.span.start, first, second)
        {
            return;
        }
        let new = self.drops(first.span.end, second.span.start, &["then", "if"]).and_then(|()| {
            self.has_only(second.span.end, body.stats[0].span.start, &["then"]).then_some(()).ok_or(None)?;
            Ok(self.joined(stat, first, inside, second, body))
        });
        let line = self.lines.line(stat.span.start);
        self.tell(Kind::Nested, stat.span, new, |_| {
            format!("The 'if' on line {line} has nothing in it but another 'if', so one with 'and' does the same")
        });
    }

    /// Such as `__DEV__`, which other tools look for.
    fn is_flag(&self, expr: &Expr) -> bool {
        let name = match &expr.kind {
            ExprKind::Global(name) => name,
            ExprKind::Local(id) => &self.parsed.ast.locals[*id].name,
            _ => return false,
        };
        name.len() > 1 && !name.bytes().any(|byte| byte.is_ascii_lowercase())
    }

    /// Whether the line with both conditions would be harder to read than two lines.
    fn is_long(&self, at: u32, first: &Expr, second: &Expr) -> bool {
        let before = &self.source[..at as usize];
        let line = &before[before.rfind('\n').map_or(0, |end| end + 1)..];
        let indent: usize = line.chars().map(|sign| if sign == '\t' { 4 } else { 1 }).sum();
        let sides: usize = [first, second].iter().map(|side| self.text(side.span).chars().count()).sum();
        indent + sides + "if  and  then".len() > LONGEST
    }

    fn joined(&self, stat: &Stat, first: &'t Expr, inside: &Stat, second: &'t Expr, body: &Block) -> String {
        let source = self.source;
        let (first_text, second_text) = (self.fit_and(first), self.fit_and(second));
        // The spaces in front of a line, if there is nothing else.
        let indent = |at: u32| {
            let at = at as usize;
            let start = source[..at].rfind('\n').map_or(0, |line| line + 1);
            source[start..at].trim_matches([' ', '\t']).is_empty().then_some(&source[start..at])
        };
        let step = match (indent(stat.span.start), indent(inside.span.start)) {
            (Some(outer), Some(inner)) => {
                inner.strip_prefix(outer).filter(|step| !step.is_empty()).map(|_| (outer, inner))
            }
            _ => None,
        };
        let end = body.end.start as usize;
        let mut kept = source[..end].trim_end().len();
        let rest = &source[body.end.end as usize..stat.span.end as usize];
        let rest = rest.strip_prefix(';').unwrap_or(rest);
        // All on one line.
        let is_line = !source[second.span.end as usize..end].contains('\n') && rest.trim() == "end";
        let rest = if is_line { " end" } else { rest };
        // A comment up to the end of its line must not swallow what comes next.
        let is_open = self.comments.iter().any(|at| at.end as usize >= kept && (at.start as usize) < kept);
        if is_open && !rest.trim_start_matches([' ', '\t', '\r']).starts_with('\n') {
            kept = end;
        }
        let mut lines = String::new();
        let mut at = second.span.end as usize;
        while let Some(line) = source[at..kept].find('\n').map(|line| at + line + 1) {
            lines += &source[at..line];
            at = line;
            let is_inside = |span: Span| (span.start as usize) < line && line < span.end as usize;
            let next = self.tokens.partition_point(|token| token.span.end as usize <= line);
            let is_text = self.tokens.get(next).is_some_and(|token| is_inside(token.span))
                || self.comments.iter().any(|comment| is_inside(*comment));
            if let Some((outer, inner)) = step.filter(|(_, inner)| !is_text && source[line..kept].starts_with(inner)) {
                lines += outer;
                at += inner.len();
            }
        }
        lines += &source[at..kept];
        let start = &source[stat.span.start as usize..first.span.start as usize];
        format!("{start}{first_text} and {second_text}{lines}{rest}")
    }

    /// For one side of `and`.
    fn fit_and(&self, expr: &'t Expr) -> String {
        let is_loose = matches!(expr.kind, ExprKind::Binary(BinOp::Or, ..)) || goes_on(expr);
        if is_loose {
            format!("({})", self.text(expr.span))
        } else {
            self.text(expr.span).to_owned()
        }
    }
}

/// Whether it ends with an `if` in a value. Whatever comes behind that would belong to its last part.
fn goes_on(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::IfElse(_) => true,
        ExprKind::Binary(_, _, last) | ExprKind::Unary(_, last) => goes_on(last),
        _ => false,
    }
}

/// "true" or "false" if that is all that this gives back, and where it ends.
fn gives_answer(stat: &Stat) -> Option<(bool, u32)> {
    match &stat.kind {
        StatKind::Return(values) => match values[..] {
            [Expr { kind: ExprKind::Bool(is), span }] => Some((is, span.end)),
            _ => None,
        },
        _ => None,
    }
}

fn only_answer(block: &Block) -> Option<(bool, u32)> {
    match &block.stats[..] {
        [stat] => gives_answer(stat),
        _ => None,
    }
}

fn self_text(source: &str, span: Span) -> &str {
    &source[span.start as usize..span.end as usize]
}

impl Hold {
    /// Behind "else", an expression goes on as far as it can.
    fn behind_else(self) -> Self {
        if self == Self::Free {
            Self::Free
        } else {
            Self::Logic
        }
    }
}
