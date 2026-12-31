//! The command-line program: its output, and above all its exit status.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Tests run at the same time, so each folder gets a number of its own.
static NUMBER: AtomicUsize = AtomicUsize::new(0);

/// A folder that is removed at the end of a test.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("sharp-luau-{}-{number}-{name}", std::process::id()));
        for (file, text) in files {
            let file = path.join(file);
            std::fs::create_dir_all(file.parent().expect("a folder")).expect("create a folder");
            std::fs::write(file, text).expect("write a file");
        }
        Self(path)
    }

    fn run(&self, args: &[&str]) -> (i32, String, String) {
        let output = Command::new(env!("CARGO_BIN_EXE_sharp-luau")).args(args).current_dir(&self.0).output();
        read(output.expect("the program starts"))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn read(output: Output) -> (i32, String, String) {
    let text = |bytes| String::from_utf8(bytes).expect("text");
    (output.status.code().expect("it ends by itself"), text(output.stdout), text(output.stderr))
}

#[test]
fn check_reports_problems_and_sets_the_status() {
    let folder = Folder::new(
        "check",
        &[
            ("src/bad.luau", "local n = 5\nprint(n.x.y)\n"),
            ("src/deep/warn.lua", "local unused = 1\n"),
            ("src/good.luau", "print(1)\n"),
            ("src/.hidden/bad.luau", "x = = 1\n"),
            ("src/types.d.luau", "declare x: number\n"),
            ("src/note.txt", "not a script\n"),
        ],
    );
    let (status, out, err) = folder.run(&["check", "src"]);
    assert_eq!(status, 1, "{out}{err}");
    assert!(
        out.contains("bad.luau:2:7: error: This is a number") || out.contains("so getting 'x' from it fails"),
        "{out}"
    );
    assert!(out.contains("2 | print(n.x.y)\n  |       ^\n"), "{out}");
    assert!(out.contains("warning: 'unused' is never used"), "{out}");
    assert!(err.contains("1 error, 1 warning in 3 files"), "{err}");

    assert_eq!(folder.run(&["check", "src/deep/warn.lua"]).0, 0);
    assert_eq!(folder.run(&["check", "--strict", "src/deep/warn.lua"]).0, 1);
    assert_eq!(folder.run(&["check", "--errors", "--strict", "src/deep/warn.lua"]).0, 0);

    let (status, out, _) = folder.run(&["check", "--json", "src/bad.luau"]);
    assert_eq!(status, 1);
    assert!(out.starts_with("{\"schema\":1,\"file\":\"src/bad.luau\",\"line\":2,\"column\":7,"), "{out}");
    assert_eq!(out.lines().count(), 1, "{out}");
}

#[test]
fn check_connects_the_scripts_of_a_folder_without_a_project() {
    let shop = "local Shop = {}\nfunction Shop.open() end\nreturn Shop\n";
    let user = "local Shop = require(script.Parent.Shop)\nShop.open()\n\tShop.opne()\n";
    let bag =
        "local Bag = {}\nBag.__index = Bag\nfunction Bag.new()\n\treturn setmetatable({ items = {} }, Bag)\nend\n\
        function Bag:count()\n\treturn #self._items\nend\nreturn Bag\n";
    let quiet = format!("--!nolint UnknownMember\n{user}");
    let files = [
        ("src/Shop.luau", shop),
        ("src/user.server.luau", user),
        ("src/quiet.server.luau", &quiet),
        ("src/Bag.lua", bag),
        ("src/one.luau", "return require(script.Parent.two)\n"),
        ("src/two.luau", "return require(script.Parent.one)\n"),
    ];
    let folder = Folder::new("between", &files);
    let (status, out, err) = folder.run(&["check", "--errors", "src"]);
    // Windows writes the paths inside of a folder with "\\".
    let out = out.replace('\\', "/");
    assert_eq!(status, 1, "{out}{err}");
    let line = "src/user.server.luau:3:2: error: Shop has no function called \"opne\"";
    assert!(out.contains(line) && out.contains("Did you mean \"open\"?"), "{out}");
    assert!(out.contains("src/Bag.lua:7:2: error: Nothing in the game has a \"_items\""), "{out}");
    assert!(out.contains("one.luau:1:1: error: These modules wait for each other"), "{out}");
    assert!(err.contains("3 errors"), "{out}{err}");
    // One script by itself says nothing about the others, and "game" is for a folder with a project.
    assert_eq!(folder.run(&["check", "--errors", "src/user.server.luau"]).0, 0);
    std::fs::write(folder.0.join("default.project.json"), "{\"tree\": {\"$path\": \"src\"}}").expect("write a file");
    assert_eq!(folder.run(&["check", "--errors", "src"]).0, 0);
}

#[test]
fn check_shows_simpler_ways_only_when_asked() {
    let folder = Folder::new("tidy", &[("a.luau", "local a, b = ...\nif not (a == b) then print(a) end\n")]);
    let (status, out, _) = folder.run(&["check", "a.luau"]);
    assert_eq!((status, &*out), (0, ""));
    let (status, out, _) = folder.run(&["check", "--tidy", "a.luau"]);
    assert_eq!(status, 0);
    assert!(out.contains("a.luau:2:4: warning: "), "{out}");
}

#[test]
fn measure_shows_the_hardest_functions_first() {
    let easy: String = (0..30).map(|at| format!("function easy{at}() end\n")).collect();
    let hard = "local function hard(a)\n\tfor _, x in a do\n\t\tif x then print(x) end\n\tend\nend\nhard({})\n";
    let folder = Folder::new("measure", &[("src/a.luau", &easy), ("src/b.luau", hard), ("src/c.luau", "x = = 1")]);
    let (status, out, err) = folder.run(&["measure", "src"]);
    assert_eq!(status, 0, "{out}{err}");
    let lines: Vec<&str> = out.lines().collect();
    assert!(lines[0].ends_with("b.luau:1: hard: 2 decisions, 2 levels deep, 5 lines, 1 parameter"), "{out}");
    assert_eq!(lines.len(), 20, "{out}");
    assert!(err.contains("20 of 33 functions, the hardest ones first"), "{err}");
    assert!(err.contains("c.luau couldn't be read"), "{err}");
    let (status, _, err) = folder.run(&["measure"]);
    assert_eq!(status, 2);
    assert!(err.contains("measure needs a script or a folder"), "{err}");
}

#[test]
fn check_reads_standard_input() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_sharp-luau"))
        .args(["check", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the program starts");
    child.stdin.take().expect("a pipe").write_all(b"local = 1").expect("write");
    let (status, out, _) = read(child.wait_with_output().expect("it ends"));
    assert_eq!(status, 1);
    assert!(out.starts_with("stdin:1:7: error:"), "{out}");
}

#[test]
fn run_runs_and_explains_failures() {
    let folder = Folder::new(
        "run",
        &[
            ("main.luau", "local m = require('./lib/m')\nprint(m.double(4), ...)\n"),
            ("lib/m.luau", "return { double = function(n) return n * 2 end }\n"),
            ("fails.luau", "local function go(t)\n\treturn t.a.b\nend\nprint('before')\ngo({})\n"),
            ("loop.luau", "while true do end\n"),
            ("syntax.luau", "print('x'\n"),
        ],
    );
    assert_eq!(folder.run(&["run", "main.luau", "one", "--two"]), (0, "8\tone\t--two\n".into(), String::new()));
    let (status, out, err) = folder.run(&["run", "fails.luau"]);
    assert_eq!((status, out.as_str()), (1, "before\n"));
    assert!(err.contains("fails.luau:2: attempt to index nil with 'b'"), "{err}");
    assert!(err.contains("2 | \treturn t.a.b"), "{err}");
    assert!(err.contains("at fails.luau:2 in function 'go'\n  at fails.luau:5"), "{err}");
    assert!(folder.run(&["run", "--steps", "1000", "loop.luau"]).2.contains("step limit"));
    assert_eq!(folder.run(&["run", "syntax.luau"]).0, 1);
}

#[test]
fn wrong_use_has_its_own_status() {
    let folder = Folder::new("usage", &[("empty/note.txt", "")]);
    for args in [
        &["fly"][..],
        &["check"],
        &["check", "--fast", "."],
        &["check", "missing.luau"],
        &["check", "empty"],
        &["run"],
        &["run", "--steps", "many", "x.luau"],
        &["run", "missing.luau"],
    ] {
        let (status, out, err) = folder.run(args);
        assert_eq!((status, out.is_empty(), err.is_empty()), (2, true, false), "{args:?}: {out}{err}");
    }
    assert_eq!(folder.run(&["--help"]).0, 0);
    assert!(folder.run(&["rules"]).1.contains("UnknownGlobal"));
}

#[test]
fn serve_takes_a_port_and_refuses_nonsense() {
    let folder = Folder::new("serve", &[("a.luau", "")]);
    for args in [
        &["serve", "--port"][..],
        &["serve", "--port", "0"],
        &["serve", "--port", "70000"],
        &["serve", "now"],
        &["serve", "--port", "--timings"],
    ] {
        let (status, _, err) = folder.run(args);
        assert_eq!(status, 2, "{args:?}: {err}");
    }
    let free =
        std::net::TcpListener::bind("127.0.0.1:0").expect("a free port").local_addr().expect("its number").port();
    let mut program = Command::new(env!("CARGO_BIN_EXE_sharp-luau"));
    let mut program = program
        .args(["serve", "--port", &free.to_string(), "--timings"])
        .stdout(Stdio::null())
        .spawn()
        .expect("it starts");
    let answers = (0..100).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(50));
        std::net::TcpStream::connect(("127.0.0.1", free)).is_ok()
    });
    program.kill().expect("it still runs");
    let _ = program.wait();
    assert!(answers);
}
