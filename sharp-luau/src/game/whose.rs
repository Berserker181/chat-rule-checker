//! Whose body does a script look through: that of a player's avatar, or a figure that the game itself has? Only avatars
//! get other joints.
//!
//! Where a body comes from says more than the name of its variable: `local character = BossController.GetRig()`. If
//! nothing says it, the answer is no.

use std::cell::Cell;

use super::facts::At;
use super::parse::{Name, Parsed, Range};

/// So many steps back at most.
const FARTHEST: usize = 8;

/// So many values at most for one joint.
const MOST: usize = 100;

/// The words for figures that no player controls.
const FIGURES: &str = "npc npcs boss bosses enemies zombie zombies monster monsters mob mobs dummy dummies pet pets \
                       creature creatures pedestrian pedestrians mannequin mannequins statue statues villager villagers";

/// Whether one of the words that a name consists of is in this list: "BossController" has "Boss" and "Controller", and
/// "NPCModel" has "NPC" and "Model".
pub fn has_word(name: &str, list: &str) -> bool {
    let signs = name.as_bytes();
    let is_start = |at: usize| {
        let (here, next) = (signs[at], signs.get(at + 1));
        let is_after = !signs[at - 1].is_ascii_alphabetic() || !here.is_ascii_alphabetic();
        let is_big = here.is_ascii_uppercase();
        is_after || is_big && (!signs[at - 1].is_ascii_uppercase() || next.is_some_and(u8::is_ascii_lowercase))
    };
    let mut start = 0;
    (1..=signs.len()).any(|at| {
        if at < signs.len() && !is_start(at) {
            return false;
        }
        let word = &signs[start..at];
        start = at;
        list.split(' ').any(|other| word.eq_ignore_ascii_case(other.as_bytes()))
    })
}

fn says_figure(name: &str) -> bool {
    has_word(name, FIGURES)
}

/// Can this be the name of something that belongs to a player?
fn says_player(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    ["character", "avatar", "player", "humanoid"].iter().any(|word| lower.contains(word))
        || has_word(name, "char chars plr plrs alive living live entities ragdoll ragdolls")
}

/// Can only the game's own things have this tag? One such as "Stunned" can also be given to a player's avatar.
fn is_own_tag(tag: &str) -> bool {
    let lower = tag.to_ascii_lowercase();
    says_figure(tag) || !says_player(tag) && !["ed", "able", "ing", "en"].iter().any(|end| lower.ends_with(end))
}

/// Is the joint at `index` one of a figure that the game itself has? That is where the joint stands in
/// `joint:IsA("Motor6D")`.
pub fn is_own_joint(p: &Parsed, index: At) -> bool {
    Bodies { p, seen: Cell::new(0) }.is_own(index, Way { left: FARTHEST, loops: 0 }) || is_about_figures(p)
}

/// The same for the body or its part in `part:FindFirstChildOfClass("Motor6D")`.
pub fn is_own_body(p: &Parsed, index: At) -> bool {
    Bodies { p, seen: Cell::new(0) }.is_own(index, Way { left: FARTHEST, loops: 1 }) || is_about_figures(p)
}

/// Is the whole script about such figures? Its name or that of its folder says it, and nothing in it is a player's.
fn is_about_figures(p: &Parsed) -> bool {
    let is_of_players = |name: &str| {
        let name = name.to_ascii_lowercase();
        ["character", "avatar", "players", "localplayer"].iter().any(|word| name.contains(word))
    };
    is_in_figure(p.aims.path()) && !p.mentions.iter().any(|name| is_of_players(name))
}

/// Does the full name of a script say that it is about figures of the game, or in one?
fn is_in_figure(place: &str) -> bool {
    place.split('.').any(|part| says_figure(part) || part == "AI") && !place.contains("StarterCharacterScripts")
}

/// How far back a body was followed.
#[derive(Clone, Copy)]
struct Way {
    /// How many steps may still come.
    left: usize,
    /// How many loops it went through.
    loops: usize,
}

struct Bodies<'p, 'a> {
    p: &'p Parsed<'a>,
    /// How many values it looked at.
    seen: Cell<usize>,
}

