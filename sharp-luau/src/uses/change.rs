//! What a change would do, before anybody makes it.
//!
//! First the places that use the thing are looked at: which of them fail then, which only get something else, and for
//! which nobody can say. Then the change is made in a copy of what the program knows, and that copy is checked like
//! after an edit. The game itself stays as it is.

use std::collections::HashMap;
use std::sync::Arc;

use super::read::ANY;
use super::{local, sides, About, Does, Sure, Thing, Use, Uses};
use crate::budget::Budget;
use crate::game::session::uses::Names;
use crate::game::session::{Item, Question, Session, Stopped, Told};
use crate::game::side::Side;
use crate::game::{Edit, Finding};
use crate::lexer::{lex, Tok};

/// What a module gives.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Table,
    Function,
    Other,
}

/// A change that somebody thinks about.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// The thing gets this place, which can have another name or another parent.
    Move {
        thing: Thing,
        to: Vec<Arc<str>>,
    },
    Delete(Thing),
    /// The function takes these, without the hidden "self".
    Parameters {
        script: usize,
        path: Vec<Arc<str>>,
        params: Vec<String>,
        is_method: bool,
    },
    /// The module doesn't give this any more.
    Remove {
        script: usize,
        path: Vec<Arc<str>>,
    },
    /// It is something else than before.
    Value {
        script: usize,
        path: Vec<Arc<str>>,
    },
    Gives {
        script: usize,
        kind: Kind,
    },
    Shared(Arc<str>),
    Attribute {
        name: Arc<str>,
        of: Option<Thing>,
    },
    /// The script runs there from now on.
    Side {
        script: usize,
        side: Side,
    },
}

/// A place that notices the change.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub place: Use,
    /// It doesn't work any more. Otherwise it only gets something else than before.
    pub fails: bool,
    pub says: String,
}

/// What the check says about the copy.
#[derive(Clone, Default)]
pub struct Effect {
    pub new: Vec<Finding>,
    pub gone: Vec<Finding>,
}

#[derive(Clone, Default)]
pub struct Outcome {
    pub hits: Vec<Hit>,
    /// Lines that use a variable which gets its value at one of the hit places.
    pub follows: Vec<Use>,
    /// Nobody can say what happens there.
    pub unclear: Vec<Use>,
    /// Places that go there and still work.
    pub stays: usize,
    /// The scripts that are in the thing.
    pub inside: Vec<usize>,
    /// Scripts that need one of the hit ones over others, each with the one through which it does.
    pub behind: Vec<(usize, usize)>,
    pub elsewhere: usize,
    pub unread: Vec<usize>,
    /// Nothing if the change can't be made in a copy.
    pub effect: Option<Effect>,
}

/// The text with these edits. Nothing if they don't fit.
pub fn with_edits(source: &str, edits: &[Edit]) -> Option<String> {
    let mut new = String::with_capacity(source.len());
    let mut at = 0;
    for edit in edits {
        if source.get(edit.start..edit.end)? != edit.old {
            return None;
        }
        new += source.get(at..edit.start)?;
        new += &edit.text;
        at = edit.end;
    }
    new += source.get(at..)?;
    Some(new)
}

/// Asks a question, whose answer is always of the same kind.
macro_rules! told {
    ($session:expr, $question:expr, $names:expr, $budget:expr, $kind:ident) => {
        match $session.tell($question, $names, $budget)? {
            Told::$kind(answer) => answer,
            _ => return Err(Stopped::Broken),
        }
    };
}

fn many(count: usize, one: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {one}s")
    }
}

