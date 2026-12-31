//! The checks of one script, once every script in the game was learned.

use super::facts::{self, At, Call, File, Harm, Id, Key, Listener, Need, Step, Target, Text, OWN};
use super::follow::{Seen, World};
use super::joints;
use super::learn::{kept, note_saves, record_flows, stored, Guards};
use super::parse::{Func, Name, Parsed, Range};
use super::rules;
use super::side::Side;
use super::timings::{self, Part};
use super::token::Kind;
use super::trace::{names_text, own, sort_of, trace, Harmed};
use super::typed::{without, Rows};
use super::util::{self, add, has_any, is_player_name, Map, Set};
use super::whole::Ask;
use super::whose;
use crate::loops::Act;
use crate::picture::Sort;
use std::cell::{LazyCell, RefCell};

/// A change to the text of a script. `start` and `end` are bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub start: usize,
    pub end: usize,
    pub text: String,
    pub line: u32,
    pub old: String,
}

/// Something that a check found.
#[derive(Clone, Debug)]
pub struct Problem {
    pub rule: &'static str,
    pub line: u32,
    /// Clearer words than those of the rule.
    pub why: Option<String>,
    pub todo: Option<String>,
    /// Only there when the program can fix it.
    pub edits: Vec<Edit>,
    /// The way the problem travels, when it goes through more than one place.
    pub trail: Vec<Step>,
    /// Who knows the value itself has better words for it.
    pub yields: bool,
}
impl Problem {
    pub fn new(rule: &'static str, line: u32) -> Self {
        Self { rule, line, why: None, todo: None, edits: Vec::new(), trail: Vec::new(), yields: false }
    }
}

/// Which problem each kind of harm is. "text" and "amount" follow a value, the others an object that the
/// player picked.
/// How many places a player's value is followed through at most, if its name doesn't say that somebody typed it. In
/// public projects, no such warning about text that went farther was right: something on the way checks the value or
/// makes another one of it. For hits, kicks and what is deleted, the long ways were right.
const FARTHEST: usize = 3;
const HARMS: [Harm; 6] = [Harm::Text, Harm::Amount, Harm::Hit, Harm::Item, Harm::Kick, Harm::Delete];
fn rule_for(harm: Harm) -> &'static str {
    match harm {
        Harm::Text => "unfiltered-text",
        Harm::Amount => "client-amount",
        Harm::Hit => "client-hit",
        Harm::Item => "free-item",
        Harm::Kick => "client-kick",
        Harm::Delete | Harm::Value | Harm::Pick => "client-delete",
    }
}

const LIMIT_HELPER: &str = r#"-- Added by Chat Rule Checker: allows one text change per minute for each player.
local ChatRules_lastChange = {}
local function ChatRules_tooSoon(player, key)
	local id = player.UserId .. ":" .. key
	local now = os.clock()
	if ChatRules_lastChange[id] and now - ChatRules_lastChange[id] < 60 then
		return true
	end
	ChatRules_lastChange[id] = now
	return false
end
"#;
const FILTER_HELPER: &str = r#"-- Added by Chat Rule Checker: returns the filtered text, or nil if it can't be shown.
local function ChatRules_filter(player, text, key): any
	if typeof(text) ~= "string" or ChatRules_tooSoon(player, key) then
		return nil
	end
	local ok, filtered = pcall(function()
		local result = game:GetService("TextService"):FilterStringAsync(text, player.UserId)
		return result:GetNonChatStringForBroadcastAsync()
	end)
	return if ok then filtered else nil
end
"#;

/// What is known about whoever runs a handler.
#[derive(Clone, Copy)]
struct Trust {
    /// How many parameters come from Roblox instead of the player's device.
    skip: At,
    /// The code that calls this handler already limits how often players can do it.
    limited: bool,
    /// That code only runs it for admins, so only the chat rules matter.
    is_admin: bool,
    /// That code checks the numbers first.
    is_checked: bool,
    /// Whoever runs functions like this one for players has others in mind, so no text of a player gets here.
    is_elsewhere: bool,
}
const NO_TRUST: Trust = Trust { skip: 1, limited: false, is_admin: false, is_checked: false, is_elsewhere: false };

/// A function that handles an event: one in this script, or the name of one in another script.
pub enum Handler {
    Here(usize),
    Elsewhere(At),
}

pub struct Checking<'t, 'a> {
    pub p: &'t Parsed<'a>,
    pub file: &'t mut File<'a>,
    pub game: Option<Ask<'t, 'a>>,
    seen: Set<(&'static str, u32)>,
    /// What a call of each function does, for those that a loop asked about.
    pub(super) acts: RefCell<Map<usize, Option<Act>>>,
    /// What was found out about the classes of this script: see `kind_of_class`.
    pub(super) classes: RefCell<Map<&'a str, (bool, bool)>>,
    handled: Set<usize>,
    /// What each handler gets: see [`super::typed`]. Those of other scripts go by the place that names them.
    pub(super) rows: Map<(bool, At), Option<Rows>>,
    pub(super) problems: Vec<Problem>,
}

/// Checks one script. `file` must be fresh: nothing may have been recorded in it yet.
pub fn check<'a>(p: &Parsed<'a>, mut file: File<'a>, game: Option<Ask<'_, 'a>>) -> Vec<Problem> {
    if p.too_deep && crate::lint::describes_types(p.source.as_bytes()) {
        return Vec::new(); // Types for an editor, and no script.
    } else if p.too_deep {
        return vec![Problem::new("unread-script", 1)];
    }
    let timer = timings::part(Part::Follow);
    record_flows(p, &mut file, game, false);
    note_saves(p, &mut file);
    let guards = Guards::find(p, World { own: &file, game });
    drop(timer);
    let mut checking = Checking::new(p, &mut file, game);
    checking.check_players();
    checking.check_hidden();
    checking.check_bugs(&guards);
    checking.check_links();
    checking.check_old();
    checking.problems.iter().for_each(|problem| checking.notes(&problem.trail));
    let mut problems = checking.problems;
    problems.sort_by_key(|problem| (problem.line, problem.rule));
    problems
}

/// What an event can do, also with the old names in small letters.
fn is_event_use(name: &str) -> bool {
    ["connect", "connectparallel", "once", "wait"].iter().any(|word| word.eq_ignore_ascii_case(name))
}

impl<'w, 'a> Checking<'w, 'a> {
    pub fn new(p: &'w Parsed<'a>, file: &'w mut File<'a>, game: Option<Ask<'w, 'a>>) -> Self {
        Self {
            p,
            file,
            game,
            acts: RefCell::default(),
            classes: RefCell::default(),
            seen: Set::default(),
            handled: Set::default(),
            rows: Map::default(),
            problems: Vec::new(),
        }
    }
}

