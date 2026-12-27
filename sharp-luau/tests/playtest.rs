//! What a playtest measured, from the looks that the plugin sends to the findings and the summary.
//! Each kind of problem has a small made-up game with it, and the same game without it.

use sharp_luau::json::{map, Json};
use sharp_luau::server::{written, Server};

const PROCESS: &str = r#""process":{"start":1000000000000,"clock":100}"#;

fn post(server: &Server, path: &str, body: &str) -> Json {
    let body = body.replace('\'', "\"");
    Json::parse(&body).unwrap_or_else(|why| panic!("{why}: {body}"));
    let (status, answer) = written(server.answer(path, &body, |_| ()));
    assert_eq!(status, 200, "{answer}");
    answer
}

fn text<'a>(value: &'a Json, name: &str) -> &'a str {
    value.get(name).and_then(Json::text).unwrap_or_else(|| panic!("no {name}: {value}"))
}
fn list<'a>(value: &'a Json, name: &str) -> &'a [Json] {
    value.get(name).and_then(Json::list).unwrap_or_else(|| panic!("no {name}: {value}"))
}
fn number(value: &Json, name: &str) -> f64 {
    match value.get(name) {
        Some(Json::Number(number)) => *number,
        _ => panic!("no {name}: {value}"),
    }
}

