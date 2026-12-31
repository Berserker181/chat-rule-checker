//! Follows the parameters of one function to where they are shown, added to a player's stats, stored,
//! or passed on.

use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use super::checks::{find_checks, Checked};
use super::facts::{
    self, Asked, At, Back, Bits, Call, Calls, Checks, Cleaned, Does, File, How, Id, Key, Need, Proven, Reader, Step,
    Text, Whose, HAS_LIMIT, HAS_OWNER, HAS_SIGN, IS_CLOSED, IS_LISTED, IS_OBJECT, OWN,
};
use super::follow::{shift_of, World};
use super::parse::{is_connect, is_filter_name, not_operand, player_like, Func, Name, Parsed, Range};
use super::token::Kind;
use super::util::{self, add, has, has_any, is_money, Map, Set};
use super::whole::Ask;
use crate::budget::Steps;
use crate::picture::{Root, Sort, Why};

/// The parameters that a value came from, one bit for each.
pub type Params = u64;

pub fn bit(position: At) -> Params {
    u32::try_from(position - 1).ok().and_then(|shift| 1_u64.checked_shl(shift)).unwrap_or(0)
}
pub fn each_param(params: Params) -> impl Iterator<Item = At> {
    (1..=64).filter(move |position| params & bit(*position) != 0)
}

/// What is known about a value. `text` and `amount` are about the whole value, `given` and `counts` only about
/// the parts that came from the parameters.
#[derive(Clone, Default)]
pub struct Known<'a> {
    pub text: Text,
    pub given: Text,
    pub counts: bool,
    pub amount: bool,
    pub params: Params,
    /// The places it was kept in before.
    pub stored: Vec<Key>,
    /// The calls it went through, because one of them may turn out to be a filter, and the ones since it was
    /// last read from where it was stored.
    pub through: Calls<'a>,
    pub after: Calls<'a>,
    pub names: Vec<Name<'a>>,
    pub field: bool,
    pub fields: Vec<&'a str>,
    /// The fields of a new table that hold what the player sent, or nothing if it may be any of them.
    pub parts: Option<Rc<Vec<&'a str>>>,
    pub cleaned: Option<Cleaned<'a>>,
    pub sent: bool,
    pub done: Option<Bits>,
    pub leak: Option<Step>,
    /// When every text in it is one of the names that the game knows, if that depends on other scripts. If it is
    /// certain, there is no text in it.
    pub proven: Option<Proven<'a>>,
}
type Value<'a> = Rc<Known<'a>>;

pub struct Show<'a> {
    pub index: At,
    pub known: Value<'a>,
    pub maybe: bool,
    /// See [`facts::End::to`].
    pub to: Option<At>,
}
pub struct Amount<'a> {
    pub index: At,
    pub known: Value<'a>,
    pub need: Need,
    pub keyed: bool,
}
pub struct Pass<'a> {
    pub index: At,
    pub call: Arc<Call<'a>>,
    pub argument: At,
    pub known: Value<'a>,
    pub checks: Checks<'a>,
    pub whose: Vec<(At, Whose)>,
}
/// Something that the player picked is given to a function.
pub struct Pick<'a> {
    pub index: At,
    pub call: Arc<Call<'a>>,
    pub argument: At,
    pub picked: Picked<'a>,
    pub checks: Checks<'a>,
}
pub struct Store<'a> {
    pub index: At,
    pub place: Place,
    pub known: Value<'a>,
    pub checks: Checks<'a>,
}
/// Something that the player picked is put away.
pub struct Keep<'a> {
    pub index: At,
    pub key: Key,
    pub picked: Picked<'a>,
    pub is_owned: bool,
}
/// Something is done to what the player picked, or to what was put away as `key`.
pub struct Harmed<'a> {
    pub index: At,
    pub picked: Picked<'a>,
    pub key: Option<Cow<'a, str>>,
}
/// Which parameters pick something, and nothing if none of them does.
#[derive(Clone, Default)]
pub struct Picked<'a> {
    pub params: Params,
    /// The calls that it came out of, if they may have just made it. Then it does no harm to delete it.
    pub through: Calls<'a>,
}

impl Picked<'_> {
    fn by(params: Params) -> Self {
        Self { params, through: Vec::new() }
    }
}

/// Everything that a function does with the values it is given.
#[derive(Default)]
pub struct Trace<'a> {
    pub shows: Vec<Show<'a>>,
    pub amounts: Vec<Amount<'a>>,
    pub passes: Vec<Pass<'a>>,
    pub picks: Vec<Pick<'a>>,
    pub stores: Vec<Store<'a>>,
    pub keeps: Vec<Keep<'a>>,
    pub deletes: Vec<Harmed<'a>>,
    pub hits: Vec<Harmed<'a>>,
    pub kicks: Vec<Harmed<'a>>,
    pub items: Vec<Harmed<'a>>,
    pub values: Vec<Harmed<'a>>,
    pub cleaned: Option<Cleaned<'a>>,
}

/// Where a value is kept: "nickname" for pet.nickname, "names[]" for names[player].
#[derive(Clone)]
pub struct Place {
    pub key: Key,
    /// The parameter that says where, as in: profile[key] = value
    pub param: Option<At>,
}
impl From<Key> for Place {
    fn from(key: Key) -> Self {
        Self { key, param: None }
    }
}

fn keeps_amount(name: &str) -> bool {
    matches!(
        name,
        "tonumber" | "floor" | "round" | "ceil" | "abs" | "max" | "min" | "select" | "unpack" | "pack" | "setmetatable"
    )
}
/// "request:Get("amount")" gives one part of the request.
fn gives_part(name: &str) -> bool {
    matches!(
        name,
        "Get"
            | "get"
            | "GetField"
            | "Field"
            | "field"
            | "Arg"
            | "arg"
            | "GetArg"
            | "Param"
            | "param"
            | "GetParam"
            | "Read"
            | "read"
            | "Require"
            | "Optional"
    )
}
fn deletes(name: &str) -> bool {
    matches!(name, "Destroy" | "ClearAllChildren" | "Remove")
}
/// world:Insert(entity, Doomed()) and CollectionService:AddTag(model, "Doomed") mark something for other
/// scripts, which look for the mark with world:Query(Doomed) or CollectionService:GetTagged("Doomed").
fn is_mark(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    matches!(lower.as_str(), "insert" | "add" | "set" | "addtag" | "addcomponent" | "attach")
}
/// Properties that only something on screen has.
fn is_look(name: &str) -> bool {
    matches!(
        name,
        "Parent" | "Size" | "Position" | "AnchorPoint" | "Font" | "FontFace" | "RichText" | "ZIndex" | "Visible"
    ) || name.starts_with("Text") && name != "Text"
        || name.starts_with("Background")
}
fn looks_for(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    matches!(lower.as_str(), "query" | "gettagged" | "view" | "each" | "all" | "getall")
}
/// Where an object of a class keeps a text of its own: "self.Text = text". Only this script knows it by that name.
pub const OWN_TEXT: &str = "self:Text";

/// Fields that every object has, so they say nothing about where a value came from.
fn not_stored(name: &str) -> bool {
    matches!(
        name,
        "Text"
            | "Value"
            | "Name"
            | "DisplayName"
            | "Parent"
            | "Health"
            | "Size"
            | "Position"
            | "CFrame"
            | "Visible"
            | "Color"
            | "WalkSpeed"
            | "JumpPower"
            | "JumpHeight"
            | "MaxHealth"
            | "Transparency"
            | "Enabled"
            | "Volume"
            | "error"
            | "err"
    )
}
fn is_shared(name: &str) -> bool {
    matches!(name, "_G" | "shared")
}
fn not_data(name: &str) -> bool {
    matches!(
        name,
        "script"
            | "game"
            | "workspace"
            | "Enum"
            | "math"
            | "string"
            | "table"
            | "os"
            | "task"
            | "Color3"
            | "UDim2"
            | "UDim"
            | "Vector3"
            | "Vector2"
            | "CFrame"
            | "Instance"
            | "coroutine"
            | "utf8"
            | "bit32"
            | "debug"
    )
}
/// What comes out of these was looked up. It isn't the player's own text any more.
fn looks_up(name: &str) -> bool {
    matches!(
        name,
        "FindFirstChild"
            | "WaitForChild"
            | "FindFirstChildOfClass"
            | "FindFirstChildWhichIsA"
            | "FindFirstAncestor"
            | "GetAttribute"
            | "GetPlayerByUserId"
            | "IsA"
            | "HasTag"
            | "GetTagged"
            | "GetService"
            | "find"
            | "rawget"
    )
}
/// These give numbers, whatever the text is.
fn measures(name: &str) -> bool {
    matches!(name, "len" | "byte" | "codepoint")
}
fn is_object_field(name: &str) -> bool {
    matches!(name, "Name" | "DisplayName" | "UserId" | "ClassName")
}

/// Does the name of a place say that it holds text?
pub fn names_text(key: &str) -> bool {
    has(key, util::TEXT)
}
/// Does the name say that it picks one of the things that the game has, such as skinId, slot or weaponName? A hacker can
/// send any text there too, but the game looks it up, and nobody types it.
pub fn names_choice(name: &str) -> bool {
    let start = |at: usize| name[..at].rfind('_').map_or(0, |found| found + 1);
    let is_capital = |at: usize| name.as_bytes()[at].is_ascii_uppercase();
    // The last word of weaponName, WEAPON_NAME or weapon_name, and what is in front of it.
    let word_before = |end: usize| {
        let trimmed = name[..end].trim_end_matches('_').len();
        let mut at = trimmed;
        while at > start(trimmed) && !(at < trimmed && is_capital(at) && !(at > 0 && is_capital(at - 1))) {
            at -= 1;
        }
        (at, name[at..trimmed].to_ascii_lowercase())
    };
    if !name.is_ascii() {
        return false;
    }
    let (at, last) = word_before(name.len());
    if CHOICES.contains(&&*last) {
        return true;
    }
    last == "name" && THINGS.contains(&&*word_before(at).1)
}
/// Words for which one of a list is meant.
const CHOICES: &[&str] = &[
    "id",
    "ids",
    "uid",
    "uuid",
    "guid",
    "key",
    "kind",
    "slot",
    "type",
    "index",
    "action",
    "mode",
    "category",
    "rarity",
    "enum",
    "code",
    "hash",
    "event",
    "command",
    "json",
    "ui",
    "gui",
    "state",
    "option",
    "preset",
    "path",
    "property",
    "screen",
    "menu",
    "tab",
    "button",
    "theme",
    "direction",
];
/// Things that have a name in the game which nobody types.
const THINGS: &[&str] = &[
    "item",
    "type",
    "crate",
    "box",
    "skin",
    "map",
    "tool",
    "weapon",
    "gun",
    "slot",
    "class",
    "stat",
    "level",
    "zone",
    "emote",
    "animation",
    "category",
    "ability",
    "move",
    "skill",
    "product",
    "remote",
    "event",
    "asset",
    "model",
    "sound",
    "key",
    "function",
    "method",
    "module",
    "ui",
    "menu",
    "screen",
    "tab",
    "state",
    "option",
    "vehicle",
    "car",
    "quest",
    "effect",
    "property",
    "command",
    "cmd",
];

/// Whether the function whose name ends at `last` turns what it is given into a text for a website, or sends it there.
fn encodes(p: &Parsed, last: At) -> bool {
    let is_web =
        |at: At| p.is_name(at) && has_any(p.code(at), &["encode", "http", "webhook", "postasync", "requestasync"]);
    is_web(last) || p.is_part(last) && is_web(last - 2)
}