impl<'a> Checking<'_, 'a> {
    pub fn world(&self) -> World<'_, 'a> {
        World { own: self.file, game: self.game }
    }

    /// The lines of these steps are used, so this script has to be checked again when they move.
    pub fn notes(&self, trail: &[Step]) {
        if let Some(game) = self.game {
            trail.iter().filter(|step| step.file != OWN).for_each(|step| game.shows(step.file));
        }
    }

    /// Each rule is reported once for each line.
    pub fn report(&mut self, problem: Problem) {
        if problem.rule == "unfiltered-text" && problem.trail.len() > FARTHEST && !self.says_text(problem.line) {
            return;
        }
        if self.seen.insert((problem.rule, problem.line)) {
            self.problems.push(problem);
        }
    }
    /// Does a name in this line say that it holds what somebody typed?
    fn says_text(&self, line: u32) -> bool {
        let p = self.p;
        (1..=p.size()).any(|at| p.line(at) == line && p.is_name(at) && p.has(at, util::TEXT))
    }
    pub fn has_seen(&self, rule: &'static str, line: u32) -> bool {
        self.seen.contains(&(rule, line))
    }

    /// The way from a line in this script to where the harm happens.
    pub fn from(&self, index: At, mut trail: Vec<Step>) -> Vec<Step> {
        trail.insert(0, Step { file: OWN, line: self.p.line(index) });
        trail
    }

    // Building fixes ---------------------------------------------------------------------------

    pub fn insert_after(&self, index: At, text: String) -> Edit {
        let (end, line) = self.p.token(index).map_or((0, 1), |token| (token.end(), token.line));
        Edit { start: end, end, text, line, old: String::new() }
    }

    fn helper_edits(&self, needs_filter: bool) -> Vec<Edit> {
        let p = self.p;
        if let Some(limit) = p.function_named("ChatRules_tooSoon") {
            if needs_filter && p.function_named("ChatRules_filter").is_none() {
                let text = format!("\n{}", FILTER_HELPER.trim_end_matches('\n'));
                return vec![self.insert_after(p.functions[limit].last, text)];
            }
            return Vec::new();
        }
        // "--!strict" and similar lines only work at the very top, so go below them.
        let (mut start, mut line) = (0, 1);
        while p.source[start..].starts_with("--!") {
            let Some(newline) = p.source[start..].find('\n') else { break };
            start += newline + 1;
            line += 1;
        }
        let text = format!("{LIMIT_HELPER}{}\n", if needs_filter { FILTER_HELPER } else { "" });
        vec![Edit { start, end: start, text, line, old: String::new() }]
    }

    /// Puts a statement at the start of a function, matching how its code is laid out. Also adds the helper
    /// functions that it needs.
    fn at_start(&self, func: &Func, statements: &[String], needs_filter: bool) -> Vec<Edit> {
        let (p, bracket) = (self.p, func.first - 1);
        let Some(next) = p.token(func.first) else { return Vec::new() };
        if p.code(bracket) != ")" || p.code(func.first) == ":" {
            return Vec::new(); // A return type sits here, so the right place isn't certain.
        }
        // The type of what the function gives back isn't among the tokens.
        let end = p.end_with_type(bracket);
        let edit = if next.line == p.line(bracket) {
            Edit { start: end, end, ..self.insert_after(bracket, format!(" {}", statements.join(" "))) }
        } else {
            let before = &p.source[..next.start()];
            let mut indent = before[before.trim_end_matches([' ', '\t']).len()..].to_owned();
            if p.code(func.first) == "end" {
                indent.push('\t');
            }
            let separator = format!("\n{indent}");
            Edit {
                start: end,
                end,
                ..self.insert_after(bracket, format!("{separator}{}", statements.join(&separator)))
            }
        };
        let mut edits = self.helper_edits(needs_filter);
        edits.push(edit);
        edits
    }

    // Player input -----------------------------------------------------------------------------

    fn report_amount(&mut self, index: At, need: Need, trail: Option<Vec<Step>>) {
        let why = rules::amount_why(need).map(str::to_owned);
        let trail = trail.map_or_else(Vec::new, |trail| self.from(index, trail));
        self.report(Problem { why, trail, ..Problem::new("client-amount", self.p.line(index)) });
    }

    /// The handler is in another script: ask what it does with each thing the player sends.
    fn check_elsewhere(&mut self, index: At, call: &Call<'a>) {
        for argument in 2..=8 {
            for harm in HARMS {
                let way = if harm == Harm::Text {
                    self.text_elsewhere(index, call, argument)
                } else {
                    self.world().reaches(call, argument, harm, OWN, &mut Seen::default())
                };
                let Some((need, trail)) = way else { continue };
                if harm == Harm::Amount {
                    self.report_amount(index, need, Some(trail));
                } else {
                    let trail = self.from(index, trail);
                    self.report(Problem { trail, ..Problem::new(rule_for(harm), self.p.line(index)) });
                }
            }
        }
    }
    /// The player can reach every function in this module.
    fn check_module(&mut self, index: At, module: Target<'a>, receiver: &'a str) {
        for (name, _) in self.game.into_iter().flat_map(|game| game.functions(module.itself())) {
            let call = Call { name, module: Some(module), receiver: Some(receiver), ..Call::default() };
            self.check_elsewhere(index, &call);
        }
    }

    fn check_handler(&mut self, number: usize, trust: Trust) {
        if !self.handled.insert(number) {
            return;
        }
        let (p, func) = (self.p, &self.p.functions[number]);
        let trust = Trust { is_admin: trust.is_admin || self.is_for_staff(func), ..trust };
        let only_text = trust.is_admin || trust.is_checked;
        let found = trace(p, self.file, number, trust.skip, self.game, false);
        // Where text is shown: the place, what is known about it, and the way there.
        let mut shows = Vec::new();
        let mut is_ours = false;
        for sink in &found.shows {
            if sink.known.params != 0 && sink.known.given != Text::No && !sink.maybe {
                if self.is_typed(number, trust.skip, &sink.known, &sink.known.fields, sink.index, false) {
                    shows.push((sink.index, &sink.known, sink.known.leak.into_iter().collect()));
                } else {
                    is_ours = true;
                }
            }
        }
        for pass in found.passes.iter().filter(|pass| pass.known.params != 0) {
            let known = &pass.known;
            if known.given != Text::No {
                let is_whole = known.fields.contains(&"*");
                let mut cleaned = known.cleaned.clone();
                loop {
                    let seen = Seen::new(known.given == Text::Yes, cleaned.clone());
                    let mut seen = seen.with_theirs(&pass.whose);
                    let way = self.world().reaches(&pass.call, pass.argument, Harm::Text, OWN, &mut seen);
                    let Some((_, trail)) = way else { break };
                    let is_part = is_whole && !seen.fields.is_empty() && !seen.fields.contains(&"*");
                    let fields = if is_part { &seen.fields } else { &known.fields };
                    if self.is_typed(number, trust.skip, known, fields, pass.index, seen.says) {
                        shows.push((pass.index, known, trail));
                        break;
                    }
                    is_ours = true;
                    // That part is the game's own, but another one can still be somebody's.
                    if !is_part || !without(&mut cleaned, &seen.fields) {
                        break;
                    }
                }
            }
            if known.counts && !only_text {
                let reaches =
                    |seen: &mut Seen<'a>| self.world().reaches(&pass.call, pass.argument, Harm::Amount, OWN, seen);
                let mut way = reaches(&mut Seen::default());
                if way.as_ref().is_some_and(|(need, _)| pass.checks.covers(*need)) {
                    way = pass.checks.open.clone().and_then(|open| {
                        let mut seen = Seen::default();
                        seen.only = Some(open);
                        reaches(&mut seen).filter(|(need, _)| seen.matched && *need == Need::Limit)
                    });
                }
                if let Some((need, trail)) = way {
                    self.report_amount(pass.index, need, Some(trail));
                }
            }
        }
        for store in &found.stores {
            for harm in [Harm::Text, Harm::Amount] {
                let is_text = harm == Harm::Text;
                if !(if is_text { store.known.text == Text::Yes } else { store.known.counts && !only_text }) {
                    continue;
                }
                let place = stored(&store.place.key, harm, store.checks.clone());
                let way = self.store_reaches(&place, harm);
                match way {
                    Some((_, trail)) if is_text => {
                        let (known, says) = (&store.known, names_text(&store.place.key));
                        if self.is_typed(number, trust.skip, known, &known.fields, store.index, says) {
                            shows.push((store.index, known, trail));
                        } else {
                            is_ours = true;
                        }
                    }
                    Some((need, trail)) => self.report_amount(store.index, need, Some(trail)),
                    None => {}
                }
            }
        }
        for item in if trust.is_admin { &[] } else { &found.keeps[..] } {
            for harm in [Harm::Kick, Harm::Delete, Harm::Item, Harm::Hit] {
                if self.world().cleaned(&item.picked.through, OWN, harm, None) {
                    continue;
                }
                let way = self.store_reaches(&kept(&item.key, item.is_owned), harm);
                let Some((_, trail)) = way else { continue };
                if !self.world().proves(own(number), harm) {
                    let trail = self.from(item.index, trail);
                    self.report(Problem { trail, ..Problem::new(rule_for(harm), p.line(item.index)) });
                }
            }
        }
        for sink in &found.amounts {
            if sink.known.params != 0 && sink.known.counts && !sink.keyed && !only_text {
                self.report_amount(sink.index, sink.need, None);
            }
        }
        for (harm, direct) in [
            (Harm::Hit, &found.hits),
            (Harm::Item, &found.items),
            (Harm::Kick, &found.kicks),
            (Harm::Delete, &found.deletes),
        ] {
            if trust.is_admin || self.world().proves(own(number), harm) {
                continue;
            }
            for Harmed { index, picked, key } in direct {
                if self.world().cleaned(&picked.through, OWN, harm, None) {
                    continue;
                }
                let line = p.line(*index);
                if !(key.is_some() && picked.params == 0)
                    && !(harm == Harm::Hit && self.has_seen("client-amount", line))
                {
                    self.report(Problem::new(rule_for(harm), line));
                }
            }
            for pick in &found.picks {
                if self.world().cleaned(&pick.picked.through, OWN, harm, None) {
                    continue;
                }
                let line = p.line(pick.index);
                let way = self.world().reaches(&pick.call, pick.argument, harm, OWN, &mut Seen::default());
                let Some((need, trail)) = way else { continue };
                if !pick.checks.covers(need) && !(harm == Harm::Hit && self.has_seen("client-amount", line)) {
                    let trail = self.from(pick.index, trail);
                    self.report(Problem { trail, ..Problem::new(rule_for(harm), line) });
                }
            }
        }
        self.check_table(number, trust);

        if trust.is_elsewhere {
            return;
        }
        if shows.is_empty() {
            // Nobody types what isn't filtered here.
            if !is_ours {
                self.check_limit(number, trust);
            }
            return;
        }
        // Only fix the simple case: one parameter that holds the text itself.
        let params = shows.iter().fold(0, |all, (_, known, _)| all | known.params);
        let is_simple = shows.iter().all(|(_, known, _)| known.text == Text::Yes && !known.field);
        let mut edits = Vec::new();
        if is_simple && trust.skip == 1 && params.is_power_of_two() {
            let (name, player) = (func.param(params.trailing_zeros() as At + 1), func.param(1));
            if name != "..." && player != "..." {
                let statements = [
                    format!("{name} = ChatRules_filter({player}, {name}, \"{name}\")"),
                    format!("if not {name} then return end"),
                ];
                edits = self.at_start(func, &statements, true);
            }
        }
        for (index, _, trail) in shows {
            let (trail, edits) = (self.from(index, trail), edits.clone());
            self.report(Problem { trail, edits, ..Problem::new("unfiltered-text", p.line(index)) });
        }
    }

    /// Does the function begin with "if not isStaff(player) then return end", for a function that compares who it is?
    fn is_for_staff(&self, func: &Func<'a>) -> bool {
        let p = self.p;
        let mut at = func.first;
        while at < func.last {
            let word = p.code(at);
            let (called, end) = (at + 2, p.end_of(at));
            let asks = word == "if" && p.code(at + 1) == "not" && p.code(called + 1) == "(" && p.is_name(called);
            if asks
                && p.name(called + 2) == func.param_name(1)
                && p.code(called + 4) == "then"
                && (called..end).any(|at| p.code(at) == "return")
            {
                let world = self.world();
                let found = world.candidates(&p.call_at(called), OWN);
                if found.exact && found.len() == 1 && world.record(found[0]).own & facts::STAFF != 0 {
                    return true;
                }
            }
            // if not AUTHORIZED[player.UserId] then return end
            let is_on_list = word == "if"
                && p.code(at + 1) == "not"
                && p.has(called, util::ADMIN)
                && p.code(called + 1) == "["
                && p.name(called + 2) == func.param_name(1)
                && (p.code(called + 4), p.code(called + 5), p.code(called + 6)) == ("UserId", "]", "then");
            if is_on_list && (called..end).any(|at| p.code(at) == "return") {
                return true;
            }
            let is_block = matches!(word, "if" | "for" | "while" | "do" | "function" | "repeat" | "(" | "{" | "[");
            at = if is_block { end.max(at) + 1 } else { at + 1 };
        }
        false
    }

    fn store_reaches(&self, store: &facts::Store<'a>, harm: Harm) -> super::follow::Way {
        let key: &Key = &store.key;
        self.world().store_reaches(store, key, harm, OWN, &mut Seen::default())
    }

    /// "actions[name](player, ...)": the player can reach every function in that table.
    fn check_table(&mut self, number: usize, trust: Trust) {
        let (p, func) = (self.p, &self.p.functions[number]);
        let mut ours = Map::default();
        for index in func.first..=func.last {
            let is_looped = p.is_name(index) && p.code(index + 1) == "(" && !p.is_part(index);
            let looped = if is_looped { p.loop_table.get(p.name(index)).copied() } else { None };
            let is_lookup = p.code(index) == "[" && p.is_name(index - 1) && p.is_name(index + 1);
            let Some(owner) = looped.or(is_lookup.then(|| p.name(index - 1))) else { continue };
            for &other in p.owned_by(owner.text) {
                if other != number {
                    let mut gets_ours =
                        |this: &Self| *ours.entry(owner).or_insert_with(|| this.gets_ours(func, trust.skip, owner));
                    let skip = match p.functions[other].param(1) {
                        "self" => 2,
                        first => At::from(is_player_name(first) || gets_ours(self)),
                    };
                    if looped.is_none() {
                        self.note_rows_of_table((number, trust.skip), index, (other, skip));
                    }
                    let world = self.world();
                    let limited = trust.limited || world.has(own(number), facts::LIMITS);
                    let is_admin = trust.is_admin || world.proves(own(number), Harm::Kick);
                    self.check_handler(other, Trust { skip, limited, is_admin, ..NO_TRUST });
                }
            }
            if let (Some(&module), None) = (p.aliases.get(owner), looped) {
                if p.code(p.end_of(index) + 1) == "(" {
                    self.check_module(index, module, owner.text);
                }
            }
        }
    }

    /// Whether each "actions[name](state, ...)" in there gives something first that didn't come from the player's device.
    fn gets_ours(&self, func: &Func<'a>, skip: At, owner: Name<'a>) -> bool {
        let p = self.p;
        let mut given = (func.first..=func.last).filter_map(|index| {
            if p.code(index) != "[" || p.name(index - 1) != owner || p.is_part(index - 1) {
                return None;
            }
            let after = p.end_of(index) + 1;
            match p.code(after) {
                "(" => Some(p.arguments(after).first().copied()),
                // pcall(actions[name], state, ...)
                "," if p.code(index - 2) == "(" && p.code(index - 3) == "pcall" => {
                    Some(p.arguments(index - 2).get(1).copied())
                }
                _ => None,
            }
        });
        let is_ours = |first: Option<Range>| {
            first.is_some_and(|first| {
                first.first == first.last && super::trace::is_ours(p, func, skip, first.first, false)
            })
        };
        given.next().is_some_and(is_ours) && given.all(is_ours)
    }

    /// The minute is for text that stays, such as names and signs. In a chat everybody writes as often as they like:
    /// Events.ChatEvent.OnServerEvent:Connect(function(player, message)
    fn is_for_chat(&self, func: &Func<'a>) -> bool {
        let p = self.p;
        let is_chat = |name: &str| name.contains("Chat") || name.starts_with("chat");
        let handler = func.start;
        let is_connected = p.code(handler - 1) == "(" && p.code(handler - 2) == "Connect";
        let is_heard = || (p.chain_start(handler - 2)..handler - 2).any(|at| is_chat(p.code(at)));
        is_connected && is_heard() || func.name.is_some_and(is_chat)
    }

    /// The text is filtered, but players may only change it once a minute.
    fn check_limit(&mut self, number: usize, trust: Trust) {
        let _timer = timings::part(Part::Limits);
        let (p, func, world) = (self.p, &self.p.functions[number], self.world());
        // Nobody types an id or an action.
        let is_typed = func.params.iter().skip(1).any(|name| !super::trace::names_choice(name));
        if !is_typed || trust.limited || !world.has(own(number), facts::FILTERS) || self.is_for_chat(func) {
            return;
        }
        // Their scripts send "Open" and the number of a door.
        if !self.can_be_text(number, trust.skip) || self.is_given_once(func) {
            return;
        }
        if !world.has(own(number), facts::LIMITS) {
            let player = func.param(1);
            let mut edits = Vec::new();
            if player != "..." && trust.skip == 1 {
                let name = func.param(2);
                let statement = format!("if ChatRules_tooSoon({player}, \"{name}\") then return end");
                edits = self.at_start(func, &[statement], false);
            }
            self.report(Problem { edits, ..Problem::new("no-minute-limit", func.line) });
            return;
        }
        let used = self.names_used(number);
        for index in 1..=p.size() {
            if p.code(index + 1) != "=" || !p.has(index, util::LIMIT) || !used.contains(p.code(index)) {
                continue;
            }
            let Some(value) = p.token(index + 2).filter(|value| value.kind == Kind::Number) else { continue };
            if util::number(value.value).is_some_and(|number| number < 60.0) && p.code(index + 3) != "*" {
                let edit = Edit {
                    start: value.start(),
                    end: value.end(),
                    text: "60".into(),
                    line: value.line,
                    old: value.value.into(),
                };
                self.report(Problem { edits: vec![edit], ..Problem::new("short-limit", p.line(index)) });
            }
        }
    }
    /// Does this handler stop if there is a text already, so that nobody can change it?
    /// if profile.studioName then return end ... profile.studioName = result
    fn is_given_once(&self, func: &Func<'a>) -> bool {
        let p = self.p;
        let is_written = |at: &At| p.is_part(*at) && p.code(at - 1) == "." && p.code(at + 1) == "=";
        // What only says that somebody is busy is taken away again.
        let is_kept = |at: &At| {
            let is_number = p.token(at + 2).is_some_and(|value| value.kind == Kind::Number);
            !is_number && !matches!(p.code(at + 2), "true" | "false" | "nil")
        };
        let gone = |field: &str| (1..=p.size()).any(|at| p.code(at) == field && is_written(&at) && !is_kept(&at));
        let written = (func.first..=func.last).filter(|at| is_written(at) && is_kept(at)).map(|at| p.code(at));
        let written: Set<&str> = written.filter(|field| !gone(field)).collect();
        if written.is_empty() {
            return false;
        }
        // "profile.studioName", with nothing or ~= "" behind it
        let is_there = |first: At, last: At| {
            let end = (first..=last).step_by(2).take_while(|at| p.is_name(*at)).find(|at| p.code(at + 1) != ".");
            let end = end.unwrap_or(first);
            let is_none = p.code(end + 1) == "~=" && end + 2 == last && matches!(p.code(last), "nil" | "\"\"" | "''");
            p.is_part(end) && written.contains(p.code(end)) && (end == last || is_none)
        };
        // local function hasName(profile) return profile.studioName ~= nil end
        let asks_for_it = |first: At, last: At| {
            let body = p.function_of(first).filter(|_| p.end_of(first + 1) == last).map(|number| &p.functions[number]);
            body.is_some_and(|body| {
                // Longer ones decide more than that.
                let is_plain = body.last - body.first < 40
                    && !(body.first..body.last)
                        .any(|at| matches!(p.code(at), "not" | "if" | "for" | "while" | "repeat"));
                is_plain && (body.first..=body.last).any(|at| p.is_part(at) && written.contains(p.code(at)))
            })
        };
        (func.first..=func.last).filter(|at| p.code(*at) == "if" && p.starts_statement(*at)).any(|start| {
            let Some(then) = (start..func.last).find(|at| p.code(*at) == "then") else { return false };
            if p.code(then + 1) != "return" {
                return false;
            }
            // One of them is enough: if not profile or profile.studioName then
            let outer = p.outer_open(start);
            let is_or = |at: &At| p.code(*at) == "or" && p.outer_open(*at) == outer;
            let mut ends: Vec<At> = (start..then).filter(is_or).collect();
            ends.push(then);
            let starts = std::iter::once(start).chain(ends.iter().copied());
            starts.zip(&ends).any(|(before, after)| {
                let (first, last) = (before + 1, after - 1);
                is_there(first, last) || asks_for_it(first, last)
            })
        })
    }

    /// Every name a function uses, including the functions it calls in this script.
    fn names_used(&self, number: usize) -> Set<&'a str> {
        let (p, mut used) = (self.p, Set::default());
        let (mut visited, mut queue) = (std::iter::once(number).collect::<Set<_>>(), vec![number]);
        while let Some(current) = queue.pop() {
            let func = &p.functions[current];
            for index in (func.first..=func.last).filter(|index| p.is_name(*index)) {
                used.insert(p.code(index));
                queue.extend(p.function_of(index).filter(|called| visited.insert(*called)));
            }
        }
        used
    }

    // Finding handlers -------------------------------------------------------------------------

    /// The functions that start at `start`, even if they are wrapped, as in debounce(function() ... end).
    fn handlers_at(&self, start: At, all: &mut Vec<Handler>) {
        let p = self.p;
        if let Some(func) = p.function_at(start) {
            all.push(Handler::Here(func));
            return;
        }
        let mut last = start;
        while matches!(p.code(last + 1), "." | ":") {
            last += 2;
        }
        if !p.is_name(last) {
            return;
        }
        if p.code(last + 1) == "(" {
            for range in p.arguments(last + 1) {
                let inner = p.function_at(range.first).or_else(|| p.function_of(range.last));
                all.extend(inner.map(Handler::Here));
            }
        } else if let Some(func) = p.function_of(last) {
            all.push(Handler::Here(func));
        } else if let Some(holder) = p.loop_table.get(p.name(last)).filter(|_| last == start) {
            // for name, handler in handlers do remotes[name].OnServerEvent:Connect(handler) end
            all.extend(p.owned_by(holder.text).iter().map(|number| Handler::Here(*number)));
            all.extend(p.refs.get(*holder).into_iter().flatten().map(|at| Handler::Elsewhere(*at)));
        } else {
            all.push(Handler::Elsewhere(last));
        }
    }

    /// Finds the functions given to an event or callback, such as OnServerEvent:Connect(f).
    pub fn handlers_of(&self, event: &str) -> Vec<Handler> {
        self.events_of(event).into_iter().flat_map(|(_, handlers)| handlers).collect()
    }

    /// The same, each time with the place where the event is taken from its object.
    fn events_of(&self, event: &str) -> Vec<(Option<At>, Vec<Handler>)> {
        let (p, mut all) = (self.p, Vec::new());
        let mut aliases: Map<&str, Option<At>> = Map::default();
        for index in 1..=if p.mentions.contains(event) { p.size() } else { 0 } {
            let is_event = p.code(index) == event && p.code(index - 1) == ".";
            let next = p.code(index + 1);
            if is_event && next != ":" && next != "=" {
                // local event = remote.OnServerEvent
                let first = p.chain_start(index);
                if p.code(first - 1) == "=" && p.is_name(first - 2) {
                    // One name can stand for the events of two remotes.
                    aliases.entry(p.code(first - 2)).and_modify(|at| *at = None).or_insert(Some(index));
                }
            } else if is_event || p.is_name(index) && aliases.contains_key(p.code(index)) {
                let at = if is_event { Some(index) } else { aliases[p.code(index)] };
                let mut handlers = Vec::new();
                if next == ":" && p.code(index + 3) == "(" {
                    self.handlers_at(index + 4, &mut handlers);
                } else if is_event && next == "=" {
                    self.handlers_at(index + 2, &mut handlers);
                }
                all.push((at, handlers));
            }
        }
        all
    }

    fn check_all(&mut self, handlers: Vec<Handler>, trust: Trust) {
        for handler in handlers {
            match handler {
                Handler::Here(func) => self.check_handler(func, trust),
                Handler::Elsewhere(index) => {
                    let call = self.p.reference_to(index);
                    self.check_elsewhere(index, &call);
                }
            }
        }
    }

    /// Checks everything that a player's message can reach.
    fn check_players(&mut self) {
        let _timer = timings::part(Part::Players);
        let p = self.p;
        // A script on the player's device hears the server and not the players. If nobody said where it runs,
        // LocalPlayer gives it away.
        let on_device = match self.file.side {
            Side::Client => true,
            Side::Server => false,
            Side::Unknown => p.mentions.contains("LocalPlayer"),
        };
        if self.file.side != Side::Client {
            let events = ["OnServerEvent", "OnServerInvoke"].into_iter().flat_map(|event| self.events_of(event));
            let events: Vec<_> = events.collect();
            events.iter().for_each(|(event, handlers)| self.note_rows(*event, handlers));
            for (_, handlers) in events {
                self.check_all(handlers, NO_TRUST);
            }
        }
        if !on_device {
            for index in 1..=p.size() {
                if p.is_name(index) && p.code(index + 1) == "(" && p.code(index - 1) != "function" {
                    let name = p.code(index);
                    let own = p.function_of(index).map(|own| &self.file.records[own]);
                    if self.game.is_some_and(|game| game.is_registrar(name))
                        || own.is_some_and(|own| !own.registers.is_empty())
                    {
                        self.check_registered(index);
                    }
                }
            }
        }
        self.check_loaded();
        self.check_libraries();
    }

    /// "Router.on('Rename', function(player, text) ... end)", where Router runs it when a message arrives.
    fn check_registered(&mut self, index: At) {
        let (p, world) = (self.p, self.world());
        let call = p.call_at(index);
        let found = world.candidates(&call, OWN);
        let is_sure = found.exact || found.len() == 1 && !world.record(found[0]).registers.is_empty();
        let mut routes: Vec<(Vec<At>, Trust)> = Vec::new();
        for id in found.iter().filter(|_| is_sure) {
            let (record, file) = (world.record(*id), world.head(id.file));
            let (mut limited, mut is_checked) = (file.limited, false);
            let before = file.itself().and_then(|module| Some(self.game?.before(module)));
            for (from, item) in before.into_iter().flatten() {
                let has = |fact| match &item.what {
                    Listener::Here(index) => world.has(Id { file: from, index: *index }, fact),
                    Listener::There(call) => world.call_has(call, fact, from),
                };
                limited = limited || has(facts::LIMITS);
                is_checked = is_checked || has(facts::INSPECTS);
            }
            limited = limited
                || (index + 2..=p.end_of(index + 1)).any(|at| {
                    p.is_name(at) && p.code(at + 1) == "=" && has_any(p.code(at), &["limit", "cooldown", "rate"])
                });
            let shift = At::from(record.method && !call.colon) - At::from(call.colon && !record.method);
            let positions = record.registers.iter().map(|param| param + shift).collect();
            routes.push((positions, Trust { limited, is_checked, ..NO_TRUST }));
        }
        let arguments = p.arguments(index + 1);
        for (positions, trust) in routes {
            for position in positions {
                let range = usize::try_from(position - 1).ok().and_then(|at| arguments.get(at));
                let Some(range) = range else { continue };
                if p.code(range.first) == "{" {
                    let mut at = range.first;
                    while at < range.last {
                        at += 1;
                        if let Some(func) = p.function_at(at) {
                            self.check_handler(func, trust);
                            at = p.functions[func].last;
                        }
                    }
                } else if let (Some(module), true) = (p.alias_of(*range), self.game.is_some()) {
                    self.check_module(range.first, module, module.word());
                } else {
                    let mut handlers = Vec::new();
                    self.handlers_at(range.first, &mut handlers);
                    self.check_all(handlers, trust);
                }
            }
        }
    }

    /// A script loaded by a loop such as "commands[module.Name] = require(module)", then run for players.
    fn check_loaded(&mut self) {
        let (p, Some(game), Some(module)) = (self.p, self.game, self.p.itself()) else { return };
        let dispatch = game.dispatch();
        if dispatch.names.is_empty() && !dispatch.any || game.is_required(module) {
            return;
        }
        let is_elsewhere = p.aims.is_for_devices() || !p.aims.is_in(&dispatch.folders);
        let is_gated = dispatch.field.is_some_and(|field| p.mentions.contains(field));
        for (number, func) in p.real_functions().iter().enumerate() {
            let is_shared = func.owner.is_some() || p.in_table(func.start);
            if is_shared && func.name.is_some_and(|name| dispatch.names.contains(name))
                || dispatch.any && self.file.whole == Some(number)
            {
                let trust = Trust {
                    skip: if func.param(1) == "self" { 2 } else { 1 },
                    limited: dispatch.limited,
                    is_admin: dispatch.checked || is_gated,
                    is_checked: false,
                    is_elsewhere,
                };
                self.check_handler(number, trust);
            }
        }
    }

    /// Popular networking libraries have their own ways to listen to players.
    fn check_libraries(&mut self) {
        let p = self.p;
        for (number, func) in p.real_functions().iter().enumerate() {
            if func.owner == Some("Client") && func.method && func.params.len() >= 2 {
                self.check_handler(number, NO_TRUST); // Knit: function Service.Client:Rename(player, text)
            }
        }
        for index in 1..=p.size() {
            if !p.is_name(index) || p.code(index + 1) != "(" || !p.is_part(index) || !listens(p.code(index)) {
                continue;
            }
            let (mut at, mut is_network) = (index - 2, false);
            while p.is_name(at) {
                // remoteEvent.OnClientEvent:Connect(function(player, news) ... end) hears the server.
                if matches!(p.code(at), "OnClientEvent" | "OnClientInvoke") {
                    is_network = false;
                    break;
                }
                let name = p.code(at).to_ascii_lowercase();
                is_network = is_network
                    || name == "client"
                    || name.starts_with("net")
                    || has_any(&name, &["network", "remote", "bridge", "packet"]);
                if !p.is_part(at) {
                    break;
                }
                at -= 2;
            }
            let (mut cursor, last) = (index + 2, p.end_of(index + 1));
            while is_network && cursor < last {
                if let Some(number) = p.function_at(cursor) {
                    let func = &p.functions[number];
                    if func.params.len() >= 2 && super::parse::player_like(func.param(1)) {
                        self.check_handler(number, NO_TRUST);
                    }
                    cursor = func.last;
                }
                cursor += 1;
            }
        }
    }

    /// Is "guide:Chat(...)" a function that the game wrote itself, and not the one from Roblox?
    fn is_own_method(&self, index: At) -> bool {
        let p = self.p;
        if p.code(p.chain_start(index) - 1) == "function" {
            return true;
        }
        let call = p.call_at(index);
        let found = self.world().candidates(&call, OWN);
        found.exact && !found.is_empty()
            || p.real_functions().iter().any(|func| func.name == Some(call.name) && func.owner == call.receiver)
    }

    /// Is this "function Net:InvokeClient(...)", or "Net:InvokeClient(...)" for a function that the game wrote? In
    /// "self.remote:InvokeClient(...)" it's the one from Roblox.
    pub(super) fn is_own_invoke(&self, index: At) -> bool {
        let p = self.p;
        let start = p.chain_start(index);
        let (name, given) = (p.code(start), p.arguments(index + 1));
        let is_player = |range: &Range| super::parse::player_like(p.code(range.last));
        // Roblox's own wants the player first.
        let has_other_first = !given.first().is_some_and(is_player) && given.iter().skip(1).any(is_player);
        let has_owner = || name == "self" || p.aliases.contains(p.name(start)) || !p.owned_by(name).is_empty();
        p.code(start - 1) == "function"
            || has_other_first
            || start == index - 2 && has_owner() && self.is_own_method(index)
    }

    // Old features and the 2027 changes --------------------------------------------------------

    /// Is the joint in `joint:IsA("Motor6D")` one that only this game has, going by its name? Those stay as they are.
    fn is_own_joint(&self, joint: At) -> bool {
        let p = self.p;
        if !p.is_name(joint) || p.is_part(joint) {
            return false;
        }
        if joints::Asked::new(p, joint + 4).is_some_and(|asked| asked.is_own()) {
            return true;
        }
        // local joint = rig:FindFirstChild("SwordJoint", true)
        let Some(open) = p.assigned.get(p.name(joint)).and_then(|value| p.open_of(value.last)) else { return false };
        matches!(p.code(open - 1), "FindFirstChild" | "WaitForChild")
            && p.text(open + 1).is_some_and(joints::is_own_name)
    }

    /// Whose joints this script is about. Only those of R15 avatars change: the ones of doors, pets, statues and R6
    /// avatars stay as they are. The name of a variable says nothing: local RightHip = Torso["Right Hip"].
    fn joints_of(p: &Parsed) -> Joints {
        let (mut r6, mut avatar) = (false, false);
        for index in 1..=p.size() {
            let Some(word) = p.text(index).or_else(|| p.is_part(index).then(|| p.code(index))) else {
                avatar = avatar || p.is_name(index) && says_character(p.code(index));
                continue;
            };
            if is_r15_part(word) {
                return Joints::Avatars;
            }
            // A script inside an avatar: script.Parent:WaitForChild("Humanoid")
            let is_inside = || {
                let open = if p.text(index).is_some() { index - 3 } else { index - 1 };
                p.code(open - 1) == "Parent" && p.code(open - 3) == "script"
            };
            r6 |= is_r6_joint(word);
            // torso.Neck, head:WaitForChild("Neck")
            let is_neck = || {
                let owner = if p.text(index).is_some() { index - 4 } else { index - 2 };
                let owner = p.value(owner).to_ascii_lowercase();
                word == "Neck" && (owner.ends_with("torso") || owner == "head")
            };
            avatar = avatar
                || says_character(word)
                || word == "AnimationConstraint"
                || word == "Humanoid" && is_inside()
                || is_neck();
        }
        match (r6, avatar) {
            (true, _) => Joints::R6,
            (false, true) => Joints::Avatars,
            (false, false) => Joints::Others,
        }
    }

    /// Is the joint in `joint:IsA("Motor6D")` found by its name? Or is it one of `named`, whose name the script asks for?
    /// If not, the script means every joint.
    fn goes_by_name(&self, joint: At, named: &Set<Name<'a>>) -> bool {
        let p = self.p;
        let is_found = || {
            let open = p.assigned.get(p.name(joint)).and_then(|value| p.open_of(value.last));
            open.is_some_and(|open| matches!(p.code(open - 1), "FindFirstChild" | "WaitForChild"))
        };
        p.is_name(joint) && !p.is_part(joint) && (named.contains(&p.name(joint)) || is_found())
    }

    /// Is the joint in `joint:IsA("Motor6D")` always the one with a name that only R6 avatars have?
    fn is_r6_by_name(&self, joint: At) -> bool {
        let (p, name) = (self.p, self.p.name(joint));
        let Some(found) = p.assigned.get(name).filter(|_| name.variable > 0) else { return false };
        let asks = |open: At| {
            matches!(p.code(open - 1), "FindFirstChild" | "WaitForChild") && p.text(open + 1).is_some_and(is_r6_joint)
        };
        // local joint = if root then root:FindFirstChild("RootJoint") else nil
        let is_or_nil = p.code(found.first) == "if" && p.code(found.last - 1) == "else" && p.code(found.last) == "nil";
        let last = if is_or_nil { found.last - 2 } else { found.last };
        p.open_of(last).is_some_and(asks)
            && !(found.first..last).any(|index| matches!(p.code(index), "or" | "else" | "elseif"))
            && (1..=p.size()).filter(|index| p.name(*index) == name && p.code(index + 1) == "=").count() == 1
    }

    /// Is the joint in `joint:IsA("Motor6D")` one of the part "Torso"? Avatars of the new kind have an "UpperTorso".
    /// local torso = model:WaitForChild("Torso") local neck = torso:FindFirstChild("Neck")
    fn is_in_torso(&self, joint: At) -> bool {
        let p = self.p;
        // What a variable that only ever gets one value gets from a search: the bracket of that.
        let search = |at: At| {
            let name = p.name(at);
            let found = p.assigned.get(name).filter(|_| name.variable > 0)?;
            let is_only = !(found.first..=found.last).any(|index| p.code(index) == "or")
                && (1..=p.size()).filter(|index| p.name(*index) == name && p.code(index + 1) == "=").count() == 1;
            p.open_of(found.last)
                .filter(|open| is_only && matches!(p.code(open - 1), "FindFirstChild" | "WaitForChild"))
        };
        // for _, joint in torso:GetChildren() do
        let in_loop = || {
            let get = p.loop_over(joint).filter(|get| p.code(*get) == "GetChildren")?;
            Some(get - 2).filter(|owner| p.is_part(*owner) || search(*owner).is_some())
        };
        let Some(owner) = search(joint).map(|open| open - 3).or_else(in_loop) else { return false };
        // local Torso = character:WaitForChild("UpperTorso")
        let source = p.assigned.get(p.name(owner)).filter(|_| !p.is_part(owner));
        match source {
            Some(source) if search(owner).is_none() => p.name_ending(source.last) == Some("Torso"),
            Some(_) => search(owner).is_some_and(|open| p.text(open + 1) == Some("Torso")),
            None => p.code(owner) == "Torso",
        }
    }

    /// Does the script also know what to do if the joint in `joint:IsA("Motor6D")` is one of the new ones? Then it reads
    /// the attachments that only those have, asks for them, or the types in the function name them.
    fn is_for_both(&self, joint: At) -> bool {
        let (p, name) = (self.p, self.p.name(joint));
        // Types are no tokens: function turn(joint: Motor6D | AnimationConstraint)
        let is_typed = |func: &Func| {
            let place = |at: At| p.token(at).map_or(0, |token| token.start());
            let source = p.source.get(place(func.start)..place(func.last)).unwrap_or_default();
            source.match_indices("AnimationConstraint").any(|(at, _)| {
                let line = source[..at].rsplit('\n').next().unwrap_or_default();
                line.trim_end().ends_with([':', '|']) && !line.contains("--")
            })
        };
        if p.enclosing(joint).is_some_and(is_typed)
            || self.asks_for_new(joint)
            || self.goes_other_way(joint)
            || self.keeps_answer(joint)
        {
            return true;
        }
        if name.variable == 0 {
            return false;
        }
        if self.is_moved_anyway(joint) {
            return true;
        }
        let (mut reads, mut asks_part) = (false, false);
        for at in (1..=p.size()).filter(|at| p.name(*at) == name) {
            match (p.code(at + 1), p.code(at + 2)) {
                (".", "Attachment0" | "Attachment1") if p.code(at + 3) != "=" => reads = true,
                (":", "IsA") => match p.text(at + 4) {
                    Some("AnimationConstraint") => return true,
                    // The attachments are those of this one: thing:IsA("BallSocketConstraint")
                    Some(class) if class.ends_with("Constraint") => return false,
                    Some("Attachment") => asks_part = true,
                    _ => {}
                },
                _ => {}
            }
        }
        reads || asks_part && (1..=p.size()).any(|at| p.text(at) == Some("AnimationConstraint"))
    }

    /// Does the script ask for a new joint at the same place, as in `joint.driver:IsA("AnimationConstraint")`? This is
    /// about longer ways than a variable.
    fn asks_for_new(&self, joint: At) -> bool {
        let p = self.p;
        let first = p.chain_start(joint);
        let is_same = |last: At| {
            let start = last - (joint - first);
            p.chain_start(last) == start && (0..=joint - first).all(|at| p.code(start + at) == p.code(first + at))
        };
        first < joint
            && (1..=p.size())
                .any(|at| p.text(at) == Some("AnimationConstraint") && p.code(at - 2) == "IsA" && is_same(at - 4))
    }

    /// `if not joint:IsA("Motor6D") then self.useIK = true end`: the script does something else then, and goes on.
    fn goes_other_way(&self, joint: At) -> bool {
        let p = self.p;
        let (first, then) = (p.path_start(joint), p.end_of(joint + 3) + 1);
        if p.code(first - 1) != "not" || p.code(first - 2) != "if" || p.code(then) != "then" {
            return false;
        }
        let mut body = then + 1..p.end_of(first - 2);
        let gives_up = |at: At| {
            matches!(p.code(at), "return" | "continue" | "break" | "else" | "elseif" | "warn" | "error" | "print")
                || p.code(at + 1) == "=" && (p.name(at) == p.name(joint) || p.code(at + 2) == "nil")
        };
        !body.is_empty() && !body.any(gives_up)
    }

    /// `pose.isOld[name] = joint:IsA("Motor6D")` in a script that also asks for the new joints: it only notes the kind.
    fn keeps_answer(&self, joint: At) -> bool {
        let p = self.p;
        let after = p.end_of(joint + 3) + 1;
        p.code(p.path_start(joint) - 1) == "="
            && (p.starts_statement(after) || matches!(p.code(after), "" | "end" | ";" | "," | "}"))
            && (1..=p.size()).any(|at| p.text(at) == Some("AnimationConstraint") && p.code(at - 2) == "IsA")
    }

    /// Does the function also set the Transform of this joint, whatever kind it is? Both kinds have one.
    fn is_moved_anyway(&self, joint: At) -> bool {
        let (p, name) = (self.p, self.p.name(joint));
        // local any = joint :: any
        let is_it = |at: At| {
            let is_same = |value: &Range| value.first == value.last && p.name(value.first) == name;
            !p.is_part(at) && (p.name(at) == name || p.assigned.get(p.name(at)).is_some_and(is_same))
        };
        let is_gated = |at: At| {
            let asks =
                |start: At| (start..at).take_while(|at| p.code(*at) != "then").any(|at| p.text(at) == Some("Motor6D"));
            p.conditions(at).into_iter().any(|(start, is_true)| is_true && asks(start))
        };
        p.enclosing(joint).is_some_and(|func| {
            let mut moves = (func.first..=func.last)
                .filter(|at| p.code(*at) == "Transform" && p.is_part(*at) && p.code(at + 1) == "=" && is_it(at - 2));
            moves.any(|at| !is_gated(at))
        })
    }

    /// Is `part` one of the things in a weapon or its handle? for _, part in handle:GetChildren() do
    /// The handle can be found in a loop itself: for _, handle in weapon:GetDescendants() do
    fn is_in_a_weapon(&self, part: At) -> bool {
        let p = self.p;
        let says_weapon = |holder: &str| {
            let holder = holder.to_ascii_lowercase();
            ["handle", "weapon", "tool", "gun", "sword", "muzzle"].iter().any(|word| holder.ends_with(word))
                || ["weapon", "sword"].iter().any(|word| holder.starts_with(word))
        };
        let mut around = std::iter::successors(p.loop_over(part), |get| p.loop_over(get - 2)).take(4);
        // The variable can say it, and so can the name of what is in it.
        around.any(|get| says_weapon(p.code(get - 2)) || p.name_ending(get - 2).is_some_and(says_weapon))
    }

    /// Is the neck at `index` that of an R6 avatar? The function around it also has joints that only those have.
    fn is_r6_neck(&self, index: At) -> bool {
        let p = self.p;
        p.enclosing(index).is_some_and(|func| {
            let words = || (func.first..=func.last).filter_map(|at| p.text(at).or_else(|| Some(p.code(at))));
            words().any(is_r6_joint) && !words().any(is_r15_part)
        })
    }

    /// Is this only for avatars of the old kind? if humanoid.RigType == Enum.HumanoidRigType.R6 then
    /// Or a function about the part "Torso", which only they have.
    fn is_for_r6(&self, index: At) -> bool {
        let p = self.p;
        for (start, is_true) in p.conditions(index) {
            let mut words = (start..index).take_while(|at| p.code(*at) != "then");
            if let Some(at) = words.find(|at| matches!(p.value(*at), "R6" | "R15")) {
                return (p.value(at) == "R6")
                    == ((p.code(at - 1) != "~=" && !(start..at).any(|at| p.code(at) == "~=")) == is_true);
            }
        }
        let says = |func: &Func, word: &str| (func.first..=func.last).any(|at| p.value(at) == word);
        p.enclosing(index).is_some_and(|func| {
            let is_new = |at: At| is_r15_part(p.value(at)) || p.value(at) == "Humanoid";
            let has_old = (func.first..=func.last).any(|at| p.text(at).is_some_and(is_r6_joint));
            let is_new = |at: At| is_new(at) && !(has_old && p.value(at) == "Humanoid");
            says(func, "Torso") && !(func.first..=func.last).any(is_new)
        })
    }

    /// Does an "if" around this ask which of the two chats the game has?
    fn asks_for_chat(&self, index: At) -> bool {
        let p = self.p;
        let asks =
            |start: At| (start..index).take_while(|at| p.code(*at) != "then").any(|at| p.code(at) == "ChatVersion");
        p.conditions(index).into_iter().any(|(start, _)| asks(start))
    }

    /// Does this only run in games with the old chat, or if the new one didn't show the message?
    fn is_for_old_chat(&self, index: At) -> bool {
        let p = self.p;
        // Whether the game has the new chat if this condition is true. Without `is_true`, whether it has if it is false.
        let has_new = |start: At, is_true: bool| {
            let last = (start..index).find(|at| p.code(*at) == "then")?;
            let is_unclear = |at: At| matches!(p.code(at), "or" | "not") || p.code(at) == "and" && !is_true;
            let asked =
                (start..last).find(|at| p.code(*at) == "ChatVersion" && matches!(p.code(at + 1), "==" | "~="))?;
            let is_new = (asked + 2..last).find_map(|at| match p.code(at) {
                "TextChatService" => Some(true),
                "LegacyChatService" => Some(false),
                _ => None,
            })?;
            (!(start..last).any(is_unclear)).then_some((is_new == (p.code(asked + 1) == "==")) == is_true)
        };
        // if channel then channel:DisplaySystemMessage(text) ... else
        let shows_new = |start: At| {
            let mut at = (start..index).find(|at| p.code(*at) == "then").unwrap_or(index);
            while at < index && !matches!(p.code(at), "else" | "elseif" | "end") {
                if matches!(p.code(at), "DisplaySystemMessage" | "DisplayBubble") && p.code(at - 1) == ":" {
                    return true;
                }
                at = if opens(p, at) { p.end_of(at).max(at) + 1 } else { at + 1 };
            }
            false
        };
        let is_other =
            |(start, is_true): (At, bool)| has_new(start, is_true) == Some(false) || !is_true && shows_new(start);
        if p.conditions(index).into_iter().any(is_other) {
            return true;
        }
        // Has the function ended before for games with the new chat? Another part of the same "if" doesn't count.
        let (mut at, mut left, mut around) = (1, false, false);
        while at < index {
            let end = if opens(p, at) { p.end_of(at).max(at) } else { at };
            match p.code(at) {
                "if" if end < index => {
                    left |= p.leaves(at, end) && (has_new(at, false) == Some(false) || shows_new(at));
                }
                "if" => around = left,
                "else" | "elseif" if p.starts_statement(at) => left = around,
                _ => {}
            }
            at = if end < index { end } else { at } + 1;
        }
        left
    }

    /// Does the function that hears "player.Chatted" ask which of the two chats the game has?
    fn hears_with_question(&self, index: At) -> bool {
        let p = self.p;
        let handler = p.function_here(index + 4).filter(|_| p.code(index + 1) == ":" && p.code(index + 3) == "(");
        handler.is_some_and(|number| {
            let func = &p.functions[number];
            (func.first..=func.last).any(|at| p.code(at) == "ChatVersion")
        })
    }

    fn check_old(&mut self) {
        let _timer = timings::part(Part::Old);
        let p = self.p;
        let joints = LazyCell::new(|| Self::joints_of(p));
        let named: LazyCell<Set<Name>, _> = LazyCell::new(|| {
            (1..=p.size()).filter(|at| p.code(at + 1) == "." && p.code(at + 2) == "Name").map(|at| p.name(at)).collect()
        });
        let new_joints: LazyCell<Vec<At>, _> =
            LazyCell::new(|| (1..=p.size()).filter(|at| p.text(*at) == Some("AnimationConstraint")).collect());
        let later = |name: &str, line: u32| Problem {
            todo: Some(rules::later_todo(name).into()),
            ..Problem::new("may-2027", line)
        };
        let is_avatar_joint =
            |name: &str| matches!(name, "Neck" | "Waist" | "RightShoulder" | "LeftShoulder" | "RightHip" | "LeftHip");
        for index in 1..=p.size() {
            let (value, previous, line) = (p.code(index), p.code(index - 1), p.line(index));
            match (p.text(index), previous) {
                (Some("Motor6D"), "(") => {
                    let finder = p.code(index - 2);
                    // "IsA("Motor6D") or IsA("AnimationConstraint")" is ready for the new joints, also if one of them
                    // is asked elsewhere in the function.
                    let around = p.enclosing(index);
                    let knows_new = new_joints.iter().any(|new| {
                        (index - 12..=index + 12).contains(new) || around.is_some_and(|func| func.holds(*new))
                    });
                    // "joint:IsA("Motor6D") or joint:IsA("Bone")": avatars have no bones, so it is about the game's own.
                    // The same goes for a WeldConstraint, which only other models are held together with.
                    let with_others = finder == "IsA" && {
                        let asked = asked_with(p, index);
                        asked.iter().any(|class| matches!(*class, "Bone" | "WeldConstraint"))
                    };
                    if matches!(finder, "IsA" | "FindFirstChildOfClass" | "FindFirstChildWhichIsA")
                        && !with_others
                        && !knows_new
                        && *joints != Joints::Others
                        && (finder == "IsA" || *joints == Joints::Avatars && is_body(p, index - 4))
                        && !(finder == "IsA"
                            && (self.is_own_joint(index - 4)
                                || self.is_r6_by_name(index - 4)
                                || self.is_in_torso(index - 4)))
                        && !(finder == "IsA" && *joints == Joints::R6 && self.goes_by_name(index - 4, &named))
                        && !self.is_for_r6(index)
                        && !(finder == "IsA"
                            && (self.is_for_both(index - 4)
                                || self.is_in_a_weapon(index - 4)
                                || whose::is_own_joint(p, index - 4)))
                        && !(finder != "IsA" && whose::is_own_body(p, index - 4))
                    {
                        self.report(Problem::new("feb-2027", line));
                    }
                }
                (Some("Motor6D"), "==" | "~=")
                    if p.code(index - 2) == "ClassName"
                        && *joints != Joints::Others
                        && !whose::is_own_joint(p, index - 4) =>
                {
                    self.report(Problem::new("feb-2027", line));
                }
                (Some("ChatMakeSystemMessage"), "(")
                    if p.code(index - 2) == "SetCore" && !self.asks_for_chat(index) && !self.is_for_old_chat(index) =>
                {
                    self.report(Problem::new("old-chat-call", line));
                }
                _ => {}
            }
            match (value, previous) {
                ("GetChatForUserAsync", ":") => {
                    let edit = Edit {
                        text: "GetNonChatStringForUserAsync".into(),
                        start: p.token(index).map_or(0, |token| token.start()),
                        old: value.into(),
                        ..self.insert_after(index, String::new())
                    };
                    self.report(Problem { edits: vec![edit], ..Problem::new("blank-filter", line) });
                }
                ("C0" | "C1", ".") if p.code(index + 1) == "=" => {
                    let is_joint =
                        is_avatar_joint(p.code(index - 2)) || p.name_ending(index - 2).is_some_and(is_avatar_joint);
                    if is_joint
                        && *joints == Joints::Avatars
                        && !self.is_for_r6(index)
                        && !self.is_r6_neck(index)
                        && !self.is_in_torso(index - 2)
                        && (is_body(p, index - 4)
                            || !joints::is_built_here(p, p.name_ending(index - 2).unwrap_or_default()))
                        && !whose::is_own_joint(p, index - 2)
                    {
                        self.report(Problem::new("feb-2027", line));
                    }
                }
                ("Chat", ":")
                    if p.code(index + 1) == "(" && !self.is_own_method(index) && !self.is_for_old_chat(index) =>
                {
                    self.report(Problem::new("old-chat-call", line));
                }
                ("SendAsync", ":") if !self.is_own_method(index) => self.report(later(value, line)),
                // "Remotes.Chatted.OnServerEvent" is a remote with that name.
                ("Chatted", ".")
                    if (p.code(index + 2).starts_with("On") && p.code(index + 1) == ".")
                        || p.code(index + 2).starts_with("Fire") => {}
                // "ReplicatedStorage.Chatted.Extra" is a thing with that name, and "connections.Chatted()" an own function.
                ("Chatted", ".")
                    if matches!(p.code(index + 1), "(" | "=" | "then")
                        || p.code(index + 1) == "." && !is_event_use(p.code(index + 2)) => {}
                // function commands.Chatted(player, text)
                ("Chatted", ".")
                    if p.functions
                        .iter()
                        .any(|func| func.name == Some(value) && func.owner == Some(p.code(index - 2))) => {}
                // if TextChatService.ChatVersion ~= Enum.ChatVersion.TextChatService then
                ("Chatted", ".")
                    if p.mentions.contains("ChatVersion")
                        && (self.asks_for_chat(index) || self.hears_with_question(index)) => {}
                // A text box of your own with something in front: self.PrefixText = Label.new(...)
                ("PrefixText", ".") if p.code(index - 2) == "self" && !p.is_part(index - 2) => {}
                ("Chatted" | "OnIncomingMessage" | "PrefixText", ".") => {
                    self.report(later(value, line));
                }
                _ => {}
            }
        }
        // Functions that read the messages, and the name of the message.
        let mut reads: Vec<(usize, &str)> = Vec::new();
        for event in [
            "OnIncomingMessage",
            "MessageReceived",
            "SendingMessage",
            "ShouldDeliverCallback",
            "OnBubbleAdded",
            "OnChatWindowAdded",
        ] {
            for handler in self.handlers_of(event) {
                if let Handler::Here(func) = handler {
                    add(&mut reads, (func, p.functions[func].param(1)));
                }
            }
        }
        for (number, func) in p.real_functions().iter().enumerate() {
            let typed =
                func.params.iter().zip(&func.sorts).filter(|(_, sort)| sort_of(p, self.game, **sort) == Sort::Message);
            typed.for_each(|(name, _)| add(&mut reads, (number, name)));
        }
        for (func, name) in reads.into_iter().filter(|(_, name)| !name.is_empty()) {
            for index in p.functions[func].first..=p.functions[func].last {
                let field = p.code(index + 2);
                if p.code(index) == name
                    && p.code(index - 1) != "."
                    && p.code(index + 1) == "."
                    && matches!(field, "Text" | "Translation")
                {
                    self.report(later(field, p.line(index)));
                }
            }
        }
    }
}

