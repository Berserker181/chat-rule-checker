//! The names that Roblox defines, from `data/roblox.txt`.

use crate::quick::Map as HashMap;
use std::sync::OnceLock;

use crate::budget::Steps;

type Names<T> = HashMap<&'static str, T>;

/// A deprecated name holds what replaces it, or an empty text.
type Deprecated = Option<&'static str>;

#[derive(Default)]
pub struct Api {
    pub globals: Names<Deprecated>,
    pub libraries: Names<Names<Deprecated>>,
    pub enums: Names<Names<()>>,
    pub types: Names<Type>,
    /// The names of all methods of all types, and whether Roblox describes them.
    pub methods: Names<bool>,
    /// Members that exist, but only for Roblox's own scripts. Code that uses one mostly tries whether it can.
    pub hidden: Names<()>,
}

pub struct Type {
    pub is_class: bool,
    pub parent: Option<&'static str>,
    pub children: Vec<&'static str>,
    pub creatable: bool,
    pub service: bool,
    /// Roblox's documentation has it. Few people know the others, so nobody means one of those by another name.
    pub described: bool,
    pub members: Names<Member>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MemberKind {
    Method,
    Property,
    ReadOnly,
    Event,
    Callback,
}

#[derive(Clone, Copy, Debug)]
pub struct Member {
    pub kind: MemberKind,
    /// The type of a property, or of a method's result. "{Player}" is a list of players.
    pub result: Option<&'static str>,
    /// The list says itself that there may be none.
    pub is_optional: bool,
    /// The types of what an event gives, with commas between them. Nothing for one that isn't known.
    pub gives: &'static str,
    pub deprecated: Deprecated,
}

impl Member {
    pub fn is_method(&self) -> bool {
        self.kind == MemberKind::Method
    }
}

pub fn api() -> &'static Api {
    static API: OnceLock<Api> = OnceLock::new();
    API.get_or_init(|| parse(include_str!("../../data/roblox.txt")))
}

/// What a method of a class takes, one type for each value and nothing for one that isn't known.
type Taken = HashMap<(&'static str, &'static str), &'static str>;

fn taken() -> &'static Taken {
    static TAKEN: OnceLock<Taken> = OnceLock::new();
    let line = |line: &'static str| {
        let (method, types) = line.split_once(' ')?;
        Some((method.split_once('.')?, types))
    };
    TAKEN.get_or_init(|| include_str!("../../data/parameters.txt").lines().filter_map(line).collect())
}

fn split_deprecated(text: &'static str) -> (&'static str, Deprecated) {
    text.split_once('!').map_or((text, None), |(name, replacement)| (name, Some(replacement)))
}

fn parse(data: &'static str) -> Api {
    let mut api = Api::default();
    for line in data.lines() {
        let mut words = line.split(' ');
        let (Some(kind), Some(name)) = (words.next(), words.next()) else { continue };
        match kind {
            "G" => api.globals.extend([split_deprecated(name)]),
            "L" => {
                api.globals.entry(name).or_default();
                api.libraries.insert(name, words.map(split_deprecated).collect());
            }
            "E" => {
                api.enums.insert(name, words.map(|item| (item, ())).collect());
            }
            "H" => {
                api.hidden = std::iter::once(name).chain(words).map(|name| (name, ())).collect();
            }
            "D" | "C" => {
                let is_class = kind == "C";
                let parent = if is_class { words.next().filter(|parent| *parent != "-") } else { None };
                let flags = if is_class { words.next().unwrap_or_default() } else { "" };
                let ty = Type {
                    is_class,
                    parent,
                    children: Vec::new(),
                    creatable: is_class && !flags.contains('N'),
                    service: flags.contains('S'),
                    described: !flags.contains('U'),
                    members: words.filter_map(parse_member).collect(),
                };
                api.types.insert(name, ty);
            }
            _ => {}
        }
    }
    for ty in api.types.values() {
        for (name, _) in ty.members.iter().filter(|(_, member)| member.is_method()) {
            *api.methods.entry(name).or_default() |= ty.described;
        }
    }
    let parents: Vec<_> = api.types.iter().filter_map(|(name, ty)| Some((*name, ty.parent?))).collect();
    for (name, parent) in parents {
        if let Some(parent) = api.types.get_mut(parent) {
            parent.children.push(name);
        }
    }
    api
}

fn parse_member(text: &'static str) -> Option<(&'static str, Member)> {
    let kind = match text.as_bytes().first()? {
        b':' => MemberKind::Method,
        b'.' => MemberKind::Property,
        b'^' => MemberKind::ReadOnly,
        b'~' => MemberKind::Event,
        _ => MemberKind::Callback,
    };
    let (text, deprecated) = split_deprecated(&text[1..]);
    let (name, result) = text.split_once('=').map_or((text, None), |(name, result)| (name, Some(result)));
    let is_optional = result.is_some_and(|result| result.ends_with('?'));
    let (result, gives) = match kind {
        MemberKind::Event => (Some("RBXScriptSignal"), result.unwrap_or_default()),
        _ => (result.map(|result| result.trim_end_matches('?')), ""),
    };
    Some((name, Member { kind, result, is_optional, gives, deprecated }))
}

/// The type of the first value that an event with this name gives, whatever has the event. An empty text is nothing.
pub fn first_given(event: &str) -> Option<&'static str> {
    static FIRST: OnceLock<HashMap<&'static str, Option<&'static str>>> = OnceLock::new();
    let first = FIRST.get_or_init(|| {
        let mut all: HashMap<&'static str, Option<&'static str>> = HashMap::default();
        for (name, member) in api().types.values().flat_map(|ty| &ty.members) {
            if member.kind == MemberKind::Event {
                let first = member.gives.split(',').next().unwrap_or_default();
                all.entry(name)
                    .and_modify(|other| *other = other.filter(|other| *other == first))
                    .or_insert(Some(first));
            }
        }
        all
    });
    first.get(event).copied().flatten()
}

