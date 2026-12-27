//! The settings in one text: what is allowed in it, what it means, and what it changes.
//!
//! ```json
//! {
//!   "chatRuleChecker": 2,
//!   "game": {
//!     "profile": "team",
//!     "rules": [{ "label": "Tidy up", "in": "ReplicatedStorage.Packages", "show": false }],
//!     "limits": { "functions": { "lines": 150 }, "playtest": { "memory": 2000 } },
//!     "own": [{ "name": "services", "where": { "in": "ServerStorage.Services" }, "must": { "exports": "Start" } }],
//!     "libraries": [{ "module": "Signal", "gives": "{ new: () -> any }" }]
//!   }
//! }
//! ```
//!
//! What was there before Phase 22, such as the ignored problems, stands next to "game". That belongs to a person and not
//! to a game, and only the plugin uses it.

use super::facts::Kind;
use super::library::Library;
use super::patterns::is_in;
use super::read::{one_of, shown, Problem, Reader, Spot};
use super::rules::{self, Rule, PREFIX};
use crate::budget::Steps;
use crate::game::rules::{Certainty, Label, RULES};
use crate::json::Json;
use crate::lint::roblox::closest;
use crate::playtest::report::METRICS;

/// The first number of the text. It goes up when older versions could no longer read it.
pub const FORMAT: usize = 2;
/// The label of what a person's own rules and limits find.
pub const OWN_LABEL: &str = "Your rule";
/// The rule for functions that are above a limit.
pub const OWN_LIMIT: &str = "own-limit";
const MOST_CHOICES: usize = 1000;
const MOST_LIBRARIES: usize = 100;

const PROFILES: [(&str, &str); 3] = [
    ("beginner", include_str!("profiles/beginner.json")),
    ("team", include_str!("profiles/team.json")),
    ("strict", include_str!("profiles/strict.json")),
];

/// What a value in "values" can be. The same as in src/Settings.luau.
pub const VALUES: [(&str, &[&str]); 14] = [
    ("watch", &[]),
    ("models", &[]),
    ("playtest", &[]),
    ("textSize", &["Normal", "Large", "Extra large"]),
    ("tips", &[]),
    ("motion", &[]),
    ("filters", &[]),
    ("evaluate", &[]),
    ("names", &[]),
    ("depth", &["Fast", "Balanced", "Deep"]),
    ("measure", &[]),
    ("hints", &[]),
    ("rename", &[]),
    ("history", &[]),
];

/// Who set something.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Origin {
    Profile,
    Own,
}

impl Origin {
    pub fn name(self) -> &'static str {
        match self {
            Self::Profile => "profile",
            Self::Own => "own",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Order {
    First,
    Last,
}

/// Whether and where some findings are shown. Of two that say something about the same finding, the later one counts.
#[derive(Clone, Debug)]
pub struct Choice {
    pub rule: Option<String>,
    pub label: Option<String>,
    pub sure: Option<&'static str>,
    pub places: Vec<String>,
    pub runs: Vec<Kind>,
    pub show: Option<bool>,
    pub order: Option<Order>,
    pub origin: Origin,
}

/// What is known about a finding when the settings are applied.
#[derive(Clone, Copy, Debug)]
pub struct About<'a> {
    pub rule: &'a str,
    pub label: &'a str,
    pub sure: &'a str,
    pub place: &'a str,
    pub kind: Option<Kind>,
}

impl Choice {
    pub fn fits(&self, about: &About, steps: &Steps) -> bool {
        self.rule.as_ref().is_none_or(|rule| rule == about.rule)
            && self.label.as_ref().is_none_or(|label| label == about.label)
            && self.sure.is_none_or(|sure| sure == about.sure)
            && (self.runs.is_empty() || about.kind.is_some_and(|kind| self.runs.contains(&kind)))
            && (self.places.is_empty() || self.places.iter().any(|place| is_in(place, about.place, steps)))
    }

