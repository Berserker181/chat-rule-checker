//! Large numbers of made-up settings, rules and damaged files. What they should do is worked out here a second time, in the
//! simplest way, without anything from the program.
//!
//! `ROUNDS` is how many settings to try, `SEED` the number of the first ones. Half as many rules and a quarter as many
//! damaged files are tried with them.

use super::game::{list, own, text, texts, Game};
use sharp_luau::json::Json;
use sharp_luau::own::apply::answer;
use sharp_luau::own::settings::Settings;

struct Random(u64);
impl Random {
    fn new(seed: usize) -> Self {
        Self((seed as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as usize % limit.max(1)
    }
    fn pick<'a, T: ?Sized>(&mut self, all: &[&'a T]) -> &'a T {
        all[self.below(all.len())]
    }
    fn some<'a>(&mut self, all: &[&'a str], most: usize) -> Vec<&'a str> {
        (0..1 + self.below(most)).map(|_| self.pick(all)).collect()
    }
}

fn number(name: &str, usual: usize) -> usize {
    std::env::var(name).ok().map_or(usual, |value| value.parse().expect("a number"))
}
fn rounds() -> std::ops::Range<usize> {
    let first = number("SEED", 1);
    first..first + number("ROUNDS", 1000)
}

/// Goes through all seeds with all cores, and gives what each one counted.
fn each(seeds: std::ops::Range<usize>, work: impl Fn(&mut Random, usize) -> usize + Sync) -> usize {
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        let part = |core| {
            let (seeds, work) = (seeds.clone(), &work);
            scope.spawn(move || seeds.skip(core).step_by(cores).map(|seed| work(&mut Random::new(seed), seed)).sum())
        };
        let all: Vec<_> = (0..cores).map(part).collect();
        all.into_iter().map(|one: std::thread::ScopedJoinHandle<usize>| one.join().expect("it holds")).sum()
    })
}

/// A list of names as it can stand in the text: a single one also without the list.
fn names(all: &[&str]) -> String {
    match all {
        [one] => format!("{one:?}"),
        _ => format!("{all:?}"),
    }
}

/// Whether a name or a place is like a pattern, by trying each way to read the stars.
fn is_like(pattern: &[u8], text: &[u8]) -> bool {
    match pattern.split_first() {
        None => text.is_empty(),
        Some((b'*', rest)) => {
            let until = text.iter().position(|byte| *byte == b'.').unwrap_or(text.len());
            (0..=until).any(|at| is_like(rest, &text[at..]))
        }
        Some((letter, rest)) => text.first() == Some(letter) && is_like(rest, &text[1..]),
    }
}
/// At this place or somewhere in it.
fn is_at(pattern: &str, path: &str) -> bool {
    let ends = path.match_indices('.').map(|(at, _)| at).chain([path.len()]);
    ends.map(|end| &path[..end]).any(|part| is_like(pattern.as_bytes(), part.as_bytes()))
}

// Settings ------------------------------------------------------------------------------------------------------------

const PAY: &str = "script.Buy.OnServerEvent:Connect(function(player, amount)\n\tplayer.leaderstats.Cash.Value += amount\nend)\nlocal n = nil\nprint(n + 1)";

