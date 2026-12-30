//! Answers where something is used, for the game of the last check. Which scripts matter follows from what is known
//! about their modules. Only these are read again, and nothing of it stays.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::super::facts::{Target, Which};
use super::super::gaps;
use super::super::on_all_cores;
use super::super::whole::{Asker, USES};
use super::{Entry, Index, Item, Stopped};
use crate::budget::{within, Budget};
use crate::diag::LineMap;
use crate::game::is_test;
use crate::uses::read::{self, Fields, Going, Links, Loose, Marked, Open, Things, Wanted, Way};
use crate::uses::written::{self, Texts};
use crate::uses::{local, About, Does, Load, Sure, Text, Thing, Use, Uses};
use crate::ways::Base;

/// The place of each script, from the service on.
pub type Names = Arc<HashMap<usize, Vec<Arc<str>>>>;

/// What nobody knows until the game runs, so a way over it leads anywhere.
const LEAD_AWAY: [&str; 6] = ["Value", "Adornee", "Character", "PrimaryPart", "CurrentCamera", "Occupant"];

/// What is in these places is copied into each player when the game runs.
const COPIED: [(&str, &[&str]); 3] = [
    ("PlayerScripts", &["StarterPlayer", "StarterPlayerScripts"]),
    ("PlayerGui", &["StarterGui"]),
    ("Backpack", &["StarterPack"]),
];

const OTHER_NAME: &str = "Only the last name is known here, and several things can have it.";
const TWIN: &str = "Another thing at the same place has the same name.";
const UNSURE_OBJECT: &str = "Nobody knows which thing this is.";
const SEVERAL_WAYS: &str = "This can lead there in a way that nobody can follow.";
const SEVERAL: &str = "Several modules have this name, and nothing says which one is meant.";

/// The place that each step of a way leads to, as far as it is known.
struct Trail {
    /// After each step.
    at: Vec<Option<Vec<Arc<str>>>>,
    /// It goes over what is copied into each player.
    is_copied: bool,
}

/// What a new place for a thing does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Moved {
    /// These lead somewhere else then, or nowhere.
    pub breaks: Vec<Use>,
    /// These use a variable that gets its value at one of those.
    pub follows: Vec<Use>,
    pub unclear: Vec<Use>,
    /// How many ways that go there, or begin in there, still work.
    pub stays: usize,
    /// The scripts that are in it.
    pub inside: Vec<usize>,
    pub elsewhere: usize,
    pub unread: Vec<usize>,
}

/// What is next to a script: other scripts, with a line, and whether it is certain.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Around {
    pub needs: Vec<(usize, u32, bool)>,
    pub needed_by: Vec<(usize, u32, bool)>,
    /// How many "require" in the game can load anything.
    pub picks: usize,
}

/// What could be tidied up. It is said to nobody who doesn't ask, and nothing of it is a mistake.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tidy {
    /// Scripts without code, or only with the line that every new script has.
    pub empty: Vec<usize>,
    /// Modules that nothing uses, as far as anybody can see.
    pub unused: Vec<usize>,
    /// How many "require" can load any module. If there is one, nobody can say that a module isn't used.
    pub picks: usize,
    pub unread: Vec<usize>,
}

/// Whether what is around a place is the same while the game runs.
fn is_at_home(names: &[Arc<str>]) -> bool {
    match names.first().map(|name| &**name) {
        Some("StarterGui" | "StarterPack") => names.len() > 1,
        Some("StarterPlayer") => names.len() > 2,
        Some("Players") => false,
        _ => true,
    }
}

fn trail(way: &Way, own: &[Arc<str>]) -> Trail {
    let mut now = match way.base {
        Base::Game => Some(Vec::new()),
        Base::Script if !own.is_empty() => Some(own.to_vec()),
        _ => None,
    };
    let mut trail = Trail { at: Vec::with_capacity(way.steps.len()), is_copied: false };
    for step in &way.steps {
        if let Some(names) = &mut now {
            if &*step.name == "Parent" && !step.is_child {
                let is_known = is_at_home(names);
                if names.pop().is_none() || !is_known {
                    now = None;
                }
            } else if let ([first, me], Some((_, place))) =
                (&names[..], COPIED.iter().find(|(name, _)| *name == &*step.name))
            {
                if (&**first, &**me) == ("Players", "LocalPlayer") {
                    *names = place.iter().map(|name| Arc::from(*name)).collect();
                    trail.is_copied = true;
                } else {
                    names.push(step.name.clone());
                }
            } else {
                names.push(step.name.clone());
            }
        }
        trail.at.push(now.clone());
        if LEAD_AWAY.contains(&&*step.name) {
            now = None;
        }
    }
    trail
}