    pub fn words(&self) -> String {
        let what = match (&self.rule, &self.label) {
            (Some(rule), _) => {
                let known = RULES.iter().find(|one| one.name == rule);
                known.map_or_else(|| format!("\"{rule}\""), |known| format!("\"{}\"", known.title))
            }
            (None, Some(label)) => format!("everything under \"{label}\""),
            (None, None) => "everything".into(),
        };
        let sure = match self.sure {
            Some("sure") => " that is sure",
            Some("likely") => " that is likely",
            Some(_) => " that is only worth a look",
            None => "",
        };
        let names: Vec<_> = self.runs.iter().map(|kind| kind.name()).collect();
        let runs = if names.is_empty() { String::new() } else { format!(" in scripts for {}", one_of(&names)) };
        let places: Vec<_> = self.places.iter().map(String::as_str).collect();
        let places = if places.is_empty() { String::new() } else { format!(" in {}", one_of(&places)) };
        let does = match (self.show, self.order) {
            (Some(false), _) => "Hides",
            (_, Some(Order::First)) => "Puts first:",
            (_, Some(Order::Last)) => "Puts last:",
            _ => "Shows",
        };
        format!("{does} {what}{sure}{runs}{places}")
    }

    fn read(reader: &mut Reader, spot: &Spot, origin: Origin, own: &[String]) -> Option<Self> {
        let mut all = Self {
            rule: None,
            label: None,
            sure: None,
            places: Vec::new(),
            runs: Vec::new(),
            show: None,
            order: None,
            origin,
        };
        let (mut selects, mut does) = (false, false);
        for (field, value) in reader.fields(spot, &["rule", "label", "sure", "in", "runs", "show", "order"]) {
            let is_what = matches!(field, "show" | "order");
            (selects, does) = (selects || !is_what, does || is_what);
            match field {
                "rule" => {
                    let name = reader.text(&value)?;
                    let known = || RULES.iter().map(|rule| rule.name).chain(own.iter().map(String::as_str));
                    if name != OWN_LIMIT && !known().any(|known| known == name) {
                        let hint = closest(name, known());
                        let hint = hint.map_or_else(
                            || "A newer version of the program may know it.".into(),
                            |hint| format!("Did you mean \"{hint}\"?"),
                        );
                        reader.wrong(&value, format!("There is no rule \"{}\". {hint}", shown(name)));
                    }
                    all.rule = Some(name.into());
                }
                "label" => {
                    let labels = Label::ALL.map(|label| (label.name(), label.name()));
                    let labels: Vec<_> = labels.into_iter().chain([(OWN_LABEL, OWN_LABEL)]).collect();
                    all.label = reader.choice(&value, &labels).map(str::to_owned);
                }
                "sure" => {
                    let names = Certainty::ALL.map(|sure| (sure.name(), sure.name()));
                    all.sure = reader.choice(&value, &names);
                }
                "in" => all.places = reader.texts(&value, 100).into_iter().map(|(text, _)| text.to_owned()).collect(),
                "runs" => {
                    for (_, one) in reader.texts(&value, Kind::ALL.len()) {
                        all.runs.push(reader.choice(&one, &Kind::ALL)?);
                    }
                }
                "show" => all.show = reader.flag(&value),
                _ => all.order = reader.choice(&value, &[("first", Order::First), ("last", Order::Last)]),
            }
        }
        if !selects {
            reader.wrong(spot, "Say what this is about, with \"rule\", \"label\", \"sure\", \"in\" or \"runs\".");
        } else if !does {
            reader.wrong(spot, "Say what to do with it, with \"show\" or \"order\".");
        }
        Some(all)
    }
}

/// What is counted about a function, as in [`crate::measure`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Counted {
    Lines,
    Decisions,
    Effort,
    Levels,
    Parameters,
}

impl Counted {
    pub const ALL: [(&'static str, Self); 5] = [
        ("lines", Self::Lines),
        ("decisions", Self::Decisions),
        ("effort", Self::Effort),
        ("levels", Self::Levels),
        ("parameters", Self::Parameters),
    ];
    pub fn name(self) -> &'static str {
        Self::ALL.iter().find(|(_, one)| *one == self).map_or("", |(name, _)| name)
    }
    pub fn of(self, one: &crate::measure::Measure) -> u32 {
        match self {
            Self::Lines => one.lines,
            Self::Decisions => one.decisions,
            Self::Effort => one.effort,
            Self::Levels => one.depth,
            Self::Parameters => one.params,
        }
    }
}