#[test]
fn many_settings_do_what_they_say() {
    let things = [
        ("ServerScriptService.Main", "Script", Some(PAY), ""),
        ("ServerScriptService.Shop.Pay", "Script", Some(PAY), ""),
        ("ServerScriptService.Shop.Half", "Script", Some("if a then"), ""),
        ("ReplicatedStorage.Shop.Tool", "ModuleScript", Some("local n = nil\nprint(n + 1)\nreturn {}"), ""),
        (
            "StarterPlayer.View",
            "LocalScript",
            Some("while true do\n\tprint(1)\nend\nlocal x = 1\nloadstring(script.Code.Value)()"),
            "",
        ),
    ];
    let kind = |place: &str| match things.iter().find(|(one, ..)| *one == place).expect("it is there").1 {
        "Script" => "server",
        "LocalScript" => "client",
        _ => "module",
    };
    let games: Vec<_> =
        (0..std::thread::available_parallelism().map_or(1, usize::from)).map(|_| Game::new(&things)).collect();
    let usual = list(&games[0].check(None), "findings").to_vec();
    assert!(usual.len() >= 8, "{}", usual.len());
    const RULES: [&str; 5] = ["client-amount", "failing-line", "broken-script", "freezing-loop", "hidden-code"];
    const LABELS: [&str; 5] = ["Hackable", "Bug", "Hidden code", "Check this", "Tidy up"];
    const PLACES: [&str; 8] = [
        "ServerScriptService",
        "ServerScriptService.Shop",
        "*.Shop",
        "Server*.*.P*",
        "StarterPlayer.View",
        "Shop",
        "*",
        "*Service.Main",
    ];
    let changed = each(rounds(), |random, seed| {
        let mut entries = Vec::new();
        let mut choices = Vec::new();
        for _ in 0..random.below(5) {
            let parts = 1 + random.below(31);
            let rule = (parts & 1 > 0).then(|| random.pick(&RULES));
            let label = (parts & 2 > 0).then(|| random.pick(&LABELS));
            let sure = (parts & 4 > 0).then(|| random.pick(&["sure", "likely", "look"]));
            let places = if parts & 8 > 0 { random.some(&PLACES, 3) } else { Vec::new() };
            let runs = if parts & 16 > 0 { random.some(&["server", "client", "module"], 2) } else { Vec::new() };
            let does = random.below(5);
            let show = [Some(false), Some(true), None, Some(true), Some(false)][does];
            let order = [None, None, Some("first"), Some("last"), Some("first")][does];
            let mut fields: Vec<String> = Vec::new();
            fields.extend(rule.map(|one| format!("\"rule\": {one:?}")));
            fields.extend(label.map(|one| format!("\"label\": {one:?}")));
            fields.extend(sure.map(|one| format!("\"sure\": {one:?}")));
            fields.extend((!places.is_empty()).then(|| format!("\"in\": {}", names(&places))));
            fields.extend((!runs.is_empty()).then(|| format!("\"runs\": {}", names(&runs))));
            fields.extend(show.map(|one| format!("\"show\": {one}")));
            fields.extend(order.map(|one| format!("\"order\": {one:?}")));
            entries.push(format!("{{{}}}", fields.join(", ")));
            choices.push((rule, label, sure, places, runs, show, order));
        }
        let game = format!("{{\"rules\": [{}]}}", entries.join(",\n"));
        let mut wanted = Vec::new();
        for finding in &usual {
            let (mut is_shown, mut order) = (true, "");
            for (rule, label, sure, places, runs, show, new) in &choices {
                let is_about = rule.is_none_or(|one| one == text(finding, "rule"))
                    && label.is_none_or(|one| one == text(finding, "label"))
                    && sure.is_none_or(|one| one == text(finding, "sure"))
                    && (places.is_empty() || places.iter().any(|place| is_at(place, text(finding, "where"))))
                    && (runs.is_empty() || runs.contains(&kind(text(finding, "where"))));
                if is_about {
                    is_shown = show.unwrap_or(is_shown);
                    order = new.unwrap_or(order);
                }
            }
            if is_shown {
                let Json::Map(mut entries) = finding.clone() else { panic!("a map") };
                if !order.is_empty() {
                    entries.push(("order".into(), order.into()));
                }
                wanted.push(Json::Map(entries));
            }
        }
        // Each core has its own game, and settings one after the other.
        let found = games[seed % games.len()].with(&game);
        assert_eq!(list(&found, "findings"), wanted, "seed {seed}: {game}");
        // The text with lines means the same, and nothing would change with it.
        let whole = format!("{{\"chatRuleChecker\": 2, \"game\": {game}}}");
        let told = answer(&whole, None);
        let again = answer(text(&told, "text"), Some(&whole));
        assert_eq!(list(&again, "changes").len(), 0, "seed {seed}: {game}");
        assert_eq!(list(&told, "words").len(), choices.len(), "seed {seed}: {game}");
        assert_eq!(again.get("words"), told.get("words"), "seed {seed}: {game}");
        usize::from(wanted != usual)
    });
    println!("{} made-up settings did what they say, and {changed} of them changed the list", rounds().len());
    assert!(changed * 3 > rounds().len(), "only {changed} changed anything");
}

