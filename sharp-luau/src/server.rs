//! What the Studio plugin talks to: a small web server that only this computer can reach.
//!
//! The plugin can't start programs or read files, but it can send web requests. A check goes like this:
//!
//! 1. `/start` with `{protocol, oldest, window, process, place: {id, name}}` answers `{check, protocol}`: a name for
//!    this check, and the way of talking that both know. `window` is a name that one Studio window made up for itself.
//! 2. `/scripts` with `{check, revision, scripts, objects, remove: [id]}`, as often as needed, because Studio limits
//!    the size of a request. An entry with a known `id` replaces the old one. `revision` goes up with each change of
//!    the game, and what is older than the newest known one is refused.
//!    - A script is `{id, name, class, parent, run, enabled, text, source, tags, attributes}`. `parent` is the `id` of
//!      what it is in, `run` its RunContext, and `text` a number for this version of its text. Without `source`, the
//!      text is the one with that number, which the program already has.
//!    - An object is anything else that matters: `{id, name, class, parent, value, tags, attributes}`. All that is
//!      around a script has to be there. `value` is the `id` of what an ObjectValue points to.
//! 3. `/check` with `{check, revision, count, numbers, items: [{rule, where, ...}]}` answers
//!    `{check, revision, scripts, findings, work}`. It can also say `interpreter`: "off", "fast", "balanced" (as without
//!    it) or "deep", for how much may be worked out ([`Mode`]). `count` is how many scripts there should be. The items
//!    are things that the plugin noticed by itself, such as a spawn. They come back with the words for people, and with
//!    their `object`, `script`, `text`, `line`, `code` and `note`, if they have them.
//!    With `ways: true` the answer has `ways: [{script, text, where, line, from, names, kinds, before}]`: the fixed ways
//!    to things in the game that the scripts write, so that the plugin can look where they lead. `from` is "game" or
//!    "script", and `kinds` has a sign for each name: ":" for one that can only be a child, and "." for one that can also
//!    be a property. The first `before` names are about another line. See [`crate::lookups`].
//!    With `gaps: true` the answer has `gaps: [{why, count, places: [{script, text, where, line, code}]}]`: what couldn't
//!    be looked into, with the first places of each kind. `why` is "text", "asset", "picked", "missing" or "several":
//!    see [`gaps::Kind`]. `calls: {all, open}` says how many calls there are, and for how many nobody can say which
//!    function they run.
//!    With `hints: true` the findings also have those with the label "Tidy up": unused or unreachable code, old functions
//!    and odd lines, and what can be written in a simpler way. Only the last kind can have `edits`. See [`crate::hints`].
//!    A finding has `sure`: "sure", "likely" or "look", for what the checker claims.
//!    A finding in a script, and each step of its `path`, has the `script` and the `text` that it is about.
//!    A finding that can be fixed has `edits: [{start, end, old, text, line}]`, in bytes counted from 0.
//!    With `settings: text` (docs/rules.md) the findings are those that the person wants for this game. One can have
//!    `order`: "first" or "last". What a rule of their own finds has the label "Your rule", and `thing` instead of
//!    `script` if it is about something else. `complete: [place]` says where the plugin sent everything there is, not
//!    only scripts. The answer then also has `own: {hidden: [{what, count}], notes: [text], places: [place]}`: what
//!    matters most and is hidden, what to tell about the rules, and which places they need completely.
//!    See [`own::apply`].
//!    `work` says what the check did: `{changed, parsed, checked, invalidated, reused, keptFindings, complete, memory,
//!    milliseconds}`. Only what a change needs is done again: see `game/session.rs`. A newer `/scripts`, `/check` or
//!    `/finish` for the same check stops one that still runs, which then answers 409.
//! 4. `/fix` with `{check, revision, findings: [id]}` answers `{good: [bool], why: [text]}`: whether each fix solves its
//!    problem without causing another, in any script. Those that do can be made together, at most one in each script.
//!    `why` has the reason against a fix, as the end of a sentence. The plugin is what changes the game, after asking.
//!
//! `/settings` with `{text, old}` needs no check. It answers `{good: false, problems: [text]}`, or `{good: true, words,
//! text, changes, places, playtest}`: what the settings say as `[{says, from, rule}]`, the same text with lines, what is
//! different from `old`, the places that own rules need, and the limits for playtests. `from` is "profile" or "own", and
//! `rule` the number of the person's entry in "rules". `/describe` with `{check, revision, script}` answers `{text}`:
//! settings with a first description of what this module gives.
//!
//! Questions about the whole game, as of the last check. See `server/questions.rs` for what each one takes and answers:
//! `/find` searches for a script, a thing, or what a module gives. `/around` says what a script needs and who needs it.
//! `/uses` says where something is used. `/impact` says what a change would do, and changes nothing. `/rename` gives the
//! edits for another name, or why there are none. `/tidy` lists what nobody seems to need.
//!
//! `/finish` with `{check}` forgets a check, to make room. `/snapshot` with `{check}` answers what is known about it.
//!
//! During a playtest the plugin runs a second time, inside the running game, and can't talk to its other half.
//! So it leaves what it sees here: `/report` with `{process, events}` keeps the events, and `/reports` with
//! `{window, process}` answers `{events, unclear}` and forgets them. See [`playtests`].
//!
//! `/stop` with `{}` ends the program. A newer version sends it, to take over from an older one.
//!
//! Every request is a POST with JSON. If something is wrong the answer is `{error, oldest, newest}`: words for people,
//! and which protocols this program knows. 409 means that the plugin should send everything again, and 410 that it
//! should start again.
//!
//! Protocol 3 is the same with most of it left out: scripts are only `{id, name, path, source}`, with the full name in
//! `path`, and playtests go by `game`, the number of the place. It is still here because Studio only loads a new
//! plugin when it starts again: until then the old one talks to the new program.

