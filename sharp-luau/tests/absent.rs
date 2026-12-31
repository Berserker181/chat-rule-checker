//! Ways that lead to no module: what a script requires, and what a project has at that place.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use sharp_luau::project::between::between;
use sharp_luau::project::check::{check, Wishes};
use sharp_luau::project::read;
use sharp_luau::room::Mode;

/// Tests run at the same time, so each folder gets a number of its own.
static NUMBER: AtomicUsize = AtomicUsize::new(0);

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let folder =
            Self(std::env::temp_dir().join(format!("sharp-luau-absent-{}-{number}-{name}", std::process::id())));
        for (file, text) in files {
            let file = folder.0.join(file);
            std::fs::create_dir_all(file.parent().expect("a folder")).expect("create a folder");
            std::fs::write(file, text).expect("write a file");
        }
        folder
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const PROJECT: &str = r#"{"name": "Game", "tree": {"$className": "DataModel",
    "ReplicatedStorage": {"Shared": {"$path": "shared"}},
    "ServerScriptService": {"Server": {"$path": "server"}},
    "StarterPlayer": {"StarterPlayerScripts": {"Client": {"$path": "client"}}},
    "Workspace": {"Map": {"$className": "Folder"}}}}"#;

/// A module that gives something, and that nothing else is to be said about.
const SHOP: &str = "local Shop = {}\n\nfunction Shop.open(price: number)\n\treturn price + 1\nend\n\nreturn Shop\n";

/// Each problem as "rule Script:line note", without those that aren't about ways.
fn told(name: &str, files: &[(&str, &str)]) -> Vec<String> {
    let folder = Folder::new(name, files);
    if !files.iter().any(|(file, _)| *file == "default.project.json") {
        std::fs::write(folder.0.join("default.project.json"), PROJECT).expect("write the project");
    }
    let tree = read(&folder.0).expect("a project");
    let checked = check(tree, &Wishes::default()).expect("the game is checked");
    let tell = |one: &sharp_luau::project::check::Finding| {
        let script = one.at.place.rsplit('.').next().unwrap_or_default().to_owned();
        let line = one.at.line.unwrap_or(0);
        format!("{} {script}:{line} {}", one.rule, one.note.as_deref().unwrap_or_default())
    };
    let is_way = |one: &&sharp_luau::project::check::Finding| matches!(&*one.rule, "failing-line" | "missing-thing");
    checked.findings.iter().filter(is_way).map(tell).collect()
}

/// A script on the server that requires this, between modules that are there.
fn required(name: &str, script: &str, more: &[(&str, &str)]) -> Vec<String> {
    let mut files = vec![
        ("shared/Shop.luau", SHOP),
        ("shared/Prices.luau", SHOP),
        ("shared/Items/Sword.luau", SHOP),
        ("client/Hud.luau", SHOP),
        ("server/Main.server.luau", script),
    ];
    files.extend(more);
    told(name, &files)
}

const SHARED: &str = "local Shared = game:GetService('ReplicatedStorage').Shared\n";

#[test]
fn a_module_that_is_called_almost_the_same() {
    let wanted = "failing-line Main:2 ReplicatedStorage.Shared has no \"Shpo\". Did you mean \"Shop\"?";
    let all = [
        ("dot", "require(Shared.Shpo)"),
        ("name", "local module = Shared.Shpo\nrequire(module)"),
        ("text", "require('@game/ReplicatedStorage/Shared/Shpo')"),
    ];
    for (name, script) in all {
        assert_eq!(required(name, &format!("{SHARED}{script}.open(1)"), &[]), [wanted], "{script}");
    }
    let case = "failing-line Main:2 ReplicatedStorage.Shared has no \"shop\". Did you mean \"Shop\"?";
    assert_eq!(required("case", &format!("{SHARED}require(Shared.shop).open(1)"), &[]), [case]);
    // The folder on the way has another name.
    let folder = "failing-line Main:2 ReplicatedStorage.Shared has no \"items\". Did you mean \"Items\"?";
    assert_eq!(required("folder", &format!("{SHARED}require(Shared.items.Sword).open(1)"), &[]), [folder]);
    let word = "failing-line Main:2 ReplicatedStorage.Shared has no \"ClientShop\". Did you mean \"Shop\"?";
    assert_eq!(required("word", &format!("{SHARED}require(Shared.ClientShop).open(1)"), &[]), [word]);
    // Whoever requires both of them means two modules.
    let both = format!("{SHARED}require(Shared.ClientShop).open(1)\nrequire(Shared.Shop).open(1)");
    assert_eq!(required("both", &both, &[]), [""; 0]);
    // Number 3 isn't a slip for number 2.
    let number = [("shared/Level2.luau", SHOP)];
    assert_eq!(required("number", &format!("{SHARED}require(Shared.Level3).open(1)"), &number), [""; 0]);
}

#[test]
fn nobody_means_the_script_itself() {
    let own = [("shared/Avatar.luau", "local fixture = require(script.Parent.avatar)\n\nreturn { fixture }\n")];
    let found = required("itself", &format!("{SHARED}require(Shared.Shop).open(1)"), &own);
    assert_eq!(found, ["failing-line Avatar:1 ReplicatedStorage.Shared has no \"avatar\"."]);
    // Its name only has the word in it, so nothing says what this is.
    let own =
        [("shared/GateVisuals.luau", "local visuals = script.Parent.Visuals\n\nreturn { visuals:GetChildren() }\n")];
    assert_eq!(required("word-itself", &format!("{SHARED}require(Shared.Shop).open(1)"), &own), [""; 0]);
}

