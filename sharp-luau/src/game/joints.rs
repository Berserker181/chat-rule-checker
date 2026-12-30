//! Whose joint is meant by `joint:IsA("Motor6D")`: that of a player's avatar, or one that only this game has?
//!
//! The words around it say it: `joint.Name == "ToolGrip" and joint:IsA("Motor6D")` is never about an avatar.

use super::facts::At;
use super::parse::{Name, Parsed, Range};

/// The joints of all avatars, without "Left" and "Right".
const SIDES: [&str; 6] = ["Shoulder", "Elbow", "Wrist", "Hip", "Knee", "Ankle"];
const MIDDLE: [&str; 4] = ["Neck", "Waist", "Root", "RootJoint"];

/// Is this the name of a joint that no avatar has?
pub fn is_own_name(name: &str) -> bool {
    let part = name.trim_start_matches("Left").trim_start_matches("Right").trim_start();
    !SIDES.contains(&part) && !MIDDLE.contains(&part)
}

/// Does this pattern fit no joint of an avatar? Only if it is plain text, such as "_Motor$".
fn is_own_pattern(pattern: &str) -> bool {
    let text = pattern.trim_start_matches('^').trim_end_matches('$');
    let is_plain = !text.is_empty() && !text.contains(['^', '$', '(', ')', '%', '.', '[', ']', '*', '+', '-', '?']);
    let on_a_side = || {
        SIDES
            .iter()
            .any(|part| ["Left", "Right", "Left ", "Right "].iter().any(|side| [side, *part].concat().contains(text)))
    };
    is_plain && !MIDDLE.iter().any(|part| part.contains(text)) && !on_a_side()
}

/// Does the script make the joint with this name itself, as part of a body that it builds? It knows the name as a text,
/// makes joints, and never searches for any.
pub fn is_built_here(p: &Parsed, name: &str) -> bool {
    let (mut is_known, mut is_made) = (false, false);
    for at in 1..=p.size() {
        let is_search = matches!(
            p.code(at),
            "FindFirstChild"
                | "WaitForChild"
                | "FindFirstChildOfClass"
                | "FindFirstChildWhichIsA"
                | "IsA"
                | "ClassName"
        );
        if is_search && p.code(at + 1) != "=" {
            // The search for a part, such as :FindFirstChild("Head"), finds no joint.
            let is_other = |text: &str| is_own_name(text) && !matches!(text, "Motor6D" | "JointInstance" | "Motor");
            // local part = rig:FindFirstChild(name) if part and part:IsA("BasePart") then
            let is_part = || {
                let start = p.chain_start(at);
                p.code(start - 1) == "=" && p.name(start - 2).variable > 0 && {
                    let is_it = |at: &At| p.name(*at) == p.name(start - 2) && !p.is_part(*at);
                    let asks = |at: At| p.code(at + 2) == "IsA" && p.text(at + 4).is_some_and(is_other);
                    (start..=p.size()).filter(is_it).any(asks)
                }
            };
            if !p.text(at + 2).map_or_else(is_part, is_other) {
                return false;
            }
        }
        is_known |= p.text(at) == Some(name);
        is_made |= p.text(at) == Some("Motor6D") && p.code(at - 2) == "new" && p.code(at - 4) == "Instance";
    }
    is_known && is_made
}

/// What stands around one question about a joint.
pub struct Asked<'p, 'a> {
    p: &'p Parsed<'a>,
    joint: Name<'a>,
    /// From the name of the joint to the bracket behind the class.
    all: Range,
}

impl<'p, 'a> Asked<'p, 'a> {
    /// The text "Motor6D" in `joint:IsA("Motor6D")` is at `index`. Nothing if the joint isn't a plain variable.
    pub fn new(p: &'p Parsed<'a>, index: At) -> Option<Self> {
        let joint = index - 4;
        let is_plain = p.code(index - 2) == "IsA" && p.is_name(joint) && !p.is_part(joint);
        is_plain.then(|| Self { p, joint: p.name(joint), all: Range { first: joint, last: index + 1 } })
    }

    /// Do the words around the question say that the joint is one that only this game has?
    pub fn is_own(&self) -> bool {
        self.is_asked_for_own() || self.had_bones() || self.is_made_here()
    }

    /// `joint.Name == "ToolGrip" and joint:IsA("Motor6D")`, or `joint.Name ~= "ToolGrip" or not joint:IsA("Motor6D")`.
    fn is_asked_for_own(&self) -> bool {
        let (p, mut range) = (self.p, self.all);
        if p.code(range.first - 1) == "not" {
            range.first -= 1;
            return self.joined(range, "or").iter().any(|other| self.says_own(*other, false));
        }
        loop {
            if self.joined(range, "and").iter().any(|other| self.says_own(*other, true)) {
                return true;
            }
            // (joint:IsA("Weld") or joint:IsA("Motor6D")) and joint.Name == "ToolGrip"
            let open = p.outer_open(range.first);
            let is_call = p.is_name(open - 1) && !matches!(p.code(open - 1), "and" | "or" | "if" | "elseif" | "return");
            if p.code(open) != "(" || is_call || matches!(p.code(open - 1), ")" | "]" | "not") {
                return false;
            }
            range = Range { first: open, last: p.end_of(open) };
        }
    }