/// Says what a change does. `copy` has the scripts as they are after it, if it is one of the place or the kind of things.
///
/// # Errors
/// If it was stopped.
pub fn change(
    session: &mut Session,
    before: &[Finding],
    change: &Change,
    copy: Option<Vec<Item>>,
    names: &Names,
    budget: &Arc<Budget>,
) -> Result<Outcome, Stopped> {
    let mut outcome = Outcome::default();
    let mut copy = copy;
    match change {
        Change::Move { thing, to } => {
            let moved = told!(session, Question::Moved(thing.clone(), Some(to.clone())), names, budget, Moved);
            let to = to.join(".");
            outcome.take(moved, |place| match place.does {
                Does::Loads => format!("This \"require\" would find nothing, because the thing is then at {to}."),
                _ => format!("This way would lead nowhere, because the thing is then at {to}."),
            });
        }
        Change::Delete(thing) => {
            let moved = told!(session, Question::Moved(thing.clone(), None), names, budget, Moved);
            outcome.take(moved, |_| "What this gets would be gone.".into());
        }
        Change::Parameters { script, path, params, is_method } => {
            let about = About::Field { script: *script, path: path.clone() };
            let uses = told!(session, Question::Uses(about), names, budget, Uses);
            copy = copy.or_else(|| in_copy(session, &uses, |source, place| with_params(source, place, params)));
            outcome.sort(uses, |place| parameters(place, params, *is_method));
        }
        Change::Remove { script, path } => {
            let about = About::Field { script: *script, path: path.clone() };
            let uses = told!(session, Question::Uses(about), names, budget, Uses);
            let gone = |source: &str, place: &Use| {
                let at = place.name_at?;
                let name = source.get(at.start as usize..at.end as usize)?;
                let edits = local::edits(source, std::iter::once(at), &format!("{name}_IsGone"));
                with_edits(source, &edits)
            };
            copy = copy.or_else(|| in_copy(session, &uses, gone));
            outcome.sort(uses, |place| match place.does {
                Does::Defines | Does::Writes => Ok(None),
                _ if place.is_careful => Ok(Some((false, "It looks first whether this is there.".into()))),
                Does::Calls => Ok(Some((true, "This call stops the script with an error.".into()))),
                _ => Ok(Some((true, "This would be nil.".into()))),
            });
        }
        Change::Value { script, path } => {
            let about = About::Field { script: *script, path: path.clone() };
            let uses = told!(session, Question::Uses(about), names, budget, Uses);
            outcome.sort(uses, other_value);
        }
        Change::Shared(name) => {
            let uses = told!(session, Question::Uses(About::Shared(name.clone())), names, budget, Uses);
            outcome.sort(uses, other_value);
        }
        Change::Gives { script, kind } => {
            let about = About::Field { script: *script, path: vec![ANY.into()] };
            let uses = told!(session, Question::Uses(about), names, budget, Uses);
            // Without a member, the module itself is called.
            outcome.sort(uses, |place| {
                // Its own lines are about its own table, whatever it gives in the end.
                if place.script == *script {
                    return Ok(None);
                }
                let is_whole = place.name_at.is_none() && place.does == Does::Calls && !place.is_built;
                Ok(match (kind, is_whole, place.does) {
                    (_, _, Does::Defines | Does::Writes) | (Kind::Table, false, _) | (Kind::Function, true, _) => None,
                    (Kind::Table, true, _) => Some((true, "A table can't be called.".into())),
                    (Kind::Function, ..) => Some((true, "A function has nothing in it.".into())),
                    (Kind::Other, ..) => Some((true, "The module wouldn't give this any more.".into())),
                })
            });
        }
        Change::Attribute { name, of } => {
            let about = About::Attribute { name: name.clone(), of: of.clone() };
            let uses = told!(session, Question::Uses(about), names, budget, Uses);
            outcome.sort(uses, |place| {
                Ok(Some(match place.does {
                    Does::Writes => (true, "This would set the old name, which nobody reads then.".into()),
                    Does::Listens => (true, "This would wait for the old name.".into()),
                    _ => (true, "This would be nil, because it asks for the old name.".into()),
                }))
            });
        }
        Change::Side { script, side } => {
            for number in told!(session, Question::Ahead(*script), names, budget, Ahead) {
                let Some(item) = session.items().iter().find(|item| item.number == number) else { continue };
                match sides::only_elsewhere(number, &item.source, *side) {
                    Some(hits) => outcome.hits.extend(hits),
                    None => outcome.unread.push(number),
                }
            }
        }
    }
    let mut scripts: Vec<usize> = outcome.hits.iter().map(|hit| hit.place.script).collect();
    if let Change::Side { script, .. } = change {
        scripts = vec![*script];
    }
    scripts.sort_unstable();
    scripts.dedup();
    outcome.behind = told!(session, Question::Behind(scripts), names, budget, Behind);
    if let Some(copy) = copy {
        let after = session.as_if(copy, budget, |_, answer| Ok(answer.findings))?;
        outcome.effect = Some(compare(before, after));
    }
    Ok(outcome)
}