/// The names of what a way leads to, from the service on, if that is known.
pub fn end_of(way: &Way, own: &[Arc<str>]) -> Option<Vec<Arc<str>>> {
    if way.steps.is_empty() {
        return (way.base == Base::Script && !own.is_empty()).then(|| own.to_vec());
    }
    trail(way, own).at.pop().flatten()
}

/// What a way has to do with a thing.
pub(super) enum Touch {
    /// It gets there with this step.
    At(usize, Sure, Option<&'static str>),
    /// It ends around it, and goes on in a way that nobody knows.
    Around,
    No,
}

/// Whether a way gets to a thing.
pub(super) fn touch(going: &Going, own: &[Arc<str>], thing: &Thing) -> Touch {
    let way = &going.way;
    let trail = trail(way, own);
    if let Some(at) = trail.at.iter().position(|names| names.as_deref() == Some(&thing.names[..])) {
        // "workspace" is written there too, only in another way.
        let from = usize::from(way.base == Base::Game).min(at);
        let sure = way.steps[from..=at].iter().filter(|step| &*step.name != "Parent").all(|step| step.at.is_some());
        let is_first = way.base == Base::Game && at == 0;
        let sure = if (sure || is_first) && !trail.is_copied { Sure::Exact } else { Sure::WorkedOut };
        return if thing.has_twin { Touch::At(at, Sure::Possible, Some(TWIN)) } else { Touch::At(at, sure, None) };
    }
    if way.base == Base::Script && way.steps.is_empty() && own == &thing.names[..] {
        return Touch::At(0, Sure::Exact, None);
    }
    let last = trail.at.last().cloned().unwrap_or_else(|| match way.base {
        Base::Script => Some(own.to_vec()),
        Base::Game => Some(Vec::new()),
        _ => None,
    });
    if let (Some(open), Some(names)) = (going.open, &last) {
        let is_around = thing.names.starts_with(names);
        let depth = thing.names.len() - names.len().min(thing.names.len());
        let is_in = match open {
            Open::Picked | Open::Children => depth == 1,
            Open::All => depth >= 1,
        };
        if is_around && is_in {
            return Touch::Around;
        }
    }
    // Only the names after the last known place say something.
    let Some(name) = thing.names.last() else { return Touch::No };
    for (at, step) in way.steps.iter().enumerate() {
        if step.name != *name || trail.at[at].is_some() {
            continue;
        }
        let before = way.steps[..at].iter().rev().zip(thing.names.iter().rev().skip(1));
        let is_unknown = |at: usize| trail.at.get(at).is_none_or(Option::is_none);
        let mut fits = true;
        for (back, (step, name)) in before.enumerate() {
            if &*step.name == "Parent" || LEAD_AWAY.contains(&&*step.name) || !is_unknown(at - 1 - back) {
                break;
            }
            fits &= step.name == *name;
        }
        if fits {
            return Touch::At(at, Sure::Possible, Some(if way.steps.len() == 1 { UNSURE_OBJECT } else { OTHER_NAME }));
        }
    }
    Touch::No
}

/// The place in the script, if this way gets to the thing.
fn use_of(going: &Going, number: usize, own: &[Arc<str>], thing: &Thing) -> Option<Use> {
    let place = Use {
        script: number,
        at: going.at,
        line: going.line,
        does: going.does,
        sure: Sure::Exact,
        why: None,
        name_at: None,
        given: going.given,
        member: None,
        is_careful: going.is_careful,
        is_built: false,
    };
    match touch(going, own, thing) {
        Touch::No => None,
        Touch::Around => {
            let why = match going.open {
                Some(Open::Picked) => "The name is only known while the game runs.",
                _ => "This goes through everything that is in there.",
            };
            Some(Use { does: Does::Reads, sure: Sure::Unknown, why: Some(why), ..place })
        }
        Touch::At(at, sure, why) => {
            let steps = &going.way.steps;
            let step = steps.get(at);
            let is_here = at >= going.way.before;
            let is_named = step.is_some_and(|step| thing.names.last() == Some(&step.name));
            let name_at = step.and_then(|step| step.at).filter(|_| is_here && is_named);
            let is_service = thing.names.len() == 1;
            let next = steps.get(at + 1);
            let does = match (going.does, next) {
                (does, None) if going.open.is_none() => does,
                (does @ (Does::Calls | Does::Listens | Does::Writes), Some(_)) if steps.len() == at + 2 => does,
                (Does::Reads, Some(_)) if steps.len() == at + 2 && going.open.is_none() => Does::Reads,
                (Does::Listens, Some(_)) if steps.len() == at + 3 => Does::Listens,
                (Does::Loads, _) => Does::Passes,
                _ => Does::Passes,
            };
            Some(Use {
                does,
                sure,
                why,
                name_at,
                member: next.map(|step| step.name.clone()),
                is_built: is_here && is_named && name_at.is_none() && !is_service && !steps.is_empty(),
                ..place
            })
        }
    }
}

/// Whether a "require" of something that isn't known can load a module at one of these places.
fn can_load(loose: &Loose, own: &[Arc<str>], places: &[&[Arc<str>]]) -> bool {
    let Some((way, open)) = &loose.within else { return true };
    let Some(around) = end_of(way, own) else { return true };
    let fits = |deeper: usize| match open {
        None => deeper == 0,
        Some(Open::All) => deeper > 0,
        Some(_) => deeper == 1,
    };
    places.iter().any(|place| place.is_empty() || place.starts_with(&around) && fits(place.len() - around.len()))
}

impl<'a> Index<'a> {
    /// What the modules say about each other.
    fn between(&self) -> Option<Links> {
        let game = self.game.as_ref()?;
        let asker = Asker::new(&USES);
        let ask = game.ask(&asker);
        let mut links = Links::default();
        for entry in &self.entries {
            let (number, module) = (entry.item.number, &entry.learned.links.module);
            let lead = |target: Target<'a>| {
                let reached = ask.reach(target);
                let at = ask.leads_to(reached.module)?;
                Some((self.entries[at as usize].item.number, reached.part.map(Box::from)))
            };
            if let Some((other, None)) = module.is.and_then(lead) {
                links.same.insert(number, other);
            }
            for (name, target) in &module.holds {
                links.holds.extend(lead(*target).map(|to| ((number, Box::from(*name)), to)));
            }
            for (name, target) in &module.makes {
                if let Some((other, None)) = lead(*target) {
                    links.makes.insert((number, Box::from(*name)), other);
                }
            }
            if module.objects.is_some() && !module.makes.contains_key("new") && module.defs.contains_key("new") {
                links.makes.insert((number, "new".into()), number);
            }
            let bases: Vec<usize> =
                module.extends.iter().filter_map(|base| lead(*base)).map(|(base, _)| base).collect();
            if !bases.is_empty() {
                links.extends.insert(number, bases);
            }
            if !module.defs.is_empty() {
                links.gives.insert(number, module.defs.keys().map(|name| Box::from(*name)).collect());
            }
        }
        // "require(script.Parent)" isn't known by its name, so what follows from it isn't either.
        let empty = Links::default();
        for entry in self.entries.iter().filter(|entry| !entry.ups.is_empty()) {
            let number = entry.item.number;
            let text = self.text_of(entry, &Names::default());
            let found = read::read(&text, &empty, |reader| reader.hands_on());
            let Some((is, fields)) = found else { continue };
            if let Some(other) = is {
                links.same.entry(number).or_insert(other);
            }
            for (name, other) in fields {
                links.holds.entry((number, name)).or_insert((other, None));
            }
        }
        Some(links)
    }