impl<'a> Bodies<'_, 'a> {
    /// Does the value that ends at `at` surely belong to a figure of the game?
    fn is_own(&self, at: At, way: Way) -> bool {
        let p = self.p;
        self.seen.set(self.seen.get() + 1);
        let Some(left) = way.left.checked_sub(1).filter(|_| self.seen.get() < MOST) else { return false };
        let way = Way { left, ..way };
        let open = p.open_of(at).filter(|open| p.code(at) == ")" && p.is_name(open - 1));
        let first = p.path_start(open.map_or(at, |open| open - 1));
        // The words on the way there. The name of a variable is none of them, because it can be anything.
        let is_variable = |at: At| p.is_name(at) && !p.is_part(at) && p.name(at).variable > 0;
        let words = || {
            (first..=at)
                .filter(|at| !is_variable(*at))
                .filter_map(|at| p.text(at).or_else(|| p.is_name(at).then(|| p.code(at))))
        };
        if first < 1 || words().any(says_player) {
            return false;
        }
        // The variable of a module is called like the module: BossController.GetRig()
        if words().any(says_figure) || first < at && says_figure(p.code(first)) {
            return true;
        }
        if self.is_workspace(first) {
            return way.loops < 2 && self.is_fixed_place(first, at);
        }
        if p.code(first) == "script" && p.code(first + 2) == "Parent" {
            return p.aims.path().starts_with("Workspace.") || is_in_figure(p.aims.path());
        }
        if p.code(at) == ")" {
            let Some(open) = open.filter(|open| p.code(open - 2) == ":") else { return false };
            return match p.code(open - 1) {
                // Nobody can copy an avatar before a script sets its Archivable.
                "Clone" | "clone" => {
                    let is_unset = !p.mentions.contains("Archivable") && !says_player(p.code(p.path_start(open - 3)));
                    is_unset || self.is_own(open - 3, way)
                }
                "FindFirstChild" | "WaitForChild" | "FindFirstChildOfClass" | "FindFirstChildWhichIsA" => {
                    self.is_own(open - 3, way)
                }
                _ => false,
            };
        }
        // list[1]
        if let Some(open) = p.open_of(at).filter(|open| p.code(at) == "]" && p.is_name(open - 1)) {
            return self.is_own_list(open - 1, way);
        }
        if p.is_part(at) {
            return self.is_own_field(at, way) || self.is_own(at - 2, way);
        }
        p.is_name(at) && self.is_own_variable(at, way)
    }

    fn is_workspace(&self, at: At) -> bool {
        let p = self.p;
        let is_service = |range: &Range| p.code(range.last) == ")" && p.text(range.last - 1) == Some("Workspace");
        matches!(p.code(at), "workspace" | "Workspace") || p.assigned.get(p.name(at)).is_some_and(is_service)
    }

    /// `workspace.Boat` and `workspace:WaitForChild("Boat")`, but not `workspace[name]` or the workspace itself. What
    /// Studio's own tool makes is called "Rig", and stands for an avatar.
    fn is_fixed_place(&self, first: At, last: At) -> bool {
        let p = self.p;
        let mut at = first + 1;
        while at < last {
            at = match (p.code(at), p.code(at + 1)) {
                (".", "CurrentCamera" | "Rig") => return false,
                (".", _) => at + 2,
                (":", "FindFirstChild" | "WaitForChild") if p.text(at + 3).is_some_and(|name| name != "Rig") => {
                    p.end_of(at + 2) + 1
                }
                _ => return false,
            };
        }
        at > first + 1
    }

    /// `gnome.model`, if every value that the script gives a field with this name is one of its own figures.
    fn is_own_field(&self, at: At, way: Way) -> bool {
        let (p, name) = (self.p, self.p.code(at));
        let is_field = |at: At| p.is_part(at) || matches!(p.code(at - 1), "{" | "," | ";") && p.in_table(at);
        let writes = (1..=p.size()).filter(|at| p.code(*at) == name && p.code(at + 1) == "=" && is_field(*at));
        let mut values = writes.map(|at| p.first_value(at + 2, p.size())).peekable();
        values.peek().is_some() && values.all(|value| value.is_some_and(|value| self.is_own(value.last, way)))
    }

    fn is_own_variable(&self, at: At, way: Way) -> bool {
        let (p, name) = (self.p, self.p.name(at));
        if name.variable == 0 {
            return false;
        }
        let mut writes = self.writes(name);
        match (writes.next(), writes.next()) {
            (None, _) => {}
            (Some(write), None) if write < at => {
                // A parameter still is what it was if the "if" around the change is false.
                let func = p.enclosing(write);
                let is_in = |start: At| func.is_some_and(|func| func.holds(start));
                let is_always = !p.is_param(name) || !p.conditions(write).iter().any(|(start, _)| is_in(*start));
                let value = p.assigned.get(name).filter(|value| value.first == write + 2);
                return is_always && value.is_some_and(|value| self.is_own(value.last, way));
            }
            _ => return false,
        }
        if let Some(list) = self.looped(at) {
            return self.is_own_list(list, way);
        }
        if let Some(body) = self.gives_parts(name) {
            return self.is_own(body, Way { loops: way.loops + 1, ..way });
        }
        self.is_always_given(name, |given| self.is_own(given, way))
    }

    /// Where the body ends in `body.DescendantAdded:Connect(function(name) ... end)`.
    fn gives_parts(&self, name: Name<'a>) -> Option<At> {
        let p = self.p;
        let func = p.real_functions().iter().find(|func| func.has_param(name) == Some(1))?;
        let event = func.start - 4;
        let is_event =
            matches!(p.code(event), "DescendantAdded" | "DescendantRemoving" | "ChildAdded" | "ChildRemoved");
        let is_heard = p.code(func.start - 1) == "(" && matches!(p.code(func.start - 2), "Connect" | "Once");
        (is_event && is_heard && p.is_part(event)).then_some(event - 2)
    }

    /// Where the variable gets a value: `name = value`.
    fn writes(&self, name: Name<'a>) -> impl Iterator<Item = At> + use<'_, 'a> {
        let p = self.p;
        (1..=p.size()).filter(move |at| p.name(*at) == name && p.code(at + 1) == "=")
    }

    /// Where the list ends that `for _, at in list do` goes through.
    fn looped(&self, at: At) -> Option<At> {
        let (p, name) = (self.p, self.p.name(at));
        let is_loop = |at: &At| p.code(*at) == "in" && (p.name(at - 1) == name || p.name(at - 3) == name);
        let start = (1..at).rev().find(is_loop)?;
        let is_wrapped = matches!(p.code(start + 1), "pairs" | "ipairs") && p.code(start + 2) == "(";
        let after = if is_wrapped { p.end_of(start + 2) } else { (start..at).find(|at| p.code(*at) == "do")? };
        Some(after - 1)
    }

    /// `model:GetDescendants()`, `CollectionService:GetTagged("Gnome")`, or a variable with one of these.
    fn is_own_list(&self, mut last: At, way: Way) -> bool {
        let p = self.p;
        if p.is_name(last) && !p.is_part(last) {
            let (name, Some(left)) = (p.name(last), way.left.checked_sub(1)) else { return false };
            match (self.writes(name).count(), p.assigned.get(name)) {
                (0, _) => return self.is_always_given(name, |given| self.is_own_list(given, Way { left, ..way })),
                (1, Some(value)) => last = value.last,
                _ => return false,
            }
        }
        let Some(open) = p.open_of(last).filter(|_| p.code(last) == ")") else { return false };
        match p.code(open - 1) {
            // Players can be among the things in a folder.
            "GetDescendants" | "GetChildren" => self.is_own(open - 3, Way { loops: way.loops + 1, ..way }),
            "GetTagged" => p.text(open + 1).is_some_and(is_own_tag),
            _ => false,
        }
    }

    /// Is this a parameter for which every call in the script gives something of which `is_fine` is true?
    fn is_always_given(&self, name: Name<'a>, is_fine: impl Fn(At) -> bool) -> bool {
        let p = self.p;
        let mut functions = p.real_functions().iter();
        let Some((func, param)) = functions.find_map(|func| Some((func, func.has_param(name)?))) else { return false };
        // CollectionService:GetInstanceAddedSignal("Gnome"):Connect(function(model) ... end)
        let hears_tag = |open: At| {
            matches!(p.code(open - 1), "Connect" | "Once")
                && p.open_of(open - 3).is_some_and(|asked| {
                    p.code(asked - 1) == "GetInstanceAddedSignal" && p.text(asked + 1).is_some_and(is_own_tag)
                })
        };
        if p.code(func.start - 1) == "(" {
            return hears_tag(func.start - 1);
        }
        if p.code(func.start - 1) != "local" {
            return false;
        }
        // What it gives itself comes from what others gave it.
        let own = p.name(func.start + 1);
        let mut uses =
            (1..=p.size()).filter(|at| p.name(*at) == own && !(func.start..func.last).contains(at)).peekable();
        uses.peek().is_some()
            && uses.all(|at| {
                if p.code(at + 1) != "(" {
                    return p.code(at - 1) == "(" && hears_tag(at - 1);
                }
                let given = p.arguments(at + 1);
                usize::try_from(param - 1).is_ok_and(|param| given.get(param).is_some_and(|value| is_fine(value.last)))
            })
    }
}