mod playtests;
mod questions;
mod snapshot;

use std::collections::hash_map::RandomState;
use std::collections::HashSet;
use std::hash::{BuildHasher, Hasher};
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use crate::budget::Budget;
use crate::diag::LineMap;
use crate::game::rules::{self, Rule, RULES};
use crate::game::session::{Counts, Item, Session, Stopped};
use crate::game::{self, gaps, timings, Edit, Finding, Place, Refused, Verdict};
use crate::hints::Hints;
use crate::json::{map, Json};
use crate::lookups::{Asked, Lookups};
use crate::own::{self, apply::Own};
use crate::playtest::fits::fits;
use crate::project::absent::Outline;
use crate::room::Mode;
use crate::ways::Base;
use playtests::{Playtests, Process};
use snapshot::{out_of_step, Scripts, Snapshot};

pub const PORT: u16 = 34910;
/// The ways of talking that this program knows. The number goes up when both sides would no longer understand each
/// other. The oldest one can go up when nobody has such a plugin any more.
const PROTOCOLS: std::ops::RangeInclusive<usize> = 3..=PROTOCOL;
/// The newest one, for whoever is a part of this program.
pub const PROTOCOL: usize = 4;
/// Proves that a request is from the plugin. A web page can't send it without asking first, and gets a no.
const HEADER: &str = "x-sharp-luau";

/// Studio sends at most 1 MB at a time.
const LARGEST_BODY: usize = 4 << 20;
const LARGEST_HEAD: u64 = 16 << 10;
/// All scripts of one game together. The largest games have around 50 MB.
const LARGEST_GAME: usize = 512 << 20;
/// All games together. The one that was used longest ago makes room.
const LARGEST_TOTAL: usize = 1 << 30;
/// In one window: the list on the page, its next version, and a model that was just added.
const MOST_IN_WINDOW: usize = 4;
const MOST_CHECKS: usize = 32;
/// Places of one kind that couldn't be looked into. Nobody reads more of them.
const MOST_GAPS: usize = 50;
const MOST_CONNECTIONS: usize = 16;
const PATIENCE: Duration = Duration::from_secs(20);
/// For each script: about 20 seconds. Only thousands of connected functions in one script take that long.
const MOST_STEPS: u64 = 1 << 29;

/// Why there is no good answer: its status and words for people.
type Refusal = (u16, String);
type Answer = Result<Json, Refusal>;

fn refuse<T>(status: u16, why: impl Into<String>) -> Result<T, Refusal> {
    Err((status, why.into()))
}

const MISSING: &str = "A part of the request is missing or wrong.";
const BROKEN: &str = "The checker program made a mistake, so nothing was checked.";

/// One game that is being checked.
#[derive(Default)]
struct Check {
    name: String,
    /// The Studio window that it belongs to. Empty for old plugins.
    window: String,
    /// What the game is called, for the lines in our own window.
    place: String,
    snapshot: Snapshot,
    /// Remembers what it learned, so that the next check only looks at what changed.
    session: Session,
    /// How many bytes the session keeps, roughly.
    kept: usize,
    /// From the last check, for the scripts as they are now.
    findings: Vec<Finding>,
    /// How much the interpreter helped with it.
    mode: Mode,
    /// The ways to things in the game that the scripts write, for a plugin that wants to look for them.
    lookups: Lookups,
    /// What could be tidied up, for a plugin that wants to show it.
    hints: Hints,
    /// What the person set for this game.
    own: Own,
    /// What somebody can search for, once somebody did.
    known: Vec<questions::Known>,
    /// The session knows the game as it is now.
    is_checked: bool,
}

impl Check {
    fn size(&self) -> usize {
        self.snapshot.size() + self.kept
    }
}

pub struct Server {
    /// The last used one is at the end.
    checks: Mutex<Vec<Check>>,
    /// What is being checked right now, and how to stop it.
    running: Mutex<Option<Work>>,
    playtests: Mutex<Playtests>,
    /// How many bytes all games together can take.
    room: usize,
    /// How much work one script may be.
    steps: u64,
    connections: AtomicUsize,
    stopped: AtomicBool,
    /// What is in the one game of this server, if it comes from a disk.
    outline: Option<Outline>,
}

impl Default for Server {
    fn default() -> Self {
        Self::with_room(LARGEST_TOTAL)
    }
}