impl Outcome {
    fn take(&mut self, moved: crate::game::session::uses::Moved, says: impl Fn(&Use) -> String) {
        self.hits = moved.breaks.into_iter().map(|place| Hit { says: says(&place), place, fails: true }).collect();
        self.follows = moved.follows;
        self.unclear = moved.unclear;
        self.stays = moved.stays;
        self.inside = moved.inside;
        self.elsewhere = moved.elsewhere;
        self.unread = moved.unread;
    }

    /// Sorts the places. `judge` says whether one fails and why, or nothing if it goes on as before. The error is why
    /// nobody can say.
    fn sort(&mut self, uses: Uses, judge: impl Fn(&Use) -> Result<Option<(bool, String)>, &'static str>) {
        self.elsewhere = uses.elsewhere;
        self.unread = uses.unread;
        for place in uses.places {
            if !place.sure.is_clear() {
                self.unclear.push(place);
                continue;
            }
            match judge(&place) {
                Ok(Some((fails, says))) => self.hits.push(Hit { place, fails, says }),
                Ok(None) => self.stays += usize::from(!matches!(place.does, Does::Defines)),
                Err(why) => self.unclear.push(Use { why: Some(why), ..place }),
            }
        }
    }
}

fn other_value(place: &Use) -> Result<Option<(bool, String)>, &'static str> {
    Ok(match place.does {
        Does::Defines => None,
        Does::Writes => Some((false, "This changes it too.".into())),
        _ => Some((false, "This gets the new value.".into())),
    })
}

fn parameters(place: &Use, params: &[String], is_method: bool) -> Result<Option<(bool, String)>, &'static str> {
    let given = match (place.does, place.given) {
        (Does::Calls, Some(given)) => given,
        (Does::Defines | Does::Writes, _) => return Ok(None),
        _ => return Err("The function goes on from here, and nobody knows who calls it."),
    };
    if given.colon != is_method {
        let right = if is_method { ":" } else { "." };
        return Ok(Some((true, format!("The function is then called with \"{right}\"."))));
    }
    let takes_any = params.last().is_some_and(|last| last == "...");
    let takes = params.len() - usize::from(takes_any);
    if given.is_open && given.count <= takes {
        return Err("The last value can be several ones, so nobody knows how many there are.");
    }
    let has = given.count;
    Ok(if has > takes && !takes_any || has < takes {
        Some((true, format!("It hands over {}, but the function then takes {takes}.", many(has, "value"))))
    } else {
        None
    })
}

/// The scripts with another text wherever this is defined. Nothing if one of these places can't be changed.
fn in_copy(session: &Session, uses: &Uses, new: impl Fn(&str, &Use) -> Option<String>) -> Option<Vec<Item>> {
    let mut items = session.items().to_vec();
    let mut defines: Vec<&Use> =
        uses.places.iter().filter(|place| place.does == Does::Defines && place.sure == Sure::Exact).collect();
    if defines.is_empty() {
        return None;
    }
    // From the last one on, so that the places of the others stay true.
    defines.sort_by_key(|place| std::cmp::Reverse((place.script, place.at.start)));
    for place in defines {
        let item = items.iter_mut().find(|item| item.number == place.script)?;
        item.source = new(&item.source, place)?.into();
    }
    Some(items)
}

