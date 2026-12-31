//! Ways that lead to no module: what a script requires, and what a project has at that place.

use std::path::PathBuf;

use sharp_luau::project::check::{check, Wishes};
use sharp_luau::project::read;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let folder = Self(std::env::temp_dir().join(format!("sharp-luau-absent-{}-{name}", std::process::id())));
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
fn a_module_that_is_somewhere_else() {
    let moved = "failing-line Main:2 ReplicatedStorage.Shared has no \"Sword\". There is one in ReplicatedStorage.Shared.Items.";
    assert_eq!(required("moved", &format!("{SHARED}require(Shared.Sword).open(1)"), &[]), [moved]);
    // The whole folder has another place now.
    let folder = "failing-line Main:2 ReplicatedStorage.Shared has no \"Weapons\". There is a \"Sword\" in ReplicatedStorage.Shared.Items.";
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