    /// What each "require" of a script leads to.
    fn loads(&self, entry: &Entry<'a>) -> Vec<(u32, Load)> {
        let mut all = Vec::new();
        for (need, is_up) in entry
            .needs
            .iter()
            .filter(|need| !need.is_folder)
            .map(|need| (need, false))
            .chain(entry.ups.iter().map(|need| (need, true)))
        {
            for at in &need.at {
                let load = match entry.aims.at(*at as usize).map(|target| target.which).filter(|_| !is_up) {
                    Some(Which::Is(number)) => Load::Is(number as usize),
                    Some(Which::Nowhere) => Load::Nothing,
                    _ => {
                        let meaning = self.places.mean(need, Some(&entry.item.path));
                        match meaning.maybe[..] {
                            [only] if is_up && meaning.is_certain => Load::Is(only as usize),
                            _ => Load::Maybe(meaning.maybe.iter().map(|number| *number as usize).collect()),
                        }
                    }
                };
                all.push((*at, load));
            }
        }
        all.sort_unstable_by_key(|(at, _)| *at);
        all
    }

    fn text_of(&self, entry: &Entry<'a>, names: &Names) -> Text {
        Text {
            number: entry.item.number,
            source: entry.item.source.clone(),
            names: names.get(&entry.item.number).cloned().unwrap_or_default(),
            loads: self.loads(entry),
            needs: entry.needs.iter().filter(|need| !need.is_folder).chain(&entry.ups).cloned().collect(),
        }
    }