/// The text with other names in the brackets of the function that is defined here.
fn with_params(source: &str, place: &Use, params: &[String]) -> Option<String> {
    let from = place.at.end as usize;
    let tokens = lex(&source.as_bytes()[from..]).tokens;
    let open = tokens.iter().position(|token| token.tok == Tok::Sym("("))?;
    // Only "= function", "]" and a list of types can stand between.
    let is_near = tokens[..open].iter().all(|token| {
        matches!(token.tok, Tok::Sym("=" | "function" | "]" | "<" | ">" | ",") | Tok::Name(_)) || token.tok == Tok::Eof
    });
    let mut depth = 0;
    let close = tokens[open..].iter().position(|token| {
        match token.tok {
            Tok::Sym("(") => depth += 1,
            Tok::Sym(")") => depth -= 1,
            _ => {}
        }
        depth == 0
    })?;
    let (start, end) = (from + tokens[open].span.end as usize, from + tokens[open + close].span.start as usize);
    is_near.then(|| format!("{}{}{}", &source[..start], params.join(", "), &source[end..]))
}

/// What is only in one of the two lists. Lines don't count.
pub fn compare(before: &[Finding], after: Vec<Finding>) -> Effect {
    let key = |one: &Finding| (one.rule.name, one.place.script, one.place.code.clone(), one.note.clone());
    let mut count: HashMap<_, Vec<&Finding>> = HashMap::new();
    before.iter().for_each(|one| count.entry(key(one)).or_default().push(one));
    let new = after.into_iter().filter(|one| count.get_mut(&key(one)).and_then(Vec::pop).is_none()).collect();
    let mut gone: Vec<Finding> = count.into_values().flatten().cloned().collect();
    gone.sort_by(|a, b| (a.place.script, a.place.line, a.rule.name).cmp(&(b.place.script, b.place.line, b.rule.name)));
    Effect { new, gone }
}

// Renaming -----------------------------------------------------------------------------------------

/// Everything that a new name takes.
#[derive(Clone, Default)]
pub struct Plan {
    /// For each script, from top to bottom.
    pub edits: Vec<(usize, Vec<Edit>)>,
    /// Why it isn't done, as a sentence.
    pub why_not: Option<String>,
    /// The places that stand in the way.
    pub unclear: Vec<Use>,
    /// How many places take a name that is only known while the game runs. No script has the old name as a text, so
    /// they can only mean it if it comes from somewhere else.
    pub elsewhere: usize,
}

impl Plan {
    fn refused(why: impl Into<String>, unclear: Vec<Use>) -> Self {
        Self { why_not: Some(why.into()), unclear, ..Self::default() }
    }
}

/// The same thing with another last name.
fn renamed(about: &About, to: &Arc<str>) -> About {
    let mut new = about.clone();
    match &mut new {
        About::Field { path: names, .. } | About::Thing(Thing { names, .. }) => {
            if let Some(last) = names.last_mut() {
                last.clone_from(to);
            }
        }
        _ => {}
    }
    new
}

/// Whatever is at this place, also if it is another script than before.
fn by_name(about: &About) -> About {
    match about {
        About::Thing(thing) => About::Thing(Thing { script: None, ..thing.clone() }),
        _ => about.clone(),
    }
}