/// The part that belongs to a person, for the words about what an import would change.
#[derive(Clone, Debug, Default)]
struct Personal {
    values: Vec<(&'static str, String)>,
    off: Vec<String>,
    views: Vec<String>,
    ignored: Vec<String>,
}

/// All that is set for a game, with what its profile says.
#[derive(Clone, Debug, Default)]
pub struct Settings {
    pub profile: Option<&'static str>,
    /// Those of the profile are at the start, so the person's own ones win.
    pub choices: Vec<Choice>,
    /// Limits for functions.
    pub functions: Vec<(Counted, u32, Origin)>,
    /// Limits for playtests, by the names in [`METRICS`].
    pub playtest: Vec<(&'static str, f64, Origin)>,
    /// Whether to show what could be tidied up. Without it the plugin's own switch decides.
    pub hints: Option<(bool, Origin)>,
    pub own: Vec<Rule>,
    pub libraries: Vec<Library>,
    personal: Personal,
    /// From a version that had nothing for a game. So it says nothing about the game, and takes nothing away.
    is_old: bool,
}

impl Settings {
    /// Reads a text that somebody exported or wrote.
    ///
    /// # Errors
    /// All that is wrong in it. Then nothing of it counts.
    pub fn read(text: &str) -> Result<Self, Vec<Problem>> {
        Reader::read(text, |reader, spot| {
            let mut settings = Self::default();
            let format = spot.value.get("chatRuleChecker");
            match format.and_then(Json::index) {
                // The versions before 2.3.0 wrote it, and it is read as they did: what doesn't fit is left out.
                Some(1) => {
                    let texts = |name| spot.value.get(name).and_then(Json::list).unwrap_or_default().iter();
                    let texts = |name| texts(name).filter_map(Json::text).map(str::to_owned).collect();
                    (settings.personal.off, settings.personal.ignored) = (texts("off"), texts("ignored"));
                    let views = spot.value.get("views").and_then(Json::list).unwrap_or_default().iter();
                    settings.personal.views =
                        views.filter_map(|view| view.get("name")?.text()).map(str::to_owned).collect();
                    for (name, choices) in VALUES {
                        let words = match spot.value.get("values").and_then(|values| values.get(name)) {
                            Some(Json::Bool(is_on)) if choices.is_empty() => if *is_on { "on" } else { "off" }.into(),
                            Some(Json::Text(text)) if choices.contains(&text.as_str()) => format!("\"{text}\""),
                            _ => continue,
                        };
                        settings.personal.values.push((name, words));
                    }
                    settings.is_old = true;
                    return Some(settings);
                }
                Some(FORMAT) => {}
                Some(newer) if newer > FORMAT => {
                    reader.wrong(&spot, "These settings are from a newer version. Update Chat Rule Checker first.");
                    return None;
                }
                _ => {
                    let start = format!("These aren't settings of Chat Rule Checker: \"chatRuleChecker\": {FORMAT}");
                    reader.wrong(&spot, format!("{start} is missing at the start."));
                    return None;
                }
            }
            let fields = ["chatRuleChecker", "values", "off", "views", "ignored", "game"];
            for (field, value) in reader.fields(&spot, &fields) {
                match field {
                    "chatRuleChecker" => {}
                    "game" => settings.read_game(reader, &value, Origin::Own),
                    _ => settings.personal.read(reader, field, &value),
                }
            }
            Some(settings)
        })
    }

    /// One of the profiles that come with the program.
    fn with_profile(&mut self, name: &'static str) {
        let (_, text) = PROFILES.iter().find(|(one, _)| *one == name).expect("only names from the list");
        let read = Reader::read(text, |reader, spot| {
            let mut settings = Self::default();
            settings.read_game(reader, &spot, Origin::Profile);
            Some(settings)
        });
        let of_profile = read.unwrap_or_else(|problems| panic!("the profile {name}: {problems:?}"));
        *self = Self { profile: Some(name), personal: std::mem::take(&mut self.personal), ..of_profile };
    }