    /// Nothing if the last check was stopped before all scripts were put together.
    pub(super) fn uses(&self, about: &About, names: &Names, budget: &Arc<Budget>) -> Result<Uses, Stopped> {
        let mut uses = match about {
            About::Variable { script, at } => {
                let at_script = self.position(*script).ok_or(Stopped::Cancelled)?;
                let source = self.entries[at_script].item.source.clone();
                let found = within(budget, || local::uses(*script, &source, *at)).map_err(|_| Stopped::Cancelled)?;
                found.map(|(_, uses)| uses).unwrap_or_default()
            }
            About::Field { script, path } => self.fields(*script, path, names, budget)?,
            About::Shared(name) => {
                let wanted = Wanted::Shared(vec![name.clone()]);
                let texts = self.entries.iter().filter(|entry| {
                    let source = &entry.item.source;
                    source.contains("_G") || source.contains("shared")
                });
                let texts: Vec<Text> = texts.map(|entry| self.text_of(entry, names)).collect();
                let links = self.between().ok_or(Stopped::Cancelled)?;
                let (found, unread) = self.read(texts, &links, budget, |reader| reader.fields(&wanted))?;
                let places = found.into_iter().flat_map(|(_, fields)| fields.places).collect();
                Uses { places, unread, ..Uses::default() }
            }
            About::Thing(thing) => self.things(thing, names, budget)?,
            About::Attribute { name, of } => self.marks(name, of.as_ref(), false, names, budget)?,
            About::Tag(name) => self.marks(name, None, true, names, budget)?,
        };
        uses.places.sort_by_key(|place| (place.script, place.at.start, place.at.end, place.sure));
        uses.places.dedup_by(|second, first| (first.script, first.at) == (second.script, second.at));
        uses.unread.sort_unstable();
        uses.unread.dedup();
        Ok(uses)
    }

    /// Reads these scripts. Gives what came out of each, and the numbers of those that can't be read.
    #[allow(clippy::type_complexity)]
    pub(super) fn read<T: Send>(
        &self,
        texts: Vec<Text>,
        links: &Links,
        budget: &Arc<Budget>,
        work: impl Fn(&read::Reader) -> T + Sync,
    ) -> Result<(Vec<(usize, T)>, Vec<usize>), Stopped> {
        let done = on_all_cores(texts, |text| {
            (text.number, within(budget, || read::read(&text, links, &work)).ok().flatten())
        });
        if budget.is_cancelled() {
            return Err(Stopped::Cancelled);
        }
        let (mut found, mut unread) = (Vec::with_capacity(done.len()), Vec::new());
        for (number, one) in done {
            match one {
                Some(one) => found.push((number, one)),
                None => unread.push(number),
            }
        }
        Ok((found, unread))
    }

    /// The modules over which one gets to others: those that hand it on, make objects of it, or are built on it.
    fn carriers(&self, module: usize, links: &Links) -> HashSet<usize> {
        let mut back: HashMap<usize, Vec<usize>> = HashMap::new();
        links.same.iter().for_each(|(one, other)| back.entry(*other).or_default().push(*one));
        links.holds.iter().for_each(|((one, _), (other, _))| back.entry(*other).or_default().push(*one));
        links.makes.iter().for_each(|((one, _), other)| back.entry(*other).or_default().push(*one));
        links
            .extends
            .iter()
            .for_each(|(one, all)| all.iter().for_each(|base| back.entry(*base).or_default().push(*one)));
        let (mut all, mut next) = (HashSet::from([module]), vec![module]);
        while let Some(one) = next.pop() {
            for other in back.get(&one).into_iter().flatten() {
                if all.insert(*other) {
                    next.push(*other);
                }
            }
        }
        all
    }

    fn fields(&self, module: usize, path: &[Arc<str>], names: &Names, budget: &Arc<Budget>) -> Result<Uses, Stopped> {
        let links = self.between().ok_or(Stopped::Cancelled)?;
        let module = links.real(module);
        let Some(last) = path.last() else { return Ok(Uses::default()) };
        let carriers = self.carriers(module, &links);
        let wanted = Wanted::Field(module, path.to_vec());
        let (mut first, mut rest) = (Vec::new(), Vec::new());
        let mut open = Vec::new();
        for entry in &self.entries {
            let loads = self.loads(entry);
            let is_one = |(_, load): &(u32, Load)| match load {
                Load::Is(other) => carriers.contains(other),
                Load::Maybe(all) => all.iter().any(|other| carriers.contains(other)),
                Load::Nothing => false,
            };
            let is_open = |(_, kind)| matches!(kind, gaps::Kind::Picked | gaps::Kind::Missing);
            if entry.gaps.known(&self.places).any(is_open) || hands_out_require(&entry.item.source) {
                open.push(self.text_of(entry, names));
            }
            if carriers.contains(&entry.item.number) || loads.iter().any(is_one) {
                first.push(entry);
            } else {
                rest.push(entry);
            }
        }
        let texts = |all: Vec<&Entry<'a>>| all.into_iter().map(|entry| self.text_of(entry, names)).collect::<Vec<_>>();
        let look = |all, uses: &mut Uses| -> Result<Vec<Fields>, Stopped> {
            let (found, unread) = self.read(texts(all), &links, budget, |reader| reader.fields(&wanted))?;
            uses.unread.extend(unread);
            Ok(found.into_iter().map(|(_, fields)| fields).collect())
        };
        let mut uses = Uses::default();
        let mut found = look(first, &mut uses)?;
        let mut is_loose = found.iter().any(|fields| fields.is_loose);
        if !is_loose {
            // Somebody who can load it without anybody knowing can hand it to everybody.
            let places: Vec<&[Arc<str>]> =
                carriers.iter().map(|number| names.get(number).map_or(&[][..], Vec::as_slice)).collect();
            let look = |reader: &read::Reader| {
                reader.things().loads.iter().any(|loose| can_load(loose, &reader.text.names, &places))
            };
            is_loose = self.read(open, &links, budget, look)?.0.into_iter().any(|(_, can)| can);
        }
        if is_loose {
            rest.retain(|entry| {
                let source = &entry.item.source;
                &**last == read::ANY || may_name(source, last) || source.contains('[')
            });
            let mut unread = Uses::default();
            found.extend(look(rest, &mut unread)?);
        }
        let is_data = found.iter().any(|fields| fields.is_data);
        for fields in found {
            uses.places.extend(fields.places);
            uses.elsewhere += match (is_loose, is_data) {
                (false, _) => 0,
                (_, true) => fields.picks,
                (_, false) => fields.picks_of_functions,
            };
            let is_near = |place: &Use| is_loose || place.why == Some(SEVERAL);
            uses.places.extend(fields.maybe.into_iter().filter(is_near));
        }
        Ok(uses)
    }