    /// The parts of a condition that `word` joins with the one at `range`.
    fn joined(&self, range: Range, word: &str) -> Vec<Range> {
        let p = self.p;
        let mut all = Vec::new();
        let mut at = range.last + 1;
        while p.code(at) == word {
            let last = self.end(at + 1);
            all.push(Range { first: at + 1, last });
            at = last + 1;
        }
        let after = at;
        at = range.first - 1;
        while p.code(at) == word {
            let first = self.start(at - 1);
            all.push(Range { first, last: at - 1 });
            at = first - 1;
        }
        // In "a and b or c", the "or" doesn't join b alone.
        if word == "or" {
            let is_whole = |range: &Range| p.code(range.first - 1) != "and" && p.code(range.last + 1) != "and";
            if !is_whole(&range) || p.code(after) == "and" || p.code(at) == "and" {
                return Vec::new();
            }
            all.retain(is_whole);
        }
        all
    }

    /// Where the part of a condition that starts at `at` ends.
    fn end(&self, mut at: At) -> At {
        let (p, first) = (self.p, at);
        while p.token(at).is_some() {
            match p.code(at) {
                "and" | "or" | "then" | "do" | "else" | "elseif" | ")" | "]" | "}" | "," | ";" => break,
                "(" | "[" | "{" => at = p.end_of(at) + 1,
                _ if at > first && p.starts_statement(at) => break,
                _ => at += 1,
            }
        }
        at - 1
    }

    /// Where the part of a condition that ends at `at` starts.
    fn start(&self, mut at: At) -> At {
        let p = self.p;
        while at > 0 {
            match p.code(at) {
                ")" | "]" | "}" => match p.open_of(at) {
                    Some(open) => at = open - 1,
                    None => break,
                },
                "and" | "or" | "if" | "elseif" | "while" | "until" | "return" | "(" | "[" | "{" | "," | "="
                | "then" | "else" | "do" => break,
                _ => at -= 1,
            }
        }
        at + 1
    }

    /// Can this part of a condition only be true for joints that no avatar has? Or, without `is_true`, is it true for
    /// all joints of avatars?
    fn says_own(&self, range: Range, is_true: bool) -> bool {
        let (p, Range { first, last }) = (self.p, range);
        if p.code(first) == "not" {
            return !is_true && self.says_own(Range { first: first + 1, last }, true);
        }
        if p.code(first) == "(" && p.end_of(first) == last {
            // (joint.Name == "BagGrip" or joint.Name == "HatGrip")
            let end = self.end(first + 1);
            let inner = Range { first: first + 1, last: end };
            let mut others = self.joined(inner, "or");
            others.push(inner);
            let is_all = others.iter().map(|part| part.last).max() == Some(last - 1);
            return is_true && is_all && others.iter().all(|part| self.says_own(*part, true));
        }
        let is_joint = |at: At| p.name(at) == self.joint && !p.is_part(at);
        let is_its_name = |at: At| is_joint(at) && p.code(at + 1) == "." && p.code(at + 2) == "Name";
        let same = if is_true { "==" } else { "~=" };
        // joint.Name == "ToolGrip"
        if is_its_name(first) && p.code(first + 3) == same && first + 4 == last {
            return p.text(last).is_some_and(is_own_name);
        }
        // joint:GetAttribute("Speed")
        if is_joint(first) && p.code(first + 1) == ":" && p.code(first + 2) == "GetAttribute" {
            let close = p.end_of(first + 3);
            let is_none = matches!(p.code(close + 2), "nil" | "false");
            return is_true
                && (close == last || p.code(close + 1) == "==" && !is_none || p.code(close + 1) == "~=" && is_none);
        }
        // string.match(joint.Name, "_Motor$") and joint.Name:match("_Motor$")
        let (method, pattern) = if p.code(first) == "string" && is_its_name(first + 4) {
            (first + 2, first + 8)
        } else if is_its_name(first) && p.code(first + 3) == ":" {
            (first + 4, first + 6)
        } else {
            return false;
        };
        let close = p.end_of(method + 1);
        match p.code(method) {
            "match" | "find" => is_true && close == last && p.text(pattern).is_some_and(is_own_pattern),
            "sub" => p.code(close + 1) == same && close + 2 == last && p.text(last).is_some_and(is_own_pattern),
            _ => false,
        }
    }

    /// if joint:IsA("Bone") then ... elseif joint:IsA("Motor6D") then: avatars have no bones.
    fn had_bones(&self) -> bool {
        let p = self.p;
        let is_bone =
            |at: &At| p.text(*at) == Some("Bone") && p.code(*at - 2) == "IsA" && p.name(*at - 4) == self.joint;
        p.conditions(self.all.first).into_iter().any(|(start, is_true)| {
            !is_true && (start..self.all.first).take_while(|at| p.code(*at) != "then").any(|at| is_bone(&at))
        })
    }

    /// Does the script put a joint of its own into this variable, and never one with the name of an avatar's?
    fn is_made_here(&self) -> bool {
        let p = self.p;
        if self.joint.variable == 0 {
            return false;
        }
        let mut is_made = false;
        for at in (1..=p.size()).filter(|at| p.name(*at) == self.joint) {
            let value = match (p.code(at + 1), p.code(at + 2), p.code(at + 3)) {
                ("=", ..) => at + 2,
                (".", "Name", "=") => at + 4,
                _ => continue,
            };
            is_made |=
                p.code(value) == "Instance" && p.code(value + 2) == "new" && p.text(value + 4) == Some("Motor6D");
            let last = p.first_value(value, p.size()).map_or(value, |value| value.last);
            if (value..=last).any(|at| p.text(at).is_some_and(|text| !is_own_name(text)) || !is_own_name(p.code(at))) {
                return false;
            }
        }
        is_made
    }
}