/// A playtest that is made up. Times are seconds since its start.
struct Game {
    seconds: u32,
    /// When a player gets a new character.
    characters: Vec<u32>,
    /// Whether somebody plays at this time.
    plays: fn(u32) -> bool,
    away: fn(u32) -> bool,
    server: fn(f64) -> Vec<(&'static str, f64)>,
    player: fn(f64) -> Vec<(&'static str, f64)>,
}

fn no_values(_: f64) -> Vec<(&'static str, f64)> {
    Vec::new()
}
fn waves(at: f64) -> f64 {
    ((at * 12.9898).sin() * 43758.5453).fract()
}
/// Numbers of a game in which nothing is wrong.
fn calm(at: f64) -> Vec<(&'static str, f64)> {
    vec![
        ("frame", 16.7 + 0.2 * waves(at)),
        ("draw.calls", 200.0 + 3.0 * waves(at)),
        ("physics.moving", 30.0),
        ("effects", 10.0),
    ]
}

impl Default for Game {
    fn default() -> Self {
        Self {
            seconds: 240,
            characters: vec![],
            plays: |at| at < 120,
            away: |_| false,
            server: no_values,
            player: calm,
        }
    }
}

const START: f64 = 1_798_000_000.0;

impl Game {
    /// Sends it in pieces of a few seconds, like the plugin.
    fn play(&self, server: &Server, sender: &str) {
        let mut number = 0;
        for first in (0..self.seconds).step_by(3) {
            let part = first..(first + 3).min(self.seconds);
            let look = |side: &str, values: fn(f64) -> Vec<(&'static str, f64)>, number: usize| {
                let point = |at: u32| {
                    let v = values(f64::from(at)).into_iter().map(|(name, value)| (name, Json::Number(value)));
                    let mut point = vec![
                        ("t", Json::Number(START + f64::from(at))),
                        ("v", Json::Map(v.map(|(name, value)| (name.into(), value)).collect())),
                    ];
                    if side != "server" {
                        point.push(("busy", Json::Bool((self.plays)(at))));
                        point.push(("away", Json::Bool((self.away)(at))));
                    }
                    Json::Map(point.into_iter().map(|(name, value)| (name.into(), value)).collect())
                };
                let mark = |at: &u32| {
                    map([
                        ("t", Json::Number(START + f64::from(*at))),
                        ("kind", "character".into()),
                        ("players", 1.into()),
                    ])
                };
                let marks =
                    self.characters.iter().filter(|at| side == "server" && part.contains(at)).map(mark).collect();
                map([
                    ("side", side.into()),
                    ("number", number.into()),
                    ("points", Json::List(part.clone().map(point).collect())),
                    ("marks", Json::List(marks)),
                    ("missing", Json::List(if side == "server" { vec!["memory.scripts".into()] } else { vec![] })),
                ])
            };
            let looks =
                Json::List(vec![look("server", self.server, number + 1), look("player 1", self.player, number + 2)]);
            number += 2;
            post(
                server,
                "/report",
                &format!("{{{PROCESS},\"sender\":\"{sender}\",\"at\":{START},\"events\":[],\"looks\":{looks}}}"),
            );
        }
    }

    fn answer(&self, more: &str) -> Json {
        let server = Server::default();
        self.play(&server, "s");
        post(&server, "/reports", &format!("{{'window':'A',{PROCESS}{more}}}"))
    }

    /// The rules of what was found, with the note of each.
    fn found(&self) -> Vec<(String, String)> {
        let answer = self.answer("");
        list(&answer, "events").iter().map(|event| (text(event, "rule").into(), text(event, "note").into())).collect()
    }
}

fn every(seconds: usize) -> Vec<u32> {
    (30..230).step_by(seconds).collect()
}
fn rounds(at: f64) -> f64 {
    ((at - 30.0) / 20.0).floor().max(-1.0) + 1.0
}

#[test]
fn a_calm_game_has_no_findings() {
    assert_eq!(Game::default().found(), []);
    let busy = Game {
        characters: every(20),
        server: |at| vec![("instances", 900.0 + 60.0 * waves(at)), ("class.Part", 300.0)],
        ..Game::default()
    };
    assert_eq!(busy.found(), []);
}

#[test]
fn what_each_new_character_leaves_is_found() {
    let game = Game {
        characters: every(20),
        server: |at| {
            vec![
                ("instances", 900.0 + 2.0 * rounds(at)),
                ("memory", 500.0 + rounds(at)),
                ("class.Sound", 7.0 + 2.0 * rounds(at)),
                ("class.Part", 300.0),
            ]
        },
        ..Game::default()
    };
    let found = game.found();
    assert_eq!(found.len(), 1, "the class says it all: {found:?}");
    assert_eq!(found[0].0, "test-left-behind");
    assert!(found[0].1.contains("2 more Sound after each new character"), "{found:?}");
    let clean = Game {
        server: |at| {
            vec![("instances", 900.0), ("class.Sound", 7.0 + if (at - 30.0) % 20.0 < 5.0 { 2.0 } else { 0.0 })]
        },
        ..game
    };
    assert_eq!(clean.found(), []);
}

#[test]
fn growth_while_nobody_plays_is_found() {
    let game = Game { server: |at| vec![("memory.scripts", 500.0 + at)], ..Game::default() };
    let found = game.found();
    assert_eq!((found.len(), &*found[0].0), (1, "test-keeps-growing"), "{found:?}");
    assert!(found[0].1.contains("60 MB per minute"), "{found:?}");
    // With somebody at it all the time, nobody can say why it grows.
    assert_eq!(Game { plays: |_| true, ..game }.found(), []);
}

/// The memory of Studio in a playtest in which nothing happened, every 5 seconds: measured in the real one, version 0.751,
/// in an empty place. The objects of the player's side went up by 2 per second there.
fn idle_memory(at: f64) -> f64 {
    const MEASURED: [f64; 11] =
        [3183.0, 3190.7, 3201.2, 3205.3, 3222.8, 3224.4, 3238.1, 3247.3, 3251.0, 3259.9, 3271.3];
    let last = MEASURED.len() - 1;
    let step = (at / 5.0) % last as f64;
    let (index, rounds) = (step as usize, (at / 5.0 / last as f64).floor());
    MEASURED[index] + (MEASURED[index + 1] - MEASURED[index]) * step.fract() + rounds * (MEASURED[last] - MEASURED[0])
}

#[test]
fn what_grows_in_studio_by_itself_is_no_finding() {
    let game = Game {
        seconds: 1500,
        server: |at| vec![("memory", idle_memory(at)), ("instances", 64_191.0)],
        player: |at| vec![("memory", idle_memory(at)), ("instances", 67_251.0 + 2.0 * at.floor())],
        ..Game::default()
    };
    assert_eq!(game.found(), []);
    let game = Game { characters: every(20), ..game };
    assert_eq!(game.found(), [], "with new characters");
    // The objects of the server stood still in the real Studio, so there it does say something.
    let leaks = Game { server: |at| vec![("instances", 64_191.0 + 30.0 * at.floor())], ..Game::default() };
    assert_eq!(leaks.found().len(), 1, "{:?}", leaks.found());
}

/// The start of a playtest says nothing about how it usually is. It may not be kept as 0.
#[test]
fn what_was_only_seen_at_the_start_is_not_kept() {
    let kept = |seconds: u32| {
        let answer = Game { seconds, ..Game::default() }.answer("");
        let summary = answer.get("playtest").and_then(|playtest| playtest.get("summary")).expect("a summary").clone();
        summary.get("sides").and_then(|sides| sides.get("player 1")).expect("a side").to_string()
    };
    assert_eq!(kept(9), "{}");
    assert!(kept(60).contains("\"draw.calls\":[") && !kept(60).contains("[0,"), "{}", kept(60));
}

type Values = fn(f64) -> Vec<(&'static str, f64)>;

#[test]
fn memory_that_both_sides_share_is_told_once() {
    let game = Game {
        server: |at| vec![("memory.scripts", 500.0 + at)],
        player: |at| vec![("memory.scripts", 500.0 + at)],
        ..Game::default()
    };
    assert_eq!(game.found().len(), 1, "{:?}", game.found());
}

/// One heavy and one light game for each group: what else rose while the frames were slow.
#[test]
fn slow_frames_name_what_rose_with_them() {
    fn slow(at: f64) -> bool {
        (60.0..75.0).contains(&at)
    }
    fn heavy(at: f64, name: &'static str, usual: f64) -> Vec<(&'static str, f64)> {
        let mut all = calm(at);
        all.retain(|(known, _)| *known != name && *known != "frame");
        all.push(("frame", if slow(at) { 60.0 } else { 16.7 }));
        all.push((name, if slow(at) { 4.0 * usual } else { usual }));
        all
    }
    let cases: [(Values, &str); 6] = [
        (|at| heavy(at, "draw.calls", 200.0), "draw calls"),
        (|at| heavy(at, "instances", 2000.0), "objects"),
        (|at| heavy(at, "effects", 10.0), "effects and lights"),
        (|at| heavy(at, "physics.moving", 30.0), "moving parts"),
        (|at| heavy(at, "net.receive", 40.0), "data received"),
        (|at| heavy(at, "nothing", 0.0), "Nothing else that was measured rose"),
    ];
    for (player, words) in cases {
        let found = Game { player, ..Game::default() }.found();
        assert_eq!((found.len(), &*found[0].0), (1, "test-slow-frames"), "{words}: {found:?}");
        assert!(found[0].1.contains(words), "{words}: {found:?}");
    }
    // More of something alone is no problem.
    let light = Game {
        player: |at| vec![("frame", 16.7), ("draw.calls", if slow(at) { 900.0 } else { 200.0 })],
        ..Game::default()
    };
    assert_eq!(light.found(), []);
    // A slow computer is slow all the time, and a window in the background too.
    assert_eq!(Game { player: |_| vec![("frame", 50.0)], ..Game::default() }.found(), []);
    let away =
        Game { away: |at| (60..75).contains(&at), player: |at| heavy(at, "draw.calls", 200.0), ..Game::default() };
    assert_eq!(away.found(), []);
    // 60 frames per second are what Roblox aims for, also if this computer could do more.
    let quick = Game { player: |at| vec![("frame", if slow(at) { 12.0 } else { 4.0 })], ..Game::default() };
    assert_eq!(quick.found(), []);
    // One hiccup is none either.
    let hiccup = Game { player: |at| vec![("frame", if at == 70.0 { 200.0 } else { 16.7 })], ..Game::default() };
    assert_eq!(hiccup.found(), []);
}

#[test]
fn a_limit_only_counts_if_the_person_set_it() {
    let game = Game { player: |_| vec![("draw.calls", 900.0)], ..Game::default() };
    assert_eq!(game.found(), []);
    let answer = game.answer(",'limits':{'draw.calls':500}");
    let found = list(&answer, "events");
    assert_eq!((found.len(), text(&found[0], "rule")), (1, "test-over-limit"));
    assert!(text(&found[0], "note").contains("900"), "{}", found[0]);
    assert_eq!(list(&game.answer(",'limits':{'draw.calls':1000,'nonsense':1,'frame':'x'}"), "events").len(), 0);
}

#[test]
fn every_finding_has_all_its_parts() {
    let game = Game {
        characters: vec![30, 50, 70, 90, 110],
        server: |at| vec![("class.Sound", 7.0 + rounds(at.min(119.0)))],
        player: |at| {
            vec![
                ("frame", if (60.0..75.0).contains(&at) { 60.0 } else { 16.7 }),
                ("memory", 500.0 + at),
                ("memory.scripts", 90.0 + at),
            ]
        },
        ..Game::default()
    };
    let answer = game.answer(",'limits':{'memory':510}");
    let found = list(&answer, "events");
    let mut rules: Vec<_> = found.iter().map(|event| text(event, "rule")).collect();
    rules.sort_unstable();
    assert_eq!(rules, ["test-keeps-growing", "test-left-behind", "test-over-limit", "test-slow-frames"]);
    let server = Server::default();
    let check = post(&server, "/start", "{'protocol':4,'oldest':4}");
    let check = text(&check, "check");
    let items = Json::List(found.to_vec());
    let shown = post(&server, "/check", &format!("{{\"check\":\"{check}\",\"numbers\":[],\"items\":{items}}}"));
    let shown = list(&shown, "findings");
    assert_eq!(shown.len(), 4);
    for finding in shown {
        // What it is, how sure, and what to try are the words of the rule.
        for name in ["title", "sure", "why", "todo", "note"] {
            assert!(!text(finding, name).is_empty(), "{name}: {finding}");
        }
        let measured = finding.get("measured").unwrap_or_else(|| panic!("not measured: {finding}"));
        for name in ["how", "lasted", "expected", "seen", "tool"] {
            assert!(!text(measured, name).is_empty(), "{name}: {finding}");
        }
        assert!(!list(measured, "reasons").is_empty(), "{finding}");
        assert!(!finding.to_string().to_lowercase().contains("leak"), "nobody knows that: {finding}");
    }
}

#[test]
fn a_number_that_is_missing_is_never_shown_as_0() {
    let game = Game { server: |_| vec![("memory", 500.0)], ..Game::default() };
    let answer = game.answer("");
    let playtest = answer.get("playtest").expect("what was measured");
    assert!((number(playtest, "seconds") - 239.0).abs() < 0.1, "{playtest}");
    let side = list(playtest, "sides").iter().find(|side| text(side, "name") == "server").expect("the server");
    let find =
        |name: &str| list(side, "series").iter().find(|series| text(series, "name") == name).expect("a series").clone();
    assert_eq!(text(&find("memory.scripts"), "answer"), "not measured");
    assert!(find("memory.scripts").get("usual").is_none());
    assert_eq!((text(&find("memory"), "answer"), number(&find("memory"), "usual")), ("steady", 500.0));
}

#[test]
fn a_long_playtest_takes_no_more_room_than_a_short_one() {
    let size = |seconds| {
        let game = Game {
            seconds,
            characters: (30..seconds).step_by(10).collect(),
            server: |at| vec![("memory", 500.0 + waves(at))],
            ..Game::default()
        };
        let server = Server::default();
        game.play(&server, "s");
        server.playtest_size()
    };
    let (short, long) = (size(1200), size(7200));
    assert!(long < short * 2, "{short} and {long}");
    assert!(long < 1 << 20, "{long}");
}

#[test]
fn looks_that_are_sent_again_or_are_nonsense_change_nothing() {
    let once = Game { server: |at| vec![("memory", 500.0 + at)], ..Game::default() };
    let plain = once.answer("");
    let server = Server::default();
    once.play(&server, "s");
    once.play(&server, "s");
    for (number, wrong) in [
        "1",
        "{}",
        "{'side':1}",
        "{'side':'server','points':1}",
        "{'side':'server','points':[1,{},{'t':'x'},{'t':1,'v':{'memory':'x'}}],'marks':[1,{}],'held':[2],'slow':[3]}",
    ]
    .iter()
    .enumerate()
    {
        let wrong = wrong.replace("{'side'", &format!("{{'number':{},'side'", 9000 + number));
        post(&server, "/report", &format!("{{{PROCESS},'sender':'s','events':[],'looks':[{wrong}]}}"));
    }
    let again = post(&server, "/reports", &format!("{{'window':'A',{PROCESS}}}"));
    assert_eq!(plain.get("playtest"), again.get("playtest"));
    assert!(post(&server, "/reports", &format!("{{'window':'A',{PROCESS}}}")).get("playtest").is_none(), "told once");
}

#[test]
fn a_playtest_without_measuring_answers_as_before() {
    let server = Server::default();
    post(&server, "/report", &format!("{{{PROCESS},'sender':'s','events':[{{'rule':'test-error'}}]}}"));
    let answer = post(&server, "/reports", &format!("{{'window':'A',{PROCESS}}}"));
    assert_eq!(list(&answer, "events").len(), 1);
    assert!(answer.get("playtest").is_none());
}

/// What the plugin keeps of a playtest, as the text in a request.
fn kept(game: &Game) -> String {
    game.answer("").get("playtest").and_then(|playtest| playtest.get("summary")).expect("a summary").to_string()
}
fn compared(game: &Game, past: &[String]) -> Json {
    let answer = game.answer(&format!(",\"past\":[{}]", past.join(",")));
    answer.get("playtest").and_then(|playtest| playtest.get("comparison")).expect("a comparison").clone()
}
fn words(comparison: &Json, name: &str) -> String {
    list(comparison, name).iter().map(|line| line.text().expect("words")).collect::<Vec<_>>().join("\n")
}

#[test]
fn two_playtests_are_compared() {
    let bad = Game {
        characters: every(20),
        server: |at| {
            vec![("class.Sound", 7.0 + rounds(at)), ("memory.scripts", 900.0 + 5.0 * waves(at)), ("memory", 3190.0)]
        },
        ..Game::default()
    };
    let good = Game {
        characters: every(20),
        server: |at| vec![("class.Sound", 7.0), ("memory.scripts", 600.0 + 5.0 * waves(at)), ("memory", 4790.0)],
        ..Game::default()
    };
    let comparison = compared(&good, &[kept(&bad)]);
    assert!(words(&comparison, "solved").contains("Sound"), "{comparison}");
    assert_eq!(words(&comparison, "new"), "");
    // How much Studio itself needs is different each time it was started.
    assert_eq!(
        words(&comparison, "changed"),
        "Memory of scripts of the server: less, 600 MB instead of 900 MB",
        "{comparison}"
    );
    let comparison = compared(&bad, &[kept(&good)]);
    assert!(words(&comparison, "new").contains("Sound"), "{comparison}");
    // The same game twice.
    let comparison = compared(&good, &[kept(&good)]);
    assert_eq!(
        (words(&comparison, "changed"), words(&comparison, "new")),
        (String::new(), String::new()),
        "{comparison}"
    );
    // What the last ones were apart says how much is nothing.
    let other = Game {
        characters: every(20),
        server: |at| vec![("class.Sound", 7.0), ("memory.scripts", 720.0 + 5.0 * waves(at))],
        ..Game::default()
    };
    let comparison = compared(&good, &[kept(&good), kept(&other), kept(&good), kept(&other)]);
    assert_eq!(words(&comparison, "changed"), "", "{comparison}");
}

#[test]
fn says_why_two_playtests_cannot_be_compared() {
    let game = Game { characters: every(20), server: |_| vec![("memory", 500.0)], ..Game::default() };
    let short = Game { seconds: 50, server: |_| vec![("memory", 500.0)], ..Game::default() };
    let other = Game { server: |_| vec![("memory", 500.0)], ..Game::default() };
    for (past, why) in [
        (kept(&short), "too short"),
        (kept(&other), "different things happened"),
        ("{\"format\":99}".into(), "newer version"),
        ("{\"format\":1,\"sides\":7}".into(), "damaged"),
        ("[]".into(), "damaged"),
    ] {
        let comparison = compared(&game, &[past]);
        assert!(text(&comparison, "why").contains(why), "{why}: {comparison}");
        assert_eq!(words(&comparison, "changed"), "");
    }
    // A finding isn't solved only because nobody did what causes it.
    let bad = Game { characters: every(20), server: |at| vec![("class.Sound", 7.0 + rounds(at))], ..Game::default() };
    assert_eq!(words(&compared(&other, &[kept(&bad)]), "solved"), "");
}

#[test]
fn a_snapshot_names_the_script_that_holds_what_is_left() {
    let game = Game { characters: every(20), server: |at| vec![("class.Sound", 7.0 + rounds(at))], ..Game::default() };
    let with = |parts: [&str; 2]| {
        let server = Server::default();
        game.play(&server, "s");
        for (index, parts) in parts.iter().enumerate() {
            let look = format!(
                "{{'side':'server','number':{},'held':[{{'t':{},'parts':[{parts}]}}]}}",
                9000 + index,
                START + 40.0 + 150.0 * index as f64
            );
            post(&server, "/report", &format!("{{{PROCESS},'sender':'s','events':[],'looks':[{look}]}}"));
        }
        post(&server, "/reports", &format!("{{'window':'A',{PROCESS}}}"))
    };
    let held = |script: &str, count: usize| format!("{{'script':'{script}','class':'Sound','count':{count}}}");
    let answer = with([&held("ServerScriptService.Music", 1), &held("ServerScriptService.Music", 8)]);
    let finding = &list(&answer, "events")[0];
    assert!(text(finding, "note").contains("ServerScriptService.Music holds 7 more"), "{finding}");
    assert_eq!(text(finding, "where"), "ServerScriptService.Music");
    // Nothing more is held, or nobody knows by whom.
    for parts in [
        [held("ServerScriptService.Music", 8), held("ServerScriptService.Music", 8)],
        [held("(unknown)", 1), held("(unknown)", 8)],
    ] {
        let answer = with([&parts[0], &parts[1]]);
        assert!(!text(&list(&answer, "events")[0], "note").contains("holds"), "{answer}");
    }
}

#[test]
fn the_slowest_functions_are_handed_on() {
    let server = Server::default();
    let look = "{'side':'server','number':1,'slow':[{'script':'ServerScriptService.Main','name':'step','line':4,'share':0.6},{'script':'A','name':'','line':2,'share':0.1}]}";
    post(&server, "/report", &format!("{{{PROCESS},'sender':'s','events':[],'looks':[{look}]}}"));
    let answer = post(&server, "/reports", &format!("{{'window':'A',{PROCESS}}}"));
    let slow = list(answer.get("playtest").expect("a playtest"), "slow");
    assert_eq!(
        (slow.len(), text(&slow[0], "script"), number(&slow[0], "line"), number(&slow[0], "share")),
        (2, "ServerScriptService.Main", 4.0, 0.6)
    );
}

/// What a check says about a finding of a playtest, in a game with this script.
fn joined(source: &str, class: &str, after: &str) -> Json {
    let server = Server::default();
    let check = post(&server, "/start", "{'protocol':4,'oldest':4}");
    let check = check.get("check").expect("a check").clone();
    let script = map([
        ("id", 1.into()),
        ("name", "Music".into()),
        ("path", "ServerScriptService.Music".into()),
        ("source", source.into()),
    ]);
    post(&server, "/scripts", &map([("check", check.clone()), ("scripts", Json::List(vec![script]))]).to_string());
    let measured = map([("class", class.into()), ("after", after.into())]);
    let item = map([
        ("rule", "test-left-behind".into()),
        ("where", "Your playtest (server)".into()),
        ("note", "2 more".into()),
        ("measured", measured),
    ]);
    let body = map([("check", check), ("numbers", Json::List(vec![])), ("items", Json::List(vec![item]))]);
    let answer = post(&server, "/check", &body.to_string());
    let found = list(&answer, "findings").iter().find(|finding| text(finding, "rule") == "test-left-behind");
    found.expect("the finding of the playtest").clone()
}

#[test]
fn a_finding_of_the_code_is_joined_if_it_fits() {
    let both = "game.Players.PlayerAdded:Connect(function(player)
	player.CharacterAdded:Connect(function(character)
		local sound = Instance.new(\"Sound\")
		sound.Parent = workspace
		game:GetService(\"RunService\").Heartbeat:Connect(function()
			sound.Volume = 1
		end)
	end)
end)";
    let finding = joined(both, "Sound", "character");
    let step = &list(&finding, "path")[1];
    assert_eq!((text(step, "where"), number(step, "line")), ("ServerScriptService.Music", 3.0));
    assert!(text(step, "says").contains("fits together"), "{step}");
    // Another class, another moment, or only one of the two.
    for (source, class, after) in [
        (both.to_owned(), "Part", "character"),
        (both.to_owned(), "Sound", "leave"),
        (both.to_owned(), "Sound", "mark"),
        (both.replace(".Heartbeat:Connect(", ".Heartbeat:Once("), "Sound", "character"),
        // Both are true, but have nothing to do with each other: the loop is in another function than what makes sounds.
        (both.replace("Instance.new(\"Sound\")", "workspace.Music") + "\nlocal function jingle()\n\tlocal sound = Instance.new(\"Sound\")\n\tsound.Parent = workspace\nend\nworkspace.Bell.Touched:Connect(jingle)", "Sound", "character"),
    ] {
        let finding = joined(&source, class, after);
        assert!(finding.get("path").is_none(), "{class} {after}: {finding}");
    }
}
