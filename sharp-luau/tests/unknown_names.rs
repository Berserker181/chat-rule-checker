//! Calls of functions that nothing in the whole game has, although nobody knows what they are called on.

use sharp_luau::game::{check, Script};

fn found(all: &[(&str, &str)]) -> Vec<String> {
    let script = |(path, source): &(&'static str, &'static str)| Script {
        name: path.rsplit('.').next(),
        path: Some(path),
        source,
        ..Script::default()
    };
    // The scripts live as long as the test, and it is only a few.
    let all: Vec<(&'static str, &'static str)> =
        all.iter().map(|(path, source)| (&*(*path).to_owned().leak(), &*(*source).to_owned().leak())).collect();
    let scripts: Vec<Script> = all.iter().map(script).collect();
    let tell = |found: &sharp_luau::game::Finding| {
        format!("{} {}:{}", found.rule.name, all[found.place.script].0, found.place.line)
    };
    check(&scripts, &[]).iter().map(tell).collect()
}

const MAIN: &str = "ServerScriptService.Main";
const TOOLS: &str = "ServerScriptService.Tools";
const NEEDS: &str = "local Tools = require(script.Parent.Tools)\n";

fn alone(source: &str) -> Vec<String> {
    found(&[(MAIN, source)])
}
fn is_right(source: &str) {
    assert_eq!(alone(source), [""; 0], "{source}");
}
fn is_wrong(source: &str, line: u32) {
    assert_eq!(alone(source), [format!("failing-line {MAIN}:{line}")], "{source}");
}

#[test]
fn a_misspelled_function_of_every_object() {
    is_wrong("return function(door)\n\treturn door:FindFirstChil(\"Lock\")\nend", 2);
    is_wrong("return function(door)\n\treturn door:GetDescendents()\nend", 2);
    is_wrong("return function(door)\n\treturn door:FindFirstOfClass(\"Tool\")\nend", 2);
    // Roblox only has the short old names in this way: door:findFirstChild(...)
    is_wrong("return function(door)\n\treturn door:findFirstChildOfClass(\"Tool\")\nend", 2);
    is_right("return function(door)\n\treturn door:FindFirstChild(\"Lock\")\nend");
    is_right("return function(door)\n\treturn door:findFirstChild(\"Lock\")\nend");
    is_right("return function(door)\n\treturn door:getChildren()\nend");
    // Another library can have it.
    is_right("return function(node)\n\treturn node:getFullName()\nend");
    is_right("return function(door)\n\treturn door:GetDoors()\nend");
    is_right("return function(copy)\n\treturn copy:GetTag(\"Owner\")\nend");
}

#[test]
fn a_name_that_somebody_uses_in_another_way() {
    is_right(
        "return function(door)\n\tif door.GetChildrens then\n\t\treturn door:GetChildrens()\n\tend\n\treturn nil\nend",
    );
    is_right("return function(door)\n\treturn door:GetChildrens(), \"GetChildrens\"\nend");
    let call = "return function(door)\n\treturn door:GetChildrens()\nend";
    let makes = "local Door = {}\nDoor.__index = Door\nfunction Door:GetChildrens()\n\treturn {}\nend\nreturn Door";
    assert_eq!(found(&[(MAIN, call), (TOOLS, makes)]), [""; 0]);
    let field = "return { GetChildrens = 1 }";
    assert_eq!(found(&[(MAIN, call), (TOOLS, field)]), [""; 0]);
    // It is only called there too.
    let calls = "return function(gate)\n\treturn gate:GetChildrens()\nend";
    assert_eq!(found(&[(MAIN, call), (TOOLS, calls)]).len(), 2);
}

#[test]
fn a_dot_before_a_function_of_every_object() {
    is_wrong("return function(door)\n\treturn door.GetChildren()\nend", 2);
    is_wrong("return function(door)\n\treturn door.Frame.FindFirstChild(\"Lock\")\nend", 2);
    is_wrong("return function(door, name)\n\treturn door.WaitForChild(name)\nend", 2);
    is_wrong("return function(door)\n\tdoor.SetAttribute(\"Open\", true)\nend", 2);
    is_wrong("return function(door)\n\tdoor.SetAttribute(\"Open\", os.clock())\nend", 2);
    // Not every object has these, but nothing else in the game does.
    is_wrong("return function(door)\n\tdoor.PivotTo(CFrame.new(0, 5, 0))\nend", 2);
    is_wrong("return function(event)\n\tevent.FireAllClients(\"Open\")\nend", 2);
    let net = "local Net = require(game.ReplicatedStorage.Net)\nNet.FireAllClients(\"Open\")";
    is_right(net);
    is_right("return function(door)\n\treturn door.GetChildren(door)\nend");
    is_right("return function(door, name)\n\treturn door.FindFirstChild(door, name)\nend");
    is_right("return function(door, other)\n\treturn door.GetChildren(other)\nend");
    is_right("return function(door, other)\n\treturn door.SetAttribute(other, \"Open\")\nend");
    is_right("return function(door, ...)\n\treturn door.WaitForChild(...)\nend");
    // Libraries have these too.
    is_right("return function(casts)\n\tcasts.Destroy()\nend");
    let call = "return function(tree)\n\treturn tree.GetChildren()\nend";
    let own = "local Tree = {}\nfunction Tree.GetChildren()\n\treturn {}\nend\nreturn Tree";
    assert_eq!(found(&[(MAIN, call), (TOOLS, own)]), [""; 0]);
}