    fn things(&self, thing: &Thing, names: &Names, budget: &Arc<Budget>) -> Result<Uses, Stopped> {
        let links = Links::default();
        let texts = self.entries.iter().map(|entry| self.text_of(entry, names)).collect();
        let mut uses = Uses::default();
        let name = thing.names.last().cloned().unwrap_or_else(|| "".into());
        let look = |reader: &read::Reader| -> (Vec<Use>, usize) {
            let (number, own) = (reader.text.number, &reader.text.names);
            let Things { ways, names, loads, picks, .. } = reader.things();
            let mut all: Vec<Use> = ways.iter().filter_map(|going| use_of(going, number, own, thing)).collect();
            all.extend(names.into_iter().filter(|(other, _)| *other == name).map(|(_, place)| place));
            if let Some(script) = thing.script {
                all.extend(
                    loads.into_iter().filter(|loose| can_load(loose, own, &[&thing.names])).map(|one| one.place),
                );
                // What a "require" leads to is known better than its way.
                for (at, load) in &reader.text.loads {
                    let going = ways.iter().find(|going| going.does == Does::Loads && going.at.start == *at);
                    let told = all.iter_mut().find(|one| one.does == Does::Loads && one.at.start == *at);
                    match (load, told) {
                        (Load::Is(other), Some(told)) if *other == script => {
                            (told.sure, told.why) = (told.sure.min(Sure::WorkedOut), None);
                        }
                        (Load::Is(other), None) if *other == script => {
                            let Some(going) = going else { continue };
                            let step = going.way.steps.last();
                            let name_at = step.filter(|step| step.name == name).and_then(|step| step.at);
                            let place = as_use(going, number);
                            all.push(Use { sure: Sure::WorkedOut, name_at, is_built: name_at.is_none(), ..place });
                        }
                        (Load::Maybe(some), told) if some.contains(&script) => {
                            if told.is_none() {
                                let Some(going) = going else { continue };
                                let place = as_use(going, number);
                                all.push(Use { sure: Sure::Possible, why: Some(SEVERAL), ..place });
                            }
                        }
                        // It surely loads another one.
                        (Load::Is(_), Some(told)) if told.sure == Sure::Possible => told.line = 0,
                        _ => {}
                    }
                }
                all.retain(|place| place.line > 0);
            }
            (all, picks)
        };
        let (found, unread) = self.read(texts, &links, budget, look)?;
        for (_, (places, picks)) in found {
            uses.places.extend(places);
            uses.elsewhere += picks;
        }
        uses.unread = unread;
        Ok(uses)
    }