#[test]
fn a_module_that_is_somewhere_else() {
    let moved = "failing-line Main:2 ReplicatedStorage.Shared has no \"Sword\". There is one in ReplicatedStorage.Shared.Items.";
    assert_eq!(required("moved", &format!("{SHARED}require(Shared.Sword).open(1)"), &[]), [moved]);
    // The whole folder has another place now.
    let folder = "failing-line Main:2 ReplicatedStorage.Shared has no \"Weapons\". \"Sword\" is in ReplicatedStorage.Shared.Items.";
    assert_eq!(required("around", &format!("{SHARED}require(Shared.Weapons.Sword).open(1)"), &[]), [folder]);
    let beside =
        "failing-line Main:1 ServerScriptService.Server has no \"Prices\". There is one in ReplicatedStorage.Shared.";
    assert_eq!(required("beside", "require(script.Parent.Prices).open(1)", &[]), [beside]);
}

#[test]
fn waiting_for_it_never_ends_and_is_no_error() {
    let wanted = "missing-thing Main:2 ReplicatedStorage.Shared has no \"Sword\". There is one in ReplicatedStorage.Shared.Items.";
    assert_eq!(required("waits", &format!("{SHARED}require(Shared:WaitForChild('Sword')).open(1)"), &[]), [wanted]);
    // Another script could put it there.
    let mover = ("server/Mover.server.luau", "return function(tool, home)\n\ttool:Clone().Parent = home\nend");
    assert_eq!(
        required("waits-long", &format!("{SHARED}require(Shared:WaitForChild('Sword')).open(1)"), &[mover]),
        [""; 0]
    );
    let maker = ("server/Maker.server.luau", "local new = Instance.new('Folder')\nnew.Parent = shared.home");
    assert_eq!(
        required("waits-still", &format!("{SHARED}require(Shared:WaitForChild('Sword')).open(1)"), &[maker]),
        [wanted]
    );
    // With a time, or asked for first, it can be missing.
    for (name, script) in [
        ("time", "local sword = Shared:WaitForChild('Sword', 5)\nif sword then require(sword).open(1) end"),
        ("asked", "if Shared:FindFirstChild('Sword') then require(Shared.Sword).open(1) end"),
        ("caught", "pcall(function() require(Shared.Sword).open(1) end)"),
    ] {
        assert_eq!(required(name, &format!("{SHARED}{script}"), &[]), [""; 0], "{script}");
    }
}

#[test]
fn without_a_sign_of_a_mistake_nothing_is_said() {
    // Nothing in the project has such a name. It can be a file that isn't in the repository.
    assert_eq!(required("gone", &format!("{SHARED}require(Shared.Armour).open(1)"), &[]), [""; 0]);
    // It is where the script looks.
    assert_eq!(required("there", &format!("{SHARED}require(Shared.Items.Sword).open(1)"), &[]), [""; 0]);
    // Things that aren't modules are often only in the place.
    assert_eq!(required("door", "workspace.Map.Shpo:Destroy()\nscript.Parent.Sword:Destroy()", &[]), [""; 0]);
}