/// Does a block or a bracket start here?
fn opens(p: &Parsed, at: At) -> bool {
    match p.code(at) {
        "if" => p.starts_statement(at),
        word => matches!(word, "for" | "while" | "do" | "function" | "repeat" | "(" | "{" | "["),
    }
}

fn listens(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "on" | "connect"
            | "listen"
            | "bind"
            | "handle"
            | "once"
            | "onevent"
            | "oninvoke"
            | "setcallback"
            | "bindevents"
            | "bindfunctions"
            | "onserver"
            | "onserverevent"
            | "onserverinvoke"
    )
}

/// Whose joints a script is about.
#[derive(Clone, Copy, PartialEq)]
enum Joints {
    /// Those of players, which are R15 avatars in most games.
    Avatars,
    /// Those of R6 avatars, whose joints have names of their own.
    R6,
    /// Nothing says that it is about avatars at all.
    Others,
}

/// Is the thing that ends at `index` an avatar or a part of one, going by its names?
fn is_body(p: &Parsed, index: At) -> bool {
    let is_part = |name: &str| {
        says_character(name)
            || name.ends_with("Torso")
            || name.ends_with("Arm")
            || name.ends_with("Leg")
            || matches!(name, "Head" | "HumanoidRootPart" | "torso" | "arm" | "leg" | "head")
    };
    let name = p.name_ending(index).unwrap_or_default();
    let is_named = |at: At| is_part(p.text(at).unwrap_or_else(|| p.code(at)));
    is_part(name)
        || (p.chain_start(index)..=index).any(is_named)
        || p.assigned.get(p.name(index)).is_some_and(|value| (value.first..=value.last).any(is_named))
}