    /// What happens to the ways in all scripts if a thing gets another place, or goes away with all that is in it.
    pub(super) fn moved(
        &self,
        thing: &Thing,
        to: Option<&[Arc<str>]>,
        names: &Names,
        budget: &Arc<Budget>,
    ) -> Result<Moved, Stopped> {
        let is_in = |place: &[Arc<str>]| place.starts_with(&thing.names);
        let new = |place: &[Arc<str>]| -> Option<Vec<Arc<str>>> {
            if !is_in(place) {
                return Some(place.to_vec());
            }
            Some(to?.iter().chain(&place[thing.names.len()..]).cloned().collect())
        };
        let inside: HashSet<usize> =
            names.iter().filter(|(_, place)| is_in(place)).map(|(number, _)| *number).collect();
        let places: Vec<&[Arc<str>]> =
            inside.iter().map(|number| names.get(number).map_or(&[][..], Vec::as_slice)).collect();
        let texts = self.entries.iter().filter(|entry| to.is_some() || !inside.contains(&entry.item.number));
        let texts: Vec<Text> = texts.map(|entry| self.text_of(entry, names)).collect();
        let look = |reader: &read::Reader| {
            let (number, own) = (reader.text.number, &reader.text.names);
            let own_later = new(own).unwrap_or_default();
            let found = reader.things();
            let (mut breaks, mut follows, mut unclear, mut stays) = (Vec::new(), Vec::new(), Vec::new(), 0);
            let mut told: HashSet<u32> = HashSet::new();
            for going in &found.ways {
                let (now, later) = (trail(&going.way, own).at, trail(&going.way, &own_later).at);
                let matters = |place: &Option<Vec<Arc<str>>>| place.as_deref().is_some_and(is_in);
                let is_mine = is_in(own) && going.way.base == Base::Script;
                if !now.iter().any(matters) && !is_mine {
                    // Nobody knows where it begins, or it goes on from around the thing.
                    if let Some(place) = use_of(going, number, own, thing).filter(|place| !place.sure.is_clear()) {
                        unclear.push(place);
                    }
                    continue;
                }
                let is_wrong = |at: &usize| now[*at].as_ref().is_some_and(|place| later[*at] != new(place));
                match (0..now.len()).find(is_wrong) {
                    Some(at) => {
                        told.insert(going.at.start);
                        let mut place = as_use(going, number);
                        // Behind a variable it breaks where the variable gets its value, which is told there.
                        if at < going.way.before && going.does != Does::Loads {
                            follows.push(place);
                            continue;
                        }
                        let step = &going.way.steps[at];
                        place.name_at = step.at.filter(|_| step.name == thing.names[thing.names.len() - 1]);
                        if thing.has_twin && now[at].as_deref().is_some_and(is_in) {
                            (place.sure, place.why) = (Sure::Possible, Some(TWIN));
                            unclear.push(place);
                        } else {
                            breaks.push(place);
                        }
                    }
                    None => stays += 1,
                }
            }
            for (_, place) in found.names.into_iter().filter(|(name, _)| Some(name) == thing.names.last()) {
                unclear.push(place);
            }
            let loads = found.loads.into_iter().filter(|loose| can_load(loose, own, &places));
            unclear.extend(loads.map(|loose| loose.place));
            // "require" that gets there in another way, such as "@game/Shop".
            for (at, load) in &reader.text.loads {
                let going = found.ways.iter().find(|going| going.does == Does::Loads && going.at.start == *at);
                let Some(going) = going.filter(|_| !told.contains(at)) else { continue };
                let is_known = trail(&going.way, own).at.last().is_some_and(Option::is_some);
                let gets_there = match load {
                    Load::Is(other) => !is_known && inside.contains(other),
                    Load::Maybe(all) => all.iter().any(|other| inside.contains(other)),
                    Load::Nothing => false,
                };
                let is_told = |place: &Use| place.at.start == *at;
                if gets_there && !unclear.iter().any(is_told) {
                    let sure = Sure::Possible;
                    unclear.push(Use { sure, why: Some(SEVERAL_WAYS), ..as_use(going, number) });
                }
            }
            (breaks, follows, unclear, stays, found.picks)
        };
        let (found, unread) = self.read(texts, &Links::default(), budget, look)?;
        let mut moved = Moved { unread, inside: inside.into_iter().collect(), ..Moved::default() };
        moved.inside.sort_unstable();
        for (_, (breaks, follows, unclear, stays, picks)) in found {
            moved.breaks.extend(breaks);
            moved.follows.extend(follows);
            moved.unclear.extend(unclear);
            moved.stays += stays;
            moved.elsewhere += picks;
        }
        Ok(moved)
    }

    /// The modules that a script loads itself or over others, with the script.
    pub(super) fn ahead(&self, script: usize) -> Vec<usize> {
        let (mut all, mut at) = (vec![script], 0);
        while at < all.len() {
            let entry = self.position(all[at]).map(|at| &self.entries[at]);
            at += 1;
            for (_, load) in entry.map(|entry| self.loads(entry)).unwrap_or_default() {
                if let Load::Is(other) = load {
                    if !all.contains(&other) {
                        all.push(other);
                    }
                }
            }
        }
        all
    }

    /// What a script loads, and who loads it. The last number counts what can load it without anybody knowing.
    pub(super) fn around(&self, script: usize) -> Around {
        let mut around = Around::default();
        for entry in &self.entries {
            let lines = LineMap::new(entry.source.as_bytes());
            let number = entry.item.number;
            for (at, load) in self.loads(entry) {
                let line = lines.line(at);
                match load {
                    Load::Is(other) => {
                        if number == script {
                            around.needs.push((other, line, true));
                        }
                        if other == script {
                            around.needed_by.push((number, line, true));
                        }
                    }
                    Load::Maybe(all) => {
                        if number == script {
                            around.needs.extend(all.iter().map(|other| (*other, line, false)));
                        }
                        if all.contains(&script) {
                            around.needed_by.push((number, line, false));
                        }
                    }
                    Load::Nothing => {}
                }
            }
            around.picks += entry.gaps.known(&self.places).filter(|(_, kind)| *kind == gaps::Kind::Picked).count();
        }
        around
    }

