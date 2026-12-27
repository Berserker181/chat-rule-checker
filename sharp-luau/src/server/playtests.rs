//! News from playtests, on its way to the window where the game is made.
//!
//! A playtest runs in the same process as the window that started it, but neither can see the other, and Studio tells
//! neither who it is: games that aren't published all have the number 0, and saved settings are shared by all windows.
//! What both can see is when their process started, by two clocks. That is what brings them together here.
//! If the news could belong to more than one window, nobody gets it: no news is better than wrong news.

use std::collections::{BTreeMap, BTreeSet};

use super::{refuse, Answer, MISSING};
use crate::json::{map, Json};
use crate::playtest::recording::Recording;
use crate::playtest::report::report;

/// From one playtest, until somebody asks. A script that fails in every frame must not fill the memory.
const MOST_EVENTS: usize = 500;
/// Playtests that nobody asked about. The oldest one makes room.
const MOST_PLAYTESTS: usize = 16;
const MOST_WINDOWS: usize = 64;
/// Copies of the plugin that told something in one process, which are its playtests one after the other.
const MOST_SENDERS: usize = 16;
/// How far two looks at one process can be apart, in milliseconds. The clock on the wall can be corrected in between.
/// Measured in Studio 0.751: 2 and 3. Two windows that were opened together were 18 and 733 apart.
const START_APART: f64 = 500.0;
const CLOCK_APART: f64 = 6.0;

/// When a process of Studio started, in milliseconds: on the wall, and on the clock that counts since the computer did.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Process {
    start: f64,
    clock: f64,
}

impl Process {
    pub fn read(body: &Json) -> Option<Self> {
        let number = |name| match body.get("process")?.get(name)? {
            Json::Number(number) if number.is_finite() => Some(*number),
            _ => None,
        };
        Some(Self { start: number("start")?, clock: number("clock")? })
    }

    fn is(self, other: Self) -> bool {
        (self.start - other.start).abs() <= START_APART && (self.clock - other.clock).abs() <= CLOCK_APART
    }
}

#[derive(PartialEq)]
enum From {
    Process(Process),
    /// The number of the game, from plugins that don't know their process (protocol 3).
    Game(String),
}

/// Which numbers were there already. News that is sent again must not be told twice.
#[derive(Default)]
struct Seen {
    /// All up to here.
    all: usize,
    /// And these.
    others: BTreeSet<usize>,
}

impl Seen {
    /// Whether this number is new.
    fn add(&mut self, number: usize) -> bool {
        if number <= self.all || !self.others.insert(number) {
            return false;
        }
        // Numbers that never come must not keep the others for ever.
        while self.others.first().is_some_and(|first| *first == self.all + 1 || self.others.len() > MOST_EVENTS) {
            self.all = self.others.pop_first().expect("there is one");
        }
        true
    }
}

/// How many pieces of news there were of each kind.
type Counts = BTreeMap<String, usize>;

fn rule(event: &Json) -> &str {
    event.get("rule").and_then(Json::text).unwrap_or_default()
}

/// One copy of the plugin in a playtest. It numbers its news, and says how many it had to leave out.
#[derive(Default)]
struct Sender {
    /// Empty for plugins that don't number their news.
    name: String,
    /// When it told something last.
    at: usize,
    seen: Seen,
    events: Vec<Json>,
    /// What it left out altogether, and how much of that the window knows.
    left: Counts,
    told: Counts,
    /// What was too much here.
    dropped: Counts,
    /// What it measured. Kept apart from the news, so that neither can push out the other.
    recording: Recording,
    looked: Seen,
}

impl Sender {
    fn hear(&mut self, body: &Json, events: &[Json]) {
        self.at = body.get("at").and_then(Json::index).unwrap_or(self.at);
        for event in events {
            if event.get("number").and_then(Json::index).is_none_or(|number| self.seen.add(number)) {
                self.events.push(event.clone());
            }
        }
        // News that had to be sent again can be older than what is there. The sort leaves what has no number as it is.
        self.events.sort_by_key(|event| event.get("number").and_then(Json::index));
        for look in body.get("looks").and_then(Json::list).unwrap_or_default() {
            if look.get("number").and_then(Json::index).is_some_and(|number| self.looked.add(number)) {
                self.recording.hear(look);
            }
        }
        if let Some(Json::Map(left)) = body.get("left") {
            for (rule, count) in left.iter().take(MOST_SENDERS) {
                // It is a sum, so an older message can't make it smaller.
                let known = self.left.entry(rule.to_string()).or_default();
                *known = count.index().unwrap_or(0).max(*known);
            }
        }
    }

    fn drop_first(&mut self, count: usize) {
        for event in self.events.drain(..count) {
            *self.dropped.entry(rule(&event).to_owned()).or_default() += 1;
        }
    }

    /// What the window doesn't know yet of what is missing.
    fn missing(&mut self) -> Counts {
        let mut missing = std::mem::take(&mut self.dropped);
        for (rule, count) in &self.left {
            let told = self.told.insert(rule.clone(), *count).unwrap_or(0);
            if *count > told {
                *missing.entry(rule.clone()).or_default() += count - told;
            }
        }
        missing
    }
}

