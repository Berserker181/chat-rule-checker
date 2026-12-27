//! The text with the settings: what is refused, what is said about it, and what it does with the list.

use super::game::{list, text, texts, Game};
use sharp_luau::json::{map, Json};
use sharp_luau::own::settings::Settings;
use sharp_luau::own::{apply::answer, read::Problem};

fn wrong(game: &str) -> Vec<Problem> {
    let text = format!("{{\n\t\"chatRuleChecker\": 2,\n\t\"game\": {game}\n}}");
    Settings::read(&text).expect_err(&text)
}

/// The line and the words of the only mistake.
fn mistake(game: &str) -> (usize, String) {
    let all = wrong(game);
    assert_eq!(all.len(), 1, "{game}: {all:?}");
    (all[0].line, all[0].says.clone())
}

#[test]
fn each_mistake_is_told_with_its_line() {
    for (game, line, words) in [
        ("{\"rulez\": []}", 3, "Did you mean \"rules\"?"),
        ("{\"rules\": [\n{\"rule\": \"unfiltered-text\"}]}", 4, "Say what to do with it"),
        ("{\"rules\": [\n\n{\"show\": false}]}", 5, "Say what this is about"),
        ("{\"rules\": [{\"rule\": \"unfilterd-text\", \"show\": false}]}", 3, "Did you mean \"unfiltered-text\"?"),
        ("{\"rules\": [{\"rule\": \"own-gone\", \"show\": false}]}", 3, "There is no rule \"own-gone\""),
        ("{\"rules\": [{\"label\": \"Bugs\", \"show\": false}]}", 3, "\"Hackable\""),
        ("{\"rules\": [{\"label\": \"Bug\", \"show\": 1}]}", 3, "true or false"),
        ("{\"rules\": [{\"label\": \"Bug\", \"show\": true,\n\"show\": false}]}", 4, "is there twice"),
        ("{\"limits\": {\"functions\": {\"lines\": -1}}}", 3, "whole number"),
        ("{\"limits\": {\"playtest\": {\"memory\": 0}}}", 3, "above 0"),
        ("{\"profile\": \"gone\"}", 3, "\"beginner\", \"team\" or \"strict\""),
        ("{\"own\": [{\"name\": \"a\", \"must\": {\"class\": \"Part\"}}]}", 3, "no \"where\""),
        ("{\"own\": [{\"name\": \"a\", \"where\": {}, \"must\": {\"class\": \"Part\"}}]}", 3, "Here should be a condition"),
        ("{\"own\": [{\"name\": \"a b\", \"where\": {\"class\": \"Part\"}, \"must\": {\"class\": \"Part\"}}]}", 3, "only letters"),
        ("{\"own\": [{\"name\": \"a\", \"where\": {\"class\": \"Prat\"}, \"must\": {\"name\": \"x\"}}]}", 3, "Did you mean \"Part\"?"),
        ("{\"own\": [{\"name\": \"a\", \"where\": {\"parent\": {\"child\": {\"name\": \"x\"}}}, \"must\": {\"name\": \"x\"}}]}", 3, "already another one"),
        ("{\"own\": [{\"name\": \"a\", \"where\": {\"exports\": \"On*\"}, \"must\": {\"name\": \"x\"}}]}", 3, "only possible in \"everyExport\""),
        ("{\"own\": [{\"name\": \"a\", \"where\": {\"exports\": {\"name\": \"A\", \"params\": {\"least\": 2, \"most\": 1}}}, \"must\": {\"name\": \"x\"}}]}", 3, "nothing can fit"),
        ("{\"own\": [{\"name\": \"a\", \"run\": \"print(1)\", \"where\": {\"name\": \"x\"}, \"must\": {\"name\": \"x\"}}]}", 3, "Nobody knows \"run\" here"),
    ] {
        let (at, says) = mistake(game);
        assert!(at == line && says.contains(words), "{game}\nline {at}: {says}");
    }
    let rule = "{\"name\": \"a\", \"where\": {\"name\": \"x\"}, \"must\": {\"name\": \"x\"}}";
    assert!(mistake(&format!("{{\"own\": [{rule},\n{rule}]}}")).1.contains("Two of your rules"));
    let deep = format!("{}{{\"name\": \"x\"}}{}", "{\"not\": ".repeat(20), "}".repeat(20));
    assert!(mistake(&format!("{{\"own\": [{{\"name\": \"a\", \"where\": {deep}, \"must\": {{\"name\": \"x\"}}}}]}}"))
        .1
        .contains("inside each other"));
}