// Rules ---------------------------------------------------------------------------------------------------------------

/// A thing of a made-up game. `gives` has the name of each field, what it is, and how many parameters it has.
struct Made {
    path: String,
    class: &'static str,
    parent: Option<usize>,
    tags: Vec<&'static str>,
    price: Option<usize>,
    gives: Vec<(&'static str, &'static str, usize)>,
    /// Which other things it requires.
    needs: Vec<usize>,
}
impl Made {
    fn name(&self) -> &str {
        self.path.rsplit('.').next().unwrap_or_default()
    }
}

const NAMES: [&str; 7] = ["Shop", "shopItem", "BuyButton", "Door_2", "MAX", "Sign", "Pet"];
const CLASSES: [&str; 7] = ["Folder", "Part", "TextButton", "Script", "LocalScript", "ModuleScript", "ModuleScript"];
const GIVEN: [&str; 4] = ["Start", "OnBuy", "OnSell", "Speed"];

fn made_game(random: &mut Random) -> Vec<Made> {
    let service = |path: &str, class| Made {
        path: path.into(),
        class,
        parent: None,
        tags: Vec::new(),
        price: None,
        gives: Vec::new(),
        needs: Vec::new(),
    };
    let mut all = vec![service("Workspace", "Workspace"), service("ServerScriptService", "ServerScriptService")];
    while all.len() < 26 {
        let parent = random.below(all.len());
        // A name for each place, so that a path stands for one thing.
        let path = format!("{}.{}", all[parent].path, random.pick(&NAMES));
        if all.iter().any(|one| one.path == path) {
            continue;
        }
        let class = random.pick(&CLASSES);
        let mut gives = Vec::new();
        for name in GIVEN {
            if class == "ModuleScript" && random.below(2) == 0 {
                gives.push((name, random.pick(&["function", "function", "number", "text", "table"]), random.below(3)));
            }
        }
        let modules: Vec<usize> = (0..all.len()).filter(|at| all[*at].class == "ModuleScript").collect();
        let is_script = matches!(class, "Script" | "LocalScript" | "ModuleScript");
        let needs = if is_script && !modules.is_empty() {
            (0..random.below(3)).map(|_| modules[random.below(modules.len())]).collect()
        } else {
            Vec::new()
        };
        let tags = if random.below(3) == 0 { random.some(&["Shop", "Old"], 2) } else { Vec::new() };
        let price = (random.below(3) == 0).then(|| random.below(3));
        all.push(Made { path, class, parent: Some(parent), tags, price, gives, needs });
    }
    all
}

fn source(one: &Made, all: &[Made]) -> String {
    let mut lines: Vec<_> = one
        .needs
        .iter()
        .enumerate()
        .map(|(at, other)| format!("local m{at} = require(game.{})", all[*other].path))
        .collect();
    if one.class == "ModuleScript" {
        lines.push("local M = {}".into());
        for (name, is, params) in &one.gives {
            let params = &["", "a", "a, b"][*params];
            lines.push(match *is {
                "function" => format!("function M.{name}({params})\nend"),
                "number" => format!("M.{name} = 5"),
                "text" => format!("M.{name} = \"x\""),
                _ => format!("M.{name} = {{}}"),
            });
        }
        lines.push("return M".into());
    }
    lines.join("\n")
}

/// The answer to a condition for each thing.
type Answers = Vec<bool>;