    fn read_game(&mut self, reader: &mut Reader, spot: &Spot, origin: Origin) {
        // A profile can't have a profile.
        let allowed = ["rules", "limits", "hints", "own", "libraries", "profile"];
        let allowed = if origin == Origin::Own { &allowed[..] } else { &allowed[..5] };
        let fields = reader.fields(spot, allowed);
        let of = |name: &str| fields.iter().find(|(field, _)| *field == name).map(|(_, value)| value);
        if let Some(value) = of("profile") {
            let names = PROFILES.map(|(name, _)| (name, name));
            if let Some(name) = reader.choice(value, &names) {
                self.with_profile(name);
            }
        }
        for one in of("own").map(|value| reader.list(value, rules::MOST_RULES)).unwrap_or_default() {
            let Some(rule) = Rule::read(reader, &one) else { continue };
            if self.own.iter().any(|known| known.name == rule.name) {
                let name = &rule.name[PREFIX.len()..];
                reader.wrong(&one, format!("Two of your rules have the name \"{name}\". Each needs its own."));
            } else if rule.name == OWN_LIMIT {
                reader.wrong(&one, "The name \"limit\" is for your limits. Take another one.");
            }
            self.own.push(rule);
        }
        for one in of("libraries").map(|value| reader.list(value, MOST_LIBRARIES)).unwrap_or_default() {
            let Some(library) = Library::read(reader, &one) else { continue };
            if self.libraries.iter().any(|known| known.module == library.module) {
                reader.wrong(&one, format!("\"{}\" is described twice.", shown(&library.module)));
            }
            self.libraries.push(library);
        }
        let own: Vec<String> = self.own.iter().map(|rule| rule.name.clone()).collect();
        for one in of("rules").map(|value| reader.list(value, MOST_CHOICES)).unwrap_or_default() {
            self.choices.extend(Choice::read(reader, &one, origin, &own));
        }
        if let Some(value) = of("hints") {
            self.hints = reader.flag(value).map(|is_on| (is_on, origin));
        }
        for (kind, limits) in
            of("limits").map(|value| reader.fields(value, &["functions", "playtest"])).unwrap_or_default()
        {
            if kind == "functions" {
                let names = Counted::ALL.map(|(name, _)| name);
                for (name, value) in reader.fields(&limits, &names) {
                    let counted = Counted::ALL.iter().find(|(one, _)| *one == name).expect("from the same list").1;
                    let Some(limit) = reader.count(&value) else { continue };
                    self.functions.retain(|(known, ..)| *known != counted);
                    self.functions.push((counted, limit, origin));
                }
            } else {
                let names: Vec<_> = METRICS.iter().map(|metric| metric.name).collect();
                for (name, value) in reader.fields(&limits, &names) {
                    let Some(limit) = reader.amount(&value) else { continue };
                    self.playtest.retain(|(known, ..)| *known != name);
                    self.playtest.push((name, limit, origin));
                }
            }
        }
    }

    /// The rules that are off in every game.
    pub fn off(&self) -> &[String] {
        &self.personal.off
    }

    /// The codes of the ignored problems.
    pub fn ignored(&self) -> &[String] {
        &self.personal.ignored
    }

    /// Whether anything is set for the game.
    pub fn is_empty(&self) -> bool {
        self.words().is_empty()
    }

    /// Everything that is set, in words, and who set it.
    pub fn words(&self) -> Vec<(String, Origin)> {
        let mut all = Vec::new();
        all.extend(self.profile.map(|name| (format!("Uses the profile \"{name}\""), Origin::Own)));
        all.extend(self.hints.map(|(is_on, origin)| {
            (
                if is_on { "Shows what could be tidied up" } else { "Doesn't show what could be tidied up" }.into(),
                origin,
            )
        }));
        all.extend(self.choices.iter().map(|choice| (choice.words(), choice.origin)));
        let functions = self.functions.iter().map(|(counted, limit, origin)| {
            (format!("Tells you about functions with more than {limit} {}", counted.name()), *origin)
        });
        all.extend(functions);
        let playtest = self.playtest.iter().map(|(name, limit, origin)| {
            let metric = METRICS.iter().find(|metric| metric.name == *name).expect("from the same list");
            (format!("Tells you in a playtest when this is above {limit}: {}", metric.title), *origin)
        });
        all.extend(playtest);
        all.extend(
            self.own.iter().map(|rule| (format!("Your rule \"{}\": {}", rule.title, rule.words()), Origin::Own)),
        );
        all.extend(self.libraries.iter().map(|one| (format!("Describes the library \"{}\"", one.module), Origin::Own)));
        all
    }