/// What the playtests in one process told.
struct News {
    from: From,
    /// The newest one is at the end.
    senders: Vec<Sender>,
}

impl News {
    fn len(&self) -> usize {
        self.senders.iter().map(|sender| sender.events.len()).sum()
    }

    fn sender(&mut self, name: &str) -> &mut Sender {
        if let Some(position) = self.senders.iter().position(|sender| sender.name == name) {
            return &mut self.senders[position];
        }
        if self.senders.len() >= MOST_SENDERS {
            self.senders.remove(0);
        }
        self.senders.push(Sender { name: name.to_owned(), ..Sender::default() });
        self.senders.last_mut().expect("it was just added")
    }
}

#[derive(Default)]
pub struct Playtests {
    /// The one that was heard last is at the end.
    windows: Vec<(String, Process)>,
    news: Vec<News>,
}

impl Playtests {
    /// Notes which process a window is in.
    pub fn meet(&mut self, window: &str, process: Process) {
        self.windows.retain(|(name, _)| name != window);
        if self.windows.len() >= MOST_WINDOWS {
            self.windows.remove(0);
        }
        self.windows.push((window.to_owned(), process));
    }

    fn from(body: &Json) -> Option<From> {
        let game = || body.get("game").and_then(Json::text).map(|game| From::Game(game.to_owned()));
        Process::read(body).map(From::Process).or_else(game)
    }

    /// Keeps what a playtest tells.
    pub fn keep(&mut self, body: &Json) -> Answer {
        let (Some(from), Some(events)) = (Self::from(body), body.get("events").and_then(Json::list)) else {
            return refuse(400, MISSING);
        };
        let is_same = |known: &From| match (known, &from) {
            (From::Process(known), From::Process(new)) => known.is(*new),
            (known, new) => known == new,
        };
        let position = self.news.iter().position(|known| is_same(&known.from)).unwrap_or_else(|| {
            if self.news.len() >= MOST_PLAYTESTS {
                // Rather one that has nothing to tell.
                self.news.remove(self.news.iter().position(|news| news.len() == 0).unwrap_or(0));
            }
            self.news.push(News { from, senders: Vec::new() });
            self.news.len() - 1
        });
        let news = &mut self.news[position];
        news.sender(body.get("sender").and_then(Json::text).unwrap_or_default()).hear(body, events);
        let mut above = news.len().saturating_sub(MOST_EVENTS);
        for sender in &mut news.senders {
            let count = above.min(sender.events.len());
            sender.drop_first(count);
            above -= count;
        }
        Ok(map([]))
    }

    /// Hands over what happened in the playtests of one window, and forgets it. `left` says how much more there was, and
    /// `unclear` counts what could be from this window or from another one.
    pub fn give(&mut self, body: &Json) -> Answer {
        let Some(asker) = Self::from(body) else { return refuse(400, MISSING) };
        let window = body.get("window").and_then(Json::text);
        if let (Some(window), From::Process(process)) = (window, &asker) {
            self.meet(window, *process);
        }
        let (mut mine, mut left, mut unclear, mut playtest) = (Vec::new(), Vec::new(), 0, None);
        for news in &mut self.news {
            let is_mine = match (&news.from, &asker) {
                (From::Process(from), From::Process(asker)) => from.is(*asker),
                (from, asker) => from == asker,
            };
            if !is_mine {
                continue;
            }
            let fits_other = |(name, process): &(String, Process)| {
                Some(name.as_str()) != window && matches!(&news.from, From::Process(from) if from.is(*process))
            };
            let is_unclear = self.windows.iter().any(fits_other);
            for sender in &mut news.senders {
                let recording = std::mem::take(&mut sender.recording);
                let (events, missing) = (std::mem::take(&mut sender.events), sender.missing());
                if is_unclear {
                    unclear += events.len() + missing.values().sum::<usize>();
                    continue;
                }
                mine.extend(events);
                if !recording.is_empty() {
                    let past = body.get("past").and_then(Json::list);
                    let (found, summary) = report(&recording, sender.at, body.get("limits"), past);
                    mine.extend(found);
                    playtest = Some(summary);
                }
                left.extend(missing.iter().map(|(rule, count)| {
                    map([("at", sender.at.into()), ("rule", rule.as_str().into()), ("count", (*count).into())])
                }));
            }
        }
        let Json::Map(mut answer) =
            map([("events", Json::List(mine)), ("left", Json::List(left)), ("unclear", unclear.into())])
        else {
            unreachable!("it is a map")
        };
        answer.extend(playtest.map(|playtest| ("playtest".into(), playtest)));
        Ok(Json::Map(answer))
    }

    /// Roughly how many bytes the measurements take.
    pub fn size(&self) -> usize {
        self.news.iter().flat_map(|news| &news.senders).map(|sender| sender.recording.size()).sum()
    }
}