    pub(super) fn tidy(&self, modules: &HashSet<usize>, names: &Names, budget: &Arc<Budget>) -> Result<Tidy, Stopped> {
        let mut tidy = Tidy::default();
        let mut loaded = HashSet::new();
        for entry in &self.entries {
            for (_, load) in self.loads(entry) {
                match load {
                    Load::Is(other) => _ = loaded.insert(other),
                    Load::Maybe(all) => loaded.extend(all),
                    Load::Nothing => {}
                }
            }
            if written::is_empty(&entry.item.source) && !is_meant(&entry.item) {
                tidy.empty.push(entry.item.number);
            }
        }
        // The places of the modules that are left, and the names in small letters.
        let left: Vec<(usize, Thing, String)> = (self.entries.iter())
            .filter(|entry| modules.contains(&entry.item.number) && !loaded.contains(&entry.item.number))
            .filter(|entry| !tidy.empty.contains(&entry.item.number))
            .filter(|entry| &*entry.item.name != "MainModule" && !is_test(&entry.item.name))
            .filter_map(|entry| {
                let number = entry.item.number;
                let names = names.get(&number).filter(|names| !names.is_empty())?.clone();
                let name = entry.item.name.to_ascii_lowercase();
                Some((number, Thing { names, has_twin: false, script: Some(number) }, name))
            })
            .collect();
        let texts = self.entries.iter().map(|entry| self.text_of(entry, names)).collect();
        let look = |reader: &read::Reader| -> (HashSet<usize>, usize) {
            let (number, own) = (reader.text.number, &reader.text.names);
            let found = reader.things();
            let texts = Texts::new(&reader.text.source);
            let is_used = |(at, (other, thing, name)): (usize, &(usize, Thing, String))| {
                let is_loaded = |loose: &Loose| loose.within.is_some() && can_load(loose, own, &[&thing.names]);
                let is_near = |going: &Going| {
                    !matches!(touch(going, own, thing), Touch::No)
                        || !going.is_kept && going.does != Does::Loads && has_all(going, own, thing)
                };
                let is_it = number != *other
                    && (texts.can_be(name) || found.loads.iter().any(is_loaded) || found.ways.iter().any(is_near));
                is_it.then_some(at)
            };
            let any = found
                .loads
                .iter()
                .filter(|loose| loose.within.as_ref().is_none_or(|(way, _)| end_of(way, own).is_none()));
            (left.iter().enumerate().filter_map(is_used).collect(), any.count())
        };
        let (found, unread) = self.read(texts, &Links::default(), budget, look)?;
        let mut used = HashSet::new();
        for (_, (some, picks)) in found {
            used.extend(some);
            tidy.picks += picks;
        }
        if tidy.picks == 0 {
            // Nobody knows what a script does that can't be read. The name in it is enough.
            let sources = unread.iter().filter_map(|number| self.position(*number));
            let sources: Vec<&str> = sources.map(|at| &*self.entries[at].item.source).collect();
            let left = left.into_iter().enumerate().filter(|(at, _)| !used.contains(at)).map(|(_, one)| one);
            let left = left.filter(|(_, thing, _)| {
                thing.names.last().is_none_or(|name| sources.iter().all(|source| !source.contains(&**name)))
            });
            tidy.unused = left.map(|(number, ..)| number).collect();
        }
        tidy.unread = unread;
        Ok(tidy)
    }

    /// See [`Question::Written`](super::Question::Written).
    pub(super) fn is_written(&self, name: &str, known: &HashSet<(usize, u32)>, names: &Names) -> bool {
        // A script that is called like it, or a folder around one.
        let is_place = |place: &Vec<Arc<str>>| place.iter().any(|one| one.eq_ignore_ascii_case(name));
        names.values().any(is_place)
            || on_all_cores(self.entries.iter().collect(), |entry| {
                let number = entry.item.number;
                let here = known.iter().filter(|(script, _)| *script == number).map(|(_, at)| *at).collect();
                written::is_written(&entry.item.source, name, &here)
            })
            .contains(&true)
    }

    /// What stands at a place of a script, so that somebody can ask about it.
    pub(super) fn stands_at(&self, script: usize, at: u32, names: &Names) -> Option<read::Found> {
        let entry = &self.entries[self.position(script)?];
        let links = self.between()?;
        read::read(&self.text_of(entry, names), &links, |reader| reader.found_at(at))?
    }