/// Starts to listen, only to programs on this computer.
///
/// Studio only accepts the name "localhost", and Windows tries that as an IPv6 address first. Without an
/// answer there, every request could lose time.
pub fn listen(port: u16) -> std::io::Result<Vec<TcpListener>> {
    let first = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
    let port = first.local_addr()?.port();
    // Some computers have no IPv6.
    let second = TcpListener::bind((IpAddr::V6(Ipv6Addr::LOCALHOST), port));
    Ok(std::iter::once(first).chain(second).collect())
}

/// Asks the program that already runs to stop, if there is one, and then starts to listen.
///
/// # Errors
/// If the port stays in use, by another program or by a version that doesn't know how to stop.
pub fn take_over(port: u16) -> std::io::Result<Vec<TcpListener>> {
    let ask = || -> std::io::Result<()> {
        let mut stream = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_secs(1))?;
        stream.set_read_timeout(Some(Duration::from_secs(2)))?;
        write!(
            stream,
            "POST /stop HTTP/1.1\r\nHost: localhost:{port}\r\n{HEADER}: 1\r\nContent-Length: 2\r\n\r\n{{}}"
        )?;
        std::io::copy(&mut stream, &mut std::io::sink())?;
        Ok(())
    };
    // Usually nothing runs yet, and then there is nobody to answer.
    let _ = ask();
    let mut tries = 0;
    loop {
        match listen(port) {
            Err(error) if error.kind() == ErrorKind::AddrInUse && tries < 30 => tries += 1,
            result => return result,
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

impl Server {
    /// A server that forgets the game that was used longest ago when all of them take more bytes than this.
    #[must_use]
    pub fn with_room(room: usize) -> Self {
        Self {
            checks: Mutex::default(),
            running: Mutex::default(),
            playtests: Mutex::default(),
            room,
            steps: MOST_STEPS,
            connections: AtomicUsize::new(0),
            stopped: AtomicBool::new(false),
            outline: None,
        }
    }

    /// The same for one game that comes from a disk: its checks also say what isn't in it.
    #[must_use]
    pub(crate) fn with_outline(self, outline: Option<Outline>) -> Self {
        Self { outline, ..self }
    }

    /// The same with another limit for the work that one script may be.
    #[must_use]
    pub fn with_steps(self, steps: u64) -> Self {
        Self { steps, ..self }
    }

    /// Roughly how many bytes the measurements of playtests take.
    pub fn playtest_size(&self) -> usize {
        self.playtests.lock().unwrap_or_else(PoisonError::into_inner).size()
    }

    /// Answers requests until one asks to stop. `tell` gets a line for people after each check.
    pub fn run(&self, listeners: &[TcpListener], tell: impl Fn(&str) + Sync) {
        std::thread::scope(|scope| {
            for listener in listeners {
                scope.spawn(|| self.accept(listener, &tell));
            }
        });
    }

    fn accept(&self, listener: &TcpListener, tell: &(impl Fn(&str) + Sync)) {
        let port = listener.local_addr().map_or(PORT, |address| address.port());
        std::thread::scope(|scope| {
            for stream in listener.incoming() {
                if self.stopped.load(Ordering::Relaxed) {
                    break;
                }
                let Ok(stream) = stream else {
                    // For example too many open files, which passes.
                    std::thread::sleep(Duration::from_millis(50));
                    continue;
                };
                if self.connections.fetch_add(1, Ordering::Relaxed) >= MOST_CONNECTIONS {
                    self.connections.fetch_sub(1, Ordering::Relaxed);
                    continue;
                }
                let serve = move || {
                    // Also counts down if the check fails in a way that nobody thought of.
                    let _open = Open(&self.connections);
                    // If the plugin has gone away there is nobody to tell.
                    let _ = self.connection(&stream, port, tell);
                    if self.stopped.load(Ordering::Relaxed) {
                        // They wait for a connection before they look whether they should stop.
                        let _ = TcpStream::connect((Ipv4Addr::LOCALHOST, port));
                        let _ = TcpStream::connect((Ipv6Addr::LOCALHOST, port));
                    }
                };
                let thread = std::thread::Builder::new().stack_size(game::STACK);
                if thread.spawn_scoped(scope, serve).is_err() {
                    self.connections.fetch_sub(1, Ordering::Relaxed);
                }
            }
        });
    }

    fn connection(&self, stream: &TcpStream, port: u16, tell: &(impl Fn(&str) + Sync)) -> std::io::Result<()> {
        stream.set_read_timeout(Some(PATIENCE))?;
        stream.set_write_timeout(Some(PATIENCE))?;
        let request = read_request(stream, port)?;
        let answer = request.and_then(|(path, body)| {
            // A mistake in this program must not leave the plugin waiting.
            let answer = std::panic::AssertUnwindSafe(|| self.answer(&path, &body, tell));
            std::panic::catch_unwind(answer).unwrap_or_else(|_| refuse(500, BROKEN))
        });
        let (status, body) = written(answer);
        let body = body.to_string();
        let mut stream = stream;
        write!(
            stream,
            "HTTP/1.1 {status} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            if status == 200 { "OK" } else { "Refused" },
            body.len()
        )?;
        stream.write_all(body.as_bytes())?;
        stream.shutdown(std::net::Shutdown::Write)?;
        // Closing with unread input would throw the answer away, for example when the request was too large.
        let mut rest = stream.take(LARGEST_BODY as u64);
        std::io::copy(&mut rest, &mut std::io::sink())?;
        Ok(())
    }

    /// Answers one request.
    pub fn answer(&self, path: &str, body: &str, tell: impl Fn(&str)) -> Answer {
        let body = Json::parse(body).or_else(|why| refuse(400, format!("The request isn't JSON: {why}")))?;
        if path == "/stop" {
            self.stopped.store(true, Ordering::Relaxed);
            return Ok(map([]));
        }
        if path == "/report" || path == "/reports" {
            let mut playtests = self.playtests.lock().unwrap_or_else(PoisonError::into_inner);
            return if path == "/report" { playtests.keep(&body) } else { playtests.give(&body) };
        }
        if path == "/settings" {
            let Some(text) = body.get("text").and_then(Json::text) else { return refuse(400, MISSING) };
            return Ok(own::apply::answer(text, body.get("old").and_then(Json::text)));
        }
        let name = body.get("check").and_then(Json::text);
        // Nobody needs an answer about a game that changed since.
        if ["/scripts", "/check", "/finish"].contains(&path) {
            let running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
            let revision = body.get("revision").and_then(Json::index).unwrap_or(usize::MAX);
            // A request that was late is about something older, and is refused below.
            let is_newer = |work: &&Work| Some(work.check.as_str()) == name && revision >= work.revision;
            if let Some(work) = running.as_ref().filter(is_newer) {
                work.budget.cancel();
            }
        }
        // One at a time: a check already uses the whole computer.
        let mut checks = self.checks.lock().unwrap_or_else(PoisonError::into_inner);
        if path == "/start" {
            return self.begin(&mut checks, &body);
        }
        if !["/scripts", "/check", "/fix", "/finish", "/snapshot", "/describe"].contains(&path)
            && !questions::ALL.contains(&path)
        {
            return refuse(404, "The checker program doesn't know this request.");
        }
        let Some(position) = checks.iter().position(|check| Some(check.name.as_str()) == name) else {
            return refuse(410, "The checker program was restarted. Check your game again.");
        };
        if path == "/finish" {
            checks.remove(position);
            return Ok(map([]));
        }
        // Move it to the end, as the last used one.
        checks[position..].rotate_left(1);
        let check = checks.last_mut().expect("it was just found");
        match path {
            "/scripts" => {
                let answer = change_game(check, &body)?;
                while checks.len() > 1 && checks.iter().map(Check::size).sum::<usize>() > self.room {
                    checks.remove(0);
                }
                Ok(answer)
            }
            "/snapshot" => Ok(check.snapshot.show()),
            "/describe" => describe(check, &body),
            _ => {
                let mut budget = Budget::with_mode(mode(check, &body)?);
                (budget.steps, budget.memory) = (self.steps, LARGEST_GAME);
                budget.uses = self.outline.as_ref().map(|_| Mutex::default());
                let budget = Arc::new(budget);
                let _running = Running::new(&self.running, check, &budget);
                if path == "/check" {
                    check_game(check, &body, budget, self.outline.as_ref(), tell)
                } else if questions::ALL.contains(&path) {
                    questions::answer(check, path, &body, &budget)
                } else {
                    check_fixes(check, &body, budget)
                }
            }
        }
    }

    fn begin(&self, checks: &mut Vec<Check>, body: &Json) -> Answer {
        let protocol = agree(body)?;
        let text = |value: Option<&Json>| value.and_then(Json::text).unwrap_or_default().to_owned();
        let window = text(body.get("window"));
        if let (false, Some(process)) = (window.is_empty(), Process::read(body)) {
            self.playtests.lock().unwrap_or_else(PoisonError::into_inner).meet(&window, process);
        }
        // A window that starts one check after the other must not push out the games of other windows.
        if checks.iter().filter(|check| check.window == window).count() >= MOST_IN_WINDOW {
            let oldest = checks.iter().position(|check| check.window == window);
            checks.remove(oldest.expect("there are some"));
        } else if checks.len() >= MOST_CHECKS {
            checks.remove(0);
        }
        // Hard to guess, and never the same after the program was started again. Only who knows it gets at the game.
        let name = format!("{:016x}", RandomState::new().build_hasher().finish());
        let place = text(body.get("place").and_then(|place| place.get("name")));
        checks.push(Check { name: name.clone(), window, place, ..Check::default() });
        Ok(map([("check", name.as_str().into()), ("protocol", protocol.into())]))
    }
}

/// The newest protocol that both sides know, or who of them is too old.
fn agree(body: &Json) -> Result<usize, Refusal> {
    let Some(newest) = body.get("protocol").and_then(Json::index) else { return refuse(400, MISSING) };
    // Old plugins know only one.
    let oldest = body.get("oldest").and_then(Json::index).unwrap_or(newest);
    if newest < *PROTOCOLS.start() {
        return refuse(400, "This plugin is older than the checker program. Close Studio and open it again, so that it loads the new plugin.");
    }
    if oldest > *PROTOCOLS.end() {
        return refuse(400, "The checker program is older than this plugin. Open the newest ChatRuleChecker, then press Check my game again.");
    }
    Ok(newest.min(*PROTOCOLS.end()))
}

/// An answer as it is sent: its status and its body.
pub fn written(answer: Result<Json, (u16, String)>) -> (u16, Json) {
    match answer {
        Ok(body) => (200, body),
        Err((status, why)) => {
            let (oldest, newest) = (*PROTOCOLS.start(), *PROTOCOLS.end());
            (status, map([("error", why.as_str().into()), ("oldest", oldest.into()), ("newest", newest.into())]))
        }
    }
}

struct Work {
    check: String,
    revision: usize,
    budget: Arc<Budget>,
}

/// As long as this is there, a newer request can stop the check.
struct Running<'a>(&'a Mutex<Option<Work>>);

impl<'a> Running<'a> {
    fn new(place: &'a Mutex<Option<Work>>, check: &Check, budget: &Arc<Budget>) -> Self {
        let work = Work { check: check.name.clone(), revision: check.snapshot.revision(), budget: budget.clone() };
        *place.lock().unwrap_or_else(PoisonError::into_inner) = Some(work);
        Self(place)
    }
}
impl Drop for Running<'_> {
    fn drop(&mut self) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

struct Open<'a>(&'a AtomicUsize);