/// Whether Roblox has a member whose name only differs in big and small letters. Roblox still knows some old names that
/// start with a small letter, and doesn't list them all.
pub fn is_old_name(name: &str) -> bool {
    static NAMES: OnceLock<HashMap<String, Vec<&'static str>>> = OnceLock::new();
    let names = NAMES.get_or_init(|| {
        let mut all: HashMap<String, Vec<&'static str>> = HashMap::default();
        for member in api().types.values().flat_map(|ty| ty.members.keys()) {
            let same = all.entry(member.to_ascii_lowercase()).or_default();
            if !same.contains(member) {
                same.push(member);
            }
        }
        all
    });
    names.get(&name.to_ascii_lowercase()).is_some_and(|same| same.iter().any(|member| *member != name))
}

impl Api {
    /// The types that a method takes, with commas between them.
    pub fn takes(&self, ty: &str, method: &str) -> Option<&'static str> {
        let mut next = self.types.get_key_value(ty);
        while let Some((name, ty)) = next {
            if let Some((method, _)) = ty.members.get_key_value(method) {
                return taken().get(&(*name, *method)).copied();
            }
            next = ty.parent.and_then(|parent| self.types.get_key_value(parent));
        }
        None
    }

    /// A member of a type or of what it inherits from.
    pub fn member(&self, ty: &str, name: &str) -> Option<Member> {
        let mut next = self.types.get(ty);
        while let Some(ty) = next {
            if let Some(member) = ty.members.get(name) {
                return Some(*member);
            }
            next = ty.parent.and_then(|parent| self.types.get(parent));
        }
        None
    }

    /// Whether something of one type is also of the other, as a Part is a BasePart.
    pub fn inherits(&self, ty: &str, other: &str) -> bool {
        let mut next = Some(ty);
        while let Some(ty) = next {
            if ty == other {
                return true;
            }
            next = self.types.get(ty).and_then(|ty| ty.parent);
        }
        false
    }

    /// The nearest class that both are made from.
    pub fn shared_class(&self, ty: &str, other: &str) -> Option<&'static str> {
        let (mut next, _) = self.types.get_key_value(ty)?;
        while !self.inherits(other, next) {
            next = self.types.get_key_value(self.types[next].parent?)?.0;
        }
        Some(*next)
    }

    /// Whether a more specific class has the member.
    pub fn descendant_has(&self, ty: &str, name: &str) -> bool {
        self.types.get(ty).is_some_and(|ty| {
            ty.children
                .iter()
                .any(|child| self.types[child].members.contains_key(name) || self.descendant_has(child, name))
        })
    }

    /// The names of a type's members, including inherited ones.
    pub fn member_names(&self, ty: &str) -> Vec<&'static str> {
        let mut names = Vec::new();
        let mut next = self.types.get(ty);
        while let Some(ty) = next {
            names.extend(ty.members.iter().filter(|(_, m)| m.deprecated.is_none()).map(|(name, _)| *name));
            next = ty.parent.and_then(|parent| self.types.get(parent));
        }
        names
    }
}

/// The candidate that `name` is most likely a misspelling of.
pub fn closest<'a>(name: &str, candidates: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let limit = match name.len() {
        0..=2 => 0,
        3..=7 => 1,
        _ => 2,
    };
    let steps = Steps::default();
    let mut rows = Rows::default();
    candidates
        .into_iter()
        .filter_map(|candidate| {
            steps.tick();
            if candidate == name || candidate.len().abs_diff(name.len()) > limit {
                return None;
            }
            let distance =
                if candidate.eq_ignore_ascii_case(name) { 0 } else { rows.distance(name, candidate, limit)? };
            Some((distance, candidate))
        })
        .min()
        .map(|(_, candidate)| candidate)
}

/// Edit distance, where swapping two neighbours counts as one edit. Nothing if it is more than `limit`.
pub fn distance(a: &str, b: &str, limit: usize) -> Option<usize> {
    if a.len().abs_diff(b.len()) > limit {
        return None;
    }
    Rows::default().distance(a, b, limit)
}

/// The room for the calculation, because thousands of names can be compared with one.
#[derive(Default)]
struct Rows {
    before: Vec<usize>,
    previous: Vec<usize>,
    row: Vec<usize>,
}

impl Rows {
    fn distance(&mut self, a: &str, b: &str, limit: usize) -> Option<usize> {
        let (a, b) = (a.as_bytes(), b.as_bytes());
        let Self { before, previous, row } = self;
        previous.clear();
        previous.extend(0..=b.len());
        let mut least_before = 0;
        for i in 1..=a.len() {
            row.clear();
            row.push(i);
            let mut least = i;
            for j in 1..=b.len() {
                let mut best =
                    (previous[j - 1] + usize::from(a[i - 1] != b[j - 1])).min(previous[j] + 1).min(row[j - 1] + 1);
                if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                    best = best.min(before[j - 2] + 1);
                }
                least = least.min(best);
                row.push(best);
            }
            // Each step only builds on the last two rows, and never gets smaller.
            if least.min(least_before) > limit {
                return None;
            }
            least_before = least;
            std::mem::swap(before, previous);
            std::mem::swap(previous, row);
        }
        Some(previous[b.len()]).filter(|distance| *distance <= limit)
    }
}