/// Where an attribute is kept. A player's own device often asks its own player for one, and shows it to nobody else.
fn attribute_key(name: &str, is_own: bool) -> Key {
    format!("#{name}.{}", if is_own { "own" } else { "attribute" }).into()
}
/// Does the name of an attribute say that people read it?
fn is_for_people(name: &str) -> bool {
    names_text(name) || name.to_ascii_lowercase().ends_with("label")
}

pub fn getter_key(name: Option<&str>, method: Option<&str>) -> Key {
    format!("(){}.{}", name.unwrap_or(""), method.unwrap_or("")).into()
}

/// A text needs no more conditions than this, and each has no more ways to be so. Code that calculates, as for
/// encryption, would double them with each line.
const MOST_ASKED: usize = 32;
/// A value that went through more calls than this isn't followed any further. What comes out has little to do with it.
const MOST_CALLS: usize = 500;

/// Both have to be so.
fn together<'a>(one: Proven<'a>, other: Proven<'a>) -> Option<Proven<'a>> {
    if Arc::ptr_eq(&one, &other) || one == other {
        return Some(one);
    }
    let mut all = one.to_vec();
    other.iter().for_each(|asked| add(&mut all, asked.clone()));
    (all.len() <= MOST_ASKED).then(|| Arc::new(all))
}

/// A bracket around a value: can text, or an amount, come back out of it?
#[derive(Clone, Default)]
struct Around<'a> {
    last: At,
    text: bool,
    unknown: bool,
    amount: bool,
    done: Bits,
    stored: Option<Rc<Vec<Key>>>,
    is_text: bool,
    asks: Option<Arc<Call<'a>>>,
    parts: Option<Rc<Vec<&'a str>>>,
}

pub struct Tracer<'t, 'a> {
    p: &'t Parsed<'a>,
    file: &'t mut File<'a>,
    game: Option<Ask<'t, 'a>>,
    func: &'t Func<'a>,
    number: usize,
    skip: At,
    /// Other scripts may not have been read yet, so leave questions about them for later.
    is_early: bool,
    from: Map<Name<'a>, Value<'a>>,
    /// Anything the player picked: what they sent, or what was looked up using it.
    chosen: Map<Name<'a>, Picked<'a>>,
    declared: Set<Name<'a>>,
    /// A value that went through thousands of calls takes long, so that work counts too.
    steps: Steps,
    made_here: Set<Name<'a>>,
    /// Names for things that were stored earlier: "local target = job.target" keeps "target".
    kept: Map<Name<'a>, Cow<'a, str>>,
    checked: Checked<'a>,
    /// Which calls filter what they are given. A long value is looked at once for each bracket in it.
    filters: RefCell<Map<At, bool>>,
    found: Trace<'a>,
}

/// What the type of a variable says. A type of another script needs the whole game.
pub fn sort_of<'a>(p: &Parsed<'a>, game: Option<Ask<'_, 'a>>, sort: Sort) -> Sort {
    match (sort, game) {
        (Sort::Elsewhere(_), Some(game)) => game.sort(p.typed(sort)),
        (Sort::Elsewhere(_), None) => Sort::Unknown,
        _ => sort,
    }
}

/// Traces the function with this number. `skip` is how many parameters to trust: the player that Roblox
/// itself passes to a handler.
pub fn trace<'a>(
    p: &Parsed<'a>,
    file: &mut File<'a>,
    number: usize,
    skip: At,
    game: Option<Ask<'_, 'a>>,
    is_early: bool,
) -> Trace<'a> {
    let func = &p.functions[number];
    let mut tracer = Tracer {
        p,
        file,
        game,
        func,
        number,
        skip,
        is_early,
        from: Map::default(),
        chosen: Map::default(),
        declared: Set::default(),
        steps: Steps::default(),
        made_here: Set::default(),
        kept: Map::default(),
        checked: p.take_checks(number).unwrap_or_else(|| find_checks(p, number, false)),
        filters: RefCell::default(),
        found: Trace::default(),
    };
    for (position, (name, sort)) in (1..).zip(func.names.iter().copied().zip(func.sorts.iter().copied())) {
        let sort = sort_of(p, game, sort);
        tracer.declared.insert(name);
        if position <= skip && name.text != "..." || name.text == "self" {
            continue;
        }
        tracer.chosen.insert(name, Picked::by(bit(position)));
        if !matches!(sort, Sort::Other) && !player_like(name.text) {
            let text = match sort {
                Sort::Number => Text::No,
                Sort::Text if names_choice(name.text) => Text::Maybe,
                Sort::Text => Text::Yes,
                _ if has(name.text, util::TEXT) => Text::Yes,
                _ => Text::Maybe,
            };
            let known = Known {
                text,
                given: text,
                amount: text != Text::Yes && !matches!(sort, Sort::Text),
                counts: text != Text::Yes && !matches!(sort, Sort::Text),
                params: bit(position),
                names: vec![name],
                ..Known::default()
            };
            tracer.from.insert(name, Rc::new(known));
        }
    }
    tracer.run();
    tracer.found.cleaned = tracer.from.get(&func.param_name(1)).and_then(|known| known.cleaned.clone());
    p.keep_checks(number, tracer.checked);
    tracer.found
}