impl Drop for Open<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

/// How much the interpreter may help. A plugin that doesn't say it gets what is usual, and fixes are tried in the same
/// way as the last check.
fn mode(check: &mut Check, body: &Json) -> Result<Mode, Refusal> {
    if let Some(name) = body.get("interpreter") {
        let Some(mode) = name.text().and_then(Mode::named) else { return refuse(400, MISSING) };
        check.mode = mode;
    }
    Ok(check.mode)
}

fn change_game(check: &mut Check, body: &Json) -> Answer {
    check.snapshot.change(body)?;
    // They are about the old scripts.
    check.findings.clear();
    check.known.clear();
    check.is_checked = false;
    if check.snapshot.size() > LARGEST_GAME {
        check.snapshot = Snapshot::default();
        return refuse(413, "This game has more code than the checker program can hold.");
    }
    Ok(map([("scripts", check.snapshot.scripts().into())]))
}

/// What to answer when there is no result.
fn stopped<T>(why: Stopped) -> Result<T, Refusal> {
    match why {
        // The plugin already sent something newer, or went away.
        Stopped::Cancelled => out_of_step(),
        Stopped::Broken => refuse(500, BROKEN),
    }
}

/// What the check did, and what it didn't have to do again.
fn work(counts: &Counts, budget: &Budget) -> Json {
    let done = budget.counts();
    map([
        ("changed", counts.changed.into()),
        ("parsed", counts.parsed.into()),
        ("checked", counts.checked.into()),
        ("invalidated", counts.invalidated.into()),
        ("reused", counts.reused.into()),
        ("keptFindings", counts.kept_findings.into()),
        ("complete", Json::Bool(counts.is_complete)),
        ("interpreter", budget.mode.name().into()),
        ("workedOut", (done.known as usize).into()),
        ("foundErrors", (done.failed as usize).into()),
        ("notRun", (done.refused.iter().sum::<u64>() as usize).into()),
        ("memory", counts.memory.into()),
        ("linked", counts.linked.into()),
        ("milliseconds", Json::Number(counts.took.as_secs_f64() * 1000.0)),
    ])
}