/// A condition as text, and what it says about each thing. `is_near` is for one about another thing.
fn condition(random: &mut Random, all: &[Made], depth: usize, is_near: bool) -> (String, Answers) {
    let each = |is_it: &dyn Fn(&Made) -> bool| all.iter().map(is_it).collect::<Answers>();
    let kind = |one: &Made| match one.class {
        "Script" => "server",
        "LocalScript" => "client",
        "ModuleScript" => "module",
        _ => "",
    };
    let first = if depth >= 3 { 3 } else { 0 };
    let last = if is_near || depth >= 3 { 14 } else { 18 };
    match first + random.below(last - first) {
        which @ 0..=1 => {
            let parts: Vec<_> = (0..1 + random.below(3)).map(|_| condition(random, all, depth + 1, is_near)).collect();
            let texts: Vec<_> = parts.iter().map(|(text, _)| text.as_str()).collect();
            let answers = (0..all.len()).map(|at| {
                let mut each = parts.iter().map(|(_, answers)| answers[at]);
                if which == 0 {
                    each.all(|one| one)
                } else {
                    each.any(|one| one)
                }
            });
            let word = ["all", "any"][which];
            (format!("{{\"{word}\": [{}]}}", texts.join(", ")), answers.collect())
        }
        2 => {
            let (text, answers) = condition(random, all, depth + 1, is_near);
            (format!("{{\"not\": {text}}}"), answers.into_iter().map(|one| !one).collect())
        }
        3 | 4 => {
            let places = random.some(&["Workspace", "Workspace.*", "*.Shop", "ServerScriptService.*.S*", "*.*.*"], 2);
            let parent = |one: &Made| one.parent.map(|at| all[at].path.clone());
            let answers = each(&|one| parent(one).is_some_and(|path| places.iter().any(|place| is_at(place, &path))));
            (format!("{{\"in\": {}}}", names(&places)), answers)
        }
        5 => {
            let places = random.some(&["Workspace.Shop", "*.Shop", "*.*.*Item", "Workspace.*"], 2);
            let answers = each(&|one| places.iter().any(|place| is_like(place.as_bytes(), one.path.as_bytes())));
            (format!("{{\"path\": {}}}", names(&places)), answers)
        }
        6 | 7 => {
            let classes = random.some(&CLASSES, 2);
            (format!("{{\"class\": {}}}", names(&classes)), each(&|one| classes.contains(&one.class)))
        }
        8 => {
            let groups: [(&str, &[&str]); 4] = [
                ("LuaSourceContainer", &["Script", "LocalScript", "ModuleScript"]),
                ("GuiButton", &["TextButton"]),
                ("BasePart", &["Part"]),
                ("Script", &["Script", "LocalScript"]),
            ];
            let (class, those) = groups[random.below(4)];
            (format!("{{\"isA\": \"{class}\"}}"), each(&|one| those.contains(&one.class)))
        }
        9 => {
            let some = random.some(&["Shop", "*o*", "Buy*", "*2", "*"], 2);
            let answers = each(&|one| some.iter().any(|name| is_like(name.as_bytes(), one.name().as_bytes())));
            (format!("{{\"name\": {}}}", names(&some)), answers)
        }
        10 => {
            let styles: [(&str, &[&str]); 4] = [
                ("PascalCase", &["Shop", "BuyButton", "Sign", "Pet", "MAX", "Workspace", "ServerScriptService"]),
                ("camelCase", &["shopItem"]),
                ("snake_case", &[]),
                ("UPPER_CASE", &["MAX"]),
            ];
            let (style, those) = styles[random.below(4)];
            (format!("{{\"style\": \"{style}\"}}"), each(&|one| those.contains(&one.name())))
        }
        11 => match random.below(4) {
            3 => ("{\"attribute\": \"Price\"}".into(), each(&|one| one.price.is_some())),
            price => (
                format!("{{\"attribute\": {{\"name\": \"Price\", \"is\": {price}}}}}"),
                each(&|one| one.price == Some(price)),
            ),
        },
        12 => {
            let tag = random.pick(&["Shop", "Old", "None"]);
            (format!("{{\"tag\": \"{tag}\"}}"), each(&|one| one.tags.contains(&tag)))
        }
        13 => {
            let runs = random.some(&["server", "client", "module"], 2);
            (format!("{{\"runs\": {}}}", names(&runs)), each(&|one| runs.contains(&kind(one))))
        }
        14 | 15 => {
            let which = random.below(4);
            let (text, near) = condition(random, all, depth + 1, true);
            let has = |those: Vec<usize>| those.into_iter().any(|at| near[at]);
            let in_it = |at: usize| (0..all.len()).filter(|one| all[*one].parent == Some(at)).collect();
            let answers = (0..all.len()).map(|at| match which {
                0 => has(all[at].parent.into_iter().collect()),
                1 => has(in_it(at)),
                2 => has(all[at].needs.clone()),
                _ => has((0..all.len()).filter(|one| all[*one].needs.contains(&at)).collect()),
            });
            let word = ["parent", "child", "requires", "requiredBy"][which];
            (format!("{{\"{word}\": {text}}}"), answers.collect())
        }
        which => {
            let is = (random.below(2) == 0).then(|| random.pick(&["function", "number", "text", "table"]));
            let most = (is.is_none() || random.below(3) == 0).then(|| random.below(3));
            let fits = |(_, given, params): &(&str, &str, usize)| {
                is.is_none_or(|is| is == *given) && most.is_none_or(|most| *given == "function" && *params <= most)
            };
            let name = if which == 16 { random.pick(&GIVEN) } else { random.pick(&["On*", "*", "*S*"]) };
            let fields = [
                Some(format!("\"name\": {name:?}")),
                is.map(|is| format!("\"is\": {is:?}")),
                most.map(|most| format!("\"params\": {{\"most\": {most}}}")),
            ];
            let text = fields.into_iter().flatten().collect::<Vec<_>>().join(", ");
            let answers = each(&|one| {
                let mut those = one.gives.iter().filter(|(given, ..)| is_like(name.as_bytes(), given.as_bytes()));
                one.class == "ModuleScript" && if which == 16 { those.any(fits) } else { those.all(fits) }
            });
            (format!("{{\"{}\": {{{text}}}}}", if which == 16 { "exports" } else { "everyExport" }), answers)
        }
    }
}