#[test]
fn a_text_that_is_none_is_refused() {
    for (text, words) in [
        ("", "This isn't written as settings are"),
        ("{\"chatRuleChecker\": 2,\n}", "Line 2"),
        ("[]", "is missing at the start"),
        ("{}", "is missing at the start"),
        ("{\"chatRuleChecker\": \"2\"}", "is missing at the start"),
        ("{\"chatRuleChecker\": 3}", "from a newer version"),
        ("{\"chatRuleChecker\": 2, \"code\": \"\"}", "Nobody knows \"code\""),
        ("{\"chatRuleChecker\": 2, \"values\": {\"watch\": 1}}", "true or false"),
        ("{\"chatRuleChecker\": 2, \"off\": [\"../x\"]}", "the name of a rule"),
        ("{\"chatRuleChecker\": 2, \"ignored\": [\"zz\"]}", "the code of an ignored problem"),
        ("{\"chatRuleChecker\": 2, \"views\": [{}]}", "no \"name\""),
    ] {
        let problems = Settings::read(text).expect_err(text);
        let all: Vec<_> = problems.iter().map(ToString::to_string).collect();
        assert!(all.join("\n").contains(words), "{text}: {all:?}");
    }
    let long = format!("{{\"chatRuleChecker\": 2, \"off\": [\"{}\"]}}", "a".repeat(1 << 20));
    assert!(Settings::read(&long).expect_err("too long")[0].says.contains("too long"));
}

/// One file of each version stays here. What it means must not change.
#[test]
fn files_of_older_versions_can_be_read() {
    let first = Settings::read(include_str!("format-1.json")).expect("the first version");
    assert!(first.is_empty());
    let second = Settings::read(include_str!("format-2.json")).expect("the second version");
    let words: Vec<_> = second.words().iter().map(|(says, from)| format!("{}: {says}", from.name())).collect();
    let wanted: Vec<_> = include_str!("format-2.txt").lines().collect();
    assert_eq!(words, wanted);
}

const HACK: &str = "script.Buy.OnServerEvent:Connect(function(player, amount)\n\tplayer.leaderstats.Coins.Value += amount\nend)\nlocal n = nil\nprint(n.x)";

fn game() -> Game {
    Game::new(&[
        ("ServerScriptService.Main", "Script", Some(HACK), ""),
        ("ServerScriptService.Main.Buy", "RemoteEvent", None, ""),
        ("ServerScriptService.Copy", "Script", Some(HACK), ""),
        ("ServerScriptService.Copy.Buy", "RemoteEvent", None, ""),
    ])
}

fn shown(answer: &Json) -> Vec<String> {
    list(answer, "findings")
        .iter()
        .map(|one| {
            format!(
                "{} {} {}",
                text(one, "where").rsplit('.').next().unwrap_or_default(),
                text(one, "rule"),
                text(one, "order")
            )
        })
        .collect()
}