fn check_game(
    check: &mut Check,
    body: &Json,
    budget: Arc<Budget>,
    outline: Option<&Outline>,
    tell: impl Fn(&str),
) -> Answer {
    let list = |name| body.get(name).and_then(Json::list);
    let (Some(numbers), Some(items)) = (list("numbers"), list("items")) else { return refuse(400, MISSING) };
    let numbers: Option<Vec<_>> = numbers.iter().map(|name| name.text().map(str::to_owned)).collect();
    let items: Option<Vec<Json>> = items.iter().map(item).collect();
    let (Some(numbers), Some(mut items)) = (numbers, items) else { return refuse(400, MISSING) };
    let scripts = check.snapshot.read(body)?;
    check.findings.clear();
    check.known.clear();
    check.is_checked = false;
    let mut done = check.session.check(scripts.items.clone(), numbers, budget.clone()).or_else(stopped)?;
    if let (Some(outline), Some(uses)) = (outline, &budget.uses) {
        let uses = std::mem::take(&mut *uses.lock().unwrap_or_else(PoisonError::into_inner));
        let absent = outline.find(uses, |number| scripts.source(number));
        // Who knows what is in the project has better words for the same mistake.
        let number = |one: &Json, name| one.get(name).and_then(Json::index);
        let fails = |one: &&Json| one.get("rule").and_then(Json::text) == Some("failing-line");
        let told: HashSet<_> =
            absent.iter().filter(fails).map(|one| (number(one, "script"), number(one, "line"))).collect();
        done.findings.retain(|one| {
            let at = (Some(one.place.script), Some(one.place.line as usize));
            one.rule.name != "failing-line" || !told.contains(&at)
        });
        items.extend(absent.iter().filter_map(item));
    }
    if timings::is_on() {
        tell(&timings::take());
    }
    check.findings = done.findings;
    check.is_checked = true;
    check.kept = done.counts.memory;
    let place = |place: &Place| {
        let (path, version) = scripts.about(place.script);
        let mut entry = vec![
            ("script".to_owned(), place.script.into()),
            ("text".to_owned(), version.into()),
            ("where".to_owned(), path.into()),
            ("line".to_owned(), (place.line as usize).into()),
            ("code".to_owned(), place.code.as_str().into()),
        ];
        entry.extend(place.says.as_deref().map(|says| ("says".to_owned(), says.into())));
        entry
    };
    let mut findings = Vec::with_capacity(check.findings.len() + items.len());
    for (index, finding) in check.findings.iter().enumerate() {
        let mut entry = place(&finding.place);
        let mut add = |name: &str, value: Json| entry.push((name.to_owned(), value));
        add("id", (index + 1).into());
        add("rule", finding.rule.name.into());
        add("label", finding.rule.label.name().into());
        add("sure", finding.rule.sure.name().into());
        add("title", finding.rule.title.into());
        add("why", finding.why.as_str().into());
        add("todo", finding.todo.as_str().into());
        if let Some(note) = &finding.note {
            add("note", note.as_str().into());
        }
        if !finding.path.is_empty() {
            add("path", Json::List(finding.path.iter().map(|step| Json::Map(place(step))).collect()));
        }
        entry.extend(edits(&finding.edits));
        findings.push(Json::Map(entry));
    }
    let wants = |name| matches!(body.get(name), Some(Json::Bool(true)));
    let settings = body.get("settings").and_then(Json::text);
    check.own.take(settings.unwrap_or_default());
    let sources = || scripts.items.iter().map(|item| (item.number, item.source.clone())).collect::<Vec<_>>();
    if check.own.settings().hints.map_or(wants("hints"), |(is_on, _)| is_on) {
        let told: HashSet<(usize, u32)> = check.findings.iter().map(|one| (one.place.script, one.place.line)).collect();
        for (number, hints) in check.hints.ask(&sources(), &budget) {
            // A real problem on the same line is worth more.
            let source = scripts.source(number);
            let lines = LineMap::new(source.as_bytes());
            for hint in hints.iter().filter(|hint| !told.contains(&(number, hint.line))) {
                let code = game::shorten(lines.text(source, hint.line));
                let rule = rules::rule(hint.rule);
                let mut entry = about(rule, scripts.about(number).0);
                let at = Place { script: number, line: hint.line, code, says: None };
                entry.extend(place(&at).into_iter().filter(|(name, _)| name != "where"));
                entry.push(("note".to_owned(), hint.message.as_str().into()));
                if !hint.edits.is_empty() {
                    // Now "/fix" can be asked about it too.
                    check.findings.push(Finding {
                        rule,
                        why: rule.why.into(),
                        todo: rule.todo.into(),
                        place: at,
                        note: None,
                        path: Vec::new(),
                        edits: hint.edits.clone(),
                    });
                    entry.push(("id".to_owned(), check.findings.len().into()));
                    entry.extend(edits(&hint.edits));
                }
                findings.push(Json::Map(entry));
            }
        }
    } else {
        check.hints = Hints::default();
    }
    let took_too_long = RULES.iter().find(|rule| rule.name == "unread-script").expect("there is such a rule");
    for number in &done.unfinished {
        let (path, version) = scripts.about(*number);
        let mut entry = about(took_too_long, path);
        entry.push(("script".to_owned(), (*number).into()));
        entry.push(("text".to_owned(), version.into()));
        entry.push(("note".to_owned(), "Checking it took too long. Smaller scripts are easier to check.".into()));
        findings.push(Json::Map(entry));
    }
    // What a playtest left behind, together with a finding in the code of the same moment that makes such a thing.
    let join = |item: Json| -> Json {
        let Json::Map(mut entries) = item else { return item };
        let measured = entries.iter().find(|(name, _)| name == "measured").map(|(_, measured)| measured);
        let word = |name| measured.and_then(|measured| measured.get(name)).and_then(Json::text);
        let (Some(class), Some(after)) = (word("class"), word("after")) else { return Json::Map(entries) };
        let again = |one: &&Finding| matches!(one.rule.name, "stacking-loop" | "piling-connections");
        let fit = check.findings.iter().filter(again).find_map(|one| {
            let source = scripts.source(one.place.script);
            Some((one, source, fits(source, one.place.line, class, after)?))
        });
        if let Some((one, source, line)) = fit {
            let code = game::shorten(LineMap::new(source.as_bytes()).text(source, line));
            let title = one.rule.title;
            let says = format!("This fits together: here one more {class} is made each time, and the same code has another problem: {title}");
            let step = Place { script: one.place.script, line, code, says: Some(says) };
            // The first step is the finding itself, as in every other way.
            entries.push(("path".into(), Json::List(vec![Json::Map(place(&one.place)), Json::Map(place(&step))])));
        }
        Json::Map(entries)
    };
    findings.extend(items.into_iter().map(join));
    let own = match settings {
        Some(text) if !text.is_empty() => Some(use_own(check, body, &scripts, &mut findings, &budget)?),
        _ => None,
    };
    let plural = |count: usize, what: &str| format!("{count} {what}{}", if count == 1 { "" } else { "s" });
    let count = scripts.items.len();
    let (all, problems) = (plural(count, "script"), plural(findings.len(), "problem"));
    let of = if check.place.is_empty() { String::new() } else { format!(" of {}", check.place) };
    let ways = if wants("ways") {
        check.lookups.ask(&sources(), &budget)
    } else {
        check.lookups = Lookups::default();
        Vec::new()
    };
    let way = |asked: &Asked| {
        let (path, version) = scripts.about(asked.script);
        map([
            ("script", asked.script.into()),
            ("text", version.into()),
            ("where", path.into()),
            ("line", (asked.line as usize).into()),
            ("from", if asked.base == Base::Game { "game" } else { "script" }.into()),
            ("names", Json::List(asked.steps.iter().map(|step| (&*step.name).into()).collect())),
            (
                "kinds",
                asked
                    .steps
                    .iter()
                    .map(|step| if step.is_child { ':' } else { '.' })
                    .collect::<String>()
                    .as_str()
                    .into(),
            ),
            ("before", asked.before.into()),
        ])
    };
    let ways = Json::List(ways.iter().map(way).collect());
    let counts = &done.counts;
    let again = if counts.is_complete { String::new() } else { format!(" ({} of them again)", counts.checked) };
    tell(&format!("Checked {all}{of}{again} in {:.1} seconds: {problems}.", counts.took.as_secs_f32()));
    let mut answer = vec![
        ("check", check.name.as_str().into()),
        ("revision", check.snapshot.revision().into()),
        ("scripts", count.into()),
        ("findings", Json::List(findings)),
        ("ways", ways),
        ("work", work(counts, &budget)),
    ];
    answer.extend(own.map(|own| ("own", own)));
    if wants("gaps") {
        answer.push(("gaps", tell_gaps(&done.gaps, &scripts)));
        answer.push(("calls", map([("all", done.calls.0.into()), ("open", done.calls.1.into())])));
    }
    Ok(Json::Map(answer.into_iter().map(|(name, value)| (name.to_owned(), value)).collect()))
}

