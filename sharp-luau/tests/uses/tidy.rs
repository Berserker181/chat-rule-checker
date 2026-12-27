//! What could be tidied up. It has to stay silent whenever somebody could still use a module.

use sharp_luau::game::session::uses::Tidy;
use sharp_luau::game::session::{Question, Told};

use crate::small::Small;

fn tidy(text: &str) -> (Small, Tidy) {
    let mut game = Small::new(text);
    let names = game.names.clone();
    let modules = game.items.iter().filter(|item| item.source.contains("return")).map(|item| item.number).collect();
    let told =
        game.session.tell(Question::Tidy(modules), &names, &std::sync::Arc::default()).expect("nobody stopped it");
    let Told::Tidy(tidy) = told else { panic!("another answer") };
    (game, tidy)
}

/// The places of the modules that nothing seems to use.
fn unused(text: &str) -> Vec<String> {
    let (game, tidy) = tidy(text);
    let place =
        |number: &usize| game.items.iter().find(|item| item.number == *number).expect("a script").path.to_string();
    tidy.unused.iter().map(place).collect()
}

const MODULES: &str = "
== ReplicatedStorage.Shop
return { buy = function() end }
== ReplicatedStorage.Old
return { sell = function() end }
";

fn with(main: &str) -> Vec<String> {
    unused(&format!(
        "{MODULES}== ServerScriptService.Main (Script)\nrequire(game.ReplicatedStorage.Shop).buy()\n{main}\n"
    ))
}

#[test]
fn a_module_that_nothing_loads() {
    // The place around it is only kept, or something else gets into it.
    assert_eq!(
        with("local all = game:GetService(\"ReplicatedStorage\")\nworkspace.Door.Parent = all\nprint(all.Door)"),
        ["ReplicatedStorage.Old"]
    );
    assert_eq!(with(""), ["ReplicatedStorage.Old"]);
    // A remark is no use.
    assert_eq!(with("-- require(game.ReplicatedStorage.Old)"), ["ReplicatedStorage.Old"]);
}

#[test]
fn a_module_that_somebody_could_use() {
    for main in [
        "local Old = require(game.ReplicatedStorage.Old)",
        "local Old = require(\"@game/ReplicatedStorage/Old\")",
        "local Old = (require :: any)(game.ReplicatedStorage.Old)",
        "print(game.ReplicatedStorage.Old.Name)",
        "for _, one in game.ReplicatedStorage:GetChildren() do require(one) end",
        "for _, one in game:GetDescendants() do print(one) end",
        "local all = game:GetService(\"ReplicatedStorage\") print(all[workspace.Name])",
        "local function load(one) return require(one) end",
        "print(\"Old\")",
        "local name = \"O\" .. \"ld\" print(game.ReplicatedStorage:FindFirstChild(name))",
        "print(workspace.CurrentCamera.Old)",
        "game.ReplicatedStorage:Clone().Parent = workspace",
        "start(game.ReplicatedStorage)",
        "this is no Luau, but Old is in it",
    ] {
        assert_eq!(with(main), [""; 0], "{main}");
    }
}

#[test]
fn what_is_in_a_module_can_be_used_over_it() {
    let text = "
== ReplicatedStorage.Shop
return require(script.Items)
== ReplicatedStorage.Shop.Items
return {}
== ReplicatedStorage.Shop.Old
return {}
== ServerScriptService.Main (Script)
require(game.ReplicatedStorage.Shop)
";
    assert_eq!(unused(text), ["ReplicatedStorage.Shop.Old"]);
    // A copy of all of it can go anywhere.
    assert_eq!(unused(&format!("{text}game.ReplicatedStorage.Shop:Clone().Parent = workspace\n")), [""; 0]);
}

/// Others load these by a number or by a rule of their own.
#[test]
fn a_module_that_others_load() {
    assert_eq!(unused("\n== ServerScriptService.MainModule\nreturn {}\n"), [""; 0]);
    assert_eq!(unused("\n== ServerScriptService.Shop_spec\nreturn {}\n"), [""; 0]);
}

#[test]
fn scripts_without_code() {
    let (_, tidy) = tidy(
        "
== ServerScriptService.Empty (Script)
-- only a remark

== ServerScriptService.New (Script)
print(\"Hello world!\")
== StarterPlayer.StarterCharacterScripts.Health (Script)
-- so that nobody heals
== ServerScriptService.ReadMe (Script)
-- how it works
== ServerScriptService.Nothing
return nil
== ServerScriptService.Main (Script)
print(1)
== ServerScriptService.Broken (Script)
local = 
",
    );
    assert_eq!(tidy.empty, [1, 2]);
    assert_eq!(tidy.unread, [7]);
}