impl<'a> Tracer<'_, 'a> {
    fn world(&self) -> World<'_, 'a> {
        World { own: self.file, game: self.game }
    }

    /// First name of the path that ends at `at`.
    fn root_of(&self, mut at: At) -> Name<'a> {
        while self.p.code(at - 1) == "." {
            at -= 2;
        }
        self.p.name(at)
    }

    /// Where the thing that ends at `at` was stored, such as "badUserId" for
    /// GetPlayerByUserId(report.badUserId).
    fn kept_as(&self, mut at: At) -> Option<Cow<'a, str>> {
        let p = self.p;
        if p.code(at) == ")" && p.code(at - 1) == "(" && p.code(at - 2) == "Clone" {
            at -= 4; // job.tool:Clone()
        }
        while p.code(at) == ")" && p.open_of(at).is_some_and(|open| open < at - 1) {
            at -= 1;
        }
        if !p.is_name(at) {
            return None;
        } else if p.code(at - 1) != "." {
            return if p.code(at - 1) == ":" { None } else { self.kept.get(&p.name(at)).cloned() };
        }
        let name = p.code(at);
        let mut root = at;
        while p.code(root - 1) == "." {
            root -= 2;
        }
        let first = p.code(root);
        if let Some(mark) = self.kept.get(&p.name(root)).filter(|kept| kept.starts_with('&')) {
            return Some(mark.clone());
        }
        let is_plain = not_stored(name) || not_data(first) || p.aliases.contains(p.name(root)) || !p.is_name(root);
        (!is_plain).then_some(Cow::Borrowed(name))
    }

    /// "&Doomed" for Components.Doomed, Doomed() or "Doomed".
    fn mark_of(&self, range: Range) -> Option<String> {
        let (p, Range { first, last }) = (self.p, range);
        if let (Some(text), true) = (p.text(first), first == last) {
            return Some(format!("&{text}"));
        }
        let at = match p.open_of(last) {
            Some(open) if p.code(last) == ")" => open - 1,
            _ => last,
        };
        let is_mark = p.is_name(at)
            && (at == first || p.code(at - 1) == ".")
            && p.code(at).starts_with(|c: char| c.is_ascii_uppercase());
        is_mark.then(|| format!("&{}", p.code(at)))
    }

    /// Does this function compare the owner of something with anybody?
    fn compares_owner(&self) -> bool {
        let (p, func) = (self.p, self.func);
        (func.first..=func.last).any(|at| {
            matches!(p.code(at), "==" | "~=")
                && (func.first.max(at - 6)..=func.last.min(at + 6)).any(|near| p.has(near, util::OWNER))
        })
    }

    /// What the player picked, or what comes out of it.
    fn is_chosen(&self, mut last: At) -> Option<Picked<'a>> {
        let mut picked = self.chosen_at(last)?;
        let p = self.p;
        while p.is_name(last) && p.is_part(last) {
            last -= 2;
        }
        let name = p.open_of(last).filter(|_| p.code(last) == ")").map(|open| open - 1);
        if let Some(name) = name.filter(|name| p.is_name(*name)) {
            let call = p.call_at(name);
            // Another script may not have been read yet.
            if self.is_early && call.module.is_some() || self.world().only_makes(&call, OWN) {
                picked.through.push(call);
            }
        }
        Some(picked)
    }

    fn chosen_at(&self, mut at: At) -> Option<Picked<'a>> {
        let p = self.p;
        while at >= self.func.first {
            let value = p.code(at);
            if matches!(value, ")" | "]") {
                let open = p.open_of(at)?;
                for inner in open + 1..at {
                    if let Some(picked) = self.chosen.get(&p.name(inner)).filter(|_| !p.is_part(inner)) {
                        return Some(picked.clone());
                    }
                }
                at = open - 1;
                if !p.is_name(at) {
                    return None;
                }
            } else if value == "}" && p.code(at - 1) == "..." && p.code(at - 2) == "{" {
                at -= 1; // "local args = { ... }"
            } else if !p.is_name(at) {
                return if value == "..." { self.chosen.get(&Name::word("...")).cloned() } else { None };
            } else if p.is_part(at) {
                at -= 2;
            } else {
                return self.chosen.get(&p.name(at)).cloned();
            }
        }
        None
    }

    fn is_filter(&self, index: At) -> bool {
        if is_filter_name(self.p.code(index)) {
            return true;
        } else if self.p.code(index + 1) != "(" && !self.is_tried(index) {
            return false;
        }
        if let Some(known) = self.filters.borrow().get(&index) {
            return *known;
        }
        let filters = self.calls_filter(index);
        self.filters.borrow_mut().insert(index, filters);
        filters
    }

    /// The function in "pcall(Filter.clean, player, text)".
    fn is_tried(&self, index: At) -> bool {
        let p = self.p;
        if p.code(index + 1) != "," {
            return false;
        }
        let open = p.path_start(index) - 1;
        p.code(open) == "(" && matches!(p.code(open - 1), "pcall" | "xpcall")
    }

    fn calls_filter(&self, index: At) -> bool {
        let call = if self.is_tried(index) { self.p.reference_to(index) } else { self.p.call_at(index) };
        let world = self.world();
        if self.game.is_some() {
            return world.call_has(&call, facts::FILTERS, OWN);
        }
        world.call_does_with(&call, facts::FILTERS, OWN, |id| {
            let known = self.p.filters.borrow().get(&id).copied();
            known.unwrap_or_else(|| {
                let filters = world.has(id, facts::FILTERS);
                self.p.filters.borrow_mut().insert(id, filters);
                filters
            })
        })
    }

    /// The things in a list. If it is a variable of a function, no other script means the same list with that name.
    fn list_key(&self, list: At) -> Key {
        let (p, name) = (self.p, self.p.name(list));
        let is_inner = name.variable > 0 && !p.is_part(list) && !p.top_locals.contains(name) && !p.is_param(name);
        format!("{}{}[]", if is_inner { "$" } else { "" }, name.text).into()
    }

    /// Where the value that ends at `last` is kept.
    fn key_of(&self, last: At, is_write: bool) -> Option<Place> {
        let p = self.p;
        let name = p.code(last);
        if name == "]" {
            let open = p.open_of(last)?;
            if let (Some(text), true) = (p.text(open + 1), open + 2 == last) {
                return if not_stored(text) { None } else { Some(Key::from(text).into()) };
            }
            if is_write && self.skip == 0 && p.is_name(open + 1) {
                let inner = p.code(open + 1);
                let param = self.func.has_param(p.name(open + 1));
                if param.is_some() && !player_like(inner) && (open + 2 == last || p.code(open + 2) == "[") {
                    return Some(Place { key: format!("?{inner}").into(), param });
                }
            }
            let holder = p.code(open - 1);
            if p.code(open - 2) == "." {
                if is_shared(p.code(open - 3)) {
                    return Some(Key::from(format!("_G.{holder}[]")).into());
                }
            } else if let Some(made) = p.assigned.get(p.name(open - 1)) {
                if is_shared(p.code(made.first)) && made.last == made.first + 2 {
                    // local titles = _G.Titles
                    return Some(Key::from(format!("_G.{}[]", p.code(made.last))).into());
                }
            }
            return p.is_name(open - 1).then(|| self.list_key(open - 1).into());
        }
        if p.code(last - 1) != "." || name.is_empty() {
            return None;
        }
        if name == "Value" {
            if let Some(holder) = p.name_ending(last - 2) {
                return Some(Key::from(format!("{holder}.Value")).into());
            }
        }
        if is_shared(p.code(last - 2)) {
            return Some(Key::from(format!("_G.{name}")).into());
        }
        if name == "Text" && self.is_own_object(last - 2) {
            return Some(Key::from(OWN_TEXT).into());
        }
        (p.is_name(last) && !not_stored(name)).then(|| Key::from(name).into())
    }

    /// Which arguments of a call come back out of it: "local amount = whole(count)".
    fn hands_back(&self, call: &Call<'a>) -> Vec<(At, Back<'a>)> {
        let world = self.world();
        let found = world.candidates(call, OWN);
        if !found.exact && call.root == Root::Unclear(Why::Several) {
            // "local tool = if loud then Shout else Whisper": what one of them hands back can come out.
            let backs = found.iter().map(|id| world.record(*id));
            let text = |(param, back): &(At, Back<'a>), shift: At| {
                (back.text != Text::No).then(|| (param - shift, Back { amount: false, ..back.clone() }))
            };
            return backs
                .flat_map(|record| record.back.iter().filter_map(|back| text(back, shift_of(call, record))))
                .collect();
        }
        if !found.exact || found.len() != 1 {
            return Vec::new();
        }
        let record = world.record(found[0]);
        if call.name == "new" && call.receiver.is_some() {
            // Request.new(player, raw) makes an object out of whatever the player sent.
            let unknown = || Back { text: Text::Maybe, ..Back::default() };
            let all = 1..=record.params.len() as At;
            return all.map(|param| (param, record.back(param).cloned().unwrap_or_else(unknown))).collect();
        }
        let shift = shift_of(call, record);
        record.back.iter().map(|(param, back)| (param - shift, back.clone())).collect()
    }

    /// The bracket at `index`, inside another one. Also finds which arguments of a helper come back out.
    fn enter(
        &self,
        index: At,
        first: At,
        outer: &Around<'a>,
        depth: usize,
        starts: &mut Vec<(At, Around<'a>)>,
    ) -> Around<'a> {
        let p = self.p;
        let caller = p.value(index - 1);
        let is_name = p.is_name(index - 1);
        let follows = index > first && (is_name && !not_operand(caller) || matches!(caller, ")" | "]"));
        let mut inner = Around {
            last: p.end_of(index),
            text: outer.text,
            unknown: outer.unknown,
            amount: outer.amount,
            done: outer.done,
            parts: outer.parts.clone(),
            ..Around::default()
        };
        if !follows {
            return inner;
        } else if p.code(index) == "[" {
            (inner.text, inner.unknown, inner.amount) = (false, false, false);
            return inner;
        }
        inner.unknown = outer.unknown && p.keeps_text(index - 1);
        inner.amount = outer.amount && keeps_amount(caller);
        match caller {
            "min" => inner.done |= HAS_LIMIT,
            "max" => inner.done |= HAS_SIGN,
            _ => {}
        }
        if matches!(caller, "tonumber" | "type" | "typeof") || looks_up(caller) || measures(caller) {
            (inner.text, inner.unknown) = (false, false);
        }
        if is_name && !inner.unknown && !inner.amount && inner.last > index + 1 {
            let call = p.call_at(index - 1);
            let ranges = p.values(index + 1, inner.last - 1);
            if self.is_early
                && depth < 6
                && call.module.is_some()
                && (World { own: self.file, game: None }).candidates(&call, OWN).is_empty()
            {
                // That script may not have been read yet, so ask later whether the value comes back out.
                for (position, range) in (1..).zip(&ranges) {
                    let asks = Call { argument: Some(position), ..(*call).clone() };
                    let around = Around {
                        last: range.last + 1,
                        stored: None,
                        is_text: false,
                        parts: None,
                        asks: Some(Arc::new(asks)),
                        ..outer.clone()
                    };
                    starts.push((range.first, around));
                }
            }
            for (position, given) in self.hands_back(&call) {
                let range = usize::try_from(position - 1).ok().and_then(|at| ranges.get(at));
                if let Some(range) = range {
                    let around = Around {
                        last: range.last + 1,
                        text: outer.text,
                        unknown: outer.unknown && given.text != Text::No,
                        amount: outer.amount && given.amount,
                        done: outer.done | given.done,
                        stored: Some(Rc::new(given.stored)),
                        is_text: given.text == Text::Yes,
                        asks: None,
                        parts: given.parts.map(Rc::new),
                    };
                    starts.push((range.first, around));
                }
            }
        }
        inner
    }

    /// Works out what is known about the value between two tokens.
    fn classify(&self, range: Range) -> Option<Value<'a>> {
        let (p, first, last) = (self.p, range.first, range.last.min(self.p.size()));
        // Most values are one token that says nothing.
        if first == last && !p.is_name(first) && p.code(first) != "..." {
            return None;
        }
        let mut result = Known::default();
        let (mut joins, mut says_text, mut filtered, mut any) = (false, false, false, false);
        // In "{ seller = player, blurb = text }" only blurb is what the player sent.
        let mut parts: Vec<&'a str> = Vec::new();
        let opening = if p.code(first) == "{" {
            Some(first)
        } else if p.code(first) == "setmetatable" && p.code(first + 2) == "{" {
            Some(first + 2)
        } else {
            None
        };
        let literal = opening.map_or_else(Vec::new, |opening| p.arguments(opening));
        // What a getter hands out, such as Mottos.get(player).
        let mut got: Option<(bool, bool, Vec<Key>)> = None;
        // When each text in it is a name that the game knows, or nothing in it if there is another text.
        let mut proven: Option<Option<Proven<'a>>> = None;
        // The names and limits of the parts that didn't come from the player.
        let (mut others, mut other_done): (Vec<Name<'a>>, Option<Bits>) = (Vec::new(), None);
        let mut around: Vec<Around> = Vec::new();
        // Arguments that a helper hands back, so what goes in also comes out.
        let mut starts: Vec<(At, Around)> = Vec::new();
        let plain = Around { text: true, unknown: true, amount: true, ..Around::default() };
        // Up to where a condition goes, as in "if name then 1 else 2". It never brings text into the value.
        let mut asks_until = 0;
        for index in first..=last {
            while around.last().is_some_and(|bracket| index >= bracket.last) {
                around.pop();
            }
            if let Some((_, start)) = starts.iter().rev().find(|(at, _)| *at == index) {
                around.push(start.clone());
            }
            let value = p.code(index);
            let is_name = p.is_name(index);
            if !is_name && !matches!(value, "(" | "[" | ".." | "...") {
                // Most of a long value is commas, brackets and numbers.
                joins |= p.token(index).is_some_and(|token| token.joined);
                continue;
            }
            if matches!(value, "(" | "[") {
                let outer = around.last().unwrap_or(&plain).clone();
                let inner = self.enter(index, first, &outer, around.len(), &mut starts);
                around.push(inner);
            }
            if is_name && p.code(index + 1) == "(" {
                if self.is_filter(index) {
                    filtered = true;
                } else if !p.keeps_text(index) && !keeps_amount(value) {
                    let outer = around.last().unwrap_or(&plain);
                    self.pass_through(index, outer, &mut result, &mut got);
                }
            } else if is_name
                && (value.starts_with("GetNonChatStringFor") || self.is_tried(index) && self.is_filter(index))
            {
                filtered = true;
            }
            if matches!(value, ".." | "tostring" | "format") || p.token(index).is_some_and(|token| token.joined) {
                joins = true;
            }
            if is_name && matches!(value, "if" | "elseif") {
                asks_until = asks_until.max(self.then_of(index, last));
            }
            if !(is_name || value == "...")
                || matches!(p.code(index - 1), "." | ":" | "#")
                || p.in_table(index) && p.code(index + 1) == "="
            {
                continue;
            }
            let outer = around.last().unwrap_or(&plain);
            let asks = Around { text: false, unknown: false, ..outer.clone() };
            let outer = if index < asks_until { &asks } else { outer };
            let Some(used) = self.use_of(index, (first, last), outer) else { continue };
            any = true;
            let Used { known, key, text, amount, field, is_indexed, sent, proven: so, is_choice } = used;
            says_text |= text != Text::No && !is_choice;
            if text != Text::No {
                proven = Some(match proven {
                    None => so,
                    Some(before) => before.zip(so).and_then(|(before, so)| together(before, so)),
                });
            }
            result.stored.extend(outer.stored.iter().flat_map(|stored| stored.iter().cloned()));
            if let Some(asks) = outer.asks.as_ref().filter(|_| amount || text != Text::Yes) {
                let asks = Arc::new(Call { certain: text == Text::Yes, ..(**asks).clone() });
                result.through.push(asks.clone());
                result.after.push(asks);
            }
            result.text = if text == Text::Yes || result.text == Text::Yes { Text::Yes } else { text.or(result.text) };
            let is_given = known.params != 0;
            // The part of the table that is used here, if it is one part.
            let part = if is_indexed { None } else { field };
            if is_given {
                if !known.fields.is_empty() && !(known.fields.contains(&"*") && field.is_some()) {
                    known.fields.iter().for_each(|part| add(&mut result.fields, part));
                } else {
                    add(&mut result.fields, part.unwrap_or("*"));
                }
                if known.cleaned.is_some() && field.is_none() {
                    result.cleaned.clone_from(&known.cleaned);
                }
                if text != Text::No {
                    let is_text = known.given != Text::No
                        && text == Text::Yes
                        && !(known.text == Text::Yes && known.given != Text::Yes);
                    let given = match known.given {
                        _ if is_text => Text::Yes,
                        // The name of a command that was found in what somebody wrote is one of the game's.
                        Text::Yes if is_choice => Text::Maybe,
                        given => given,
                    };
                    result.given = if given == Text::Yes || result.given == Text::Yes {
                        Text::Yes
                    } else {
                        given.or(result.given)
                    };
                }
                let whole = match &outer.parts {
                    Some(parts) => Some(parts),
                    None if field.is_none() && !is_indexed => known.parts.as_ref(),
                    None => None,
                };
                match literal.iter().find(|range| index >= range.first && index <= range.last) {
                    Some(range) if p.is_name(range.first) && p.code(range.first + 1) == "=" => {
                        add(&mut parts, p.code(range.first));
                    }
                    Some(_) => add(&mut parts, "*"),
                    None => match whole {
                        Some(whole) => whole.iter().for_each(|part| add(&mut parts, part)),
                        None => add(&mut parts, "*"),
                    },
                }
            }
            result.amount |= amount;
            result.sent |= known.sent || amount && sent;
            result.leak = result.leak.or(known.leak);
            if amount {
                // Only keep a limit that covers every part of what the player sent.
                let counts = known.counts && is_given;
                let before = if counts { &mut result.done } else { &mut other_done };
                let has = (outer.done | known.done.unwrap_or(0)) & (HAS_LIMIT | HAS_SIGN);
                *before = Some(has & before.unwrap_or(has));
                result.counts |= counts;
            }
            result.field |= known.field || field.is_some() || is_indexed;
            result.params |= known.params;
            result.stored.extend(known.stored.iter().cloned());
            result.through.extend(known.through.iter().cloned());
            match key {
                Some(key) => result.stored.push(key),
                None => result.after.extend(known.after.iter().cloned()),
            }
            let names = if is_given { &mut result.names } else { &mut others };
            known.names.iter().for_each(|name| add(names, *name));
        }
        result.parts = (!parts.is_empty() && !parts.contains(&"*")).then(|| Rc::new(parts));
        if result.params == 0 {
            (result.names, result.done) = (others, other_done);
            if let Some((text, amount, stored)) = got.clone() {
                // Only when the player's own input isn't in there too, because that says more.
                any = true;
                result.text = result.text.or(if text { Text::Maybe } else { Text::No });
                result.amount |= amount;
                result.done = Some(0);
                result.stored.extend(stored);
                result.after.clear();
            }
        }
        result.proven = proven.flatten().filter(|_| got.is_none());
        if filtered {
            (result.text, result.given) = (Text::No, Text::No);
            (result.amount, result.counts) = (false, false);
        } else if result.text != Text::No && joins && says_text {
            result.text = Text::Yes;
            result.given = if result.given == Text::No { Text::No } else { Text::Yes };
        }
        let mut stored: Vec<Key> = Vec::with_capacity(result.stored.len());
        for key in std::mem::take(&mut result.stored) {
            add(&mut stored, key);
        }
        result.stored = stored;
        // "a = mix(a) .. a" would double them each time.
        for calls in [&mut result.through, &mut result.after] {
            if calls.len() > 1 {
                let mut seen = Set::with_capacity_and_hasher(calls.len(), Default::default());
                calls.retain(|call| {
                    self.steps.tick();
                    seen.insert(Arc::as_ptr(call))
                });
            }
        }
        let is_near = result.through.len() <= MOST_CALLS;
        (any && is_near && (result.text != Text::No || result.amount)).then(|| Rc::new(result))
    }

    /// A value goes through the call at `index`, or comes out of it.
    fn pass_through(
        &self,
        index: At,
        outer: &Around<'a>,
        result: &mut Known<'a>,
        got: &mut Option<(bool, bool, Vec<Key>)>,
    ) {
        let (p, world) = (self.p, self.world());
        if let ("GetAttribute", Some(name), true) = (p.code(index), p.text(index + 2), outer.unknown) {
            let got = got.get_or_insert_with(Default::default);
            got.0 = true;
            let holder = Range { first: index - 2, last: index - 2 };
            let made = p.assigned.get(p.name(index - 2)).filter(|_| !p.is_part(index - 2)).unwrap_or(&holder);
            got.2.push(attribute_key(name, p.code(made.last) == "LocalPlayer"));
            return;
        }
        let call = p.call_at(index);
        if self.game.is_none() {
            result.through.push(call.clone());
            result.after.push(call.clone());
        }
        let found = world.candidates(&call, OWN);
        for id in found.iter() {
            if let Some(line) = world.record(*id).leak_line {
                result.leak = Some(Step { file: id.file, line });
            }
        }
        // "Mottos.get(player)" may hand out something that was stored earlier.
        let is_getter = if found.is_empty() {
            let is_other = match call.receiver {
                Some(holder) => {
                    holder == "self" || p.stands_for_module(p.receiver_of(index).unwrap_or(Name::word(holder)))
                }
                None => call.module.is_some(),
            };
            self.is_early && is_other && call.name != "new"
        } else {
            found.exact && found.len() == 1 && found[0].file == OWN && world.record(found[0]).gives
        };
        if is_getter && !looks_up(call.name) && !is_connect(call.name) && (outer.unknown || outer.amount) {
            let got = got.get_or_insert_with(Default::default);
            got.0 |= outer.unknown;
            got.1 |= outer.amount;
            let is_named = call.receiver.is_some() || found.len() == 1;
            let method = if is_named { Some(call.name) } else { None };
            got.2.push(getter_key(call.module.map(|module| module.word()).or(self.file.module), method));
        }
    }

    /// Where the condition ends that begins at "if" or "elseif".
    fn then_of(&self, index: At, last: At) -> At {
        let (p, mut depth) = (self.p, 0);
        for at in index + 1..=last {
            match p.code(at) {
                "if" if p.is_name(at) => depth += 1,
                "then" if depth == 0 => return at,
                "then" => depth -= 1,
                _ => {}
            }
        }
        index
    }

    /// The functions that get the value at `index` as an argument, in the value that begins at `first`. Maybe nothing of
    /// it comes back out.
    fn goes_into(&self, index: At, first: At) -> Vec<Asked<'a>> {
        let (p, mut all, mut at) = (self.p, Vec::new(), index);
        while all.len() < 6 {
            let open = p.outer_open(at);
            if open <= first {
                break;
            }
            let is_call = p.code(open) == "(" && p.is_name(open - 1) && !not_operand(p.code(open - 1));
            if is_call && !p.keeps_text(open - 1) && !self.is_filter(open - 1) {
                let before = p.arguments(open).iter().take_while(|range| range.last < index).count();
                all.push(Asked { call: p.call_at(open - 1), argument: before as At + 1, is_result: true });
            }
            at = open;
        }
        all
    }

    /// When the variable at `index`, or a field of it, has to be one of the names that the game knows.
    fn proven_at(&self, index: At, cursor: At, field: Option<&str>) -> Option<Proven<'a>> {
        let p = self.p;
        if p.code(cursor + 1) == "[" || field.is_some() && (cursor != index + 2 || p.code(index + 1) != ".") {
            return None;
        }
        let proof = p.proofs.at(p.place_of(index), field)?;
        // In a function that anybody can call, whoever calls it brings the list. A handler gets it from the player.
        p.proven(proof, |name| {
            let position = self.func.names.iter().position(|param| param.variable == name.variable);
            self.skip == 0 || position.is_none_or(|at| at < self.skip as usize)
        })
    }

    /// What the name at `index` brings into a value, if it can bring anything.
    fn use_of(&self, index: At, (first, last): (At, At), outer: &Around<'a>) -> Option<Used<'a>> {
        let p = self.p;
        let value = p.code(index);
        let mut known = self.from.get(&p.name(index)).cloned();
        let (mut field, mut last_field, mut cursor) = (None, "", index);
        while p.code(cursor + 1) == "." && p.is_name(cursor + 2) {
            cursor += 2;
            last_field = p.code(cursor);
            field = field.or(Some(last_field));
            if known.is_some() && player_like(last_field) {
                known = None; // request.player.Name comes from Roblox
            }
        }
        if let Some(whole) = &known {
            let part = p.text(cursor + 4).filter(|_| {
                whole.params != 0
                    && p.code(cursor + 1) == ":"
                    && gives_part(p.code(cursor + 2))
                    && p.code(cursor + 3) == "("
                    && p.code(cursor + 5) == ")"
            });
            if let Some(part) = part {
                last_field = part; // request:Get("amount")
                field = Some(part);
                cursor += 5;
            } else if let (Some(field), Some(parts)) = (field, &whole.parts) {
                if !parts.contains(&field) {
                    known = None;
                }
            }
        }
        // The place this value may have been kept in earlier, if it isn't the parameter itself.
        let mut finish = cursor;
        while p.code(finish + 1) == "[" && p.end_of(finish + 1) <= last {
            finish = p.end_of(finish + 1);
            while p.code(finish + 1) == "." && p.is_name(finish + 2) {
                finish += 2;
            }
        }
        let mut key: Option<Key> = None;
        let after = p.code(finish + 1);
        if after != "(" && (after != ":" || p.keeps_text(finish + 2)) && !not_data(value) {
            if finish > index {
                key = self.key_of(finish, false).map(|place| place.key);
            } else if known.is_none()
                && value != "..."
                && p.function_of(index).is_none()
                && !p.aliases.contains(p.name(index))
            {
                if p.fills.contains(p.name(index)) {
                    key = Some(self.list_key(index));
                } else if p.top_locals.contains(p.name(index)) && !self.declared.contains(&p.name(index)) {
                    key = Some(format!("${value}").into());
                }
            }
        }
        let known = match (known, &key) {
            (Some(known), _) => known,
            (None, Some(key)) => Rc::new(Known {
                text: if p.says_text(key) { Text::Yes } else { Text::Maybe },
                amount: true,
                names: vec![p.name(index)],
                field: true,
                ..Known::default()
            }),
            (None, None) => return None,
        };
        // A comparison gives yes or no, not the value itself.
        let is_equal = |at: At| matches!(p.code(at), "==" | "~=");
        if is_equal(finish + 1) || is_equal(index - 1) {
            return None;
        }
        let mut text = known.text;
        let is_choice = p.names_choice(field.unwrap_or(value)) || p.names_choice(last_field);
        if is_choice && text == Text::Yes {
            text = Text::Maybe;
        }
        if let (Text::Maybe, Some(field), false) = (text, field, is_choice) {
            if is_object_field(last_field) && self.checked.type_of(p.name(index), value) != "table" {
                text = Text::No;
            } else if p.names_text(field) || p.names_text(last_field) {
                text = Text::Yes;
            }
        }
        let mut is_words = false;
        let is_text = p.is_text_at(cursor);
        if self.checked.has_types() {
            let path: String = (index..=cursor).map(|at| p.value(at)).collect();
            let asked = self.checked.type_of(p.name(index), &path);
            // Text is no amount, but tonumber(text) is one.
            is_words = asked == "string" && p.code(index - 1) != "(";
            // What holds in this place counts more than what the function asks somewhere.
            match is_text.map_or(asked, |is_text| if is_text { "string" } else { "number" }) {
                "string" if text != Text::No && !is_choice => text = Text::Yes,
                "number" | "boolean" => text = Text::No,
                _ => {}
            }
        } else if is_text == Some(false) {
            text = Text::No;
        }
        // text:len() and amount * 2
        let is_sum = |at: At| matches!(p.code(at), "+" | "-" | "*" | "/" | "//" | "%" | "^");
        if after == ":" && measures(p.code(finish + 2)) || is_sum(finish + 1) || is_sum(index - 1) {
            text = Text::No;
        }
        let is_clean = |field: &str| {
            let cleaned = known.cleaned.iter().flat_map(|cleaned| cleaned.iter());
            cleaned.into_iter().any(|(part, how)| *part == field && matches!(how, How::Certain))
        };
        if p.flow.functions.is_empty()
            && known.names.iter().any(|name| self.checked.bits_at(p, *name, index) & IS_LISTED != 0)
            || field.is_some_and(is_clean)
            || text == Text::Yes && !outer.text
            || text == Text::Maybe && !outer.unknown
            // "name and 5" is 5, or no text at all.
            || p.is_name(finish + 1) && p.code(finish + 1) == "and"
        {
            text = Text::No;
        }
        let mut proven = None;
        if text != Text::No {
            proven = self.proven_at(index, cursor, field).or_else(|| known.proven.clone());
            let into = self.goes_into(index, first);
            if !into.is_empty() {
                let mut all = proven.map_or_else(|| vec![Vec::new()], |proven| proven.to_vec());
                all.iter_mut().for_each(|asked| asked.extend(into.iter().cloned()));
                proven = all.iter().all(|asked| asked.len() <= MOST_ASKED).then(|| Arc::new(all));
            }
            let is_certain =
                |proven: &Proven<'a>| proven.is_empty() || !self.is_early && self.world().is_proven(Some(proven), OWN);
            if proven.as_ref().is_some_and(is_certain) {
                (text, proven) = (Text::No, None);
            }
        }
        // "item.Price.Value" is only trustworthy if the item is a real object, not a table made to look like one.
        let sent = last_field == "Value" && known.params != 0;
        let is_real = sent && self.checked.object_at.get(&p.name(index)).is_some_and(|at| *at < index);
        let is_indexed = p.code(cursor + 1) == "[";
        let amount = known.amount
            && outer.amount
            && !is_words
            && !is_real
            && p.code(cursor + 1) != ":"
            && (!is_indexed || key.is_some());
        if text == Text::No && !amount {
            return None;
        } else if text != Text::No && outer.is_text {
            text = Text::Yes;
        }
        Some(Used { known, key, text, amount, field, is_indexed, sent, proven, is_choice })
    }

    // What happens to the values ----------------------------------------------------------------

    fn checks_of(&self, known: &Known<'a>, index: At) -> Checks<'a> {
        let mut all = Checks { bits: known.done.unwrap_or(0), open: None };
        for name in &known.names {
            let Some(check) = self.checked.names.get(name) else { continue };
            let bits = self.checked.bits_at(self.p, *name, index);
            if check.open.is_some() {
                all.open = if bits & IS_CLOSED != 0 { None } else { check.open.clone() };
            }
            let is_object = self.checked.object_at.get(name).is_none_or(|at| *at < index);
            all.bits |= if is_object { bits } else { bits & !IS_OBJECT };
        }
        all
    }
    /// Whether the server never gets to this place: `if IS_SERVER then ... return end` stands before it, or
    /// `if RunService:IsClient() then` around it.
    fn is_for_devices(&self, index: At) -> bool {
        let (p, func) = (self.p, self.func);
        if !p.mentions.contains("IsServer") && !p.mentions.contains("IsClient") {
            return false;
        }
        // The question that the condition behind "if" asks, if it is only that.
        let asks = |start: At| {
            let (mut at, mut is_true) = (start + 1, true);
            if p.code(at) == "not" {
                (at, is_true) = (at + 1, false);
            }
            let last = (at..index).find(|at| p.code(*at) == "then")? - 1;
            let last = if at == last { p.assigned.get(p.name(at))?.last } else { last };
            match (p.code(last - 2), p.code(last)) {
                ("IsServer", ")") => Some(is_true),
                ("IsClient", ")") => Some(!is_true),
                _ => None,
            }
        };
        let around = p.conditions(index).into_iter().filter(|(start, _)| func.holds(*start));
        if around.into_iter().any(|(start, is_true)| asks(start).is_some_and(|is_server| is_server != is_true)) {
            return true;
        }
        let mut at = func.first;
        while at < index {
            let is_block =
                matches!(p.code(at), "if" | "for" | "while" | "do" | "function" | "repeat" | "(" | "{" | "[");
            let end = if is_block { p.end_of(at) } else { at };
            if p.code(at) == "if" && end < index && asks(at) == Some(true) && self.leaves(at, end) {
                return true;
            }
            at = end.max(at) + 1;
        }
        false
    }

    /// Whether what is between "if" and "end" has no "else", and ends with "return".
    fn leaves(&self, start: At, end: At) -> bool {
        let p = self.p;
        let (mut at, mut last) = (start + 1, "");
        while at < end {
            let is_block =
                matches!(p.code(at), "if" | "for" | "while" | "do" | "function" | "repeat" | "(" | "{" | "[");
            match p.code(at) {
                "else" | "elseif" => return false,
                word if p.starts_statement(at) => last = word,
                _ => {}
            }
            at = if is_block { p.end_of(at).max(at) + 1 } else { at + 1 };
        }
        last == "return"
    }
    fn show(&mut self, index: At, known: &Value<'a>) {
        // What a device puts on its own screen isn't what the server does with a message.
        if known.params != 0 && self.is_for_devices(index) {
            return;
        }
        self.found.shows.push(Show { index, known: known.clone(), maybe: false, to: None });
    }
    fn amount(&mut self, index: At, known: &Value<'a>, need: Need, keyed: bool) {
        let need = if known.sent { Need::Object } else { need };
        if known.amount && !self.checks_of(known, index).covers(need) {
            self.found.amounts.push(Amount { index, known: known.clone(), need, keyed });
        }
    }
    fn store(&mut self, index: At, place: Option<Place>, known: Option<&Value<'a>>) {
        let (Some(place), Some(known)) = (place, known) else { return };
        if known.params == 0 {
            return;
        }
        let mut known = known.clone();
        if known.text == Text::Maybe && place.param.is_none() && self.p.says_text(&place.key) {
            Rc::make_mut(&mut known).text = Text::Yes;
        }
        let checks = self.checks_of(&known, index);
        self.found.stores.push(Store { index, place, known, checks });
    }
    /// Something the player picked is put away: { target = structure } or job.target = structure
    fn keep(&mut self, index: At, key: Option<Key>, last: At) {
        let Some(key) = key else { return };
        if let (Some(picked), true) = (self.is_chosen(last), self.p.code(last) != ")") {
            let is_owned = self.checked.is_owned(self.p, self.root_of(last), index);
            self.found.keeps.push(Keep { index, key, picked, is_owned });
        }
    }

    /// "if count > self.left then return end": is this amount compared with the thing it is taken from?
    fn is_balance(&self, known: &Known, balance: &str) -> bool {
        let (p, func) = (self.p, self.func);
        let look = |at: At, step: At| {
            let (mut is_known, mut is_balance, mut cursor) = (false, false, at + step);
            while cursor > func.first && cursor < func.last && (cursor - at).abs() < 14 {
                let name = if p.is_name(cursor) { p.code(cursor) } else { "" };
                if not_operand(name) && name != "or" {
                    break;
                }
                is_known = is_known || p.is_name(cursor) && known.names.contains(&p.name(cursor));
                is_balance = is_balance || name == balance;
                cursor += step;
            }
            (is_known, is_balance)
        };
        (func.first..=func.last).any(|at| {
            matches!(p.code(at), "<" | ">" | "<=" | ">=") && {
                let (left, right) = (look(at, -1), look(at, 1));
                left.0 && right.1 || left.1 && right.0
            }
        })
    }

    /// Is this name inside a smaller function that ends before the script checks that it worked?
    fn may_keep_old(&self, index: At) -> bool {
        let p = self.p;
        let is_inside = |other: &&Func| other.start > self.func.start && other.start < index && other.last > index;
        let Some(inner) = p.real_functions().iter().rev().find(is_inside) else { return false };
        if !p.function_at(inner.start).is_some_and(|number| p.runs_in_place(number)) {
            return false;
        }
        let near = inner.last + 1..=(inner.last + 30).min(self.func.last);
        let at = near.into_iter().find(|at| p.code(*at) == "return");
        at.is_none_or(|at| !matches!(p.code(at - 1), "then" | ")") && p.kind(at - 1) != Some(Kind::Text))
    }

    fn run(&mut self) {
        let (p, func) = (self.p, self.func);
        let is_main = self.number == p.main();
        let mut index = func.first - 1;
        while index < func.last {
            index += 1;
            if let (true, Some(inner)) = (is_main, p.function_at(index)) {
                index = p.functions[inner].last;
                continue;
            }
            let value = p.code(index);
            let is_name = p.is_name(index);
            if value == "=" && p.in_table(index) {
                self.table_part(index);
            } else if matches!(value, "=" | "..=" | "+=" | "-=" | "*=") {
                self.assign(index);
            } else if value == "for" && is_name {
                self.loop_over(index);
            } else if value == "return"
                && !is_main
                && (self.skip == 0 || self.file.records[self.number].own & facts::FILTERS != 0)
            {
                self.give_back(index);
            } else if p.code(index + 1) == "(" {
                let is_call = is_name && p.function_at(index - 1).is_none() && p.code(index - 1) != "function";
                let is_picked = || value == "]" && p.open_of(index).is_some_and(|open| p.is_name(open - 1));
                if is_call || is_picked() {
                    self.call(index);
                }
            }
        }
    }

    /// create("TextLabel", { Text = text }) or table.insert(queue, { message = text })
    fn table_part(&mut self, index: At) {
        let p = self.p;
        let (is_name, name) = (p.is_name(index - 1), p.code(index - 1));
        if !is_name && name != "]" {
            return;
        }
        let Some(range) = p.first_value(index + 1, self.func.last) else { return };
        if is_name && !not_stored(name) {
            self.keep(index, Some(name.into()), range.last);
        }
        let Some(known) = self.classify(range) else { return };
        let change = |at: At| match p.code(at) {
            "-" => Some(Need::Sign),
            "+" => Some(Need::Limit),
            _ => None,
        };
        let module_is_money = || {
            let words = ["wallet", "purse", "bank", "economy"];
            self.file.module.is_some_and(|module| has_any(module, &words) || is_money(module))
        };
        let mut need = None;
        if known.amount && is_name && is_money(name) {
            // { coins = state.coins + action.amount }
            need = (range.first + 1..range.last)
                .filter(|at| p.code(*at) == name && p.code(at - 1) == ".")
                .find_map(|at| change(at + 1));
        } else if let (true, false, Some(first)) = (known.amount, is_name, p.open_of(index - 1)) {
            // In a script about wallets: { [action.userId] = state[action.userId] + worth }
            if module_is_money() {
                let size = index - 1 - first;
                let is_same = |at: &At| {
                    p.code(*at) == "]"
                        && p.open_of(*at).is_some_and(|open| {
                            at - open == size && (1..size).all(|step| p.code(first + step) == p.code(open + step))
                        })
                };
                need = (range.first + 1..range.last).filter(is_same).find_map(|at| change(at + 1));
            }
        }
        if let Some(need) = need {
            self.amount(index, &known, need, false);
        }
        if name == "Text" && known.text == Text::Yes {
            if self.is_label(index) {
                self.show(index, &known);
            }
        } else if is_name && !not_stored(name) && known.params != 0 && !self.is_only_encoded(index) {
            self.store(index, Some(Key::from(name).into()), Some(&known));
        }
    }

    /// The bracket around a place.
    fn bracket_around(&self, index: At) -> At {
        let (p, mut open) = (self.p, index - 1);
        while open > 0 && !matches!(p.code(open), "{" | "(" | "[") {
            open = p.open_of(open).unwrap_or(open) - 1;
        }
        open
    }

    /// Whether the table around a field is only made to send it to a website: http:JSONEncode({ content = text }). Then no
    /// script reads the field from there.
    fn is_only_encoded(&self, index: At) -> bool {
        let p = self.p;
        let is_given = |at: At| {
            let bracket = self.bracket_around(at);
            p.code(bracket) == "(" && encodes(p, bracket - 1)
        };
        let mut open = self.bracket_around(index);
        // { embeds = { { title = text } } }
        while p.code(open) == "{" && p.code(self.bracket_around(open)) == "{" {
            open = self.bracket_around(open);
        }
        let holder = open - 2;
        if p.code(open) != "{" {
            return false;
        } else if p.code(open - 1) != "=" {
            return is_given(open);
        } else if !p.is_name(holder) || p.is_part(holder) || p.code(holder - 1) != "local" {
            return false;
        }
        let name = p.name(holder);
        let mut uses = (p.end_of(open)..=self.func.last).filter(|at| p.name(*at) == name && p.is_name(*at)).peekable();
        uses.peek().is_some()
            && uses.all(|at| matches!(p.code(at + 1), "." | "[") || matches!(p.code(at + 1), ")" | ",") && is_given(at))
    }

    /// Whether the table around a field describes something on screen: New "TextLabel" { ... }, create("TextLabel", { ... }),
    /// or a table with a color for its text. Others only have a field of that name: Command.new({ Text = text }).
    fn is_label(&self, index: At) -> bool {
        let p = self.p;
        let mut open = index - 1;
        while open > 0 && !matches!(p.code(open), "{" | "(" | "[") {
            let first = p.open_of(open);
            open = first.unwrap_or(open) - 1;
        }
        // Fields of the same table, not of the ones inside it.
        let (mut at, last) = (open + 1, p.end_of(open));
        while at < last {
            if p.code(at + 1) == "=" && is_look(p.code(at)) {
                return true;
            }
            at = if matches!(p.code(at), "{" | "(" | "[") { p.end_of(at).max(at) + 1 } else { at + 1 };
        }
        let mut before = open - 1;
        if p.code(before) == ")" || p.text(before).is_some() {
            return true;
        }
        let is_first = p.code(before) == "(";
        if !is_first && p.code(before) != "," {
            return false;
        }
        while before > 0 && !matches!(p.code(before), "{" | "(" | "[") {
            before = p.open_of(before).unwrap_or(before) - 1;
        }
        if p.code(before) != "(" {
            return false;
        }
        let maker = p.code(before - 1).to_ascii_lowercase();
        if is_first {
            has_any(&maker, &["label", "text", "button", "element", "create"])
        } else {
            maker != "insert"
        }
    }

    fn assign(&mut self, index: At) {
        let (p, func) = (self.p, self.func);
        // Find every name on the left, so "local a, b = x, y" is matched up correctly.
        let mut first = index - 1;
        while p.is_name(first) && p.code(first - 1) == "," && p.is_name(first - 2) {
            first -= 2;
        }
        let is_local = p.code(first - 1) == "local";
        let ranges = p.values(index + 1, func.last);
        for (position, target) in (first..index).step_by(2).enumerate() {
            let range = ranges.get(position).or(ranges.last()).copied();
            // With "local player, text = ..." the first one is the player Roblox passes in.
            let is_player = range.is_some_and(|range| p.single(range) == "...")
                && func.param(1) == "..."
                && position == 0
                && self.skip > 0;
            let known = range.filter(|_| !is_player).and_then(|range| self.classify(range));
            let open = if p.code(target) == "]" { p.open_of(target) } else { None };
            if open.is_some() || p.code(target - 1) == "." {
                self.assign_part(index, target, open, range, known);
            } else if p.is_name(target) {
                self.assign_name(index, target, is_local, range, known);
            }
        }
    }

    fn assign_name(
        &mut self,
        index: At,
        target: At,
        is_local: bool,
        range: Option<Range>,
        mut known: Option<Value<'a>>,
    ) {
        let p = self.p;
        let name = p.name(target);
        if p.code(index) != "=" {
            if let (Some(known), false) = (known, self.from.contains_key(&name)) {
                self.from.insert(name, known);
            }
            return;
        }
        if is_local && range.is_some_and(|range| matches!(p.code(range.first), "{" | "setmetatable")) {
            self.made_here.insert(name);
        } else {
            self.made_here.remove(&name);
        }
        if is_local {
            self.declared.insert(name);
        } else if p.top_locals.contains(name) && !self.declared.contains(&name) {
            self.store(index, Some(Key::from(format!("${}", name.text)).into()), known.as_ref());
        }
        if let Some(known) = &mut known {
            // What the code checks about the new name counts for this value as well.
            add(&mut Rc::make_mut(known).names, name);
        }
        let before = self.from.get(&name).filter(|before| before.text != Text::No).cloned();
        // "if type(value) == "number" then value = tostring(value) end" says nothing about a value that is a text.
        let is_other_kind =
            |range: Range| (range.first..=range.last).any(|at| p.name(at) == name && p.is_text_at(at) == Some(false));
        let is_kept = before.is_some() && !is_local && range.is_some_and(is_other_kind);
        match known {
            Some(mut known) => {
                if let (true, Text::No, Some(before)) = (is_kept, known.text, &before) {
                    let changed = Rc::make_mut(&mut known);
                    (changed.text, changed.given) = (before.text, before.given);
                }
                self.from.insert(name, known);
            }
            None if is_kept || before.is_some() && self.may_keep_old(index) => {}
            None => _ = self.from.remove(&name),
        }
        match range.and_then(|range| self.is_chosen(range.last)) {
            Some(picked) => self.chosen.insert(name, picked),
            None => self.chosen.remove(&name),
        };
        match range.and_then(|range| self.kept_as(range.last)) {
            Some(key) => _ = self.kept.insert(name, key),
            None => _ = self.kept.remove(&name),
        }
    }

    /// A property: label.Text, label["Text"] or data[stat].
    fn assign_part(&mut self, index: At, target: At, open: Option<At>, range: Option<Range>, known: Option<Value<'a>>) {
        let (p, value) = (self.p, self.p.code(index));
        let is_set = value == "=";
        let name = match open {
            Some(open) if open + 2 == target => p.text(open + 1).unwrap_or(""),
            Some(_) => "",
            None => p.code(target),
        };
        let is_first = open.is_none() && p.code(target - 3) != ".";
        let holder = if is_first { p.name(target - 2) } else { Name::word("") };
        if let (Some(range), None, true) = (range, open, is_set) {
            if name == "Value" {
                self.keep(index, self.key_of(target, false).map(|place| place.key), range.last);
            } else if !not_stored(name) {
                self.keep(index, Some(name.into()), range.last);
            }
        }
        if name == "Value" && p.is_name(target - 2) {
            if let Some(picked) = self.chosen.get(&holder).cloned() {
                self.found.values.push(Harmed { index, picked, key: None });
            }
        }
        // "action.name = Filter.clean(action.name)" makes only that part safe.
        if is_set && !holder.text.is_empty() && has(name, util::TEXT) {
            if let Some(owner) = self.from.get_mut(&holder).filter(|owner| owner.params != 0) {
                let mut cleaned = owner.cleaned.as_ref().map_or_else(Vec::new, |cleaned| cleaned.to_vec());
                cleaned.retain(|(part, _)| *part != name);
                match &known {
                    Some(known) if known.given != Text::No => {
                        if !known.through.is_empty() {
                            cleaned.push((name, How::By(known.through.clone())));
                        }
                    }
                    _ => cleaned.push((name, How::Certain)),
                }
                Rc::make_mut(owner).cleaned = Some(Arc::new(cleaned));
            }
        }
        if let Some(known) = known.as_ref().filter(|known| is_set && known.params != 0) {
            self.fill(target, known);
        }
        if let Some(known) = &known {
            if matches!(value, "=" | "..=") {
                if self.is_own_object(target - 2) {
                    self.store(index, self.key_of(target, true), Some(known));
                } else if name == "Text" && known.text != Text::No
                    || name == "Name" && known.text == Text::Yes && self.is_team(target - 2)
                    || name == "DisplayName" && known.text == Text::Yes
                    || name == "Value" && known.text == Text::Yes && !self.is_in_script(target)
                {
                    self.show(index, known);
                } else {
                    self.store(index, self.key_of(target, true), Some(known));
                }
            }
            if let (true, true, Some(range)) = (known.amount, value != "..=", range) {
                self.change(index, target, open, range, name, known);
            }
        }
        if open.is_some() {
            return;
        }
        let picked = self.is_chosen(target - 2);
        if let ("Health", Some(picked)) = (name, &picked) {
            if !self.picks_own(picked.params, index) {
                self.found.hits.push(Harmed { index, picked: picked.clone(), key: None });
            }
        } else if let ("Parent", Some(range)) = (name, range) {
            let key = self.kept_as(target - 2);
            let is_backpack = |at: At| {
                let place = p.value(at);
                matches!(place, "Backpack" | "StarterGear")
                    || p.is_name(at)
                        && (place.eq_ignore_ascii_case("backpack") || p.paths.get(p.name(at)) == Some(&"Backpack"))
            };
            if (picked.is_some() || key.is_some()) && (range.first..=range.last).any(is_backpack) {
                self.found.items.push(Harmed { index, picked: picked.unwrap_or_default(), key });
            }
        }
    }

    /// Is this a table that the script made for one of its classes, and nothing on screen?
    /// function Footer.new(text) local self = setmetatable({}, Footer) self.Text = text
    fn is_own_object(&self, at: At) -> bool {
        let p = self.p;
        let is_made = || p.assigned.get(p.name(at)).is_some_and(|value| p.code(value.first) == "setmetatable");
        p.is_name(at) && !p.is_part(at) && (p.code(at) == "self" || is_made())
    }

    /// "script.Title.Value": nobody else sees what is in a script, unless it is read there.
    fn is_in_script(&self, target: At) -> bool {
        let first = self.p.path_start(target);
        self.p.code(first) == "script" && self.p.code(first + 2) != "Parent"
    }

    /// Is this a team? The player list shows everybody its name: player.Team, game:GetService("Teams").Red
    fn is_team(&self, index: At) -> bool {
        let p = self.p;
        if p.code(index) == "Team" && p.is_part(index) && super::util::is_player_name(p.code(index - 2)) {
            return true;
        }
        let end = p.open_of(index).filter(|_| p.code(index) == "]").map_or(index, |open| open - 1);
        let first = p.path_start(end);
        let is_service = |at: At| match p.code(at) {
            "Teams" => p.is_part(at) && at == first + 2 && p.code(first) == "game",
            ")" => p.text(at - 1) == Some("Teams") && p.code(at - 3) == "GetService",
            _ => p.paths.get(p.name(at)) == Some(&"Teams") && at == first,
        };
        let last = if end == index { index.saturating_sub(2) } else { end };
        (first..=last).any(is_service)
    }

    /// "self.fields[key] = value" puts it in a table that was made here.
    fn fill(&mut self, target: At, known: &Value<'a>) {
        let p = self.p;
        let (mut at, mut part) = (target, "*");
        loop {
            if let ("]", Some(open)) = (p.code(at), p.open_of(at)) {
                (part, at) = ("*", open - 1);
            } else if p.is_name(at) && p.code(at - 1) == "." {
                (part, at) = (p.code(at), at - 2);
            } else {
                break;
            }
        }
        let holder = p.name(at);
        if !self.made_here.contains(&holder) {
            return;
        }
        let mut whole = (**known).clone();
        let mut parts = Some(Vec::new());
        if let Some(before) = self.from.get(&holder) {
            if before.params == 0 || !known.through.is_empty() || !before.through.is_empty() {
                return;
            }
            whole = (**before).clone();
            whole.params |= known.params;
            whole.text = before.text.or(known.text);
            whole.given = before.given.or(known.given);
            whole.amount |= known.amount;
            whole.counts |= known.counts;
            whole.done = None;
            whole.proven = None;
            parts = before.parts.as_ref().map(|parts| parts.to_vec());
        }
        (whole.names, whole.field, whole.fields) = (vec![holder], true, vec!["*"]);
        whole.parts = parts.filter(|_| part != "*").map(|mut parts| {
            add(&mut parts, part);
            Rc::new(parts)
        });
        self.from.insert(holder, Rc::new(whole));
    }

    /// An amount is written to a property, which may be a player's money.
    fn change(&mut self, index: At, target: At, open: Option<At>, range: Range, name: &str, known: &Value<'a>) {
        let (p, value) = (self.p, self.p.code(index));
        let adds = value != "=";
        let mut money = name == "Health" || is_money(name);
        let mut keyed = false;
        if let Some(open) = open {
            let key = p.name(open + 1);
            money = money || p.path_is_money(open - 1) || adds && self.skip > 0 && self.chosen.contains_key(&key);
            // "profile[key] = profile[key] + amount" is about money if the caller says so.
            if !money && p.is_name(open + 1) && open + 2 == target && self.func.has_param(key).is_some() {
                (money, keyed) = (self.skip == 0, true);
            }
        } else if name == "Value" {
            money = money || p.path_is_money(target - 1);
        }
        let takes_away = value == "-="
            || (range.first..=range.last).any(|at| p.code(at) == "-" && self.from.contains_key(&p.name(at + 1)));
        if !money && takes_away {
            money = self.is_balance(known, open.map_or(name, |open| p.code(open - 1)));
        }
        if money {
            self.amount(index, known, if takes_away { Need::Sign } else { Need::Limit }, keyed);
        }
    }

    /// "for _, line in data.lines do": what comes out is still player input.
    fn loop_over(&mut self, index: At) {
        let p = self.p;
        let (mut cursor, mut names) = (index + 1, Vec::new());
        while p.is_name(cursor) && p.code(cursor) != "in" {
            names.push(p.name(cursor));
            cursor += if p.code(cursor + 1) == "," { 2 } else { 1 };
        }
        if p.code(cursor) != "in" {
            return;
        }
        let mut last = cursor + 1;
        while last < self.func.last && p.code(last + 1) != "do" {
            last += 1;
        }
        let known = self.classify(Range { first: cursor + 1, last });
        let mut picked = self.is_chosen(last);
        let mut marks = String::new();
        if let (")", Some(open)) = (p.code(last), p.open_of(last)) {
            if p.is_name(open - 1) && looks_for(p.code(open - 1)) {
                marks.extend(p.arguments(open).into_iter().filter_map(|range| self.mark_of(range)));
                picked = None;
            }
        }
        let count = names.len();
        for (at, name) in names.into_iter().enumerate() {
            self.declared.insert(name);
            match picked.clone() {
                Some(picked) => self.chosen.insert(name, picked),
                None => self.chosen.remove(&name),
            };
            if marks.is_empty() {
                self.kept.remove(&name);
            } else {
                self.kept.insert(name, Cow::Owned(marks.clone()));
            }
            // for place, item in list do: the place says nothing of what is in the list, if the player didn't send the list.
            let is_place = |known: &Known| at == 0 && count > 1 && (self.skip == 0 || known.params == 0);
            match &known {
                Some(known) => {
                    let (text, given) = if is_place(known) { (Text::No, Text::No) } else { (known.text, known.given) };
                    let known = Known {
                        text,
                        given,
                        field: true,
                        fields: Vec::new(),
                        parts: None,
                        cleaned: None,
                        sent: false,
                        done: None,
                        leak: None,
                        proven: None,
                        ..(**known).clone()
                    };
                    self.from.insert(name, Rc::new(known));
                }
                None => _ = self.from.remove(&name),
            }
        }
    }

    fn give_back(&mut self, index: At) {
        let (p, func) = (self.p, self.func);
        let known: Vec<_> = p.values(index + 1, func.last).into_iter().map(|range| self.classify(range)).collect();
        if self.skip == 0 {
            let typed = known.iter().flatten().filter(|known| known.given != Text::No);
            self.file.records[self.number].returns |= typed.fold(0, |all, known| all | known.params);
        }
        let Some(known) = known.into_iter().next().flatten() else { return };
        let line = p.line(index);
        if self.skip == 0 && p.returns_from.get(&index) == Some(&self.number) {
            if !known.stored.is_empty() {
                self.file.records[self.number].gives = true;
                let name = if self.file.whole == Some(self.number) { None } else { func.name };
                let key = getter_key(p.module, name);
                for stored in &known.stored {
                    let does = Does::Return { key: key.clone() };
                    let reader = Reader { line, through: known.after.clone(), does, proven: known.proven.clone() };
                    self.file.readers.entry(stored).push(Arc::new(reader));
                }
            }
            if known.through.iter().all(|call| call.argument.is_none()) {
                let done = self.checks_of(&known, index).bits & (HAS_LIMIT | HAS_SIGN);
                let all = &mut self.file.records[self.number].back;
                for param in each_param(known.params) {
                    if let Some((_, before)) = all.iter_mut().find(|(at, _)| *at == param) {
                        before.done &= done;
                        before.text = if before.text == Text::Yes { Text::Yes } else { known.given.or(before.text) };
                        before.amount |= known.counts;
                        match (&mut before.parts, &known.parts) {
                            (Some(parts), Some(more)) => more.iter().for_each(|part| add(parts, part)),
                            _ => before.parts = None,
                        }
                    } else {
                        let back = Back {
                            text: known.given,
                            amount: known.counts,
                            done,
                            stored: known.stored.clone(),
                            parts: known.parts.as_ref().map(|parts| parts.to_vec()),
                        };
                        all.push((param, back));
                    }
                }
            }
        }
        // "if not ok then return text end": the filter failed, so the raw text comes out.
        let record = &mut self.file.records[self.number];
        if record.own & facts::FILTERS == 0 || record.leak_line.is_some() || known.text == Text::No || known.params == 0
        {
            return;
        }
        let mut is_empty_check = false;
        if p.code(index - 1) == "then" {
            for at in (func.first.max(index - 20)..index).rev() {
                is_empty_check = is_empty_check || p.code(at) == "#" || p.text(at).is_some();
                if p.code(at) == "if" {
                    break;
                }
            }
        }
        if !is_empty_check {
            record.leak_line = Some(line);
            self.p.filters.borrow_mut().clear();
            self.filters.borrow_mut().clear();
        }
    }

    fn call(&mut self, index: At) {
        let (p, func) = (self.p, self.func);
        let value = p.code(index);
        let arguments = p.arguments(index + 1);
        let is_method = p.code(index - 1) == ":";
        if is_method {
            self.harm(index, &arguments);
        }
        if is_method && matches!(value, "FireAllClients" | "FireClient" | "SetAttribute") {
            self.send(index, &arguments);
        } else if let (true, "TakeDamage", Some(range)) = (is_method, value, arguments.first()) {
            if let Some(known) = self.classify(*range) {
                self.amount(index, &known, Need::Limit, false);
            }
        } else if value == "insert" && p.code(index - 2) == "table" && arguments.len() >= 2 {
            let (list, last) = (arguments[0].last, arguments[arguments.len() - 1]);
            let place = p.is_name(list).then(|| self.list_key(list).into());
            let known = self.classify(last);
            if let Some(known) = known.as_ref().filter(|known| known.params != 0) {
                self.fill(list, known);
            }
            self.store(index, place, known.as_ref());
        } else if !p.keeps_text(index) && !self.is_for_devices(index) {
            let call = p.call_at(index);
            let to_self = self.sends_back(index, &arguments);
            let mut whose = None;
            for (position, range) in (1..).zip(&arguments) {
                // "..." fills this argument and the ones after it. The first is the player if it comes from Roblox.
                let is_rest = p.single(*range) == "...";
                let start = position + At::from(is_rest && func.param(1) == "..." && self.skip > 0);
                let finish = position + if is_rest { 6 } else { 0 };
                if let Some(mut known) = self.classify(*range) {
                    if to_self {
                        let known = Rc::make_mut(&mut known);
                        (known.text, known.given) = (Text::No, Text::No);
                    }
                    let checks = self.checks_of(&known, index);
                    for argument in start..=finish {
                        let (call, known, checks) = (call.clone(), known.clone(), checks.clone());
                        let whose = whose.get_or_insert_with(|| self.whose(index, &arguments)).clone();
                        self.found.passes.push(Pass { index, call, argument, known, checks, whose });
                    }
                }
                if let Some(picked) = self.is_chosen(range.last) {
                    let root = self.root_of(range.last);
                    let proof = self.checked.names.get(&root).cloned().unwrap_or_default();
                    let owner = if self.checked.is_owned(p, root, index) { HAS_OWNER } else { 0 };
                    let checks = Checks { bits: self.checked.bits_at(p, root, index) | owner, open: proof.open };
                    for argument in start..=finish {
                        let (call, picked, checks) = (call.clone(), picked.clone(), checks.clone());
                        self.found.picks.push(Pick { index, call, argument, picked, checks });
                    }
                }
            }
        }
    }

    /// "if entity.Owner ~= player then return end", for something that was chosen with the same values.
    fn picks_own(&self, params: Params, index: At) -> bool {
        let mut chosen = self.chosen.iter().filter(|(_, by)| by.params & params != 0);
        chosen.any(|(name, _)| self.checked.is_owned(self.p, *name, index))
    }

    /// Is this the very thing that a player sent, or a part of a table that they sent, and not something that the
    /// server looked up with it? "local thing = sent", "data.thing"
    fn is_sent(&self, last: At) -> bool {
        let (p, mut at) = (self.p, last);
        for _ in 0..4 {
            while p.is_name(at) && p.code(at - 1) == "." {
                at -= 2;
            }
            if !p.is_name(at) || p.is_part(at) {
                return false;
            }
            if let Some(position) = self.func.has_param(p.name(at)) {
                return at == last || self.skip > 0 && position > self.skip;
            }
            let Some(value) = p.assigned.get(p.name(at)).filter(|_| self.declared.contains(&p.name(at))) else {
                return false;
            };
            let is_path = |at: At| p.is_name(at) || p.code(at) == ".";
            if value.first == value.last && p.code(value.last) == "..." {
                return self.skip > 0;
            } else if !(value.first..=value.last).all(is_path) {
                return false;
            }
            at = value.last;
        }
        false
    }

    /// "if data.thing:GetAttribute("Owner") == player.UserId then", for the path that ends at `last`.
    fn asks_about(&self, last: At) -> bool {
        let (p, func) = (self.p, self.func);
        let first = p.chain_start(last);
        let is_path = |at: At| (0..=last - first).all(|step| p.code(at + step) == p.code(first + step));
        let ifs = (func.first..first).filter(|at| matches!(p.code(*at), "if" | "elseif"));
        ifs.into_iter().any(|start| {
            let end = (start..first).find(|at| p.code(*at) == "then").unwrap_or(first);
            let mut inside = start + 1..end;
            inside.clone().any(is_path)
                && inside.clone().any(|at| p.name(at) == func.param_name(1))
                && inside.any(|at| matches!(p.code(at), "==" | "~="))
        })
    }

    /// target:Destroy(), target:Kick(), target:TakeDamage(5), or a mark that tells another script to do it.
    fn harm(&mut self, index: At, arguments: &[Range]) {
        let (p, func) = (self.p, self.func);
        let value = p.code(index);
        let holder = if p.is_name(index - 2) { p.name(index - 2) } else { Name::word("") };
        let is_delete = deletes(value);
        let deleted = if is_delete && p.code(index - 3) != "." {
            holder
        } else if value == "AddItem" && !is_delete {
            arguments.first().map_or(Name::word(""), |range| p.single_name(*range))
        } else {
            Name::word("")
        };
        let picked = self.chosen.get(&deleted).cloned();
        let is_owned = |tracer: &Self, name: Name<'a>| tracer.checked.is_owned(p, name, index);
        let is_sent = is_delete && self.is_sent(index - 2) && !self.asks_about(index - 2);
        let picked = if is_sent { picked.or_else(|| self.is_chosen(index - 2)) } else { picked };
        let is_all = is_sent || func.has_param(deleted).is_some();
        let root = if is_sent { self.root_of(index - 2) } else { deleted };
        if let (Some(picked), false, true) = (picked, is_owned(self, root), is_all) {
            self.found.deletes.push(Harmed { index, picked, key: None });
        } else if is_delete {
            if let Some(key) = self.kept_as(index - 2) {
                let is_checked = if key.starts_with('&') {
                    self.compares_owner()
                } else {
                    self.file.records[self.number].own & facts::OWNER != 0
                };
                if !is_checked && !(!holder.text.is_empty() && is_owned(self, holder)) {
                    self.found.deletes.push(Harmed { index, picked: Picked::default(), key: Some(key) });
                }
            }
        }
        match value {
            "Kick" => {
                let (picked, key) = (self.is_chosen(index - 2), self.kept_as(index - 2));
                if picked.is_some() || key.is_some() {
                    self.found.kicks.push(Harmed { index, picked: picked.unwrap_or_default(), key });
                }
            }
            "BanAsync" => {
                let inside = index + 2..=p.end_of(index + 1);
                let picked = inside.into_iter().find_map(|at| {
                    if p.is_name(at) {
                        self.chosen.get(&p.name(at)).cloned()
                    } else {
                        None
                    }
                });
                if let Some(picked) = picked {
                    self.found.kicks.push(Harmed { index, picked, key: None });
                }
            }
            "TakeDamage" => {
                if let Some(picked) = self.is_chosen(index - 2) {
                    if !self.picks_own(picked.params, index) {
                        self.found.hits.push(Harmed { index, picked, key: None });
                    }
                } else if let Some(key) = self.kept_as(index - 2).filter(|key| key.starts_with('&')) {
                    self.found.hits.push(Harmed { index, picked: Picked::default(), key: Some(key) });
                }
            }
            _ => {}
        }
        if let ([first, marks @ ..], true) = (arguments, is_mark(value)) {
            if let (Some(picked), false) = (self.is_chosen(first.last), marks.is_empty()) {
                let is_owned = is_owned(self, self.root_of(first.last));
                let marks: Vec<String> = marks.iter().filter_map(|range| self.mark_of(*range)).collect();
                for mark in marks {
                    self.found.keeps.push(Keep { index, key: mark.into(), picked: picked.clone(), is_owned });
                }
            }
        }
    }

    /// Is this a parameter of the function here, or of one around it?
    fn is_given(&self, index: At, name: Name<'a>) -> bool {
        self.func.has_param(name).is_some()
            || self.p.around(index).any(|number| self.p.functions[number].has_param(name).is_some())
    }

    /// Is this "remote:FireClient(player, ...)" for the player whose message is being handled? Sending somebody's own text
    /// back is fine. A helper such as "reply(remote, player, text)" gets that player from the one who calls it.
    fn sends_back(&self, index: At, arguments: &[Range]) -> bool {
        let (p, func) = (self.p, self.func);
        let is_self = |range: &Range| {
            let name = p.name(range.first);
            range.first == range.last
                && (name == func.param_name(1) || player_like(name.text) && self.is_given(index, name))
        };
        // A function of the game can have the player elsewhere: Net.FireClient("Told", player, text)
        let is_player = |range: &&Range| player_like(p.code(range.last));
        let receiver = arguments.iter().find(is_player).or(arguments.first());
        p.code(index) == "FireClient" && receiver.is_some_and(is_self)
    }

    /// What each argument of a call belongs to, with 0 for the object before a ":".
    fn whose(&self, index: At, arguments: &[Range]) -> Vec<(At, Whose)> {
        let p = self.p;
        let object = (p.code(index - 1) == ":").then(|| (0, Range { first: p.path_start(index - 2), last: index - 2 }));
        let all = object.into_iter().chain((1..).zip(arguments.iter().copied()));
        all.filter_map(|(position, range)| Some((position, self.owner_of(range)?))).collect()
    }

    /// Whom the thing at the end of a path belongs to: "self", "session.Hands", a parameter, or a variable that only
    /// holds what the game keeps for the player.
    fn owner_of(&self, path: Range) -> Option<Whose> {
        let (p, func) = (self.p, self.func);
        if !p.is_name(path.last) || p.path_start(path.last) != path.first {
            return None;
        }
        let name = p.name(path.first);
        if let Some(position) = func.has_param(name) {
            return Some(if position <= self.skip { Whose::Theirs } else { Whose::Param(position) });
        } else if name.text == "self" && func.method {
            return Some(Whose::Param(0));
        }
        if is_ours(p, func, self.skip, path.first, true) {
            return Some(Whose::Theirs);
        }
        // local player = self.player
        let made = p.assigned.get(name).filter(|made| name.variable > 0 && func.holds(made.first))?;
        let is_path = p.is_name(made.last) && p.path_start(made.last) == made.first && made.first != made.last;
        let is_only = || p.count_writes(func, name) == 1;
        (is_path && p.name(made.first) != name && is_only()).then(|| self.owner_of(*made))?
    }

    /// The parameter that isn't a player if this place is reached:
    /// if tostring(to):lower() == "all" then remote:FireAllClients(text) else remote:FireClient(to, text) end
    fn never_with_player(&self, index: At) -> Option<Whose> {
        let (p, func) = (self.p, self.func);
        p.conditions(index).into_iter().filter(|(start, _)| func.holds(*start)).find_map(|(start, is_true)| {
            let last = (start + 1..index).find(|at| p.code(*at) == "then")? - 1;
            let (joined, other) = if is_true { ("and", "or") } else { ("or", "and") };
            let mut first = start + 1;
            for at in start + 1..=last + 1 {
                if p.code(at) == other {
                    return None;
                } else if at == last + 1 || p.code(at) == joined {
                    if let Some(name) = self.rules_out_player(Range { first, last: at - 1 }, is_true) {
                        return self.owner_of(Range { first: name, last: name });
                    }
                    first = at + 1;
                }
            }
            None
        })
    }

    /// The name that holds no player if this condition is true (or if it isn't).
    fn rules_out_player(&self, condition: Range, is_true: bool) -> Option<At> {
        let p = self.p;
        let Range { mut first, mut last } = condition;
        let mut is_nothing = !is_true;
        if p.code(first) == "not" {
            (first, is_nothing) = (first + 1, !is_nothing);
        }
        if first == last {
            return (is_nothing && p.is_name(first)).then_some(first);
        }
        let is_same = match p.code(last - 1) {
            "==" => !is_nothing,
            "~=" => is_nothing,
            _ => return None,
        };
        let value = p.text(last);
        let is_none = p.code(last) == "nil";
        last -= 2;
        let mut is_type = false;
        while p.code(last) == ")" {
            let open = p.open_of(last)?;
            if open + 1 == last && matches!(p.code(open - 1), "lower" | "upper") && p.code(open - 2) == ":" {
                last = open - 3;
            } else if matches!(p.code(open - 1), "tostring" | "lower" | "upper" | "type" | "typeof") {
                is_type |= p.code(open - 1).starts_with("type");
                (first, last) = (open + 1, last - 1);
            } else {
                return None;
            }
        }
        let is_player = is_type && matches!(value, Some("Instance" | "userdata"));
        let rules_out = if is_none || !is_player { is_same } else { !is_same };
        (first == last && p.is_name(first) && (is_none || value.is_some()) && rules_out).then_some(first)
    }

    /// remote:FireAllClients(text) and part:SetAttribute("Coins", amount)
    fn send(&mut self, index: At, arguments: &[Range]) {
        let (p, func) = (self.p, self.func);
        let value = p.code(index);
        let first = usize::from(value != "FireAllClients");
        // remote:FireClient(self.player, text)
        let receiver = arguments.first().filter(|_| value == "FireClient");
        let owner = match receiver {
            Some(receiver) => self.owner_of(*receiver),
            None => self.never_with_player(index),
        };
        let to = if let Some(Whose::Param(position)) = owner { Some(position) } else { None };
        let to_self = self.sends_back(index, arguments)
            || owner == Some(Whose::Theirs) && receiver.is_none_or(|receiver| receiver.first < receiver.last);
        // What goes through a remote called "chat" is almost certainly text, whatever its name.
        let is_chat =
            value != "SetAttribute" && p.is_name(index - 2) && has_any(p.code(index - 2), &["chat", "message"]);
        // Nobody sees an attribute, unless its name says that it is a text for people, or some script shows what it holds.
        let attribute = p.text(index + 2).filter(|name| value == "SetAttribute" && !is_for_people(name));
        let holder = Range { first: p.path_start(index - 2), last: index - 2 };
        let is_theirs = attribute.is_some()
            && (holder.first == holder.last && player_like(p.code(holder.last))
                || self.owner_of(holder) == Some(Whose::Theirs));
        for range in arguments.iter().skip(first) {
            let Some(known) = self.classify(*range) else { continue };
            if let (Some(name), true) = (attribute, known.text == Text::Yes) {
                let mut kept = (*known).clone();
                (kept.amount, kept.counts) = (false, false);
                let kept = Rc::new(kept);
                self.store(index, Some(attribute_key(name, false).into()), Some(&kept));
                if !is_theirs {
                    self.store(index, Some(attribute_key(name, true).into()), Some(&kept));
                }
            } else if !to_self && known.text != Text::No {
                if known.text == Text::Yes || is_chat || known.params == 0 {
                    self.found.shows.push(Show { index, known: known.clone(), maybe: false, to });
                } else if !known.stored.is_empty() || self.skip == 0 && value == "FireAllClients" {
                    // It isn't clear that this is text, unless some script stores or sends text here.
                    self.found.shows.push(Show { index, known: known.clone(), maybe: true, to });
                }
            }
            if value == "SetAttribute" {
                if p.text(index + 2).is_some_and(is_money) {
                    self.amount(index, &known, Need::Limit, false);
                } else if self.skip == 0
                    && p.is_name(index + 2)
                    && p.code(index + 3) == ","
                    && func.has_param(p.name(index + 2)).is_some()
                {
                    self.amount(index, &known, Need::Limit, true);
                }
            }
        }
    }
}

/// What a name brings into a value.
struct Used<'a> {
    known: Value<'a>,
    /// Where it was kept earlier.
    key: Option<Key>,
    text: Text,
    amount: bool,
    field: Option<&'a str>,
    /// It goes on with a "[" that picks something out of it.
    is_indexed: bool,
    sent: bool,
    proven: Option<Proven<'a>>,
    /// Going by its name, it only says which of the game's things is meant.
    is_choice: bool,
}

