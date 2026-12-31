//! Small helpers: a fast hash, a map that keeps its order, and word lists.

use std::hash::Hash;

pub use crate::quick::{Map, Quick, Set};

/// A map that is walked in the order in which keys were added, so that the same
/// game always gives the same answers.
#[derive(Clone, Debug)]
pub struct Ordered<K, V> {
    pub places: Map<K, usize>,
    pub items: Vec<(K, V)>,
}

impl<K, V> Default for Ordered<K, V> {
    fn default() -> Self {
        Self { places: Map::default(), items: Vec::new() }
    }
}

impl<K: PartialEq, V: PartialEq> PartialEq for Ordered<K, V> {
    fn eq(&self, other: &Self) -> bool {
        self.items == other.items
    }
}

impl<K: Hash + Eq + Clone, V> Ordered<K, V> {
    pub fn get<Q: Hash + Eq + ?Sized>(&self, key: &Q) -> Option<&V>
    where
        K: std::borrow::Borrow<Q>,
    {
        self.places.get(key).map(|at| &self.items[*at].1)
    }
    pub fn insert(&mut self, key: K, value: V) {
        if let Some(at) = self.places.get(&key) {
            self.items[*at].1 = value;
        } else {
            self.places.insert(key.clone(), self.items.len());
            self.items.push((key, value));
        }
    }
    pub fn entry(&mut self, key: &K) -> &mut V
    where
        V: Default,
    {
        let at = *self.places.entry(key.clone()).or_insert_with(|| {
            self.items.push((key.clone(), V::default()));
            self.items.len() - 1
        });
        &mut self.items[at].1
    }
}

/// Adds a value to a short list that holds each value once.
pub fn add<T: PartialEq>(list: &mut Vec<T>, value: T) {
    if !list.contains(&value) {
        list.push(value);
    }
}

// Word lists. A name "has" a word if the word is anywhere in it, in any case.

/// Which of the word lists below a name matches, one bit for each.
pub type Words = u16;
pub const TEXT: Words = 1;
pub const LIMIT: Words = 1 << 1;
pub const CHECK: Words = 1 << 2;
pub const MONEY: Words = 1 << 3;
pub const PAID: Words = 1 << 4;
pub const PAYS: Words = 1 << 5;
pub const ADMIN: Words = 1 << 6;
pub const CLOSE: Words = 1 << 7;
pub const OWNER: Words = 1 << 8;
/// Words that only sound like a check. "canBuy(player)" is believed until we can
/// read what it does.
pub const WEAK: Words = 1 << 9;
pub const STRONG_PAID: Words = 1 << 10;
pub const INSPECTS: Words = 1 << 11;

const LISTS: &[(Words, &[&str])] = &[
    (
        TEXT,
        &[
            "text",
            "message",
            "msg",
            "name",
            "note",
            "title",
            "caption",
            "comment",
            "bio",
            "description",
            "plate",
            "slogan",
            "motto",
            "blurb",
            "tagline",
            "headline",
            "greeting",
            "words",
            "speech",
            "shout",
            "feedback",
        ],
    ),
    (LIMIT, &["cooldown", "ratelimit", "rate_limit", "debounce", "throttle", "islimited", "canpost"]),
    (CHECK, &["valid", "check", "verify", "allow", "clamp", "find", "schema", "owns", "owner"]),
    (
        MONEY,
        &[
            "leaderstats",
            "coin",
            "cash",
            "money",
            "gem",
            "gold",
            "diamond",
            "points",
            "score",
            "credits",
            "currency",
            "balance",
            "wins",
            "kills",
        ],
    ),
    // Names that show a function makes sure an action is allowed. These only count inside a condition.
    (
        PAID,
        &[
            "owns",
            "owned",
            "owner",
            "inventory",
            "valid",
            "check",
            "bought",
            "purchas",
            "unlock",
            "price",
            "cost",
            "allow",
            "admin",
            "gamepass",
            "permission",
            "free",
            "starter",
            "claimed",
            "level",
        ],
    ),
    (PAYS, &["spend", "afford", "charge", "deduct"]),
    (
        ADMIN,
        &[
            "admin",
            "authorized",
            "rank",
            "owner",
            "permission",
            "allow",
            "creator",
            "moderator",
            "staff",
            "group",
            "whitelist",
        ],
    ),
    (
        CLOSE,
        &[
            "magnitude",
            "raycast",
            "distance",
            "range",
            "near",
            "close",
            "overlap",
            "getparts",
            "spherecast",
            "blockcast",
            "shapecast",
            "valid",
            "check",
        ],
    ),
    (OWNER, &["owner", "owns", "userid", "plot", "belong", "creator", "placedby", "builder", "team"]),
    (WEAK, &["valid", "check", "allow", "level", "free"]),
    (STRONG_PAID, &["own", "bought", "purchas", "unlock", "gamepass", "inventory"]),
    (INSPECTS, &["check", "valid", "verify", "schema", "shape", "matches"]),
];