/// What couldn't be looked into, by its reason.
fn tell_gaps(all: &[(usize, u32, gaps::Kind)], scripts: &Scripts) -> Json {
    let tell = |why: gaps::Kind| {
        let of_this = || all.iter().filter(move |(.., kind)| *kind == why);
        let place = |(number, line, _): &(usize, u32, gaps::Kind)| {
            let (path, version) = scripts.about(*number);
            let source = scripts.source(*number);
            map([
                ("script", (*number).into()),
                ("text", version.into()),
                ("where", path.into()),
                ("line", (*line as usize).into()),
                ("code", game::shorten(LineMap::new(source.as_bytes()).text(source, *line)).as_str().into()),
            ])
        };
        let places = of_this().take(MOST_GAPS).map(place).collect();
        (
            of_this().count(),
            map([("why", why.name().into()), ("count", of_this().count().into()), ("places", Json::List(places))]),
        )
    };
    let told = gaps::Kind::ALL.into_iter().map(tell);
    Json::List(told.filter(|(count, _)| *count > 0).map(|(_, one)| one).collect())
}

/// The changes of a fix, if it has some.
fn edits(all: &[Edit]) -> Option<(String, Json)> {
    let edit = |edit: &Edit| {
        map([
            ("start", edit.start.into()),
            ("end", edit.end.into()),
            ("old", edit.old.as_str().into()),
            ("text", edit.text.as_str().into()),
            ("line", (edit.line as usize).into()),
        ])
    };
    (!all.is_empty()).then(|| ("edits".to_owned(), Json::List(all.iter().map(edit).collect())))
}