/// What a field or a thing takes to get another name in the whole game. It is only done if every place is known, and if
/// the game then has the same places with the new name and no new problem. `copy` makes the scripts with the new texts
/// into those after the change.
///
/// # Errors
/// If it was stopped.
pub fn rename(
    session: &mut Session,
    before: &[Finding],
    about: &About,
    to: &str,
    copy: impl FnOnce(Vec<Item>) -> Vec<Item>,
    names: (&Names, &Names),
    budget: &Arc<Budget>,
) -> Result<Plan, Stopped> {
    let (path, is_field) = match about {
        About::Field { path, .. } => (path, true),
        About::Thing(thing) => (&thing.names, false),
        _ => {
            return Ok(Plan::refused(
                "Only variables, what a module gives, and things in the game get a new name here.",
                Vec::new(),
            ))
        }
    };
    let to_name: Arc<str> = to.into();
    let Some(old) = path.last().cloned() else { return Ok(Plan::refused("There is nothing to rename.", Vec::new())) };
    if old == to_name {
        return Ok(Plan::refused("It has this name already.", Vec::new()));
    }
    // Things in the game can be called anything, but the ways to them couldn't be written any more.
    if let Err(why) = local::is_name(to) {
        return Ok(Plan::refused(why, Vec::new()));
    }
    let uses = told!(session, Question::Uses(about.clone()), names.0, budget, Uses);
    if !uses.unread.is_empty() {
        return Ok(Plan::refused("Some scripts can't be read, so nobody knows whether they use it.", uses.places));
    }
    let unclear: Vec<Use> =
        uses.places.iter().filter(|place| !place.sure.is_clear() || place.is_built).cloned().collect();
    if !unclear.is_empty() {
        let why =
            format!("{} can't be followed or changed for sure, so nothing is changed.", many(unclear.len(), "place"));
        return Ok(Plan::refused(why, unclear));
    }
    let known = uses.places.iter().filter_map(|place| Some((place.script, place.name_at?.start))).collect();
    let is_open = uses.elsewhere > 0
        && (!is_field || told!(session, Question::Written(old.clone(), known), names.0, budget, Written));
    if is_open {
        let why = format!(
            "{} in the game {} something up by a name that is only known while it runs. That can be this one.",
            many(uses.elsewhere, "place"),
            if uses.elsewhere == 1 { "looks" } else { "look" }
        );
        return Ok(Plan::refused(why, Vec::new()));
    }
    if is_field && !uses.places.iter().any(|place| place.does == Does::Defines) {
        return Ok(Plan::refused("Nobody can see where the module gets this from.", Vec::new()));
    }
    let new_about = renamed(about, &to_name);
    let taken = told!(session, Question::Uses(by_name(&new_about)), names.0, budget, Uses);
    if !taken.places.is_empty() {
        let is_clear = taken.places.iter().any(|place| place.sure.is_clear());
        let why = if is_clear {
            format!("The game uses \"{to}\" there already.")
        } else {
            format!("Something that nobody can follow uses the name \"{to}\". That could be this one then.")
        };
        return Ok(Plan::refused(why, taken.places));
    }
    let mut plan = Plan { elsewhere: uses.elsewhere, ..Plan::default() };
    let mut items = session.items().to_vec();
    for script in uses.scripts() {
        let Some(item) = items.iter_mut().find(|item| item.number == script) else { continue };
        let places = uses.places.iter().filter(|place| place.script == script).filter_map(|place| place.name_at);
        let edits = local::edits(&item.source, places, to);
        if edits.is_empty() {
            continue;
        }
        let Some(new) = with_edits(&item.source, &edits) else {
            return Ok(Plan::refused("A script changed since the last check.", Vec::new()));
        };
        item.source = new.into();
        plan.edits.push((script, edits));
    }
    // The proof: with the new texts there are as many places with the new name, in the same scripts, and none with the
    // old one.
    let items = copy(items);
    let later = names.1;
    let (after, new, left) = session.as_if(items, budget, |session, answer| {
        let new = told!(session, Question::Uses(new_about), later, budget, Uses);
        let left = told!(session, Question::Uses(by_name(about)), later, budget, Uses);
        Ok((answer.findings, new, left))
    })?;
    let shape = |uses: &Uses| -> Vec<(usize, Does, Sure, u32)> {
        uses.places.iter().map(|place| (place.script, place.does, place.sure, place.line)).collect()
    };
    if shape(&new) != shape(&uses) || left.places.iter().any(|place| place.name_at.is_some()) {
        return Ok(Plan::refused("With the new name some places would mean something else.", Vec::new()));
    }
    // Findings that name the old name in their words come back with the new one.
    let effect = compare(before, after);
    let is_same = |one: &Finding, other: &Finding| {
        (one.rule.name, one.place.script, one.place.line) == (other.rule.name, other.place.script, other.place.line)
    };
    if let Some(one) = effect.new.iter().find(|one| !effect.gone.iter().any(|other| is_same(one, other))) {
        return Ok(Plan::refused(format!("It would cause a new problem: {}.", one.rule.title), Vec::new()));
    }
    Ok(plan)
}