/// Does this name or text speak of an avatar?
fn says_character(word: &str) -> bool {
    let word = word.to_ascii_lowercase();
    word == "char" || word.contains("character") || word.contains("avatar")
}

/// The names of parts and joints that only R15 avatars have.
fn is_r15_part(name: &str) -> bool {
    let part = name.trim_start_matches("Left").trim_start_matches("Right");
    matches!(name, "R15" | "UpperTorso" | "LowerTorso" | "Waist")
        || (part != name
            && matches!(
                part,
                "Shoulder" | "Elbow" | "Wrist" | "Hip" | "Knee" | "Ankle" | "UpperArm" | "LowerArm" | "Hand"
            ))
        || matches!(part, "UpperLeg" | "LowerLeg" | "Foot") && part != name
}

/// The names of joints that only R6 avatars have.
fn is_r6_joint(name: &str) -> bool {
    matches!(name, "Left Shoulder" | "Right Shoulder" | "Left Hip" | "Right Hip" | "RootJoint")
}

/// The other classes in "joint:IsA("Motor6D") or joint:IsA("Weld")", if the first text is at `index`.
fn asked_with<'a>(p: &Parsed<'a>, index: At) -> Vec<&'a str> {
    let thing = p.path_start(index - 4);
    // The place of the text in "joint:IsA("Weld")", if that is asked about the same joint.
    let is_same = |text: At| {
        p.code(text - 2) == "IsA"
            && p.code(text + 1) == ")"
            && p.path_start(text - 4) == text - 4
            && p.name(text - 4) == p.name(thing)
    };
    let mut all = Vec::new();
    let mut at = index;
    while p.code(at + 2) == "or" && is_same(at + 7) {
        at += 7;
        all.extend(p.text(at));
    }
    at = index;
    while at > 7 && p.code(at - 5) == "or" && is_same(at - 7) {
        at -= 7;
        all.extend(p.text(at));
    }
    all
}