/// The last step: what the person set for this game.
fn use_own(
    check: &mut Check,
    body: &Json,
    scripts: &Scripts,
    findings: &mut Vec<Json>,
    budget: &Arc<Budget>,
) -> Answer {
    // The places of which the plugin sent everything.
    let complete = body.get("complete").and_then(Json::list).unwrap_or_default();
    let complete = complete.iter().filter_map(|place| place.text().map(str::to_owned)).collect();
    let about = if check.own.needs_facts() { check.session.facts().unwrap_or_default() } else { Vec::new() };
    let source = |item: &Item| (item.number, item.source.clone(), scripts.about(item.number).1);
    let sources: Vec<_> = scripts.items.iter().map(source).collect();
    let now = own::apply::Now { things: check.snapshot.things(), about, sources: &sources, complete };
    check.own.apply(findings, now, budget).or_else(|_| out_of_step())
}

/// A first description of a module that somebody wants to use as a library: see [`own::library`].
fn describe(check: &Check, body: &Json) -> Answer {
    let scripts = check.snapshot.read(body)?;
    let number = body.get("script").and_then(Json::index);
    let is_it = |item: &&Item| Some(item.number) == number;
    let Some(item) = scripts.items.iter().find(is_it) else { return refuse(400, MISSING) };
    let (path, source) = (item.path.to_string(), item.source.clone());
    // Deeply nested code needs a deep stack.
    let thread = std::thread::Builder::new().stack_size(game::STACK);
    let draft =
        thread.spawn(move || own::library::draft(&path, &source).map(|one| own::library::file(one).to_string()));
    match draft.ok().and_then(|thread| thread.join().ok()).flatten() {
        Some(text) => Ok(map([("text", text.as_str().into())])),
        None => refuse(400, "This script gives nothing that can be described: it has to give back a table with names."),
    }
}