/// Does something with the name in small letters. This is asked so often that most names don't get memory of their own.
fn in_small<R>(name: &str, work: impl FnOnce(&str) -> R) -> R {
    let mut room = [0; 48];
    let Some(small) = room.get_mut(..name.len()) else { return work(&name.to_ascii_lowercase()) };
    small.copy_from_slice(name.as_bytes());
    small.make_ascii_lowercase();
    work(std::str::from_utf8(small).expect("the same letters"))
}

pub fn words_of(name: &str) -> Words {
    in_small(name, |lower| {
        let pairs = pairs_of(lower);
        let is_in = |words: &[&str]| words.iter().any(|word| has_word(lower, pairs, word));
        LISTS.iter().filter(|(_, words)| is_in(words)).fold(0, |found, (bit, _)| found | bit)
    })
}

pub fn has(name: &str, list: Words) -> bool {
    has_any(name, LISTS.iter().find(|(bit, _)| *bit == list).expect("a known list").1)
}

pub fn has_any(name: &str, words: &[&str]) -> bool {
    in_small(name, |lower| {
        let pairs = pairs_of(lower);
        words.iter().any(|word| has_word(lower, pairs, word))
    })
}

/// A bit for each two signs that stand side by side in a name. Two pairs can have the same bit.
fn pairs_of(name: &str) -> u64 {
    name.as_bytes().windows(2).fold(0, |all, two| all | pair(two[0], two[1]))
}
fn pair(a: u8, b: u8) -> u64 {
    1 << (a.wrapping_mul(11).wrapping_add(b) & 63)
}

/// "words" is what somebody says, but "swords" and "passwords" are something else.
fn has_word(name: &str, pairs: u64, word: &str) -> bool {
    // Nearly every word can be left out without a search for it: its first or its last two letters aren't in the name.
    if let ([a, b, ..], [.., y, z]) = (word.as_bytes(), word.as_bytes()) {
        let both = pair(*a, *b) | pair(*y, *z);
        if pairs & both != both {
            return false;
        }
    }
    match word {
        "words" => name.match_indices(word).any(|(at, _)| !name[..at].ends_with('s')),
        _ => name.contains(word),
    }
}

pub fn is_money(name: &str) -> bool {
    name.eq_ignore_ascii_case("xp") || has(name, MONEY)
}

/// "canBuy", but not "cancel".
pub fn starts_can(name: &str) -> bool {
    starts_word(name, "an", b"cC")
}
/// "hasItem", but not "hash".
pub fn starts_has(name: &str) -> bool {
    starts_word(name, "as", b"hH")
}
fn starts_word(name: &str, rest: &str, first: &[u8; 2]) -> bool {
    let bytes = name.as_bytes();
    bytes.len() > 3 && first.contains(&bytes[0]) && &bytes[1..3] == rest.as_bytes() && bytes[3].is_ascii_uppercase()
}

pub fn is_player_name(name: &str) -> bool {
    matches!(name, "player" | "plr" | "p" | "client" | "sender" | "user" | "ply" | "_" | "_player")
}

/// The number that a token stands for, as `tonumber` sees it.
pub fn number(text: &str) -> Option<f64> {
    crate::number::parse_runtime(text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::{in_small, words_of, LISTS};

    #[test]
    fn the_quick_look_leaves_out_no_word() {
        let words = || LISTS.iter().flat_map(|(_, words)| words.iter());
        for name in words().flat_map(|word| [word.to_string(), format!("my{word}2"), format!("X_{word}")]) {
            let slow = |word: &&&str| in_small(&name, |lower| lower.contains(**word)) && **word != "words";
            for (list, words) in LISTS.iter().filter(|(_, words)| words.iter().any(|word| slow(&word))) {
                assert_ne!(words_of(&name) & list, 0, "{name} {words:?}");
            }
        }
        assert_eq!(words_of("q"), 0);
    }
}
