//! Whether a script has a name in it that a program could use as a text. `service[phase]` can only get to "start" if
//! somebody has that name: as a text, as parts that are put together, or as a key of another table.

use std::collections::HashSet;

use crate::lexer::{lex, Tok};

/// Fewer letters than this say nothing: `count .. "s"` isn't about every name with an "s" at the end.
const FEWEST: usize = 2;

fn is_word(letter: u8) -> bool {
    letter == b'_' || letter.is_ascii_alphanumeric()
}

/// Whether the name is in this text, in small or capital letters.
fn is_in(text: &[u8], name: &str) -> bool {
    let name = name.as_bytes();
    let is_there = |at: usize| {
        let (before, after) = (at.checked_sub(1).map(|at| text[at]), text.get(at + name.len()));
        !before.is_some_and(is_word) && !after.is_some_and(|letter| is_word(*letter))
    };
    text.windows(name.len()).enumerate().any(|(at, part)| part.eq_ignore_ascii_case(name) && is_there(at))
}

/// Whether the name begins or ends with this, and something else comes in between.
fn is_part(text: &[u8], name: &str) -> bool {
    let (name, long) = (name.as_bytes(), text.len());
    let same = |part: &[u8]| part.eq_ignore_ascii_case(text);
    (FEWEST..name.len()).contains(&long) && (same(&name[..long]) || same(&name[name.len() - long..]))
}

/// All that a script has as a text, in small letters.
#[derive(Default)]
pub struct Texts {
    pub words: HashSet<String>,
    /// What can be put together with something else.
    pub parts: HashSet<String>,
}

impl Texts {
    pub fn new(source: &str) -> Self {
        let mut all = Self::default();
        for token in lex(source.as_bytes()).tokens {
            let (Tok::Str(text)
            | Tok::InterpSimple(text)
            | Tok::InterpBegin(text)
            | Tok::InterpMid(text)
            | Tok::InterpEnd(text)) = &token.tok
            else {
                continue;
            };
            let text = String::from_utf8_lossy(text).to_ascii_lowercase();
            let words = text.split(|letter: char| !(letter == '_' || letter.is_ascii_alphanumeric()));
            all.words.extend(words.filter(|word| !word.is_empty()).map(str::to_owned));
            // Longer than every name that somebody puts together.
            if text.len() < 60 {
                all.parts.insert(text);
            }
        }
        all
    }

    /// Whether this name, in small letters, can come out of it.
    pub fn can_be(&self, name: &str) -> bool {
        let is_part = |part: &String| {
            is_part(part.as_bytes(), name) || part.split('%').any(|part| is_format(part.as_bytes(), name))
        };
        self.words.contains(name) || self.parts.iter().any(is_part)
    }
}

/// `known` are the places where the name is known to be the one that is asked about. Remarks don't count.
pub fn is_written(source: &str, name: &str, known: &HashSet<u32>) -> bool {
    let tokens = lex(source.as_bytes()).tokens;
    let sym = |at: Option<usize>| match at.and_then(|at| tokens.get(at)).map(|token| &token.tok) {
        Some(Tok::Sym(sign)) => *sign,
        _ => "",
    };
    // "function Shop.Items.buy(": from the last name back to the first word.
    let is_function = |at: usize| {
        let back = (0..at).rev().find(|at| !matches!(&tokens[*at].tok, Tok::Name(_) | Tok::Sym("." | ":")));
        sym(back) == "function"
    };
    tokens.iter().enumerate().any(|(at, token)| {
        let (before, after) = (sym(at.checked_sub(1)), sym(Some(at + 1)));
        match &token.tok {
            Tok::Name(word) if **word == *name && !known.contains(&token.span.start) => match before {
                "." | ":" => after == "=" || is_function(at),
                "{" | "," | ";" => after == "=",
                _ => false,
            },
            Tok::Str(text) | Tok::InterpSimple(text) => {
                // A quote comes before the name if the place is a known one: Shop["buy"].
                let is_known = known.contains(&(token.span.start + 1));
                let is_joined = before == ".." || after == "..";
                !is_known
                    && (is_in(text, name)
                        || is_joined && is_part(text, name)
                        || text.contains(&b'%')
                            && text.split(|letter| *letter == b'%').any(|part| is_format(part, name)))
            }
            Tok::InterpBegin(text) | Tok::InterpMid(text) | Tok::InterpEnd(text) => {
                is_in(text, name) || is_part(text, name)
            }
            _ => false,
        }
    })
}

/// A part of "start%s": what is behind the sign can begin with a letter that belongs to it.
fn is_format(part: &[u8], name: &str) -> bool {
    is_part(part, name) || part.split_first().is_some_and(|(_, rest)| is_part(rest, name))
}

/// Whether a script has no code, or only the line that Studio puts into every new one.
pub fn is_empty(source: &str) -> bool {
    let code: Vec<Tok> = lex(source.as_bytes()).tokens.into_iter().map(|token| token.tok).collect();
    match &code[..] {
        [] | [Tok::Eof] => true,
        [Tok::Name(print), Tok::Sym("("), Tok::Str(text), Tok::Sym(")"), Tok::Eof] => {
            &**print == "print" && **text == *b"Hello world!"
        }
        _ => false,
    }
}
