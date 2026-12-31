//! Fields of a module, or of an object of its class, that is known as a whole: a line that works with one that nobody
//! gives it stops the script.

use sharp_luau::game::{check, Script};

/// The scripts next to each other in one folder. The lines of "Main" that stop with an error.
fn stops(all: &[(&str, &str)]) -> Vec<u32> {
    let paths: Vec<String> = all.iter().map(|(name, _)| format!("ServerScriptService.{name}")).collect();
    let scripts: Vec<Script> = all
        .iter()
        .zip(&paths)
        .map(|((name, source), path)| Script {
            name: name.rsplit('.').next(),
            path: Some(path),
            source,
            ..Script::default()
        })
        .collect();
    let main = all.iter().position(|(name, _)| *name == "Main").expect("each test has one");
    let found = check(&scripts, &[]);
    let of_main = found.iter().filter(|found| found.place.script == main);
    of_main
        .filter(|found| matches!(found.rule.name, "failing-line" | "missing-function"))
        .map(|found| found.place.line)
        .collect()
}

const PRICES: &str = "local Prices = {}\nPrices.food = { apple = 1 }\nPrices.rate = 2\nreturn Prices";
const NEEDS: &str = "local Prices = require(script.Parent.Prices)\n";

fn with_prices(source: &str) -> Vec<u32> {
    stops(&[("Prices", PRICES), ("Main", &format!("{NEEDS}{source}"))])
}

#[test]
fn a_field_that_the_module_does_not_have() {
    assert_eq!(with_prices("print(Prices.food.apple, Prices.drinks.water)"), [2]);
    assert_eq!(with_prices("print(Prices.rate * 2)\nprint(Prices.rates * 2)"), [3]);
    assert_eq!(with_prices("for name in pairs(Prices.drinks) do\n\tprint(name)\nend"), [2]);
}

#[test]
fn nothing_fails_if_nobody_needs_the_field() {
    assert_eq!(with_prices("print(Prices.drinks)"), []);
    assert_eq!(with_prices("if Prices.drinks then\n\tprint(Prices.drinks.water)\nend"), []);
    assert_eq!(with_prices("while Prices.drinks do\n\tprint(Prices.drinks.water)\n\ttask.wait()\nend"), []);
    assert_eq!(with_prices("local water = Prices.drinks and Prices.drinks.water\nprint(water)"), []);
}

#[test]
fn somebody_can_put_it_into_the_module() {
    let other = |source: &str| {
        let main = format!("{NEEDS}print(Prices.drinks.water)");
        stops(&[("Prices", PRICES), ("Other", &format!("{NEEDS}{source}")), ("Main", &main)])
    };
    assert_eq!(other("print(Prices.food)"), [2]);
    assert_eq!(other("Prices.drinks = { water = 1 }"), []);
    assert_eq!(other("Prices[tostring(1)] = {}"), []);
    // It gets the whole module, and somebody puts something with this name into something.
    assert_eq!(other("local shop = script.Parent.Shop:Clone()\nshop.prices = Prices\nshop.prices.drinks = {}"), []);
}

#[test]
fn the_functions_of_the_module_can_put_it_there() {
    let source = "local Prices = { food = {} }\nfunction Prices:load()\n\tself.drinks = {}\nend\nreturn Prices";
    let main = format!("{NEEDS}print(Prices.drinks.water)");
    assert_eq!(stops(&[("Prices", source), ("Main", &main)]), []);
    let source = "local Prices = { food = {} }\nfunction Prices:add(name)\n\tself[name] = {}\nend\nreturn Prices";
    let adds = format!("{NEEDS}Prices:add(\"drinks\")\nprint(Prices.drinks.water)");
    assert_eq!(stops(&[("Prices", source), ("Main", &adds)]), []);
    let source = "local Prices = { food = {} }\nfor _, one in script:GetChildren() do\n\tPrices[one.Name] = one\nend\nreturn Prices";
    assert_eq!(stops(&[("Prices", source), ("Main", &main)]), []);
}

#[test]
fn only_the_module_that_is_meant() {
    // Another thing has a module with the same name, which isn't here.
    let main = "local Prices = require(script.Parent.Parent.Shop.Prices)\nprint(Prices.drinks.water)";
    assert_eq!(stops(&[("Prices", PRICES), ("Main", main)]), []);
    // Nobody keeps an eye on names of two letters.
    let source = "local Prices = {}\nPrices.UI = { size = 1 }\nreturn Prices";
    assert_eq!(stops(&[("Prices", source), ("Main", &format!("{NEEDS}print(Prices.UI.size)"))]), []);
}