#[test]
fn a_function_that_a_module_has_nowhere() {
    let call = format!("{NEEDS}Tools.sharpen(1)");
    let gone = [format!("failing-line {MAIN}:2")];
    // Another function gets the module, and could add something to it.
    let open = "local Tools = { cut = 1 }\nprint(Tools)\nreturn Tools";
    assert_eq!(found(&[(MAIN, &call), (TOOLS, open)]), gone);
    // The name is put into it in a way that somebody can read.
    let loops = "local Tools = {}\nfor _, name in { \"sharpen\", \"cut\" } do\n\tTools[name] = function() end\nend\nreturn Tools";
    assert_eq!(found(&[(MAIN, &call), (TOOLS, loops)]), [""; 0]);
    // Any name leads to something.
    let any = "return setmetatable({}, { __index = function()\n\treturn print\nend })";
    assert_eq!(found(&[(MAIN, &call), (TOOLS, any)]), [""; 0]);
    // It stands in for something of Roblox.
    let table = "local Tools = {}\nsetmetatable(Tools, { __index = table })\nreturn Tools";
    let creates = format!("{NEEDS}Tools.create(1)");
    assert_eq!(found(&[(MAIN, &creates), (TOOLS, table)]), [""; 0]);
    let made = "return PluginManager()";
    assert_eq!(found(&[(MAIN, &call), (TOOLS, made)]), [""; 0]);
    // It takes everything from a module that isn't there.
    let more = "local Tools = {}\nfor name, value in require(game.ServerStorage.Kit) do\n\tTools[name] = value\nend\nreturn Tools";
    assert_eq!(found(&[(MAIN, &call), (TOOLS, more)]), [""; 0]);
    let asks = format!("{NEEDS}if Tools.sharpen then\n\tTools.sharpen(1)\nend");
    assert_eq!(found(&[(MAIN, &asks), (TOOLS, open)]), [""; 0]);
}

#[test]
fn a_function_that_a_module_calls_in_itself() {
    let own = "local Tools = {}\nfunction Tools.cut()\n\treturn Tools.sharpen()\nend\nreturn Tools";
    assert_eq!(found(&[(TOOLS, own)]), [format!("failing-line {TOOLS}:3")]);
    let itself = "local Tools = {}\nTools.__index = Tools\nfunction Tools.new()\n\treturn setmetatable({}, Tools)\nend\nfunction Tools:cut()\n\treturn self:sharpen()\nend\nreturn Tools";
    assert_eq!(found(&[(TOOLS, itself)]), [format!("failing-line {TOOLS}:7")]);
    let frozen = "local Tools = { cut = table.pack(1) }\nreturn table.freeze(Tools)";
    assert_eq!(found(&[(TOOLS, frozen)]), [""; 0]);
    let there = "local Tools = {}\nfunction Tools.cut()\n\treturn Tools.sharpen()\nend\nfunction Tools.sharpen() end\nreturn Tools";
    assert_eq!(found(&[(TOOLS, there)]), [""; 0]);
}

#[test]
fn a_property_of_a_new_object_of_any_class() {
    is_wrong(
        "return function(class)\n\tlocal part = Instance.new(class)\n\tpart.CanColide = false\n\treturn part\nend",
        3,
    );
    is_wrong(
        "return function(class)\n\tlocal part = Instance.new(class or \"Part\")\n\tpart.CanColide = false\nend",
        3,
    );
    is_right(
        "return function(class)\n\tlocal part = Instance.new(class)\n\tpart.CanCollide = false\n\treturn part\nend",
    );
    is_right("return function(class)\n\tlocal part = Instance.new(class)\n\treturn part:FindFirstChild(\"Lid\")\nend");
}

const DOOR: &str = "local Door = {}
Door.__index = Door
function Door.new()
\treturn setmetatable({ size = 1 }, Door)
end
function Door:open()
\treturn self.size
end
local door = Door.new()
";