#[test]
fn many_rules_find_what_they_should() {
    const TOGETHER: usize = 10;
    let first = rounds().start;
    let games = first..first + rounds().len().div_ceil(2 * TOGETHER);
    let count = games.len() * TOGETHER;
    let found = each(games, |random, seed| {
        let all = made_game(random);
        let sources: Vec<_> = all.iter().map(|one| source(one, &all)).collect();
        let more = all.iter().map(|one| {
            let price = one.price.map_or(String::new(), |price| format!("\"Price\": {price}"));
            format!("{{\"tags\": {:?}, \"attributes\": {{{price}}}}}", one.tags)
        });
        let more: Vec<_> = more.collect();
        let things = all.iter().enumerate().map(|(at, one)| {
            let is_script = matches!(one.class, "Script" | "LocalScript" | "ModuleScript");
            (one.path.as_str(), one.class, is_script.then_some(sources[at].as_str()), more[at].as_str())
        });
        let mut game = Game::new(&things.collect::<Vec<_>>());
        game.complete = vec!["*".into()];
        let (mut rules, mut wanted) = (Vec::new(), Vec::new());
        for number in 0..TOGETHER {
            let (about, is_about) = condition(random, &all, 0, false);
            let (must, is_good) = condition(random, &all, 0, false);
            rules.push(format!("{{\"name\": \"r{number}\", \"where\": {about}, \"must\": {must}}}"));
            let wrong = (0..all.len()).filter(|at| is_about[*at] && !is_good[*at]);
            wanted.extend(wrong.map(|at| format!("own-r{number} {}", all[at].path)));
        }
        let text_of = format!("{{\"own\": [{}]}}", rules.join(",\n"));
        let answer = game.with(&text_of);
        assert_eq!(texts(&answer, "own", "notes"), [""; 0], "game {seed}: {text_of}");
        let mine = list(&answer, "findings").iter().filter(|one| text(one, "label") == "Your rule");
        let mut found: Vec<_> = mine.map(|one| format!("{} {}", text(one, "rule"), text(one, "where"))).collect();
        let count = found.len();
        assert_eq!(count, own(&answer).len());
        found.sort();
        wanted.sort();
        let only = |some: &[String], other: &[String]| -> Vec<String> {
            some.iter().filter(|one| !other.contains(one)).cloned().collect()
        };
        assert!(
            found == wanted,
            "game {seed}: too much {:?}, missing {:?}\n{text_of}",
            only(&found, &wanted),
            only(&wanted, &found)
        );
        count
    });
    println!("{count} made-up rules found what they should: {found} things");
    assert!(found > count, "only {found}");
}