/// What there is to say about a rule and a thing in the game.
fn about(rule: &Rule, place: &str) -> Vec<(String, Json)> {
    let known = [
        ("where", place),
        ("rule", rule.name),
        ("label", rule.label.name()),
        ("sure", rule.sure.name()),
        ("title", rule.title),
        ("why", rule.why),
        ("todo", rule.todo),
    ];
    known.map(|(name, value)| (name.to_owned(), value.into())).into()
}

/// A finding about something that isn't a line in a script.
fn item(item: &Json) -> Option<Json> {
    let name = item.get("rule")?.text()?;
    let rule = RULES.iter().find(|rule| rule.name == name)?;
    let mut entries = about(rule, item.get("where")?.text()?);
    if let (Some(why), Some((_, own))) = (item.get("why"), entries.iter_mut().find(|(name, _)| name == "why")) {
        *own = why.clone();
    }
    for name in ["object", "script", "text", "line", "code", "note", "measured"] {
        if let Some(value) = item.get(name) {
            entries.push((name.to_owned(), value.clone()));
        }
    }
    Some(Json::Map(entries))
}

fn check_fixes(check: &mut Check, body: &Json, budget: Arc<Budget>) -> Answer {
    check.snapshot.is_about(body)?;
    let find = |id: &Json| check.findings.get(id.index()?.checked_sub(1)?).cloned();
    let findings = body.get("findings").and_then(Json::list).and_then(|ids| ids.iter().map(find).collect());
    let Some(findings) = findings else {
        return refuse(400, "The game was checked again since. Look for the problem in the new list.");
    };
    let scripts = check.snapshot.read(body)?;
    let verdicts = check.session.check_fixes(findings, budget).or_else(stopped)?;
    let why = |verdict: &Verdict| match verdict {
        Ok(()) => String::new(),
        Err(Refused::DoesNotFit) => "the script isn't the one that was checked any more.".into(),
        Err(Refused::Stays) => "it wouldn't solve the problem.".into(),
        Err(Refused::NotTheSame(why)) => format!("it may not do the same as before: {why}."),
        Err(Refused::TooLong) => "finding out if it is safe takes too long.".into(),
        Err(Refused::Causes { rule, script, line }) => {
            format!(
                "it would cause another problem in {}, line {line}: {}.",
                scripts.about(*script).0,
                rules::rule(rule).title
            )
        }
    };
    let good = verdicts.iter().map(|verdict| Json::Bool(verdict.is_ok())).collect();
    let why = verdicts.iter().map(|verdict| why(verdict).as_str().into()).collect();
    Ok(map([("good", Json::List(good)), ("why", Json::List(why))]))
}

/// Reads a request: its path and its body, or why it is refused.
#[allow(clippy::type_complexity)]
fn read_request(stream: &TcpStream, port: u16) -> std::io::Result<Result<(String, String), (u16, String)>> {
    let mut reader = BufReader::new(stream);
    let mut head = (&mut reader).take(LARGEST_HEAD);
    let mut line = || {
        let mut line = Vec::new();
        head.read_until(b'\n', &mut line)?;
        match line.pop() {
            Some(b'\n') => Ok(String::from_utf8_lossy(&line).trim_end().to_owned()),
            // Cut off, or longer than anything the plugin sends.
            _ => Err(std::io::Error::from(ErrorKind::InvalidData)),
        }
    };
    let first = line()?;
    let mut headers: Vec<(String, String)> = Vec::new();
    loop {
        let line = line()?;
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            headers.push((name.trim().to_ascii_lowercase(), value.trim().to_owned()));
        }
    }
    let header = |name: &str| headers.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str());
    // A web page that is open in a browser on this computer must not get in. It would send an origin, and
    // can't add our header. The host shows if its own address was pointed at this computer.
    let host = header("host").unwrap_or_default();
    let is_here = [format!("127.0.0.1:{port}"), format!("localhost:{port}")].iter().any(|here| here == host);
    if !is_here || header("origin").is_some() || header(HEADER).is_none() {
        return Ok(refuse(403, "Only the Studio plugin can use this."));
    }
    let mut parts = first.split(' ');
    let (method, path) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
    if method != "POST" {
        return Ok(refuse(405, "Only POST requests are answered."));
    }
    let Some(length) = header("content-length").and_then(|length| length.parse::<usize>().ok()) else {
        return Ok(refuse(411, "The length of the request is missing."));
    };
    if length > LARGEST_BODY {
        return Ok(refuse(413, "The request is too large."));
    }
    if header("expect").is_some_and(|value| value.eq_ignore_ascii_case("100-continue")) {
        let mut stream = stream;
        stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n")?;
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    Ok(match String::from_utf8(body) {
        Ok(body) => Ok((path.to_owned(), body)),
        Err(_) => refuse(400, "The request isn't valid text."),
    })
}