#[test]
fn without_settings_nothing_is_different() {
    let game = game();
    let usual = game.check(None);
    assert_eq!(usual.get("own"), None);
    assert_eq!(
        shown(&usual),
        ["Main client-amount ", "Main failing-line ", "Copy client-amount ", "Copy failing-line "]
    );
    // Not even with some that don't change anything.
    let with = game.with("{}");
    assert_eq!(with.get("findings").expect("a list").to_string(), usual.get("findings").expect("a list").to_string());
    // Nor afterwards.
    game.with(r#"{"rules": [{"label": "Bug", "show": false}]}"#);
    assert_eq!(game.check(None).get("findings"), usual.get("findings"));
}

#[test]
fn choices_hide_and_order_and_the_last_one_wins() {
    let game = game();
    let places = r#"{"rules": [{"in": "ServerScriptService.Copy", "show": false}]}"#;
    assert_eq!(shown(&game.with(places)), ["Main client-amount ", "Main failing-line "]);
    let back = r#"{"rules": [{"in": "ServerScriptService.Copy", "show": false}, {"rule": "failing-line", "show": true, "order": "last"}]}"#;
    assert_eq!(shown(&game.with(back)), ["Main client-amount ", "Main failing-line last", "Copy failing-line last"]);
    let runs =
        r#"{"rules": [{"runs": "client", "show": false}, {"runs": ["server"], "label": "Bug", "order": "first"}]}"#;
    assert_eq!(shown(&game.with(runs)).iter().filter(|one| one.ends_with("first")).count(), 2);
    // A finding keeps its own label.
    let finding = &list(&game.with(back), "findings")[1].clone();
    assert_eq!(
        (text(finding, "label"), text(finding, "title")),
        ("Bug", text(&list(&game.check(None), "findings")[1], "title"))
    );
}

fn hidden(answer: &Json) -> Vec<(String, usize)> {
    let all = list(answer.get("own").expect("settings"), "hidden");
    all.iter()
        .map(|one| (text(one, "what").to_owned(), one.get("count").and_then(Json::index).expect("a count")))
        .collect()
}

#[test]
fn what_matters_most_is_never_hidden_without_a_word() {
    let game = game();
    let hide = |rules: &str| hidden(&game.with(&format!("{{\"rules\": [{rules}]}}")));
    assert_eq!(hide(r#"{"label": "Hackable", "show": false}"#), [("Hackable".to_owned(), 2)]);
    assert_eq!(hide(r#"{"in": "ServerScriptService.Copy", "show": false}"#), [("Hackable".to_owned(), 1)]);
    // Also if there is nothing of it now.
    assert_eq!(hide(r#"{"label": "Hidden code", "show": false}"#), [("Hidden code".to_owned(), 0)]);
    assert_eq!(hide(r#"{"rule": "broken-script", "show": false}"#), [("Broken scripts".to_owned(), 0)]);
    assert_eq!(hide(r#"{"label": "Bug", "show": false}"#), [("Broken scripts".to_owned(), 0)]);
    assert_eq!(hide(r#"{"label": "Hackable", "show": false}, {"label": "Hackable", "show": true}"#), []);
    assert_eq!(hide(r#"{"label": "Tidy up", "show": false}"#), []);
}

#[test]
fn a_hidden_problem_still_counts_for_a_fix() {
    let game = game();
    game.with(r#"{"rules": [{"label": "Hackable", "show": false}]}"#);
    let good = game.ask("/fix", vec![("findings", Json::List(vec![1.into()]))]);
    assert_eq!(list(&good, "good").len(), 1, "the numbers of the findings stay the same");
}

#[test]
fn wrong_settings_never_stop_a_check() {
    let game = game();
    let answer = game.check(Some("{\"chatRuleChecker\": 2, \"game\": {\"x\": 1}}"));
    assert_eq!(shown(&answer), shown(&game.check(None)));
    assert_eq!(texts(&answer, "own", "problems").len(), 1);
}

#[test]
fn limits_for_functions() {
    let long = format!(
        "local M = {{}}\nfunction M.long()\n{}end\nfunction M.short()\nend\nreturn M",
        "\tprint(1)\n".repeat(20)
    );
    let game = Game::new(&[("ServerStorage.M", "ModuleScript", Some(&long), "")]);
    let answer = game.with(r#"{"limits": {"functions": {"lines": 21, "levels": 3}}}"#);
    let found = list(&answer, "findings");
    assert_eq!(found.len(), 1, "{answer}");
    assert_eq!((text(&found[0], "rule"), found[0].get("line").and_then(Json::index)), ("own-limit", Some(2)));
    assert_eq!(text(&found[0], "note"), "M.long: 22 lines, and your limit is 21.");
    assert_eq!(list(&game.with(r#"{"limits": {"functions": {"lines": 22}}}"#), "findings").len(), 0);
}

#[test]
fn profiles() {
    let text = |game: &str| format!("{{\"chatRuleChecker\": 2, \"game\": {game}}}");
    let read = |game: &str| Settings::read(&text(game)).expect("good settings");
    for name in ["beginner", "team", "strict"] {
        let words = read(&format!("{{\"profile\": \"{name}\"}}")).words();
        assert_eq!(words[0].0, format!("Uses the profile \"{name}\""));
        assert!(words.len() > 1 && words[1..].iter().all(|(_, from)| from.name() == "profile"), "{words:?}");
    }
    // What somebody set stays with another profile, wins over it, and says whose it is.
    let own = "\"limits\": {\"functions\": {\"lines\": 7}}, \"rules\": [{\"label\": \"Bug\", \"order\": \"last\"}]";
    for name in ["team", "strict"] {
        let settings = read(&format!("{{\"profile\": \"{name}\", {own}}}"));
        let lines: Vec<_> = settings.functions.iter().filter(|(counted, ..)| counted.name() == "lines").collect();
        assert!(matches!(lines[..], [(_, 7, from)] if from.name() == "own"));
        assert_eq!(settings.choices.last().expect("the own one").origin.name(), "own");
    }
    // The own line wins, wherever "profile" stands in the text.
    assert_eq!(read(&format!("{{{own}, \"profile\": \"team\"}}")).functions.len(), 3);
}

#[test]
fn an_import_says_what_it_changes() {
    let old = r#"{"chatRuleChecker": 2, "values": {"watch": true, "depth": "Fast"}, "off": ["free-item"], "game": {"profile": "team", "rules": [{"label": "Bug", "show": false}]}}"#;
    let new = r#"{"chatRuleChecker": 2, "values": {"watch": false, "depth": "Fast"}, "off": ["free-item", "text-box"], "ignored": ["0123456789abcdef"], "views": [{"name": "Mine", "text": "", "labels": []}], "game": {"rules": [{"label": "Bug", "show": false}], "limits": {"playtest": {"memory": 900}}}}"#;
    let told = answer(new, Some(old));
    let changes: Vec<_> = list(&told, "changes").iter().filter_map(Json::text).collect();
    assert_eq!(
        changes,
        [
            "New: Tells you in a playtest when this is above 900: memory of Studio and your game",
            "Gone: Uses the profile \"team\"",
            "Gone: Puts last: everything under \"Tidy up\"",
            "Gone: Tells you about functions with more than 40 effort",
            "Gone: Tells you about functions with more than 200 lines",
            "Gone: Tells you about functions with more than 6 levels",
            "Your setting \"watch\" becomes off",
            "Turns off \"text-box\" in all your games",
            "Adds the saved search \"Mine\"",
            "Ignores 1 more problem in this game",
        ]
    );
    assert_eq!(told.get("playtest"), Some(&map([("memory", 900.into())])));
    assert_eq!(list(&answer(old, Some(old)), "changes").len(), 0);
    let refused = answer("{", None);
    assert_eq!((refused.get("good"), list(&refused, "problems").len()), (Some(&Json::Bool(false)), 1));
}

/// Settings.luau reads the same names.
#[test]
fn the_plugin_and_the_program_know_the_same_values() {
    let source = include_str!("../../../src/Settings.luau");
    let (_, defaults) = source.split_once("local DEFAULTS = {\n").expect("the settings");
    let (defaults, rest) = defaults.split_once("\n}").expect("their end");
    let mut names: Vec<_> = defaults.lines().filter_map(|line| line.trim().split(' ').next()).collect();
    let mut known: Vec<_> = sharp_luau::own::settings::VALUES.iter().map(|(name, _)| *name).collect();
    names.sort_unstable();
    known.sort_unstable();
    assert_eq!(names, known);
    for (name, choices) in sharp_luau::own::settings::VALUES {
        if !choices.is_empty() {
            assert!(rest.contains(&format!("{name} = {{ \"{}\" }}", choices.join("\", \""))), "{name}");
        }
    }
    assert!(source.contains(&format!("local FORMAT = {}\n", sharp_luau::own::settings::FORMAT)));
}

/// The plugin can only take away what it finds again, so the entries of the person have the numbers from their text.
#[test]
fn the_words_know_which_entry_they_are_about() {
    let game = r#"{"profile": "beginner", "hints": false, "rules": [{"label": "Bug", "show": false}, {"in": "A", "show": false}, {"in": "A", "show": false}]}"#;
    let told = answer(&format!("{{\"chatRuleChecker\": 2, \"game\": {game}}}"), None);
    let of_person: Vec<_> = list(&told, "words")
        .iter()
        .filter(|word| text(word, "from") == "own")
        .map(|word| (text(word, "says"), word.get("rule").and_then(Json::index)))
        .collect();
    assert_eq!(
        of_person[2..],
        [
            ("Hides everything under \"Bug\"", Some(1)),
            ("Hides everything in \"A\"", Some(2)),
            ("Hides everything in \"A\"", Some(3))
        ]
    );
    assert!(of_person[..2].iter().all(|(_, number)| number.is_none()), "{of_person:?}");
}

/// The text with lines is the same text.
#[test]
fn settings_can_be_read_by_a_person() {
    let packed = Json::parse(include_str!("format-2.json")).expect("good").to_string();
    let told = answer(&packed, None);
    let lines = text(&told, "text");
    assert!(lines.lines().count() > 20 && lines.lines().all(|line| line.len() < 200), "{lines}");
    assert_eq!(Json::parse(lines).expect("good").to_string(), packed);
}

/// What was exported by an older version has nothing about the game, so it must not take that away.
#[test]
fn old_settings_leave_the_game_alone() {
    let old = r#"{"chatRuleChecker": 2, "values": {"watch": true}, "game": {"profile": "team"}}"#;
    let new = r#"{"chatRuleChecker": 1, "values": {"watch": false, "tips": 5}, "off": ["odd-name"], "views": [{"name": "Mine"}, 3]}"#;
    let wanted = [
        "Your setting \"watch\" becomes off",
        "Turns off \"odd-name\" in all your games",
        "Adds the saved search \"Mine\"",
    ];
    let told = answer(new, Some(old));
    let changes: Vec<_> = list(&told, "changes").iter().filter_map(Json::text).collect();
    assert_eq!(changes, wanted);
}
