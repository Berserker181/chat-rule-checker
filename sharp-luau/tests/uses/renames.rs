//! Giving something another name.

use sharp_luau::uses::change::with_edits;
use sharp_luau::uses::local;

use crate::small::Small;

fn local(source: &str, name: &str, to: &str) -> Result<String, String> {
    let at = source.find(&format!(" {name}")).expect("the name") as u32 + 1;
    let edits = local::rename(1, source, at, to)?;
    Ok(with_edits(source, &edits).expect("they fit"))
}

#[test]
fn a_variable() {
    let source = "local count = 1\nlocal function add()\n\tcount += 1\n\tlocal count = 2\n\treturn count\nend\nprint(count, \"count\", { count = add })\n";
    let new = "local total = 1\nlocal function add()\n\ttotal += 1\n\tlocal count = 2\n\treturn count\nend\nprint(total, \"count\", { count = add })\n";
    assert_eq!(local(source, "count", "total").as_deref(), Ok(new));
}

#[test]
fn a_variable_in_a_type() {
    let source = "local Shop = {}\ntype Shop = typeof(Shop)\nreturn Shop :: Shop\n";
    assert_eq!(
        local(source, "Shop", "Store").as_deref(),
        Ok("local Store = {}\ntype Shop = typeof(Store)\nreturn Store :: Shop\n")
    );
}

#[test]
fn names_that_clash() {
    let clash = |source: &str, name: &str, to: &str| local(source, name, to).expect_err("it has to be refused");
    // Another one would be hidden, on the way in and on the way out.
    assert!(clash("local a = 1\nlocal b = 2\nprint(a, b)\n", "a", "b").contains("Another variable"));
    assert!(clash("local a = 1\ndo\n\tlocal b = 2\n\tprint(a, b)\nend\n", "a", "b").contains("Another variable"));
    assert!(clash("local a = 1\nprint(a)\n", "a", "print").contains("something else"));
    assert!(clash("local a = 1\nprint(a)\n", "a", "end").contains("word of the language"));
    assert!(clash("local a = 1\nprint(a)\n", "a", "1a").contains("letters"));
    assert!(clash("local a = 1\nprint(a)\n", "a", "").contains("Write the new name"));
    assert!(clash("local a = 1\nprint(a)\n", "a", "a").contains("already"));
    // This one hides nothing that is used.
    assert!(local("do\n\tlocal b = 2\n\tprint(b)\nend\nlocal a = 1\nprint(a)\n", "a = 1", "b").is_ok());
}

const GAME: &str = r#"
== ReplicatedStorage.Shop
local Shop = {}
function Shop.buy(item)
	return item
end
function Shop.sell(item)
	return Shop.buy(item)
end
return Shop
== ServerScriptService.Main (Script)
local Shop = require(game.ReplicatedStorage.Shop)
Shop.buy("buy")
local buy = Shop["buy"]
buy("Sword")
"#;

fn plan(game: &str, about: &str, to: &str) -> Result<Vec<String>, String> {
    let mut game = Small::new(game);
    let plan = game.rename(&game.about(about), to);
    if let Some(why) = plan.why_not {
        assert!(plan.edits.is_empty());
        return Err(why);
    }
    let new = |(script, edits): &(usize, Vec<_>)| {
        with_edits(&game.items.iter().find(|item| item.number == *script).expect("it").source, edits).expect("they fit")
    };
    Ok(plan.edits.iter().map(new).collect())
}

#[test]
fn a_function_of_a_module() {
    let new = plan(GAME, "field ReplicatedStorage.Shop buy", "purchase").expect("it can be done");
    assert_eq!(
        new,
        [
            "local Shop = {}\nfunction Shop.purchase(item)\n\treturn item\nend\nfunction Shop.sell(item)\n\treturn Shop.purchase(item)\nend\nreturn Shop",
            "local Shop = require(game.ReplicatedStorage.Shop)\nShop.purchase(\"buy\")\nlocal buy = Shop[\"purchase\"]\nbuy(\"Sword\")\n",
        ]
    );
}

#[test]
fn what_stands_in_the_way() {
    let refused = |more: &str, to: &str| {
        plan(&(GAME.to_owned() + more), "field ReplicatedStorage.Shop buy", to).expect_err("it has to be refused")
    };
    assert!(refused("", "sell").contains("already"));
    assert!(refused("", "end").contains("word of the language"));
    assert!(refused("for name in Shop do print(name) end\n", "purchase").contains("1 place can't"));
    assert!(refused("print(Shop[\"b\" .. \"uy\"])\n", "purchase").contains("1 place can't"));
    assert!(refused("print(Shop[tostring(1)])\n", "purchase").contains("1 place can't"));
    assert!(refused("local function use(shop) shop.buy() end\nuse(Shop)\n", "purchase").contains("1 place can't"));
    assert!(refused("print(Shop.purchase)\n", "purchase").contains("already"));
}

/// Nothing in the text says that `service[phase]()` calls "start".
#[test]
fn not_if_a_registry_calls_by_name() {
    let mut game = Small::new(
        r#"
== ServerScriptService.Registry
local Registry = {}
function Registry.go(services, phase)
	for _, service in services do
		service[phase]()
	end
end
return Registry
== ServerScriptService.Market
local Market = {}
function Market.start()
end
return Market
== ServerScriptService.Main (Script)
require(script.Parent.Registry).go({ require(script.Parent.Market) }, "start")
"#,
    );
    let about = game.about("field ServerScriptService.Market start");
    let why = game.rename(&about, "begin").why_not.expect("a reason");
    assert!(why.starts_with("1 place in the game looks something up by a name"), "{why}");
}

/// `data[key]` could get every name there is. But a name that nobody writes anywhere else can't come from the game.
#[test]
fn a_name_that_nobody_can_make() {
    let game = |more: &str| {
        Small::new(&format!(
            r#"
== ServerScriptService.Registry
local Registry = {{}}
function Registry.go(services, phase)
	for _, service in services do
		service[phase]()
	end
end
return Registry
== ServerScriptService.Market
local Market = {{}}
-- startMarket is what the registry calls.
function Market.startMarket()
end
return Market
== ServerScriptService.Main (Script)
local Market = require(script.Parent.Market)
Market.startMarket()
require(script.Parent.Registry).go({{ Market }}, "stop")
{more}
"#
        ))
    };
    let is_done = |more: &str| {
        let mut game = game(more);
        let about = game.about("field ServerScriptService.Market startMarket");
        game.rename(&about, "begin").why_not.is_none()
    };
    assert!(is_done(""));
    assert!(is_done("-- startMarket"));
    assert!(is_done("print(\"start\")"));
    // Each of these can make the name, or hand it on.
    assert!(!is_done("print(\"startMarket\")"));
    assert!(!is_done("print({ startMarket = 1 })"));
    assert!(!is_done("for _, what in { \"Market\" } do print(\"start\" .. what) end"));
    assert!(!is_done("for _, what in { \"start\" } do print(what .. \"Market\") end"));
    assert!(!is_done("for _, what in { \"Market\" } do print(`start{what}`) end"));
    assert!(!is_done("print((\"start%s\"):format(\"Market\"))"));
}