    fn marks(
        &self,
        name: &Arc<str>,
        of: Option<&Thing>,
        is_tag: bool,
        names: &Names,
        budget: &Arc<Budget>,
    ) -> Result<Uses, Stopped> {
        let word = if is_tag { "Tag" } else { "Attribute" };
        let texts = self.entries.iter().filter(|entry| entry.item.source.contains(word));
        let texts = texts.map(|entry| self.text_of(entry, names)).collect();
        let look = |reader: &read::Reader| -> Vec<Use> {
            let marks = reader.things().marks.into_iter().filter(|mark| mark.is_tag == is_tag);
            let named = marks.filter(|mark| mark.name.as_ref().is_none_or(|other| other == name));
            named.filter_map(|mark| of_thing(mark, &reader.text.names, of)).collect()
        };
        let (found, unread) = self.read(texts, &Links::default(), budget, look)?;
        Ok(Uses { places: found.into_iter().flat_map(|(_, places)| places).collect(), elsewhere: 0, unread })
    }

    /// The scripts that need one of these over others, each with the one through which it does.
    pub(super) fn behind(&self, scripts: &[usize]) -> Vec<(usize, usize)> {
        let mut back: HashMap<usize, Vec<usize>> = HashMap::new();
        for entry in &self.entries {
            for (_, load) in self.loads(entry) {
                if let Load::Is(other) = load {
                    back.entry(other).or_default().push(entry.item.number);
                }
            }
        }
        let mut seen: HashSet<usize> = scripts.iter().copied().collect();
        let (mut next, mut found) = (scripts.to_vec(), Vec::new());
        let mut at = 0;
        while at < next.len() {
            let one = next[at];
            at += 1;
            for other in back.get(&one).into_iter().flatten() {
                if seen.insert(*other) {
                    found.push((*other, one));
                    next.push(*other);
                }
            }
        }
        found
    }
}

/// Whether a script is empty on purpose: it stands in the place of one that Roblox adds, or it is only there to be read.
fn is_meant(item: &Item) -> bool {
    const FROM_ROBLOX: [&str; 6] =
        ["Animate", "Health", "Sound", "RbxCharacterSounds", "PlayerScriptsLoader", "PlayerModule"];
    let name = item.name.to_ascii_lowercase();
    item.path.starts_with("StarterPlayer") && FROM_ROBLOX.contains(&&*item.name)
        || ["readme", "read me", "credits", "license"].iter().any(|word| name.starts_with(word))
}

/// Whether something that a thing is in goes to somebody, or is copied, with everything in it.
fn has_all(going: &Going, own: &[Arc<str>], thing: &Thing) -> bool {
    let is_around = |place: &Option<Vec<Arc<str>>>| {
        place.as_deref().is_some_and(|place| !place.is_empty() && thing.names.starts_with(place))
    };
    let at = trail(&going.way, own).at;
    let is_copy = going.way.steps.last().is_some_and(|step| &*step.name == "Clone" && !step.is_child);
    match &at[..] {
        [.., around, _] if is_copy => is_around(around),
        [.., last] => is_around(last),
        [] => false,
    }
}

fn as_use(going: &Going, script: usize) -> Use {
    Use {
        script,
        at: going.at,
        line: going.line,
        does: going.does,
        sure: Sure::Exact,
        why: None,
        name_at: None,
        given: going.given,
        member: None,
        is_careful: going.is_careful,
        is_built: false,
    }
}

/// Leaves out what is surely about another thing.
fn of_thing(mark: Marked, own: &[Arc<str>], of: Option<&Thing>) -> Option<Use> {
    let Some(thing) = of else { return Some(mark.place) };
    let unsure =
        |place: Use| Use { sure: place.sure.max(Sure::Possible), why: place.why.or(Some(UNSURE_OBJECT)), ..place };
    let Some(way) = mark.of else { return Some(unsure(mark.place)) };
    match end_of(&way, own) {
        Some(names) if names == thing.names => {
            Some(if thing.has_twin { Use { why: Some(TWIN), ..unsure(mark.place) } } else { mark.place })
        }
        Some(_) => None,
        None => Some(unsure(mark.place)),
    }
}

/// Whether "require" goes somewhere itself, as in `pcall(require, module)`. It can also be a remark that says so.
fn hands_out_require(source: &str) -> bool {
    source.match_indices("require").any(|(at, word)| {
        let after = &source[at + word.len()..];
        let is_word = after.starts_with(|letter: char| letter == '_' || letter.is_alphanumeric());
        !is_word && !after.trim_start_matches([' ', '\t']).starts_with(['(', '"', '\'', '[', '{', '`'])
    })
}

/// Whether a text can have a name in it: as it is, or written with signs such as "\x62".
fn may_name(source: &str, name: &str) -> bool {
    source.contains(name)
        || source.as_bytes().windows(2).any(|two| two[0] == b'\\' && matches!(two[1], b'x' | b'u' | b'z' | b'0'..=b'9'))
}