#[test]
fn what_can_be_there_without_being_in_the_files() {
    let script = format!("{SHARED}require(Shared.Sword).open(1)");
    let quiet = |name: &str, more: &[(&str, &str)]| assert_eq!(required(name, &script, more), [""; 0], "{name}");
    // The project file says that there is more.
    let project = PROJECT.replace(r#""$path": "shared""#, r#""$path": "shared", "$ignoreUnknownInstances": true"#);
    quiet("unknown", &[("default.project.json", &project)]);
    // Git leaves it out, or has another repository there.
    quiet("ignored", &[(".gitignore", "*.log\n/shared/Sword.luau\n")]);
    quiet("ignored-everywhere", &[(".gitignore", "Sword.*\n")]);
    quiet("other", &[(".gitmodules", "[submodule \"x\"]\n\tpath = shared/Sword\n\turl = https://example.com/x\n")]);
    // It is there, but this program can't read it.
    quiet("model", &[("shared/Sword.rbxm", "")]);
    let ignored = PROJECT.replacen('{', r#"{"globIgnorePaths": ["shared/Sword.luau"], "#, 1);
    quiet("glob", &[("default.project.json", &ignored), ("shared/Sword.luau", SHOP)]);
    // A script puts something there while the game runs.
    let mover = "script.Parent.Tools.Sword.Parent = game.ReplicatedStorage.Shared";
    quiet("mover", &[("server/Mover.server.luau", mover), ("server/Tools/Sword.luau", SHOP)]);
    let maker = "local module = script.Parent.Tools.Sword:Clone()\nmodule.Parent = game:GetService('ReplicatedStorage'):WaitForChild('Shared')";
    quiet("maker", &[("server/Maker.server.luau", maker), ("server/Tools/Sword.luau", SHOP)]);
    let known = "local home = ...\nscript.Parent.Tools.Sword.Parent = home";
    quiet(
        "known",
        &[("server/Known.server.luau", known), ("server/Tools/Sword.luau", SHOP), ("shared/Items/Sword.luau", SHOP)],
    );
    let all = "for _, tool in script.Parent.Tools:GetChildren() do\n\ttool.Parent = game.ReplicatedStorage.Shared\nend";
    quiet("all", &[("server/All.server.luau", all), ("server/Tools/Sword.luau", SHOP)]);
}

#[test]
fn no_script_can_write_a_module() {
    let script = format!("{SHARED}require(Shared.Sword).open(1)");
    let with = |name: &str, text: &str| required(name, &script, &[("server/Other.server.luau", text)]);
    let wanted = "failing-line Main:2 ReplicatedStorage.Shared has no \"Sword\". There is one in \
                  ReplicatedStorage.Shared.Items.";
    assert_eq!(with("text", "print('Sword')"), [wanted]);
    assert_eq!(with("list", "local tools = { 'Sword', Sword = 1 }\nprint(tools)"), [wanted]);
    // But it can give a copy that name, or find out first whether there is one.
    let copy = "local copy = script.Parent.Main:Clone()\ncopy.Name = 'Sword'\ncopy.Parent = game.ReplicatedStorage";
    assert_eq!(with("copy", copy), [""; 0]);
    assert_eq!(with("asks", "print(script:FindFirstChild('Sword'))"), [""; 0]);
}

#[test]
fn packages_may_not_be_there_yet() {
    let script =
        "local Packages = game:GetService('ReplicatedStorage').Shared.Packages\nrequire(Packages.Signal).new()";
    let more = [("shared/Packages/Promise.luau", SHOP), ("shared/Items/Signal.luau", SHOP)];
    assert_eq!(required("packages", script, &more), [""; 0]);
    assert_eq!(required("no-packages", script, &more[1..]), [""; 0]);
    // What is wrong inside of a package isn't up to whoever uses it.
    let inside = [("shared/Packages/Promise.luau", "return require(script.Parent.Parent.Sword)")];
    assert_eq!(required("inside", "print('hello')", &inside), [""; 0]);
}

/// What `told` says about a package with these files: "src/init.luau" is the package itself, called "Kit".
fn package(name: &str, list: &str, files: &[(&str, &str)]) -> Vec<String> {
    let project = r#"{"name": "Kit", "tree": {"$path": "src"}}"#;
    let mut all = vec![("default.project.json", project), ("src/init.luau", SHOP), ("src/Till.luau", SHOP)];
    all.retain(|(file, _)| !files.iter().any(|(other, _)| other == file));
    all.extend([("src/Parts/Handle.luau", SHOP), ("wally.toml", list)]);
    all.extend(files);
    told(name, &all)
}

const LIST: &str = "[package]\nname = \"someone/kit\"\n\n[dependencies]\nJanitor = \"someone/janitor@1.0.0\"\n";

#[test]
fn a_listed_package_is_only_where_the_tool_puts_it() {
    let wanted = |script: &str, place: &str| {
        format!(
            "failing-line {script} ReplicatedStorage.{place} has no \"Janitor\". It is a package from \"wally.toml\", and \
             those are beside ReplicatedStorage.Kit."
        )
    };
    let init = [("src/init.luau", "return require(script.Janitor).new()")];
    assert_eq!(package("list-init", LIST, &init), [wanted("Kit:1", "Kit")]);
    let part = [("src/Till.luau", "return require(script.Parent.Janitor).new()")];
    assert_eq!(package("list-part", LIST, &part), [wanted("Till:1", "Kit")]);
    let inside = [("src/Parts/Handle.luau", "return require(script.Parent.Janitor).new()")];
    assert_eq!(package("list-inside", LIST, &inside), [wanted("Handle:1", "Kit.Parts")]);
    // There it is, or nobody listed it.
    let right = [("src/init.luau", "return require(script.Parent.Janitor).new()")];
    assert_eq!(package("list-right", LIST, &right), [""; 0]);
    let other = [("src/init.luau", "return require(script.Broom).new()")];
    assert_eq!(package("list-other", LIST, &other), [""; 0]);
    // A part of it has its own list, and only what is there already says where those are.
    let part = [inside[0], ("wally.toml", ""), ("src/Parts/wally.toml", LIST)];
    assert_eq!(package("list-of-part", "", &part), [""; 0]);
    let there = [&part[..], &[("src/Janitor.luau", SHOP)]].concat();
    let wanted = "failing-line Handle:1 ReplicatedStorage.Kit.Parts has no \"Janitor\". There is one in \
                  ReplicatedStorage.Kit.";
    assert_eq!(package("list-there", "", &there), [wanted]);
    // The files say that there is more, or git leaves it out.
    let ignored = [init[0], (".gitignore", "/src/Janitor.lua\n")];
    assert_eq!(package("list-ignored", LIST, &ignored), [""; 0]);
}

#[test]
fn a_game_has_its_packages_in_one_folder() {
    let project = PROJECT.replace(r#""Shared": {"#, r#""Packages": {"$path": "Packages"}, "Shared": {"#);
    let files = |more: &[(&'static str, &'static str)]| {
        let mut all = vec![("default.project.json", project.clone().leak() as &str), ("wally.toml", LIST)];
        all.extend(more);
        all
    };
    let there = [("Packages/Janitor.lua", SHOP)];
    let wanted =
        "failing-line Main:2 ReplicatedStorage.Shared has no \"Janitor\". It is a package from \"wally.toml\", and \
                  those are in ReplicatedStorage.Packages.";
    let script = format!("{SHARED}require(Shared.Janitor).open(1)");
    assert_eq!(required("list-game", &script, &files(&there)), [wanted]);
    assert_eq!(required("list-game-none", &script, &files(&[])), [wanted]);
    // The list gives a package another name than the script.
    let near =
        "failing-line Main:1 ReplicatedStorage.Packages has no \"janitor\". \"wally.toml\" calls it \"Janitor\".";
    let script = "require(game.ReplicatedStorage.Packages.janitor).open(1)";
    assert_eq!(required("list-near", script, &files(&there)), [near]);
    assert_eq!(required("list-near-none", script, &files(&[])), [near]);
    let right = "require(game.ReplicatedStorage.Packages.Janitor).open(1)";
    assert_eq!(required("list-same", right, &files(&[])), [""; 0]);
    // Packages that nobody listed can come from somewhere else.
    let other = "require(game.ReplicatedStorage.Packages.Broom).open(1)";
    assert_eq!(required("list-unknown", other, &files(&there)), [""; 0]);
    // Another tool can call it like the script does.
    let both = [files(&[]), vec![("pesde.toml", "[dependencies]\njanitor = { name = \"a/janitor\" }")]].concat();
    assert_eq!(required("list-both", script, &both), [""; 0]);
    // Without a list, only what is there says how it is called.
    let without = [files(&there)[0], there[0]];
    let near = "failing-line Main:1 ReplicatedStorage.Packages has no \"janitor\". Did you mean \"Janitor\"?";
    assert_eq!(required("list-gone", script, &without), [near]);
    // An empty folder can be another repository, which gives itself a name.
    let folder = [without[0], ("Packages/Janitor/readme.md", ""), ("Packages/Broom.lua", SHOP)];
    assert_eq!(required("list-folder", script, &folder), [""; 0]);
}

/// Only the packages that a package lists are beside it.
#[test]
fn what_is_beside_a_package() {
    let up = [("src/init.luau", "return require(script.Parent.Till).open(1)")];
    let wanted = "failing-line Kit:1 ReplicatedStorage has no \"Till\". There is one in ReplicatedStorage.Kit.";
    assert_eq!(package("beside-up", LIST, &up), [wanted]);
    let folder = [("src/Till.luau", "return require(script.Parent.Parent.Tools.Handle).open(1)")];
    let wanted =
        "failing-line Till:1 ReplicatedStorage has no \"Tools\". \"Handle\" is in ReplicatedStorage.Kit.Parts.";
    assert_eq!(package("beside-folder", LIST, &folder), [wanted]);
    // One of them is called like a part of it.
    let same = [("src/init.luau", "return require(script.Parent.Janitor).open(1)"), ("src/Janitor.luau", SHOP)];
    assert_eq!(package("beside-same", LIST, &same), [""; 0]);
    // Without a list, anything can be there.
    let project = ("default.project.json", r#"{"name": "Kit", "tree": {"$path": "src"}}"#);
    let handle = ("src/Parts/Handle.luau", SHOP);
    assert_eq!(told("beside-none", &[project, handle, ("src/init.luau", SHOP), folder[0]]), [""; 0]);
}

/// Many keep several packages in one repository, and try them in one place. In a game, a tool puts what a package needs
/// beside its folder "src".
#[test]
fn a_package_beside_others() {
    let list = "[package]\nname = \"a/bank\"\nversion = \"0.1.0\"\n[dependencies]\nTill = \"a/till@1\"\n";
    let bank = |script: &'static str| {
        [
            ("shared/bank/wally.toml", list),
            ("shared/bank/src/init.luau", script),
            ("shared/bank/src/Safe.luau", SHOP),
            ("shared/till/src/Till.luau", SHOP),
        ]
    };
    let hello = "print('hello')";
    assert_eq!(required("several", hello, &bank("return require(script.Parent.Till).open(1)")), [""; 0]);
    assert_eq!(required("several-text", hello, &bank("return require('../Till').open(1)")), [""; 0]);
    // The list doesn't name this one, or the way ends in the package itself.
    let wrong = |name: &str, script| required(name, hello, &bank(script)).len();
    assert_eq!(wrong("several-other", "return require(script.Parent.Prices).open(1)"), 1);
    assert_eq!(wrong("several-inside", "return require(script.Parent.src.Till).open(1)"), 1);
}

/// Each folder in "shared" is a package of its own, and a tool puts what they need beside them.
#[test]
fn a_folder_of_packages_is_filled_by_a_tool() {
    let script = format!("{SHARED}require(Shared.Dev.Sword)");
    assert!(!required("folder-plain", &script, &[]).is_empty());
    for list in ["wally.toml", "rotriever.toml", "pesde.toml"] {
        let list = format!("shared/Items/{list}");
        let told = required("folder-packages", &script, &[(&list, "[package]\n")]);
        assert_eq!(told, Vec::<String>::new(), "{list}");
    }
}

#[test]
fn a_script_that_is_copied_to_another_place() {
    // A script in StarterPlayerScripts is in the PlayerScripts of each player when it runs.
    let files = [("client/Main.client.luau", "require(script.Parent.Parent.Parent.Sword).open(1)")];
    assert_eq!(required("copied", "print('hello')", &files), [""; 0]);
    // What is copied together stays together.
    let files = [("client/Main.client.luau", "require(script.Parent.Sword).open(1)")];
    let wanted = "failing-line Main:1 StarterPlayer.StarterPlayerScripts.Client has no \"Sword\". There is one in ReplicatedStorage.Shared.Items.";
    assert_eq!(required("together", "print('hello')", &files), [wanted]);
    // This one puts itself somewhere else.
    let script = "script.Parent = game.ReplicatedStorage\nrequire(script.Parent.Sword).open(1)";
    assert_eq!(required("itself", script, &[]), [""; 0]);
}

#[test]
fn a_text_can_be_the_way_to_a_file() {
    let init = |text: &str| {
        [("shared/Bag/init.luau", &*format!("require('{text}').open(1)").leak()), ("shared/Bag/Part.luau", SHOP)]
    };
    let hello = "print('hello')";
    // Roblox looks beside the script, and other programs in the folder of the file.
    for text in ["./Shop", "./Part", "@self/Part", "../Shop", "../Shop/init"] {
        assert_eq!(required("text", hello, &init(text)), [""; 0], "{text}");
    }
    let wanted =
        "failing-line Bag:1 ReplicatedStorage.Shared has no \"Sword\". There is one in ReplicatedStorage.Shared.Items.";
    assert_eq!(required("no-text", hello, &init("./Sword")), [wanted]);
}

#[test]
fn only_modules_can_be_required() {
    let folder = "failing-line Main:2 ReplicatedStorage.Shared.Items is a Folder. Only a ModuleScript can be required.";
    assert_eq!(required("is-folder", &format!("{SHARED}require(Shared.Items).open(1)"), &[]), [folder]);
    assert_eq!(
        required("wait-folder", &format!("{SHARED}require(Shared:WaitForChild('Items')).open(1)"), &[]),
        [folder]
    );
    let project = PROJECT.replace(r#""Shared": {"#, r#""Event": {"$className": "RemoteEvent"}, "Shared": {"#);
    let event = "failing-line Main:1 ReplicatedStorage.Event is a RemoteEvent. Only a ModuleScript can be required.";
    let script = "require(game.ReplicatedStorage.Event).open(1)";
    assert_eq!(required("is-event", script, &[("default.project.json", &project)]), [event]);
    // It is said once, where the script is.
    let data = [("server/Data.server.luau", "print('hello')")];
    assert_eq!(required("is-script", "require(script.Parent.Data).open(1)", &data), ["failing-line Data:1 "]);
    // The folder has another repository in it, or its "init.luau" isn't in this one.
    let script = format!("{SHARED}require(Shared.Lib).open(1)");
    let lib = ("shared/Lib/Part.luau", SHOP);
    assert_eq!(required("no-init", &script, &[lib, (".gitignore", "init.luau\n")]), [""; 0]);
    // On Windows, "lib" and "Lib" are one folder.
    assert_eq!(required("one-folder", &script, &[lib, ("shared/lib/init.luau", SHOP)]), [""; 0]);
    // Nobody knows what belongs there.
    let project = PROJECT.replace(
        r#""Shared": {"#,
        r#""Lib": {"$path": "lib/src", "Part": {"$path": "shared/Shop.luau"}}, "Shared": {"#,
    );
    let gone = [("default.project.json", &*project)];
    assert_eq!(required("no-path", "require(game.ReplicatedStorage.Lib).open(1)", &gone), [""; 0]);
    // Argon begins the names of such files with a dot, and once wrote ".source".
    for (name, file) in [("dot-src", "shared/Lib/.src.luau"), ("dot-source", "shared/Lib/.source.lua")] {
        assert_eq!(required(name, &script, &[lib, (file, SHOP)]), [""; 0], "{file}");
        let called = format!("{SHARED}Shared.Lib.open(1)");
        assert_eq!(required(name, &called, &[lib, (file, SHOP)]).len(), 1, "{file}");
    }
    let class = ("shared/Lib/.data.json", r#"{"className": "Configuration"}"#);
    let told =
        "failing-line Main:2 ReplicatedStorage.Shared.Lib is a Configuration. Only a ModuleScript can be required.";
    assert_eq!(required("dot-data", &script, &[lib, class]), [told]);
    // Some programs write a module with something in it like this.
    let double = [("shared/Sword/Sword.luau", SHOP), ("shared/Sword/Main.luau", "require(script.Parent.Shop).open(1)")];
    assert_eq!(required("double", &format!("{SHARED}require(Shared.Sword).open(1)"), &double), [""; 0]);
    let asked =
        format!("{SHARED}local items = Shared.Items\nif items:IsA('ModuleScript') then require(items).open(1) end");
    assert_eq!(required("asked-folder", &asked, &[]), [""; 0]);
    let caught = format!("{SHARED}pcall(function() return require(Shared.Items) end)\npcall(require, Shared.Items)");
    assert_eq!(required("caught-folder", &caught, &[]), [""; 0]);
}

#[test]
fn a_module_that_was_never_required() {
    let wanted = "failing-line Main:2 \"open\" is in what the module ReplicatedStorage.Shared.Shop gives, not in the module itself. First load it with \"require\".";
    assert_eq!(required("method", &format!("{SHARED}Shared.Shop:open(1)"), &[]), [wanted]);
    assert_eq!(required("field", &format!("{SHARED}print(Shared.Shop.open(1))"), &[]), [wanted]);
    assert_eq!(required("value", &format!("{SHARED}print(Shared.Shop.open)"), &[]), [wanted]);
    let named = "local Shop = game.ReplicatedStorage.Shared.Shop\nShop.open(1)";
    assert_eq!(required("named", named, &[]), [wanted]);
    // Whoever looks at the script alone knows as well that this fails, but not why. It is said once.
    let project = PROJECT.replace(r#""Shared": {"#, r#""Till": {"$path": "shared/Shop.luau"}, "Shared": {"#);
    let there = [("default.project.json", &*project)];
    let till = "failing-line Main:1 \"open\" is in what the module ReplicatedStorage.Till gives, not in the module itself. First load it with \"require\".";
    assert_eq!(required("alone", "game.ReplicatedStorage.Till:open(1)", &there), [till]);
    // It can be a thing in the module that this program can't read, or that git leaves out.
    let model = [("shared/Bag/init.luau", SHOP), ("shared/Bag/open.rbxm", "")];
    let script = format!("{SHARED}print(Shared.Bag.open.Value)");
    assert_eq!(required("in-model", &script, &model), [""; 0]);
    let ignored = [("shared/Bag/init.luau", SHOP), (".gitignore", "/shared/Bag/open*\n")];
    assert_eq!(required("in-ignored", &script, &ignored), [""; 0]);
    // What every object has.
    let own = format!("{SHARED}Shared.Shop:Clone()\nprint(Shared.Shop.Name)\nShared.Shop:SetAttribute('open', 1)");
    assert_eq!(required("own", &own, &[]), [""; 0]);
}

/// Things that aren't modules, in a folder of which everything is on the disk.
const ASSETS: [(&str, &str); 5] = [
    ("shared/Assets/ItemSounds/Fired/Scout.model.json", r#"{"ClassName": "Sound"}"#),
    ("shared/Assets/ItemSounds/Burn.model.json", r#"{"ClassName": "Sound"}"#),
    ("shared/Assets/Models/Scout.model.json", r#"{"ClassName": "Model"}"#),
    ("shared/Assets/Models/Barrel.rbxm", ""),
    (
        "shared/Assets/Cooldown.model.json",
        r#"{"ClassName": "ScreenGui", "Children": [{"Name": "Frame", "ClassName": "Frame"}]}"#,
    ),
];

/// A script that wants something from the folder with the assets.
fn wanted(name: &str, script: &str, more: &[(&str, &str)]) -> Vec<String> {
    let script = format!("local Assets = game:GetService('ReplicatedStorage').Shared.Assets\n{script}");
    let all: Vec<_> = ASSETS.iter().chain(more).copied().collect();
    required(name, &script, &all)
}

#[test]
fn a_thing_that_has_another_name() {
    let begin = "failing-line Main:2 ReplicatedStorage.Shared.Assets has no";
    for (name, script, told) in [
        ("thing-near", "print(Assets.Coldown:Clone())", "\"Coldown\". Did you mean \"Cooldown\"?"),
        ("thing-case", "print(Assets['cooldown'].Frame)", "\"cooldown\". Did you mean \"Cooldown\"?"),
        ("thing-word", "print(Assets.RoundCooldown:Clone())", "\"RoundCooldown\". Did you mean \"Cooldown\"?"),
        ("thing-folder", "print(Assets.itemSounds.Burn:Clone())", "\"itemSounds\". Did you mean \"ItemSounds\"?"),
    ] {
        assert_eq!(wanted(name, script, &[]), [format!("{begin} {told}")], "{script}");
    }
    let model = "failing-line Main:2 ReplicatedStorage.Shared.Assets.Models has no \"Barel\". Did you mean \"Barrel\"?";
    assert_eq!(wanted("thing-model", "print(Assets.Models.Barel:Clone())", &[]), [model]);
    let waits = "missing-thing Main:2 ReplicatedStorage.Shared.Assets has no \"Coldown\". Did you mean \"Cooldown\"?";
    assert_eq!(wanted("thing-waits", "print(Assets:WaitForChild('Coldown'))", &[]), [waits]);
    // Nothing in it is like that, or the script knows both names.
    for (name, script) in [
        ("thing-none", "print(Assets.Banner:Clone())"),
        ("thing-both", "print(Assets.Coldown, Assets.Cooldown)"),
        ("thing-inside", "print(Assets.itemSounds.Reload:Clone())"),
        ("thing-asked", "if Assets:FindFirstChild('Coldown') then print(Assets.Coldown) end"),
        ("thing-caught", "pcall(function() print(Assets.Coldown.Frame) end)"),
        ("thing-property", "print(Assets.Cooldown.DisplayOrder, Assets.Name)"),
    ] {
        assert_eq!(wanted(name, script, &[]), [""; 0], "{script}");
    }
}

#[test]
fn a_thing_that_is_somewhere_else() {
    let begin = "failing-line Main:2 ReplicatedStorage.Shared.Assets has no";
    let sounds = "is in ReplicatedStorage.Shared.Assets.ItemSounds";
    for (name, script, told) in [
        ("else-folder", "print(Assets.WeaponNoises.Burn:Clone())", format!("\"WeaponNoises\". \"Burn\" {sounds}.")),
        // There are two called "Scout", but only one in a "Fired".
        ("else-deep", "print(Assets.Noises.Fired.Scout:Clone())", format!("\"Noises\". \"Scout\" {sounds}.Fired.")),
        ("else-value", "print(Assets.WeaponNoises.Burn.Volume)", format!("\"WeaponNoises\". \"Burn\" {sounds}.")),
        (
            "else-inside",
            "print(Assets.Burn:Clone())",
            "\"Burn\". There is one in ReplicatedStorage.Shared.Assets.ItemSounds.".into(),
        ),
        (
            "else-model",
            "print(Assets.Barrel:Clone())",
            "\"Barrel\". There is one in ReplicatedStorage.Shared.Assets.Models.".into(),
        ),
    ] {
        assert_eq!(wanted(name, script, &[]), [format!("{begin} {told}")], "{script}");
    }
    // The thing with that name has no such part.
    assert_eq!(wanted("else-part", "print(Assets.Burn.Visible)", &[]), [""; 0]);
    // Which of both could be meant?
    let two = [("client/Kit/Scout.model.json", r#"{"ClassName": "Tool"}"#)];
    assert_eq!(wanted("else-two", "print(game.ReplicatedStorage.Shared.Scout:Clone())", &two), [""; 0]);
    // Some script moves it, or puts things there.
    let mover =
        [("server/Mover.server.luau", "game.ReplicatedStorage.Shared.Assets.ItemSounds.Burn.Parent = shared.home")];
    assert_eq!(wanted("else-moved", "print(Assets.Burn:Clone())", &mover), [""; 0]);
    let filler = [("server/Filler.server.luau", "shared.thing.Parent = game.ReplicatedStorage.Shared.Assets")];
    assert_eq!(wanted("else-filled", "print(Assets.Burn:Clone())", &filler), [""; 0]);
    // Another script can still put it where this one waits.
    let open = [("server/Open.server.luau", "return function(thing, home)\n\tthing.Parent = home\nend")];
    assert_eq!(wanted("else-waits", "print(Assets:WaitForChild('Burn'))", &open), [""; 0]);
    assert_eq!(wanted("else-stops", "print(Assets.Burn)", &open).len(), 1);
}

#[test]
fn one_parent_too_many_or_too_few() {
    let bag = |script: &str| {
        [("shared/Bag/init.luau", script.to_owned().leak() as &str), ("shared/Bag/Parts/Handle.luau", SHOP)]
    };
    let hello = "print('hello')";
    let told =
        "failing-line Bag:1 ReplicatedStorage.Shared has no \"Parts\". There is one in ReplicatedStorage.Shared.Bag.";
    assert_eq!(required("up", hello, &bag("return script.Parent.Parts:GetChildren()")), [told]);
    // Two folders with the same name say nothing about each other. Git doesn't have those that are empty.
    let shared = format!("{SHARED}print(Shared.Services:GetChildren())");
    assert_eq!(required("empty-folder", &shared, &[("client/Services/Shop.luau", SHOP)]), [""; 0]);
}

/// Right in a service, more can be than the files say. But a module that fits exactly is the one that is meant.
#[test]
fn a_way_that_begins_in_a_service() {
    let bank =
        |script: &str| [("server/init.server.luau", script.to_owned().leak() as &str), ("server/Bank.luau", SHOP)];
    let hello = "print('hello')";
    let up = "failing-line Server:1 ServerScriptService has no \"Bank\". There is one in ServerScriptService.Server.";
    assert_eq!(required("service-up", hello, &bank("require(script.Parent.Bank).open(1)")), [up]);
    let deep =
        "failing-line Server:1 ServerScriptService has no \"Parts\". \"Safe\" is in ServerScriptService.Server.Parts.";
    let parts = [bank("require(script.Parent.Parts.Safe).open(1)")[0], ("server/Parts/Safe.luau", SHOP)];
    assert_eq!(required("service-deep", hello, &parts), [deep]);
    // The file of a script makes one with nothing in it.
    let file = [("shared/Till.luau", "return require(script.Prices).open(1)")];
    let wanted = "failing-line Till:1 ReplicatedStorage.Shared.Till has no \"Prices\". There is one in ReplicatedStorage.Shared.";
    assert_eq!(required("service-file", hello, &file), [wanted]);
    // A folder on the way was left out.
    let left =
        "failing-line Main:1 ReplicatedStorage has no \"Items\". \"Sword\" is in ReplicatedStorage.Shared.Items.";
    assert_eq!(required("service-left", "require(game.ReplicatedStorage.Items.Sword).open(1)", &[]), [left]);
    // One name alone can be anything, and so can what a script puts there.
    assert_eq!(required("service-one", "require(game.ReplicatedStorage.Sword).open(1)", &[]), [""; 0]);
    let mover = ("client/Mover.client.luau", "shared.thing.Parent = game.ServerScriptService");
    let moved = [bank("require(script.Parent.Bank).open(1)"), [mover, mover]].concat();
    assert_eq!(required("service-moved", hello, &moved), [""; 0]);
    let named = ("client/Asks.client.luau", "print(workspace:FindFirstChild('Bank'))");
    let asked = [bank("require(script.Parent.Bank).open(1)"), [named, named]].concat();
    assert_eq!(required("service-asked", hello, &asked), [""; 0]);
    // Other programs find a text by the folders on the disk.
    assert_eq!(required("service-text", hello, &bank("require('./Bank').open(1)")), [""; 0]);
}

/// "HatPets.server.luau" is a sample that another script copies to a player's hat.
#[test]
fn a_sample_runs_in_another_place() {
    let sample = "print(script.Parent.Burn.Volume)";
    let place =
        "ReplicatedStorage.Shared.Assets has no \"Burn\". There is one in ReplicatedStorage.Shared.Assets.ItemSounds.";
    let as_module = [("shared/Assets/Hat.luau", &*format!("{sample}\nreturn 1").leak())];
    assert_eq!(wanted("sample-module", "print('hello')", &as_module), [format!("failing-line Hat:1 {place}")]);
    assert_eq!(wanted("sample-script", "print('hello')", &[("shared/Assets/Hat.server.luau", sample)]), [""; 0]);
    let off = [
        ("server/Hat.server.luau", "print(script.Parent.Sward)"),
        ("server/Sword.model.json", r#"{"ClassName": "Tool"}"#),
    ];
    assert_eq!(wanted("sample-runs", "print('hello')", &off).len(), 1);
    let project = PROJECT.replace(r#""Map": {"$className": "Folder"}"#, r#""Map": {"$path": "map"}"#);
    let map = [
        ("map/Hat.server.luau", "print(script.Parent.Sward)"),
        ("map/Sword.model.json", r#"{"ClassName": "Tool"}"#),
        ("default.project.json", &project),
    ];
    assert_eq!(wanted("sample-map", "print('hello')", &map).len(), 1);
    let meta = [off[0], off[1], ("server/Hat.meta.json", r#"{"properties": {"Disabled": true}}"#)];
    assert_eq!(wanted("sample-off", "print('hello')", &meta), [""; 0]);
}

/// "Shop.local.luau" is a script for another program, which leaves alone what it doesn't know.
#[test]
fn another_program_keeps_what_is_not_in_the_files() {
    let script = "print(Assets.Coldown:Clone())";
    assert_eq!(wanted("program", script, &[]).len(), 1);
    assert_eq!(wanted("other-program", script, &[("client/Shop.local.luau", "print('hello')")]), [""; 0]);
    let door = ("shared/Door/init.model.json", r#"{ "ClassName": "Part" }"#);
    assert_eq!(wanted("other-door", script, &[door]), [""; 0]);
}

/// What `check FOLDER` says about ways if there is no project file, as "file:line message".
fn in_folder(name: &str, script: &str, more: &[(&str, &str)]) -> Vec<String> {
    let all = format!("return {{ {} }}", "require(script.Parent.Shop), ".repeat(10));
    let mut files = vec![("game/Shop.luau", SHOP), ("game/Items/Sword.luau", SHOP), ("game/Items/Bag.luau", script)];
    files.push(("game/All.luau", &all));
    files.extend(more);
    let folder = Folder::new(name, &files);
    let all = between(&folder.0.join("game"), Mode::default());
    let is_way = |message: &str| message.contains(" has no \"") || message.contains("ModuleScript");
    let all = all.into_iter().filter(|one| is_way(&one.message));
    all.map(|one| format!("{}:{} {}", one.file.rsplit(['/', '\\']).next().unwrap_or(""), one.line, one.message))
        .collect()
}

#[test]
fn a_folder_without_a_project_file() {
    let near = "Bag.luau:1 Items has no \"Swrod\". Did you mean \"Sword\"?";
    assert_eq!(in_folder("part-near", "return require(script.Parent.Swrod)", &[]), [near]);
    let other = "Bag.luau:1 Items has no \"Shop\". There is one in game.";
    assert_eq!(in_folder("part-other", "return require(script.Parent.Shop)", &[]), [other]);
    // Nobody knows where the folder is in the game, or what other programs do with an "init.luau".
    for way in ["game.ReplicatedStorage.Shpo", "script.Parent.Parent.Parent.Shop", "script.Parent.Parent.Items"] {
        assert_eq!(in_folder("part-open", &format!("return require({way})"), &[]), [""; 0], "{way}");
    }
    // Somebody keeps single scripts in the folder, or gives the files other names.
    let single = [("game/Items/Coat.luau", "return require(script.Parent.sword)")];
    assert_eq!(in_folder("part-single", "return require(script.Parent.Swrod)", &single), [""; 0]);
    // An example that is meant for a place with more things in it.
    let example = "return require(script.Parent.Set.Shop)";
    assert_eq!(in_folder("part-example", example, &[]), [""; 0]);
    let init = [("game/Tools/init.luau", "return require(script.Parent.Hammer)"), ("game/Tools/Hammer.luau", SHOP)];
    assert_eq!(in_folder("part-init", "return 1", &init), [""; 0]);
    let wrong = [("game/Tools/init.luau", "return require(script.Hamer)"), ("game/Tools/Hammer.luau", SHOP)];
    let wanted = "init.luau:1 Tools has no \"Hamer\". Did you mean \"Hammer\"?";
    assert_eq!(in_folder("part-init-near", "return 1", &wrong), [wanted]);
}

/// A tool puts a package into a folder for packages, wherever a game has that.
#[test]
fn a_package_is_somewhere_else_in_a_game() {
    let elsewhere = |script: &str, way: &str, right: &str| format!("failing-line {script} {way}. Write {right}.");
    let list = LIST.replace("[dependencies]", "[dependencies]\nSignal = \"someone/signal@1.0.0\"");
    let own = "return require(game.ReplicatedStorage.Kit.Till).open(1)";
    let wanted =
        |script: &str, right: &str| [elsewhere(script, "ReplicatedStorage.Kit is only in this project", right)];
    let till = [("src/Parts/Handle.luau", own)];
    assert_eq!(package("own", &list, &till), wanted("Handle:1", "script.Parent.Parent.Till"));
    let up = [("src/init.luau", own)];
    assert_eq!(package("own-init", &list, &up), wanted("Kit:1", "script.Till"));
    let whole = [("src/Till.luau", "return require(game:GetService('ReplicatedStorage').Kit).open(1)")];
    assert_eq!(package("own-whole", &list, &whole), wanted("Till:1", "script.Parent"));
    // In the folder for packages is only a module that leads to the package, with nothing in it.
    let packages = "local Packages = game.ReplicatedStorage.Packages\n";
    let through = format!("{packages}return require(Packages.Kit.Till).open(1)");
    let through = [("src/Parts/Handle.luau", through.as_str())];
    let there = "ReplicatedStorage.Packages.Kit only leads to the package and has nothing in it";
    let there = [elsewhere("Handle:2", there, "script.Parent.Parent.Till")];
    assert_eq!(package("own-through", &list, &through), there);
    // What it needs is beside it, and only there for sure.
    let needs = format!("{packages}return require(Packages.Signal).new()");
    let needs = [("src/Till.luau", needs.as_str())];
    let there = "ReplicatedStorage.Packages.Signal is only there if the game asks for it itself";
    let there = [elsewhere("Till:2", there, "script.Parent.Parent.Signal")];
    assert_eq!(package("needs", &list, &needs), there);

    // It can be the way that leads there: the game gives the package this name itself.
    let link = format!("{packages}return require(Packages.Kit).open(1)");
    assert_eq!(package("own-link", &list, &[("src/Till.luau", link.as_str())]), [""; 0]);
    // Nobody lists it, somebody looks for it first, or no tool gets this package.
    let other = format!("{packages}return require(Packages.Broom).new()");
    assert_eq!(package("needs-other", &list, &[("src/Till.luau", other.as_str())]), [""; 0]);
    let asks = format!(
        "local near = script.Parent.Parent:FindFirstChild('Signal')\nif near then return near end\n{}",
        needs[0].1
    );
    assert_eq!(package("needs-asks", &list, &[("src/Till.luau", asks.as_str())]), [""; 0]);
    // Only the project itself gets what it is tried with.
    let dev = list.replace("[dependencies]\nSignal", "[dev-dependencies]\nSignal");
    assert_eq!(package("needs-dev", &dev, &needs), [""; 0]);
    let beside = [("src/Till.luau", "return require(script.Parent.Signal).new()")];
    assert_eq!(package("beside-dev", &dev, &beside), [""; 0]);
    let private = list.replace("[package]", "[package]\nprivate = true");
    assert_eq!(package("own-private", &private, &till), [""; 0]);
    assert_eq!(package("own-nameless", "[dependencies]\n", &till), [""; 0]);
    // Tests and examples stay with the project.
    assert_eq!(package("own-example", &list, &[("src/Examples/Door.luau", own)]), [""; 0]);
    assert_eq!(package("own-test", &list, &[("src/Till.spec.luau", own)]), [""; 0]);
}

/// The project beside it is only a game to try it in.
#[test]
fn a_package_in_a_game() {
    let list = LIST.replace("[dependencies]", "[dependencies]\nSignal = \"someone/signal@1.0.0\"");
    let more = |script: &'static str| {
        let list: &'static str = list.clone().leak();
        [("shared/Kit/init.luau", SHOP), ("shared/Kit/Till.luau", script), ("shared/Kit/wally.toml", list)]
    };
    let main = format!("{SHARED}require(Shared.Kit).open(1)");
    let own = more("return require(game.ReplicatedStorage.Shared.Kit).open(1)");
    let wanted = "failing-line Till:1 ReplicatedStorage.Shared.Kit is only in this project. Write script.Parent.";
    assert_eq!(required("inner", &main, &own), [wanted]);
    let needs = more("return require(game.ReplicatedStorage.Packages.Signal).open(1)");
    let wanted =
        "failing-line Till:1 ReplicatedStorage.Packages.Signal is only there if the game asks for it itself. Write \
                  script.Parent.Parent.Signal.";
    assert_eq!(required("inner-needs", &main, &needs), [wanted]);
    // The game itself may do that.
    let list = [("wally.toml", LIST), ("shared/Kit.luau", "return require(game.ReplicatedStorage.Packages.Janitor)")];
    assert_eq!(required("inner-game", &main, &list), [""; 0]);
}
