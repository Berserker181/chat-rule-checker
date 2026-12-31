//! Checking a whole game without Studio: how a Rojo project is read, the reports, and the exit status.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use sharp_luau::json::Json;
use sharp_luau::project::check::{check, Checked, Finding, Place, Wishes};
use sharp_luau::project::report::{compare, Form};
use sharp_luau::project::rojo::{plain, shown};
use sharp_luau::project::{read, Thing};

/// Tests run at the same time, so each folder gets a number of its own.
static NUMBER: AtomicUsize = AtomicUsize::new(0);

/// A folder that is removed at the end of a test.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("sharp-luau-project-{}-{number}-{name}", std::process::id()));
        let folder = Self(path);
        for (file, text) in files {
            folder.put(file, text);
        }
        folder
    }

    fn put(&self, file: &str, text: &str) {
        let file = self.0.join(file);
        std::fs::create_dir_all(file.parent().expect("a folder")).expect("create a folder");
        std::fs::write(file, text).expect("write a file");
    }

    fn run(&self, args: &[&str]) -> (i32, String, String) {
        let output = Command::new(env!("CARGO_BIN_EXE_sharp-luau")).args(args).current_dir(&self.0).output();
        let output = output.expect("the program starts");
        let text = |bytes| String::from_utf8(bytes).expect("text");
        (output.status.code().expect("it ends by itself"), text(output.stdout), text(output.stderr))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Each thing as "Place.Name Class", with what else is known.
fn list(things: &[Thing], around: &str, out: &mut Vec<String>) {
    for thing in things {
        let place = format!("{around}{}", thing.name);
        let mut line = format!("{place} {}", thing.class);
        for (what, value) in [("run", thing.run.clone()), ("enabled", thing.enabled.map(|is_on| is_on.to_string()))] {
            line += &value.map_or(String::new(), |value| format!(" {what}={value}"));
        }
        for tag in &thing.tags {
            line += &format!(" #{tag}");
        }
        for (name, value) in &thing.attributes {
            line += &format!(" {name}={value}");
        }
        if thing.class.ends_with("Script") {
            line += &format!(" <{}>", thing.source.as_deref().unwrap_or("?"));
        }
        out.push(line);
        list(&thing.children, &format!("{place}."), out);
    }
}

fn tree(folder: &Folder, file: &str) -> (Vec<String>, Vec<String>) {
    let tree = read(&folder.0.join(file)).expect("a project");
    let mut out = Vec::new();
    list(&tree.things, "", &mut out);
    (out, tree.told())
}

#[test]
fn a_project_becomes_the_same_tree_as_with_rojo() {
    let folder = Folder::new(
        "tree",
        &[
            (
                "default.project.json",
                r#"{
                // Many people write notes.
                "name": "Game",
                "globIgnorePaths": ["**/*.spec.luau"],
                "tree": {
                    "$className": "DataModel",
                    "ReplicatedStorage": {
                        "Shared": { "$path": "src/shared" },
                        "Buy": { "$className": "RemoteEvent", "$attributes": { "Limit": 5, "Where": { "Vector3": [1, 2, 3] } } },
                        "Missing": { "$path": "Packages" },
                        "Maybe": { "$path": { "optional": "Other" } },
                    },
                    "ServerScriptService": { "$path": "src/server" },
                    "StarterPlayer": { "StarterPlayerScripts": { "$path": "src/client" } },
                    "Workspace": { "$properties": { "Tags": ["World"] }, "Odd": {} },
                }
            }"#,
            ),
            ("src/shared/init.luau", "return 1"),
            ("src/shared/Shop.lua", "return 2\r\n"),
            ("src/shared/Shop.spec.luau", "return 3"),
            ("src/shared/Words.json", r#"{"a": [1, true, null], "b\"": "x\ny"}"#),
            ("src/shared/Package/default.project.json", r#"{"name": "Pack", "tree": {"$path": "lib"}}"#),
            ("src/shared/Package/lib/init.lua", "return 4"),
            ("src/shared/Package/README.md", "text"),
            ("src/server/Main.server.luau", "print(1)"),
            (
                "src/server/Main.meta.json",
                r#"{"properties": {"Disabled": true, "Tags": ["Old"]}, "attributes": {"A": {"String": "b"}}}"#,
            ),
            ("src/server/Tool/init.server.lua", "print(2)"),
            ("src/server/Tool/init.meta.json", r#"{"attributes": {"Speed": 1.5}}"#),
            ("src/server/Parts/init.meta.json", r#"{"className": "Model"}"#),
            (
                "src/server/Door.model.json",
                r#"{"className": "Part", "children": [{"name": "Code", "className": "Script", "properties": {"Source": "print(3)", "RunContext": "Client"}}]}"#,
            ),
            ("src/server/Thing.rbxm", "binary"),
            ("src/server/.hidden/a.luau", "x"),
            ("src/client/Hud.client.luau", "print(4)"),
            ("src/client/note.txt", "text"),
            ("src/client/data.toml", "a = 1"),
        ],
    );
    let (things, notes) = tree(&folder, "");
    assert_eq!(
        things,
        [
            "ReplicatedStorage ReplicatedStorage",
            "ReplicatedStorage.Shared ModuleScript <return 1>",
            "ReplicatedStorage.Shared.Pack ModuleScript <return 4>",
            "ReplicatedStorage.Shared.Shop ModuleScript <return 2\n>",
            "ReplicatedStorage.Shared.Words ModuleScript <return {[\"a\"] = {1.0, true, nil, }, [\"b\\\"\"] = \"x\\ny\", }>",
            "ReplicatedStorage.Buy RemoteEvent Limit=5",
            "ServerScriptService ServerScriptService",
            "ServerScriptService.Door Part",
            "ServerScriptService.Door.Code Script run=Client <print(3)>",
            "ServerScriptService.Main Script enabled=false #Old A=\"b\" <print(1)>",
            "ServerScriptService.Parts Model",
            "ServerScriptService.Tool Script Speed=1.5 <print(2)>",
            "StarterPlayer StarterPlayer",
            "StarterPlayer.StarterPlayerScripts StarterPlayerScripts",
            "StarterPlayer.StarterPlayerScripts.Hud LocalScript <print(4)>",
            "StarterPlayer.StarterPlayerScripts.data ModuleScript <return game:GetService(\"HttpService\"):JSONDecode(...)>",
            "StarterPlayer.StarterPlayerScripts.note StringValue",
            "Workspace Workspace #World",
            "Workspace.Odd Folder",
        ]
    );
    assert_eq!(
        notes,
        [
            "\"Other\" from the project file isn't there or isn't understood, and doesn't have to be",
            "\"Packages\" from the project file isn't there or isn't understood",
            "Models in .rbxm and .rbxmx files aren't read, so scripts in them aren't checked",
            "The entry \"Odd\" of the project file doesn't say what it is",
            "The values in .toml and .yaml files aren't read, only that there is a module",
        ]
    );
}

#[test]
fn other_ways_to_write_a_project() {
    let folder = Folder::new(
        "ways",
        &[
            (
                "new.project.json",
                r#"{"name": "N", "emitLegacyScripts": false, "syncRules": [{"pattern": "x"}], "tree": {"$className": "DataModel", "Workspace": {"$path": "src"}}}"#,
            ),
            ("library.project.json", r#"{"name": "Lib", "tree": {"$path": "src"}}"#),
            (
                "one.project.json",
                r#"{"name": "One", "tree": {"$className": "DataModel", "Workspace": {"$path": "src/B.luau"}}}"#,
            ),
            ("src/A.server.luau", "print(1)"),
            ("src/A.client.luau", "print(2)"),
            ("src/A.plugin.luau", "print(3)"),
            ("src/B.luau", "return 1"),
        ],
    );
    let (things, notes) = tree(&folder, "new.project.json");
    assert_eq!(
        things,
        [
            "Workspace Workspace",
            "Workspace.A Script run=Client <print(2)>",
            "Workspace.A Script run=Plugin <print(3)>",
            "Workspace.A Script run=Server <print(1)>",
            "Workspace.B ModuleScript <return 1>",
        ]
    );
    assert!(notes[0].contains("\"syncRules\" isn't understood"), "{notes:?}");
    let (things, notes) = tree(&folder, "library.project.json");
    assert_eq!(things[..2], ["ReplicatedStorage ReplicatedStorage", "ReplicatedStorage.Lib Folder"]);
    assert!(notes[0].contains("isn't a game"), "{notes:?}");
    // It isn't clear which one is meant.
    let why = read(&folder.0).expect_err("three of them");
    assert!(why.contains("library.project.json, ") && why.contains("Say which one"), "{why}");
}

#[test]
fn what_a_project_puts_into_a_missing_folder_is_there() {
    let folder = Folder::new(
        "missing",
        &[
            (
                "default.project.json",
                r#"{"tree": {"$className": "DataModel", "ReplicatedStorage": {
                    "Packages": {"$path": "Packages", "Own": {"$path": "src"}, "Gone": {"$path": "gone"}}}}}"#,
            ),
            ("src/init.luau", "return 1"),
        ],
    );
    let (things, notes) = tree(&folder, "");
    assert_eq!(
        things,
        [
            "ReplicatedStorage ReplicatedStorage",
            "ReplicatedStorage.Packages Folder",
            "ReplicatedStorage.Packages.Own ModuleScript <return 1>",
        ]
    );
    assert_eq!(notes.len(), 2, "{notes:?}");
}

#[test]
fn damaged_projects_are_told_and_never_stop_the_program() {
    let folder = Folder::new("damaged", &[("a/x.txt", "")]);
    let why = |name: &str, text: Option<&str>| {
        if let Some(text) = text {
            folder.put(&format!("{name}/default.project.json"), text);
        }
        read(&folder.0.join(name)).expect_err(name)
    };
    assert!(why("a", None).contains("has no Rojo project file"));
    assert!(why("gone", None).contains("cannot read"));
    assert!(why("b", Some("{")).contains("isn't written as JSON"));
    assert!(why("c", Some("{}")).contains("has no \"tree\""));
    assert!(why("d", Some(r#"{"tree": {"$path": "x"}}"#)).contains("nothing in this project"));
    assert!(why("e", Some(&"[".repeat(100_000))).contains("isn't written as JSON"));
    // One wrong file doesn't matter for the others.
    let game = r#"{"tree": {"$className": "DataModel", "Workspace": {"$path": "src"}, "Lighting": 5}}"#;
    folder.put("f/default.project.json", game);
    folder.put("f/src/Good.luau", "return 1");
    folder.put("f/src/Bad.json", "{,");
    folder.put("f/src/Bad.model.json", "[1]");
    folder.put("f/src/Bad.meta.json", "5");
    folder.put("f/src/Deep/default.project.json", "nonsense");
    std::fs::write(folder.0.join("f/src/Signs.luau"), b"return '\xff'").expect("write");
    let (things, notes) = tree(&folder, "f");
    assert_eq!(things.len(), 4, "{things:?}");
    assert_eq!(notes.len(), 5, "{notes:#?}");
}

#[cfg(unix)]
#[test]
fn links_that_lead_back_end() {
    let game = r#"{"tree": {"$className": "DataModel", "Workspace": {"$path": "src"}, "Lighting": {"$path": "."}}}"#;
    let folder = Folder::new("links", &[("default.project.json", game), ("src/A.luau", "return 1")]);
    std::os::unix::fs::symlink(folder.0.join("src"), folder.0.join("src/again")).expect("a link");
    std::os::unix::fs::symlink(&folder.0, folder.0.join("src/all")).expect("a link");
    std::os::unix::fs::symlink("nowhere", folder.0.join("src/gone.luau")).expect("a link");
    let (things, notes) = tree(&folder, "");
    assert_eq!(things, ["Workspace Workspace", "Workspace.A ModuleScript <return 1>", "Lighting Lighting"]);
    assert!(notes.iter().any(|note| note.contains("leads back to itself")), "{notes:?}");
}

#[test]
fn json_as_people_write_it() {
    let text = "\u{feff}{ // a \"note\"\n\"a//b\": [1, 2, /* x\n, */ ], \"c\\\"\": \"/*,]\",\n}";
    let json = plain(text);
    assert_eq!(json.lines().count(), text.lines().count());
    assert_eq!(Json::parse(&json).expect("JSON").to_string(), r#"{"a//b":[1,2],"c\"":"/*,]"}"#);
    let path = |path: &str| shown(&PathBuf::from(path));
    assert_eq!(path("./lib/../src/a.luau"), "src/a.luau");
    assert_eq!(path("../a/./b"), "../a/b");
    assert_eq!(path("/x/../a"), "/a");
}

const GAME: &str = r#"{"name": "G", "tree": {"$className": "DataModel",
    "ReplicatedStorage": {"Give": {"$className": "RemoteEvent"}},
    "ServerScriptService": {"$path": "src"}}}"#;
const HACK: &str = "local Give = game.ReplicatedStorage.Give\nGive.OnServerEvent:Connect(function(player, target)\n\ttarget.Humanoid:TakeDamage(10)\nend)\n";

#[test]
fn the_command_says_what_is_wrong_and_ends_as_asked() {
    let folder = Folder::new(
        "command",
        &[("default.project.json", GAME), ("src/My Shop.server.luau", HACK), ("src/Good.luau", "return 1")],
    );
    let (status, out, err) = folder.run(&["game", "."]);
    assert_eq!((status, &*err), (0, ""), "{out}");
    assert!(out.starts_with("src/My Shop.server.luau:3: Hackable ("), "{out}");
    assert!(out.contains("    | target.Humanoid:TakeDamage(10)\n"), "{out}");
    assert!(out.ends_with("1 problem in 2 scripts: 1 Hackable\n"), "{out}");
    // Only what is named makes it fail.
    assert_eq!(folder.run(&["game", "--fail-on", "Bug", "."]).0, 0);
    assert_eq!(folder.run(&["game", "--fail-on", "Bug", "--fail-on", "hackable", "."]).0, 1);
    let (status, _, err) = folder.run(&["game", "--fail-on", "any", "."]);
    assert_eq!(status, 1);
    assert!(err.contains("This fails because of 1 of them"), "{err}");
    // An older report has it already, also when lines above it were added.
    let (status, _, err) = folder.run(&["game", "--format", "json", "--output", "old.json", "."]);
    assert_eq!((status, &*err), (0, "1 problem in 2 scripts: 1 Hackable\n"));
    folder.put("src/My Shop.server.luau", &format!("-- More\n\n{HACK}"));
    let (status, out, err) = folder.run(&["game", "--older", "old.json", "--fail-on", "any", "."]);
    assert_eq!((status, &*err), (0, "Compared with the older report: 0 new, 0 gone\n"));
    assert!(out.contains(", known)"), "{out}");
    folder.put("src/Other.server.luau", HACK);
    let (status, _, err) = folder.run(&["game", "--older", "old.json", "--fail-on", "Hackable", "."]);
    assert_eq!(status, 1);
    assert!(err.contains("1 new, 0 gone"), "{err}");
    // What can't be done is no result.
    for (args, words) in [
        (&["game"][..], "needs one project"),
        (&["game", "a", "b"], "needs one project"),
        (&["game", "gone"], "cannot read"),
        (&["game", "--fail-on", "Bugs", "."], "\"Hackable\"".trim_matches('"')),
        (&["game", "--format", "pdf", "."], "sarif"),
        (&["game", "--format"], "needs something after it"),
        (&["game", "--older", "default.project.json", "."], "isn't one that"),
        (&["game", "--settings", "gone.json", "."], "cannot read"),
        (&["game", "--settings", "default.project.json", "."], "nothing was checked"),
        (&["game", "--output", "gone/x.json", "."], "cannot write"),
        (&["game", "--what", "."], "unknown option"),
    ] {
        let (status, out, err) = folder.run(args);
        assert_eq!((status, &*out), (2, ""), "{args:?}: {err}");
        assert!(err.contains(words), "{args:?}: {err}");
    }
}

#[test]
fn settings_are_used_and_what_they_hide_is_told() {
    let settings = r#"{"chatRuleChecker": 2, "game": {
        "rules": [{"label": "Hackable", "show": false}],
        "own": [{"name": "names", "title": "No spaces", "where": {"in": "ServerScriptService"}, "must": {"not": {"name": "* *"}}}]
    }}"#;
    let folder = Folder::new(
        "settings",
        &[("default.project.json", GAME), ("src/My Shop.server.luau", HACK), ("mine.json", settings)],
    );
    let (status, out, _) = folder.run(&["game", "--settings", "mine.json", "--fail-on", "Your rule", "."]);
    assert_eq!(status, 1);
    assert!(out.contains("Your rule (sure): No spaces"), "{out}");
    assert!(out.contains("Hidden by your settings: Hackable (1 now)\n1 problem in 1 script: 1 Your rule\n"), "{out}");
    // Also what was turned off or ignored in the plugin.
    folder.put("off.json", r#"{"chatRuleChecker": 1, "off": ["client-hit"]}"#);
    let (_, out, _) = folder.run(&["game", "--settings", "off.json", "."]);
    assert_eq!(out, "Hidden by your settings: Rules that you turned off everywhere (1 now)\n0 problems in 1 script\n");
}

#[test]
fn describe_writes_a_first_description() {
    let shop = "local Shop = {}\nfunction Shop.buy(name: string): boolean\n\treturn true\nend\nreturn Shop";
    let folder = Folder::new("describe", &[("default.project.json", GAME), ("src/Shop.luau", shop)]);
    let (status, out, _) = folder.run(&["describe", ".", "ServerScriptService.Shop"]);
    assert_eq!(status, 0);
    assert!(out.contains(r#""gives":"{ buy: (string) -> boolean }""#), "{out}");
    folder.put("mine.json", &out);
    assert_eq!(folder.run(&["game", "--settings", "mine.json", "."]).0, 0);
    assert_eq!(folder.run(&["describe", ".", "ServerScriptService.Gone"]).0, 2);
    assert_eq!(folder.run(&["describe", ".", "ReplicatedStorage.Give"]).0, 2);
}

fn finding(number: usize) -> Finding {
    let odd = "a|b`` <b>*x*</b> [y](z) \"q\" \\ \u{1F600} \u{7} @name #1\u{2028}";
    let place = Place {
        place: format!("Workspace.{odd}{number}"),
        file: Some("src/a b/ü#%.luau".into()),
        line: Some(number + 1),
        code: Some(odd.into()),
        says: Some(odd.into()),
    };
    Finding {
        rule: "odd".into(),
        label: "Bug".into(),
        sure: "sure".into(),
        title: odd.into(),
        why: odd.into(),
        todo: odd.into(),
        note: Some(odd.into()),
        steps: vec![place.clone()],
        at: place,
        key: format!("{odd}{number}"),
        is_known: false,
    }
}

fn written(form: Form, checked: &Checked) -> String {
    let mut out = Vec::new();
    form.write(checked, &mut out).expect("written");
    String::from_utf8(out).expect("text")
}

#[test]
fn all_forms_have_the_same_findings_with_any_signs() {
    for count in [0, 1, 10_000] {
        let findings = (0..count).map(finding).collect();
        let mut checked = Checked { game: "default.project.json".into(), scripts: 1, findings, ..Checked::default() };
        checked.notes.push("a note <b>".into());
        let json = Json::parse(&written(Form::Json, &checked)).expect("JSON");
        let all = json.get("findings").and_then(Json::list).expect("findings");
        assert_eq!(all.len(), count);
        assert_eq!(json.get("schema").and_then(Json::index), Some(1));
        let sarif = Json::parse(&written(Form::Sarif, &checked)).expect("JSON");
        let run = &sarif.get("runs").and_then(Json::list).expect("runs")[0];
        let results = run.get("results").and_then(Json::list).expect("results");
        assert_eq!(results.len(), count);
        for ((json, sarif), one) in all.iter().zip(results).zip(&checked.findings) {
            assert_eq!(json.get("code").and_then(Json::text), one.at.code.as_deref());
            let place = &sarif.get("locations").and_then(Json::list).expect("a place")[0];
            let place = place.get("physicalLocation").expect("a file");
            let region = place.get("region").expect("a line");
            assert_eq!(region.get("startLine").and_then(Json::index), one.at.line);
            assert_eq!(
                region.get("snippet").and_then(|text| text.get("text")).and_then(Json::text),
                one.at.code.as_deref()
            );
            let address = place.get("artifactLocation").and_then(|file| file.get("uri")).and_then(Json::text);
            assert_eq!(address, Some("src/a%20b/%C3%BC%23%25.luau"));
        }
        let markdown = written(Form::Markdown, &checked);
        assert_eq!(markdown.lines().filter(|line| line.starts_with("- ```src/")).count(), 0);
        assert_eq!(markdown.lines().filter(|line| line.starts_with("- `src/")).count(), count);
        assert!(!markdown.contains("<b>*x*") || markdown.contains("```"), "only in code");
        assert_eq!(written(Form::Text, &checked).lines().filter(|line| line.contains(": Bug (sure): ")).count(), count);
        // What was written can be read again.
        let older = written(Form::Json, &checked);
        assert_eq!(compare(&mut checked, &older), Ok(0));
        assert!(checked.findings.iter().all(|one| one.is_known));
    }
    let mut none = Checked::default();
    for (text, words) in [
        ("x", "isn't written"),
        ("{}", "isn't one that"),
        (r#"{"schema":2,"findings":[]}"#, "the form 2"),
        (r#"{"schema":1,"findings":[{}]}"#, "no \"key\""),
    ] {
        assert!(compare(&mut none, text).expect_err(text).contains(words));
    }
}

/// Files for a fixed game. If one changes, others who read them have to know: see `SCHEMA`.
#[test]
fn the_reports_of_a_fixed_game_stay_the_same() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/project");
    for (name, form) in Form::ALL {
        // From the folder, so that no name of another folder is in it.
        let output = Command::new(env!("CARGO_BIN_EXE_sharp-luau"))
            .args(["game", "--format", name, "--tidy", "game"])
            .current_dir(&folder)
            .output();
        let output = output.expect("the program starts");
        let text = String::from_utf8(output.stdout).expect("text");
        let version = format!("\"version\":\"{}\"", env!("CARGO_PKG_VERSION"));
        let text = text.replace(&version, "\"version\":\"0\"");
        let file = folder.join(format!("report.{name}"));
        if std::env::var_os("SAVE_REPORTS").is_some() {
            std::fs::write(&file, &text).expect("write");
        }
        let wanted = std::fs::read_to_string(&file).expect("a report").replace("\r\n", "\n");
        assert_eq!(text, wanted, "{form:?}. After a change on purpose, run this once with SAVE_REPORTS=1");
    }
}

#[test]
fn a_very_large_project() {
    let folder = Folder::new("large", &[("default.project.json", GAME)]);
    for number in 0..3000 {
        folder.put(
            &format!("src/{}/M{number}.luau", number % 50),
            &format!("local M = {{}}\nfunction M.f{number}() end\nreturn M"),
        );
    }
    let checked = check(read(&folder.0).expect("a project"), &Wishes::default()).expect("a check");
    assert_eq!((checked.scripts, checked.findings.len()), (3000, 0));
}

#[test]
fn where_something_is_used_on_the_disk() {
    let project = r#"{ "name": "Game", "tree": { "$className": "DataModel",
        "ReplicatedStorage": { "$path": "shared" }, "ServerScriptService": { "$path": "server" }, "ServerStorage": {} } }"#;
    let shop = "local Shop = {}\nfunction Shop.buy(item)\n\treturn item\nend\nreturn Shop\n";
    let main = "local Shop = require(game.ReplicatedStorage.Shop)\nShop.buy(1)\nfor name in Shop do print(name) end\n";
    let folder = Folder::new(
        "uses",
        &[("default.project.json", project), ("shared/Shop.luau", shop), ("server/Main.server.luau", main)],
    );
    let ask = |args: &[&str]| {
        let (status, out, error) = folder.run(&[&["uses"], args].concat());
        assert_eq!(status, 0, "{error}");
        out
    };
    let out = ask(&[".", "ReplicatedStorage.Shop:buy"]);
    assert_eq!(
        out,
        "Exact:\n  shared/Shop.luau:2  function Shop.buy(item)\n  server/Main.server.luau:2  Shop.buy(1)\n\
         Can't be followed:\n  server/Main.server.luau:3  for name in Shop do print(name) end\n\
         \x20     This goes through everything that is in there.\n"
    );
    assert!(ask(&["--rename", "purchase", ".", "ReplicatedStorage.Shop:buy"])
        .starts_with("It can't be renamed for sure. 1 place"));
    let out = ask(&["--rename", "Store", ".", "ReplicatedStorage.Shop"]);
    assert!(out.starts_with("It can be renamed: 1 places in 1 scripts"), "{out}");
    assert!(out.contains("This would fail:\n  server/Main.server.luau:1 "), "{out}");
    assert!(ask(&["--move", "ServerStorage", ".", "ReplicatedStorage.Shop"]).contains("then at ServerStorage.Shop"));
    assert!(ask(&["--parameters", "item, count", ".", "ReplicatedStorage.Shop:buy"]).contains("It hands over 1 value"));
    assert!(ask(&["--remove", ".", "ReplicatedStorage.Shop:buy"]).contains("stops the script with an error"));
    let (status, out, _) = folder.run(&["tidy", "."]);
    assert_eq!((status, out.as_str()), (0, "There is nothing to tidy up.\n"));
    let (status, _, error) = folder.run(&["uses", ".", "ReplicatedStorage.Nothing"]);
    assert_eq!((status, error.trim()), (2, "nothing in this project is ReplicatedStorage.Nothing"));
}