// Damaged files --------------------------------------------------------------------------------------------------------

/// Makes one mistake in a good text with one field in each line. Gives the text, the line, and a word of the message.
fn damage(random: &mut Random, good: &str) -> Option<(String, usize, String)> {
    let lines: Vec<&str> = good.lines().collect();
    let at = random.below(lines.len());
    let line = lines[at];
    let start = line.len() - line.trim_start().len();
    let name = line[start..].strip_prefix('"').and_then(|rest| rest.split_once("\": "));
    let which = random.below(5);
    if which != 2 && which != 4 && name.is_some_and(|(name, _)| name == "chatRuleChecker") {
        // Without it these aren't settings at all.
        let mut lines = lines.clone();
        lines[at] = "\t\"version\": 2,";
        return Some((lines.join("\n"), 1, "is missing at the start".into()));
    }
    let (new, word) = match (which, name) {
        // A name that nobody knows.
        (0 | 1, Some((name, rest))) => (format!("\"{name}x\": {rest}"), format!("{name}x")),
        // The same thing twice.
        (2, Some((name, rest))) if !rest.ends_with(['{', '[']) => {
            let comma = if rest.ends_with(',') { "" } else { "," };
            let last = rest.trim_end_matches(',');
            let end = if comma.is_empty() { "," } else { "" };
            (format!("\"{name}\": {last}, \"{name}\": {last}{end}"), "twice".into())
        }
        // Another kind of value.
        (3, Some((name, rest))) if !rest.ends_with(['{', '[']) => {
            let end = if rest.ends_with(',') { "," } else { "" };
            (format!("\"{name}\": null{end}"), "Here should be".into())
        }
        // The end is missing.
        (4, _) if at > 0 => {
            let cut = lines[..at].join("\n");
            return Some((cut, 0, "isn't written as settings are".into()));
        }
        _ => return None,
    };
    let mut lines: Vec<String> = lines.into_iter().map(str::to_owned).collect();
    lines[at] = format!("{}{new}", "\t".repeat(start));
    Some((lines.join("\n"), at + 1, word))
}

#[test]
fn damaged_files_are_refused_with_the_place_of_the_mistake() {
    let whole = Json::parse(include_str!("format-2.json")).expect("good").pretty();
    // One field in each line, as deep as it goes.
    let good = whole.lines().map(str::to_owned).collect::<Vec<_>>().join("\n");
    assert!(Settings::read(&good).is_ok());
    let first = rounds().start;
    let count = rounds().len().div_ceil(4);
    let named = each(first..first + count, |random, seed| {
        let Some((bad, line, word)) = damage(random, &good) else {
            // Any letters anywhere: whatever comes of it, it ends, and the line is one of the text.
            let old = include_str!("format-1.json");
            let mut bytes = if random.below(3) == 0 { old.to_owned() } else { good.clone() }.into_bytes();
            for _ in 0..1 + random.below(4) {
                let at = random.below(bytes.len());
                match random.below(3) {
                    0 => bytes[at] = b"\"{}[],:x1\n*\\"[random.below(12)],
                    1 => _ = bytes.remove(at),
                    _ => bytes.insert(at, b"\"{}[],:x1\n*\\"[random.below(12)]),
                }
            }
            let text = String::from_utf8(bytes).expect("only plain letters");
            if let Err(problems) = Settings::read(&text) {
                assert!(!problems.is_empty() && problems.len() <= 30, "seed {seed}");
                assert!(
                    problems.iter().all(|one| one.line >= 1 && one.line <= text.split('\n').count()),
                    "seed {seed}"
                );
            }
            return 0;
        };
        let problems = Settings::read(&bad).expect_err(&bad);
        let is_named =
            |one: &sharp_luau::own::read::Problem| (line == 0 || one.line == line) && one.says.contains(&word);
        assert!(problems.iter().any(is_named), "seed {seed}: line {line}, {word}: {problems:?}\n{bad}");
        1
    });
    println!("{count} damaged files: {named} with a known mistake, and each was named with its line");
    assert!(named * 3 > count, "only {named}");
}