    /// What would be different with other settings, for somebody who has to say yes to it. What belongs to a person is
    /// only added, and never taken away.
    pub fn changes(&self, new: &Self) -> Vec<String> {
        let (before, after) = (self.words(), new.words());
        let after = if new.is_old { before.clone() } else { after };
        let missing = |all: &[(String, Origin)], one: &str| !all.iter().any(|(words, _)| words == one);
        let mut all = Vec::new();
        all.extend(after.iter().filter(|(words, _)| missing(&before, words)).map(|(words, _)| format!("New: {words}")));
        all.extend(
            before.iter().filter(|(words, _)| missing(&after, words)).map(|(words, _)| format!("Gone: {words}")),
        );
        let is_other = |(one, other): &(&Library, &Library)| one.module == other.module && !one.is_same(other);
        let pairs = self.libraries.iter().flat_map(|one| new.libraries.iter().map(move |other| (one, other)));
        all.extend(pairs.filter(is_other).map(|(one, _)| format!("Another description of \"{}\"", one.module)));
        for (name, value) in &new.personal.values {
            if self.personal.values.iter().any(|(known, now)| known == name && now != value) {
                all.push(format!("Your setting \"{name}\" becomes {value}"));
            }
        }
        let more =
            |old: &[String], new: &[String]| new.iter().filter(|one| !old.contains(one)).cloned().collect::<Vec<_>>();
        for rule in more(&self.personal.off, &new.personal.off) {
            all.push(format!("Turns off \"{}\" in all your games", shown(&rule)));
        }
        for view in more(&self.personal.views, &new.personal.views) {
            all.push(format!("Adds the saved search \"{}\"", shown(&view)));
        }
        let ignored = more(&self.personal.ignored, &new.personal.ignored).len();
        if ignored > 0 {
            all.push(format!("Ignores {ignored} more problem{} in this game", if ignored == 1 { "" } else { "s" }));
        }
        all
    }

    /// The places of which own rules have to know everything, not only the scripts. "*" is the whole game.
    pub fn places(&self) -> Vec<String> {
        let mut all: Vec<String> = self.own.iter().flat_map(Rule::places).collect();
        all.sort();
        all.dedup();
        if all.iter().any(|place| place == "*") {
            all = vec!["*".into()];
        }
        all
    }
}

impl Personal {
    fn read(&mut self, reader: &mut Reader, field: &str, spot: &Spot) {
        match field {
            "values" => {
                for (name, value) in reader.fields(spot, &VALUES.map(|(name, _)| name)) {
                    let choices = VALUES.iter().find(|(one, _)| *one == name).map_or(&[][..], |(_, all)| all);
                    let words = if choices.is_empty() {
                        reader.flag(&value).map(|is_on| if is_on { "on" } else { "off" }.to_owned())
                    } else {
                        let choices: Vec<_> = choices.iter().map(|one| (*one, *one)).collect();
                        reader.choice(&value, &choices).map(|one| format!("\"{one}\""))
                    };
                    self.values.extend(words.map(|words| (name, words)));
                }
            }
            "views" => {
                for view in reader.list(spot, 100) {
                    let name = reader.fields(&view, &["name", "text", "labels", "new", "fixable"]);
                    let name = name.into_iter().find(|(field, _)| *field == "name");
                    match name.and_then(|(_, value)| value.value.text()) {
                        Some(name) => self.views.push(name.into()),
                        None => reader.wrong(&view, "This saved search has no \"name\"."),
                    }
                }
            }
            _ => {
                let is_off = field == "off";
                for one in reader.list(spot, 100_000) {
                    let text = one.value.text().unwrap_or_default();
                    let is_good = if is_off {
                        !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                    } else {
                        text.len() == 16 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
                    };
                    if !is_good {
                        let what = if is_off { "the name of a rule" } else { "the code of an ignored problem" };
                        reader.wrong(&one, format!("Here should be {what}."));
                    }
                    if is_off { &mut self.off } else { &mut self.ignored }.push(text.into());
                }
            }
        }
    }
}