/// Whether the name at `at` is the player, or a variable that only holds what "states[player]" or "getState(player)" gives,
/// and if `by_id`, also "getState(player.UserId)".
pub fn is_ours(p: &Parsed, func: &Func, skip: At, at: At, by_id: bool) -> bool {
    // A function that somebody else calls gets the player by the name.
    let is_player = |name: Name| {
        name.variable > 0
            && match func.has_param(name) {
                Some(position) => position <= skip || skip == 0 && player_like(name.text),
                None => false,
            }
    };
    let name = p.name(at);
    if is_player(name) {
        return true;
    }
    let Some(made) = p.assigned.get(name).filter(|made| name.variable > 0 && func.holds(made.first)) else {
        return false;
    };
    let Some(open) = p.open_of(made.last).filter(|open| matches!(p.code(*open), "[" | "(")) else { return false };
    let is_path = (made.first..open).all(|index| p.is_name(index) || matches!(p.code(index), "." | ":"));
    let last = if by_id && p.code(open + 3) == "UserId" { open + 4 } else { open + 2 };
    is_path && last == made.last && is_player(p.name(open + 1)) && p.count_writes(func, name) == 1
}

/// The record of a function in the script that is being read.
pub fn own(index: usize) -> Id {
    Id { file: OWN, index }
}