#[test]
fn an_object_of_a_class_in_the_same_script() {
    is_right(&format!("{DOOR}print(door:open())"));
    is_wrong(&format!("{DOOR}print(door:sharpen())"), 10);
    // Somebody asks for it, or gives it.
    is_right(&format!("{DOOR}if door.sharpen then\n\tdoor:sharpen()\nend"));
    is_right(&format!("{DOOR}door.sharpen = print\ndoor:sharpen()"));
    // It isn't only one class.
    is_right(&format!("{DOOR}door = workspace.Door\ndoor:GetPivot()"));
    // A function answers for every name.
    is_right(&format!("{DOOR}setmetatable(Door, {{ __index = function() return print end }})\ndoor:sharpen()"));
    let own =
        "local Door = {}\nDoor.__index = Door\nfunction Door:open()\n\tself:sharpen()\nend\nreturn { door = Door }";
    is_wrong(own, 4);
    assert_eq!(found(&[(MAIN, own), (TOOLS, "return { sharpen = 1 }")]), [""; 0]);
}

#[test]
fn a_class_that_another_script_makes_something_cleverer_of() {
    let class = "local Tools = {}
Tools.__index = Tools
function Tools.new()
\treturn setmetatable({}, Tools)
end
function Tools:open()
\tself:sharpen()
end
return Tools";
    let plain = format!("{NEEDS}Tools.new():open()");
    assert_eq!(found(&[(MAIN, &plain), (TOOLS, class)]), [format!("failing-line {TOOLS}:7")]);
    let clever = format!(
        "{NEEDS}local Clever = {{ __index = function(_, name) return Tools[name] or print end }}\nsetmetatable({{}}, Clever):open()"
    );
    assert_eq!(found(&[(MAIN, &clever), (TOOLS, class)]), [""; 0]);
}

#[test]
fn a_name_that_another_script_gives_to_a_function() {
    let main = "return function()\n\tdebugPrint(\"on\")\nend";
    let start = "local start = require(script.Parent.Main)\n";
    let runs = |names: &str| {
        let script = format!("{start}{names}");
        found(&[(MAIN, main), (TOOLS, script.as_str())])
    };
    let wrong = [format!("failing-line {MAIN}:2")];
    assert_eq!(
        runs("local names = getfenv(start)\nnames[\"debugPrint\"] = print\nsetfenv(start, names)\nstart()"),
        [""; 0]
    );
    assert_eq!(runs("setfenv(start, { debugPrint = print })()"), [""; 0]);
    assert_eq!(runs("getfenv(start).debugPrint = print\nstart()"), [""; 0]);
    assert_eq!(runs("local names = getfenv(start)\nfunction names.debugPrint() end\nstart()"), [""; 0]);
    // It gives something else, or only a table has the name.
    assert_eq!(runs("setfenv(start, { debugWarn = print })()"), wrong);
    assert_eq!(runs("local names = { debugPrint = print }\nstart(names)"), wrong);
    assert_eq!(runs("local debugPrint = print\nsetfenv(start, { print = debugPrint })()"), wrong);
    assert_eq!(runs("local names = { debugPrint = print }\nstart(getfenv(1).print, names)"), wrong);
    // Calling it doesn't give it.
    assert_eq!(runs("local names = getfenv(start)\nnames.debugWarn = print\ndebugPrint()\nstart()"), wrong);
}

/// Some programs run scripts in the games of others, and give them more functions than Roblox does, all of them together.
#[test]
fn functions_that_only_other_programs_have() {
    let saves = "return function(name)\n\twritefile(name, \"1\")\n\treturn readfile(name)\nend";
    let loads = "return function(url)\n\treturn game:HttpGet(url)\nend";
    let wrong = |lines: &[u32]| lines.iter().map(|line| format!("failing-line {MAIN}:{line}")).collect::<Vec<_>>();
    // Nobody knows about it here.
    assert_eq!(alone(saves), wrong(&[2, 3]));
    assert_eq!(alone(loads), wrong(&[2]));
    // Whoever asks for one of them knows that the others can be missing too.
    is_right(&format!("local can = typeof(isfile) == \"function\"\n{saves}"));
    let asks = "return { save = if setclipboard then setclipboard else print }";
    assert_eq!(found(&[(MAIN, saves), (TOOLS, asks)]), [""; 0]);
    assert_eq!(found(&[(MAIN, loads), (TOOLS, asks)]), [""; 0]);
    let part = "return function(can)\n\tif not can.writefile then return end\n\tcan.writefile(\"a\", \"1\")\nend";
    assert_eq!(found(&[(MAIN, loads), (TOOLS, part)]), [""; 0]);
    // A list of such names is for finding cheats, and calling another one asks nothing.
    let list = "return { \"writefile\", \"getgenv\", \"isfile\" }";
    assert_eq!(found(&[(MAIN, saves), (TOOLS, list)]), wrong(&[2, 3]));
    let calls = "return function(text)\n\tsetclipboard(text)\nend";
    assert_eq!(found(&[(MAIN, saves), (TOOLS, calls)]).len(), 3);
    // Every other mistake stays one.
    let other = "return function(name)\n\twritfile(name)\n\tInstance.New(name)\nend";
    assert_eq!(found(&[(MAIN, other), (TOOLS, asks)]), wrong(&[2, 3]));
}