#[test]
fn what_a_function_of_the_module_gives_is_something_else() {
    let source = "local Prices = {}\nfunction Prices.get()\n\treturn script.Drinks\nend\nreturn Prices";
    let main = "local prices = require(script.Parent.Prices).get()\nprint(prices.drinks.water)";
    assert_eq!(stops(&[("Prices", source), ("Main", main)]), []);
    let main = "local Prices = require(script.Parent.Prices)\nPrices = Prices.get()\nprint(Prices.drinks.water)";
    assert_eq!(stops(&[("Prices", source), ("Main", main)]), []);
}

const ZONE: &str = "local Zone = {}
Zone.__index = Zone
function Zone.new(size)
\tlocal self = setmetatable({}, Zone)
\tself.size = size
\tself.entered = Instance.new(\"BindableEvent\")
\treturn self
end
function Zone:remove()
\tself.entered:Destroy()
end
return Zone";

fn with_zone(source: &str) -> Vec<u32> {
    let main = format!("local Zone = require(script.Parent.Zone)\n{source}");
    stops(&[("Zone", ZONE), ("Main", &main)])
}

#[test]
fn a_field_that_no_object_of_the_class_has() {
    assert_eq!(with_zone("local zone = Zone.new(3)\nzone.entered:Fire()\nzone.entred:Fire()"), [4]);
    assert_eq!(with_zone("local zone = Zone.new(3)\nprint(zone.size * 2, zone.sise * 2)"), [3]);
}

#[test]
fn an_object_in_a_field_of_another_one() {
    let door = |line: &str| {
        with_zone(&format!(
            "local Door = {{}}\nDoor.__index = Door\nfunction Door.new()\n\tlocal self = setmetatable({{}}, Door)\n\tself.zone = Zone.new(3)\n\treturn self\nend\nfunction Door:open()\n\t{line}\nend\nDoor.new():open()"
        ))
    };
    assert_eq!(door("self.zone:remove()"), []);
    assert_eq!(door("self.zone:delete()"), [10]);
    assert_eq!(door("self.zone.entred:Fire()"), [10]);
}

#[test]
fn somebody_can_put_it_into_the_object() {
    assert_eq!(with_zone("local zone = Zone.new(3)\nzone.color = { r = 1 }\nprint(zone.color.r)"), []);
    assert_eq!(with_zone("local zone = Zone.new(3)\nif zone.color then\n\tprint(zone.color.r)\nend"), []);
    assert_eq!(with_zone("local zone = Zone.new(3)\nzone = { color = { r = 1 } }\nprint(zone.color.r)"), []);
    let painter = "return function(thing)\n\tthing.color = { r = 1 }\nend";
    let main = "local Zone = require(script.Parent.Zone)\nlocal zone = Zone.new(3)\nrequire(script.Parent.Paint)(zone)\nprint(zone.color.r)";
    assert_eq!(stops(&[("Zone", ZONE), ("Paint", painter), ("Main", main)]), []);
}

const SIGNAL: &str = "local Signal = {}\nSignal.__index = Signal\nfunction Signal.new()\n\treturn setmetatable({ all = {} }, Signal)\nend\nfunction Signal:Connect(call)\n\ttable.insert(self.all, call)\nend\nreturn Signal";

fn with_signal(source: &str) -> Vec<u32> {
    stops(&[("Signal", SIGNAL), ("Main", &format!("local Signal = require(script.Parent.Signal)\n{source}"))])
}

#[test]
fn the_things_in_a_table_are_all_made_alike() {
    let hooks = "local hooks = {}\nlocal function add(id)\n\thooks[id] = Signal.new()\nend\n";
    let one = |last: &str| {
        format!("{hooks}local function close(id)\n\tlocal hook = hooks[id]\n\tif hook then\n\t\t{last}\n\tend\nend\nadd(1)\nclose(1)")
    };
    assert_eq!(with_signal(&one("hook:DisconnectAll()")), [9]);
    assert_eq!(with_signal(&one("hook:Connect(print)")), []);
    let each = |head: &str| format!("{hooks}add(1)\n{head} do\n\thook:DisconnectAll()\nend");
    for head in ["for _, hook in hooks", "for id, hook in pairs(hooks)", "for _, hook in next, hooks"] {
        assert_eq!(with_signal(&each(head)), [8], "{head}");
    }
    let field = "local Door = {}\nDoor.__index = Door\nfunction Door.new()\n\tlocal self = setmetatable({}, Door)\n\tself.hooks = {}\n\treturn self\nend\nfunction Door:add(id)\n\tself.hooks[id] = Signal.new()\nend\nfunction Door:close(id)\n\tself.hooks[id]:DisconnectAll()\nend\nreturn Door";
    assert_eq!(with_signal(field), [13]);
}

#[test]
fn a_table_that_can_hold_something_else() {
    let main = |fills: &str| {
        with_signal(&format!("local hooks = {{}}\nscript.Parent.Touched:Connect(function(part) hooks[part] = Signal.new() end)\n{fills}\nfor _, hook in hooks do\n\thook:Fire()\nend"))
    };
    // Roblox has a "Fire" too, so the name alone says nothing.
    assert_eq!(main(""), [6]);
    assert_eq!(main("hooks[2] = script.Parent.Hook"), []);
    assert_eq!(main("table.insert(hooks, game.Players)"), []);
    // Somebody else has the table too.
    assert_eq!(main("shared.hooks = hooks"), []);
    assert_eq!(main("script.Parent.Fill:Invoke(hooks)"), []);
    assert_eq!(main("setmetatable(hooks, { __newindex = print })"), []);
    // What comes back isn't what "new" makes.
    let chain = "local hooks = {}\nscript.Parent.Touched:Connect(function(part) hooks[part] = Signal.new():Connect(print) end)\nfor _, hook in hooks do\n\thook:Fire()\nend";
    assert_eq!(with_signal(chain), []);
}

#[test]
fn an_object_that_becomes_one_of_another_class() {
    let main = |makes: &str| {
        with_signal(&format!("local Late = setmetatable({{}}, Signal)\nLate.__index = Late\nfunction Late.new()\n\tlocal self = {makes}\n\tself:DisconnectAll()\n\treturn self\nend\nfunction Late:DisconnectAll()\nend\nLate.new()"))
    };
    assert_eq!(main("setmetatable(Signal.new(), Late)"), []);
}

#[test]
fn a_function_that_an_object_gets_when_it_is_made() {
    let signal = SIGNAL.replace(
        "\treturn setmetatable({ all = {} }, Signal)",
        "\tlocal self = setmetatable({ all = {} }, Signal)\n\tfunction self:DisconnectAll() end\n\treturn self",
    );
    let main = "local Signal = require(script.Parent.Signal)\nlocal signal = Signal.new()\nsignal:DisconnectAll()\nsignal:DisconnectAny()";
    assert_eq!(stops(&[("Signal", &signal), ("Main", main)]), [4]);
}

#[test]
fn what_is_in_the_table_or_made_if_it_is_not() {
    let main = |gets: &str, last: &str| {
        with_signal(&format!("local hooks = {{}}\nlocal function wait(id)\n\t{gets}\n\t{last}\nend\nwait(1)\nscript.Parent.Touched:Connect(function(part)\n\tlocal hook = hooks[part]\n\tif hook then hook:DisconnectAll() end\nend)"))
    };
    let twice = "local hook = hooks[id] if not hook then hook = Signal.new() hooks[id] = hook end";
    let once = "local hook = hooks[id] or Signal.new() hooks[id] = hook";
    for gets in [twice, once] {
        assert_eq!(main(gets, "hook:Connect(print)"), [10], "{gets}");
        assert_eq!(main(gets, "hook:Fire()"), [5, 10], "{gets}");
    }
    let other = "local hook = hooks[id] if not hook then hook = script.Parent.Hook:Clone() hooks[id] = hook end";
    assert_eq!(main(other, "hook:Fire()"), []);
}

#[test]
fn another_script_that_gives_more_functions_to_what_it_gets() {
    let main = "local Signal = require(script.Parent.Signal)\nlocal kept = { signal = Signal.new() }\nrequire(script.Parent.Fill)(kept.signal)\nkept.signal:DisconnectAll()";
    let fill = |body: &str| format!("return function(signal)\n\t{body}\nend");
    let with = |body: &str| stops(&[("Signal", SIGNAL), ("Fill", &fill(body)), ("Main", main)]);
    assert_eq!(with("print(signal)"), [4]);
    assert_eq!(with("function signal:DisconnectAll() end"), []);
}

#[test]
fn a_module_with_a_second_class() {
    let signal = SIGNAL.replace(
        "function Signal.new()",
        "local Link = {}\nLink.__index = Link\nlocal function link(signal)\n\treturn setmetatable({ signal = signal }, Link)\nend\nfunction Link:Cut() end\nfunction Signal.new()",
    );
    let main = |call: &str| {
        let source = format!("local Signal = require(script.Parent.Signal)\nlocal signal = Signal.new()\n{call}");
        stops(&[("Signal", &signal), ("Main", &source)])
    };
    assert_eq!(main("signal:DisconnectAll()"), [3]);
    assert_eq!(main("signal:Connect(print)"), []);
    let other = signal.replace("return setmetatable({ all = {} }, Signal)", "return setmetatable({ all = {} }, Link)");
    let source = "local Signal = require(script.Parent.Signal)\nlocal signal = Signal.new()\nsignal:Cut()";
    assert_eq!(stops(&[("Signal", &other), ("Main", source)]), []);
}
