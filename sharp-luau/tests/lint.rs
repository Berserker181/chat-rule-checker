//! Every rule finds what it is for, and leaves correct code alone.

use sharp_luau::diag::Severity::{self, Error, Warning};
use sharp_luau::lint::{check, RULES};

const FINDS: &[(&str, Severity, &str)] = &[
    ("Syntax", Error, "local x = = 1"),
    ("Syntax", Error, "if x then print(1)"),
    ("TypeMismatch", Error, "local x = nil print(x.y)"),
    ("TypeMismatch", Error, "print('a' + 1)"),
    ("TypeMismatch", Error, "print('score: ' .. true)"),
    ("TypeMismatch", Error, "local n = 5 n()"),
    ("TypeMismatch", Error, "for _, part in workspace do print(part) end"),
    ("TypeMismatch", Error, "for _, part in pairs(workspace) do print(part) end"),
    ("TypeMismatch", Error, "Instance.new('Part').Size = UDim2.new()"),
    ("TypeMismatch", Error, "Instance.new('TextLabel').Font = Font.new('rbxasset://fonts/families/Nunito.json')"),
    ("TypeMismatch", Error, "Instance.new('Part').Material = Color3.new()"),
    ("TypeMismatch", Error, "Instance.new('Part').Material = true"),
    ("TypeMismatch", Error, "print(Vector3.new() + 1)"),
    ("TypeMismatch", Error, "print(1 < 'a')"),
    ("TypeMismatch", Error, "Instance.new('Part').Changed:Connect(function(name) print(name >= 3) end)"),
    (
        "TypeMismatch",
        Error,
        "return function(x) if x:IsA('Model') then x.Changed:Connect(function(name) print(name >= 3) end) end end",
    ),
    ("TypeMismatch", Error, "Instance.new('IntValue').Changed:Connect(function(new) print(new >= '3') end)"),
    ("TypeMismatch", Warning, "print(#'a' == 'a')"),
    ("UnknownGlobal", Error, "pritn('hi')"),
    ("UnknownGlobal", Error, "helper() local function helper() end helper()"),
    ("UnknownGlobal", Warning, "print(speed)"),
    ("AskedInVain", Warning, "local function go(door) print(door) end if door then go(door) end"),
    ("UnknownMember", Error, "print(math.flor(1.5))"),
    ("UnknownMember", Error, "print(Enum.Material.Wod)"),
    ("UnknownMember", Error, "local States = Enum.PlaybackState return function(x) return x == States.Canceled end"),
    ("UnknownMember", Error, "Instance.new('Part').Colour = nil"),
    ("UnknownMember", Error, "workspace:GetChildern()"),
    ("UnknownMember", Warning, "return function(model) model:FindFirstChlid('x') end"),
    ("UnknownType", Error, "print(game:GetService('Playrs'))"),
    ("UnknownType", Error, "print(Instance.new('Prat'))"),
    ("UnknownType", Error, "print(Instance.new('Players'))"),
    ("UnknownType", Warning, "print(type(1) == 'nubmer')"),
    ("UnknownType", Warning, "return function(x) return typeof(x) == 'Part' end"),
    ("ReadOnlyMember", Error, "Instance.new('Part').Position.X = 5"),
    ("ReadOnlyMember", Error, "Instance.new('Part').ClassName = 'x'"),
    ("ArgumentCount", Error, "table.insert({})"),
    ("ArgumentCount", Error, "table.insert({}, string.gsub(game.Name, 'a', ''))"),
    ("ArgumentCount", Error, "table.insert({}, game.Name:gsub('a', ''))"),
    ("ArgumentCount", Warning, "local function f(a) return a end f(1, 2)"),
    (
        "FailingCall",
        Error,
        "local function first(name) return ({ Bow = {} })[string.lower(name)].Name end print(first('Bow'))",
    ),
    ("FormatString", Error, "print(string.format('%d %d', 1))"),
    ("FormatString", Error, "print(('%y'):format(1))"),
    ("FormatString", Error, "print(string.find('x', '[a'))"),
    ("CallbackResult", Error, "local function go() end workspace.ChildAdded:Connect(go())"),
    ("CallbackResult", Error, "local function go() end task.spawn(go())"),
    ("MethodCall", Error, "Instance.new('Part').Destroy()"),
    ("MethodCall", Error, "Instance.new('Part'):Touched()"),
    ("MethodCall", Warning, "local M = {} function M:go() end M.go()"),
    ("MethodCall", Warning, "local M = {} function M.go(speed) return speed end M:go()"),
    ("InfiniteLoop", Error, "while true do end"),
    ("UninitializedLocal", Warning, "local x print(x)"),
    ("InfiniteLoop", Error, "local n = 0 while 1 == 1 do n += 1 end"),
    ("InfiniteLoop", Error, "local n = 0 while true do for i = 1, 3 do if i == n then break end end n += 1 end"),
    ("InfiniteLoop", Error, "local n, on = 0, true while on do n += 1 end"),
    ("InfiniteLoop", Error, "local n = 0 repeat n += 1 if false then task.wait() end until false"),
    ("InfiniteLoop", Error, "local n = 0 while true do n += 1 do continue end task.wait() end"),
    ("UninitializedLocal", Warning, "local x print(x) x = 1 print(x)"),
    ("AlwaysTrue", Warning, "return function(x) if x == 'a' or 'b' then print(x) end end"),
    ("AlwaysTrue", Warning, "return function(x) if x ~= 1 or x ~= 2 then print(x) end end"),
    (
        "AlwaysTrue",
        Warning,
        "return function(x) if x.Kind ~= Enum.KeyCode.A or x.Kind ~= Enum.KeyCode.B then print(x) end end",
    ),
    (
        "MisspelledField",
        Warning,
        "local D = {} D.__index = D function D.new() local self = setmetatable({}, D) self._initial = 1 return self end \
         function D:get() return self._inital end return D",
    ),
    ("ComparisonPrecedence", Warning, "return function(x) return not x == 1 end"),
    ("MisleadingAndOr", Warning, "return function(x) return x and false or 1 end"),
    ("MisleadingAndOr", Warning, "return function(stop) return (stop + 1) or 1 end"),
    ("MisleadingAndOr", Warning, "return function(list) return #list or 0 end"),
    ("MisleadingAndOr", Warning, "return function(name) return 'Hello ' .. name or 'you' end"),
    ("MisleadingAndOr", Warning, "return function(x) return type(x) == ('table' or 'userdata') end"),
    ("MisleadingAndOr", Warning, "return function(x) return x.Value ~= (1 or 2) end"),
    ("MisleadingAndOr", Warning, "return function(x) return x.KeyCode == (Enum.KeyCode.A or Enum.KeyCode.B) end"),
    ("MisleadingAndOr", Warning, "return function(x) return x:FindFirstChild('Gui' and #x.Gui:GetChildren() > 0) end"),
    ("MisleadingAndOr", Warning, "return function(x) return (`{x}f` or '%.3f'):format(1) end"),
    ("DuplicateCondition", Warning, "return function(x) if x == 1 then print(1) elseif x == 1 then print(2) end end"),
    ("DuplicateFunction", Warning, "local M = {} function M.a() end function M.a() end return M"),
    ("DuplicateLocal", Warning, "local a, a = 1, 2 print(a)"),
    ("LocalShadow", Warning, "local x if math.random() > 0.5 then local x = 1 print(x) end print(x)"),
    ("TableLiteral", Warning, "return { a = 1, a = 2 }"),
    ("TableLiteral", Warning, "return { 'x', [1] = 2 }"),
    ("ForRange", Warning, "for i = 10, 1 do print(i) end"),
    ("ForRange", Warning, "return function(t) for i = #t, 1 do print(i) end end"),
    ("ForRange", Error, "for i = 1, 2, 0 do print(i) end"),
    ("UnbalancedAssignment", Warning, "local a, b = 1 print(a, b)"),
    ("SelfAssignment", Warning, "local a = 1 a = a print(a)"),
    ("UnreachableCode", Warning, "while true do task.wait() end print(1)"),
    ("UnreachableCode", Warning, "local n = 0 while 1 == 1 do task.wait() n += 1 end print(n)"),
    ("UnreachableCode", Warning, "repeat task.wait() until false print(1)"),
    ("UnreachableCode", Warning, "return function(x) if x then return 1 else error('no') end print(x) end"),
    ("ImpossibleCondition", Warning, "return function(x) if not x then return end if x == nil then print(1) end end"),
    (
        "ImpossibleCondition",
        Warning,
        "return function(x) if type(x) == 'number' and type(x) == 'string' then print(1) end end",
    ),
    (
        "ImpossibleCondition",
        Warning,
        "return function(x) if x == nil then return 1 elseif x ~= nil then return 2 else return 3 end end",
    ),
    ("ImplicitReturn", Warning, "return function(x) if x then return 1 end end"),
    ("ImplicitReturn", Warning, "return function(list) for _, x in list do if x.ok then return x end end end"),
    ("GlobalUsedAsLocal", Warning, "return function() count = 1 print(count) end"),
    ("BuiltinGlobalWrite", Warning, "print = 1"),
    ("DeprecatedGlobal", Warning, "wait(1)"),
    ("DeprecatedApi", Warning, "workspace.ChildAdded:connect(print)"),
    ("DeprecatedApi", Warning, "print(table.getn({}))"),
    ("UnusedResult", Warning, "('x'):upper()"),
    ("LocalUnused", Warning, "local x = 1"),
    ("LocalUnused", Warning, "local x = 1 x = 2"),
    ("FunctionUnused", Warning, "local function f() end"),
    ("ImportUnused", Warning, "local m = require(script.Parent)"),
    ("Syntax", Error, "if local a, b = f() then print(a, b) end"),
    ("Syntax", Error, "if local x then print(x) end"),
    ("Syntax", Error, "if const x = 1 then x = 2 end"),
    ("Syntax", Error, "type Bag = { [string]: number, [number]: string }"),
    ("Syntax", Error, "type Bag = { read [string]: number, write [string]: number }"),
    ("Syntax", Error, "type Pair = { number, string }"),
    ("Syntax", Error, "type Bag = { Name: string, number }"),
    ("Syntax", Error, "type List<> = { number }"),
    ("Syntax", Error, "type List<T,> = { T }"),
    ("Syntax", Error, "type List<T = number, U> = { T }"),
    ("Syntax", Error, "type Call<T..., U> = (T...) -> U"),
    ("Syntax", Error, "local x: Map<string,> = {}"),
    ("Syntax", Error, "local x: (number,) -> () = print"),
    ("Syntax", Error, "local x: (...number, string) -> () = print"),
    ("Syntax", Error, "local x: typeof = 1"),
    ("Syntax", Error, "local x: Model & Part | nil = nil"),
    ("Syntax", Error, "local x: Model & Part? = nil"),
    ("Syntax", Error, "const function f() end f = nil"),
    ("Syntax", Error, "do export local x = 1 end"),
    ("Syntax", Error, "local function f() export local x = 1 end f()"),
    ("Syntax", Error, "export local x = 1 export function x() end"),
    ("Syntax", Error, "export local x = 1 return x"),
    ("Syntax", Error, "if game then return end export local x = 1"),
    ("Syntax", Error, "export local function f() end"),
    ("Syntax", Error, "export const function f() end"),
    ("Syntax", Error, "export function f() end f = nil"),
    ("Syntax", Error, "export const x"),
    ("ImpossibleCondition", Warning, "local function go(x) if x then print(x) end end go(nil)"),
    ("UnknownGlobal", Warning, "if local x = workspace:FindFirstChild('x') then print(x) else print(x) end"),
    ("LocalUnused", Warning, "if local x = workspace:FindFirstChild('x') then print(1) end"),
    ("CommentDirective", Warning, "--!nolint LocalUnusd"),
];

/// Somebody will correct a loop that never ends, so what comes after it is looked at too.
#[test]
fn looks_past_a_loop_that_never_ends() {
    let loops = "local n = 0\nwhile true do n += 1 end\nlocal on = true\nwhile on do n += 1 end\nlocal x\nprint(x.a)";
    let found = check(loops.as_bytes());
    let errors: Vec<_> = found.iter().filter(|one| one.severity == Error).map(|one| one.rule).collect();
    assert_eq!(errors, ["InfiniteLoop", "InfiniteLoop", "TypeMismatch"], "{found:#?}");
    // But nobody will correct a "return".
    let found = check(b"do return end\nlocal n = 0\nwhile true do n += 1 end");
    assert!(found.iter().all(|one| one.severity == Warning), "{found:#?}");
}

/// Fields of a class that nothing sets, while the class has one with nearly the same name.
#[test]
fn a_field_under_a_wrong_name() {
    let told = |source: &str| -> Vec<String> {
        let found = check(source.as_bytes()).into_iter().filter(|one| one.rule == "MisspelledField");
        found.map(|one| one.message).collect()
    };
    let start = "local Door = {}\nDoor.__index = Door\n";
    let new =
        "function Door.new(part)\n\tlocal self = setmetatable({}, Door)\n\tself.part = part\n\tself._routes = {}\n\t\
               self.config = part.Name\n\treturn self\nend\n";
    let says = |code: &str, name: &str, meant: &str| {
        let source = format!("{start}{new}{code}\nreturn Door");
        let found = told(&source);
        let words = [format!("'{name}'"), format!("did you mean '{meant}'?")];
        assert!(found.len() == 1 && words.iter().all(|word| found[0].contains(word)), "{source}: {found:#?}");
    };
    // Another underscore, another capital, two swapped letters, one too many.
    says("function Door:add(route)\n\ttable.insert(self.__routes, route)\nend", "__routes", "_routes");
    says("function Door:add(route)\n\ttable.insert(self.routes, route)\nend", "routes", "_routes");
    says("function Door:name()\n\treturn self.Part.Name\nend", "Part", "part");
    says("function Door:name()\n\treturn self.confgi .. 'x'\nend", "confgi", "config");
    says("function Door:name()\n\treturn self.configg\nend", "configg", "config");
    // The function of an object, of the class, and one that is handed over.
    says("function Door:open()\nend\nfunction Door:use()\n\tself:Open()\nend", "Open", "open");
    says("function Door.parseText()\nend\nDoor.all = { Door.new(Door.praseText()) }", "praseText", "parseText");
    says(
        "function Door:register(x)\n\tprint(self, x)\nend\nfunction Door:use()\n\tpcall(self.regsiter, self, 1)\nend",
        "regsiter",
        "register",
    );
    // The object comes from a table of its own, and gets its functions there.
    let own = "function Door.new(part)\n\tlocal self = { _types = part }\n\tsetmetatable(self, Door)\n\t\
               function self:get()\n\t\treturn self.types\n\tend\n\treturn self\nend\nreturn Door";
    assert_eq!(told(&format!("{start}{own}")).len(), 1);
    // Another object of the script has a field of this name.
    says("function Door:name()\n\treturn self.Part.Name .. workspace.Part.Name\nend", "Part", "part");

    let silent = |source: &str| assert_eq!(told(source), Vec::<String>::new(), "{source}");
    let clean = |code: &str| silent(&format!("{start}{new}{code}\nreturn Door"));
    // Another word, not another letter.
    clean("function Door:sum()\n\tself.tileW = 1\n\tself.d_open = 1\n\treturn self.tileX + self.o_open\nend");
    clean("function Door:setState(x)\n\tprint(self, x)\nend\nfunction Door:use()\n\treturn self:getState()\nend");
    // A function is no value, and the other way round.
    clean("function Door:Debug()\n\tif self.debug then print(1) end\nend");
    clean("function Door:action(x)\n\tprint(self, x)\nend\nfunction Door:use()\n\treturn #self.actions\nend");
    // Something else can set it.
    clean("function Door:fill(all)\n\tfor name, one in all do self[name] = one end\n\treturn self.Part\nend");
    clean("function Door:name()\n\treturn self.Part\nend\nfunction Door.__index(self, name)\n\treturn name\nend");
    clean("function Door:name()\n\treturn self.Part\nend\nprint('Part')");
    clean("function Door:name()\n\treturn self.Part\nend\nreturn function(door) door.Part = 1 end");
    // The class or its object is built on something that this script doesn't say.
    let rest = "Door.__index = Door\nfunction Door.new()\n\tlocal self = setmetatable({}, Door)\n\t\
                self._shown = 1\n\treturn self\nend\nfunction Door:get()\n\treturn self.shown\nend\nreturn Door";
    for made in ["Base:Extend('Door')", "setmetatable({}, Base)", "setmetatable({}, { __index = Base })", "Base"] {
        silent(&format!("local Base = require(script.Base)\nlocal Door = {made}\n{rest}"));
    }
    assert_eq!(told(&format!("local Door = setmetatable({{}}, {{ __call = print }})\n{rest}")).len(), 1);
    silent(&format!("local Base = require(script.Base)\nlocal Door = {{}}\nsetmetatable(Door, Base)\n{rest}"));
    let of_base = rest.replace("setmetatable({}", "setmetatable(Base.new()");
    silent(&format!("local Base = require(script.Base)\nlocal Door = {{}}\n{of_base}"));
    // What is built on it can set it as well.
    silent(&format!("local Door = {{}}\nlocal Gate = setmetatable({{}}, {{ __index = Door }})\nprint(Gate)\n{rest}"));
    let child = "local Gate = {}\nGate.__index = Door\nprint(Gate)\nreturn Door";
    silent(&format!("local Door = {{}}\n{}", rest.replace("return Door", child)));
}

/// A text is never nil, so nothing chooses between two of them.
#[test]
fn a_choice_between_two_texts() {
    let told = |code: &str| -> Vec<String> {
        let source = format!("return function(x, y)\n\treturn {code}\nend");
        check(source.as_bytes()).into_iter().map(|one| format!("{} {}", one.rule, one.message)).collect()
    };
    for (code, words) in [
        ("x.ClassName ~= ('Script' or 'LocalScript' or 'ModuleScript')", "compare with each one"),
        ("x.Value == (1 or 2)", "compare with each one"),
        ("(Enum.KeyCode.A or Enum.KeyCode.B) == x", "compare with each one"),
        ("x:IsA('Part' or 'MeshPart')", "the value after 'or' is never used"),
        ("x:FindFirstChild('Gui' and x.Gui.Enabled)", "only the value after 'and' counts"),
    ] {
        let found = told(code);
        assert!(
            matches!(&found[..], [one] if one.starts_with("MisleadingAndOr") && one.contains(words)),
            "{code}: {found:?}"
        );
    }
    for code in [
        "x and 'Script' or 'LocalScript'",
        "x.ClassName == (y or 'Script')",
        // Numbers and tables that somebody put in front to try something.
        "(15 or y) + 1",
        "1 and 2",
        "(10 or 2) == 10",
        // Two texts say nothing about what was meant.
        "x and y or 'All' and 'Every'",
    ] {
        assert_eq!(told(code), Vec::<String>::new(), "{code}");
    }
}

/// Names that a script asks for, although it only has them in another place.
#[test]
fn a_name_that_is_asked_for_in_vain() {
    let told = |source: &str| -> Vec<(Severity, u32, String)> {
        let lines = sharp_luau::diag::LineMap::new(source.as_bytes());
        let found = check(source.as_bytes()).into_iter().filter(|one| one.rule == "AskedInVain");
        found.map(|one| (one.severity, lines.line(one.span.start), one.message)).collect()
    };
    let says = |source: &str, line: u32, words: &str| {
        let found = told(source);
        assert!(
            matches!(&found[..], [(Warning, at, message)] if *at == line && message.contains(words)),
            "{source}: {found:#?}"
        );
    };
    let use_it = "local function heal(human)\n\thuman.Health = 100\nend\nworkspace.ChildAdded:Connect(heal)\n";
    says(&format!("{use_it}if human then\n\theal(human)\nend"), 5, "a parameter of the function on line 1");
    says(
        &format!("{use_it}for _, one in workspace:GetChildren() do\n\tif one == human then break end\nend"),
        6,
        "human",
    );
    says(
        "local function get(level)\n\treturn level\nend\nlocal use = { level = level or 6 }\nreturn { get, use }",
        4,
        "level",
    );
    // Its declaration comes later.
    says(
        "local function stop()\n\tif not isOn then return end\n\tprint(1)\nend\nlocal isOn = true\nprint(isOn, stop)",
        2,
        "comes later",
    );
    // The function can't see the variable that its own line makes.
    says(
        "local touched = workspace.ChildAdded:Connect(function()\n\tif touched then print(1) end\nend)\nprint(touched)",
        2,
        "only exists after that statement",
    );
    // A wrong letter.
    says(
        "return function(unsafe, size)\n\tif not unasfe and size > 5 then return unsafe end\n\treturn size\nend",
        2,
        "did you mean 'unsafe'?",
    );
    says("return function()\n\tlocal freeMouse = workspace:GetAttribute('Free')\n\tprint(freeMouse)\n\treturn freemouse or 1\nend", 4, "did you mean 'freeMouse'?");
    says(
        "return function(level, last)\n\tif not levels or last > 5 then return level end\n\treturn 1\nend",
        2,
        "did you mean 'level'?",
    );
    // Each place that asks is wrong, and what only runs with the name isn't told again.
    let twice = "local function show(frame) print(frame) end\nreturn function()\n\tif frame and frame.Parent then show(frame) end\n\tif frame and frame.Visible then show(frame) end\nend";
    assert_eq!(told(twice).iter().map(|one| one.1).collect::<Vec<_>>(), [3, 4], "{:#?}", told(twice));
}

/// Correct code that looks a little like the mistakes above.
const CLEAN: &[&str] = &[
    "",
    // Nothing here is unused: other scripts can have it.
    "export local price, name = 5, 'Sword'\nexport const limit = 5\nexport function buy() return price end",
    "@native export function f() end",
    // Others can call it with something else.
    "export function go(x) if x then print(x) end end go(nil)",
    "export type Item = { name: string }\nreturn {}",
    "local export = 1\nexport += 1\nprint(export)",
    "type Bag<T = number, U... = ...number> = { read [string]: T, [\"Size\"]: number, read: string }\nreturn {} :: Bag<>",
    "local x: ((Model & Part) | nil, ...number) -> () = print\nx()",
    "local x = nil\nif x == nil then x = {} end\nprint(x.y)",
    "print('5' + 1, 'a' .. 1, #'a', #{})",
    "for _, part in workspace:GetChildren() do print(part) end",
    "for key, value in { a = 1 } do print(key, value) end",
    "local part = Instance.new('Part')\npart.Position += Vector3.new(0, 1, 0)\npart.Parent = workspace",
    "local part = Instance.new('Part')\npart.Touched:Connect(function(hit) print(hit.Name) end)",
    // "Changed" gives the name of a property, but the new value if the thing is a NumberValue.
    "script.Parent:WaitForChild('Hits').Changed:Connect(function(new) print(new >= 3, new.Name, new:Foo()) end)",
    "return function(x) if x:IsA('ValueBase') then x.Changed:Connect(function(new) print(new >= 3) end) end end",
    "local part = workspace.Map.Door\npart.Colour = 1\npart:Open()",
    "print(Vector3.new(1, 2, 3) * 2, 2 * Vector3.new())",
    "print(Enum.Material.Wood, Enum.KeyCode.E.Name, Enum.KeyCode:GetEnumItems())",
    "local Players = game:GetService('Players')\nprint(Players.LocalPlayer.Character.Humanoid.Health)",
    "function later() print(1) end\nlater()",
    "local go\nlocal function other() go() end\nfunction go() other() end\ngo()",
    "local function make() return function() end end\nworkspace.ChildAdded:Connect(make())",
    "print(string.format('%d%%', 5), ('%s'):format('x'), string.format('%s %s', table.unpack({ 1, 2 })))",
    "print(string.find('a[b', '[', 1, true), ('x'):gsub('%[(%d+)%]', '%1'))",
    "while true do\n\ttask.wait(1)\nend",
    "while true do\n\tif math.random() > 0.5 then break end\nend\nprint('done')",
    "return function(x) return x ~= x end",
    "return function(x) return not (x == 1), x and x.y or nil end",
    "return function(x) if x == 'a' or x == 'b' then return 1 end return 2 end",
    // Each of these can be nil or false.
    "return function(x, y) return x and #x or 0, tonumber(x) or 0, (x or 1) + 1, x:match('a') or y, -(x or 1) end",
    "for i = 10, 1, -1 do print(i) end",
    "return function(t) for i = #t, 1, -1 do print(i) end end",
    "local M = {}\nfunction M:go() return self end\nfunction M.new(class) return class end\nM:go()\nM.go(M)\nM:new()\nreturn M",
    "local a, b = math.modf(1.5)\nlocal c, d = nil\nprint(a, b, c, d)",
    "return function(x)\n\tif x then\n\t\terror('no')\n\tend\n\tprint(x)\nend",
    "return function()\n\terror('not made yet')\n\treturn nil\nend",
    "local _unused = 1\nfor i, _ in {} do print(i) end",
    "local success, result = pcall(function() return 1 end)\nprint(success, result)",
    "describe('x', function() it('y', function() expect(1).to.equal(1) end) end)",
    "('x'):gsub('.', print)",
    "getfenv().anything = 1\nprint(anything)",
    "--!nolint LocalUnused\nlocal x = 1",
    "--!strict\n--!nolint\nlocal x = pritn",
    "type A = { b: number }\nlocal a: A = { b = 1 }\nprint(a.b :: any, `{a.b}`)",
    "print(typeof(1) == 'Instance', type({}) == 'table')",
    // Every path returns, and so does one that can't come to its end.
    "return function(x) if x then return 1 else return 2 end end",
    "return function(x) if x then return 1 end error('no') end",
    "return function(x) while true do if x() then return 1 end task.wait() end end",
    "return function(x) if x then return end print(x) end",
    "return function(x) if x then return nil end print(x) end",
    // Whoever changes these does it on purpose.
    "local DEBUG = false\nif DEBUG then print('debug') end",
    "local on = true\nwhile on do task.wait() end",
    // Somebody may change it in the meantime.
    "local on = true\nworkspace.ChildAdded:Connect(function() on = false end)\nwhile on do task.wait() end\nprint('off')",
    "local last\nreturn function(x)\n\tif last == nil then last = x end\n\treturn last\nend",
    "local best\nfor _, x in { 1, 2 } do\n\tif best == nil or x > best then best = x end\nend\nprint(best)",
    "local x\nif math.random() > 0.5 then x = 1 end\nprint(x)",
    "while true do\n\tfor i = 1, 3 do\n\t\tif i == 2 then break end\n\tend\n\ttask.wait()\nend",
    // Roblox turned these on for everyone on 2026-12-02.
    "local function find() return workspace:FindFirstChild('x') end\nif local x = find() then print(x) elseif local y = find() then print(y) end",
    "local list = { 1, 2 }\nwhile local item: number? = table.remove(list) do\n\tprint(item)\nend",
    "if const door = workspace:FindFirstChild('Door') then print(door) else print('none') end",
    "local name = if local x = workspace:FindFirstChild('x') then x.Name elseif const y = game.Name then y else 'none'\nprint(name)",
    "local label = Instance.new('TextLabel')\nlabel.Font = Enum.Font.Arial\nlabel.Font = 'Arial'\nlabel.Font = 3\nlabel.FontFace = Font.fromName('Arial')",
    "local States = Enum.PlaybackState\nprint(States.Playing, States:GetEnumItems(), States.FromName)",
    "local States = Enum.PlaybackState\nif game.Name == 'x' then States = { Canceled = 1 } :: any end\nprint(States.Canceled)",
    "local list = {}\ntable.insert(list, (string.gsub(game.Name, 'a', '')))\ntable.insert(list, 1, (game.Name:gsub('a', '')))\nprint(list)",
    "local const = 1\nif const then print(const) end\nwhile const == 2 do task.wait() end",
    // These look for what another program has.
    "local cloneref = cloneref or function(object) return object end\nprint(cloneref(workspace))",
    "local ProtectGui = protectgui or function() end\nProtectGui(script.Parent)",
    "local frequest, copy = request or print, setclipboard or print\nprint(frequest, copy)",
    "local function makeFolder(name)\n\tif type(makefolder) == 'function' then makefolder(name) end\nend\nmakeFolder('a')",
    "if saveinstance then saveinstance() end\nlocal function save(instance) print(instance) end\nsave(1)",
    "if lib and lib.get then print(lib.get()) end\nlocal function find(lab) return lab end\nprint(find(1))",
    "return function(Player) if Players then print(Players.LocalPlayer == Player) end end",
];

#[test]
fn finds_mistakes() {
    for (rule, severity, source) in FINDS {
        let found = check(source.as_bytes());
        assert!(found.iter().any(|d| d.rule == *rule && d.severity == *severity), "{rule} in {source}: {found:#?}");
        for diagnostic in &found {
            assert!(
                diagnostic.span.start <= diagnostic.span.end && diagnostic.span.end as usize <= source.len(),
                "{source}"
            );
        }
    }
}

#[test]
fn tests_and_code_use_the_listed_rules() {
    // What "--tidy" adds has its own tests, in simpler.rs.
    for (rule, _) in RULES.iter().filter(|(rule, _)| *rule != "SimplerCode") {
        assert!(FINDS.iter().any(|(tested, ..)| tested == rule), "no test for {rule}");
    }
    for (_, _, source) in FINDS {
        for diagnostic in check(source.as_bytes()) {
            assert!(RULES.iter().any(|(rule, _)| *rule == diagnostic.rule), "{} is not listed", diagnostic.rule);
        }
    }
}

#[test]
fn leaves_correct_code_alone() {
    for source in CLEAN {
        let found = check(source.as_bytes());
        assert!(found.is_empty(), "{source}: {found:#?}");
    }
}

#[test]
fn reports_every_syntax_error_at_its_place() {
    let source = "local a = \nprint(a)\nlocal function f(\nend\nlocal b = 1 +\nreturn b";
    let found = check(source.as_bytes());
    assert!(found.len() >= 2, "{found:#?}");
    assert!(found.iter().all(|d| d.rule == "Syntax" && d.severity == Error), "{found:#?}");
}

/// The same answers as those of official Luau: what counts is the line on which the text ends.
#[test]
fn a_call_goes_on_behind_a_text_over_several_lines() {
    let is_ambiguous = |source: &str| {
        let found = check(source.as_bytes());
        found.iter().any(|error| error.rule == "Syntax" && error.message.starts_with("Ambiguous syntax"))
    };
    for fine in [
        "local f = require(script.Parent.A)\nlocal a = f[=[\nreturn 1\n]=](2)\nprint(a)\n",
        "local f = require(script.Parent.A)\nlocal a = f:make[[\n]](2)\nprint(a)\n",
        "local f = require(script.Parent.A)\nlocal a = f'one\\\ntwo'(2)\nprint(a)\n",
    ] {
        assert!(!is_ambiguous(fine), "{fine}");
    }
    for ambiguous in [
        "local f = require(script.Parent.A)\nlocal a = f[=[\nreturn 1\n]=]\n(2)\nprint(a)\n",
        "local f = require(script.Parent.A)\nlocal a = f\n(2)\nprint(a)\n",
    ] {
        assert!(is_ambiguous(ambiguous), "{ambiguous}");
    }
}

#[test]
fn long_expressions_do_not_take_exponential_time() {
    let sum = vec!["1"; 200].join(" + ");
    let text = vec!["'a'"; 200].join(" .. ");
    check(format!("print({sum}, {text}, game{})", ":GetChildren()".repeat(200)).as_bytes());
}

/// The same answers as those of official Luau 0.751.
#[test]
fn a_local_without_a_register_is_told() {
    let made =
        |count: usize, from: usize| (from..from + count).map(|n| format!("local v{n} = f()\n")).collect::<String>();
    let used = |count: usize, from: usize| (from..from + count).map(|n| format!("f(v{n})\n")).collect::<String>();
    let both = |count: usize, from: usize| made(count, from) + &used(count, from);
    let is_full = |source: &str| {
        let source = format!("local f = print\n{source}f()\n");
        let errors: Vec<_> = check(source.as_bytes()).into_iter().filter(|error| error.rule == "Syntax").collect();
        assert!(errors.iter().all(|error| error.message.starts_with("Out of local registers")), "{errors:?}");
        errors.first().map(|error| source[..error.span.start as usize].lines().count())
    };
    assert_eq!(is_full(&both(199, 0)), None);
    assert_eq!(is_full(&both(200, 0)), Some(201));
    // Luau writes these into the code where they are used.
    let fixed =
        "local a = 5\nlocal b, c = -a * 2, 'x'\nlocal d\nlocal e: boolean = not d\nlocal g = if e then a else (b)\nlocal h = 2 ^ a\n";
    let uses = "f(a, b, c, d, e, g, h)\n";
    assert_eq!(is_full(&format!("{fixed}{}{uses}", both(199, 0))), None);
    assert_eq!(is_full(&format!("{fixed}{}{uses}", both(200, 0))), Some(207));
    // With "--!optimize 2", which is how Roblox runs a published game, also these.
    assert_eq!(is_full(&format!("local a, b = math.huge, -math.pi\n{}f(a, b)\n", both(199, 0))), None);
    assert!(is_full(&format!("local a = math.random\n{}f(a)\n", both(199, 0))).is_some());
    // Also bits put together by "bit32", whatever the script calls it.
    for bits in ["bit32.lshift(1, 19)", "shift(1, 19)", "bits.bor(1, shift(1, 2), bits.bnot(0))", "(shift(b, 1))"] {
        let source = format!("local bits, shift = bit32, bit32.lshift\nlocal b = 3\nlocal a = {bits}\n");
        assert_eq!(is_full(&format!("{source}{}f(a)\n", both(199, 0))), None, "{bits}");
    }
    for other in ["shift(f(), 1)", "shift('x', 1)", "shift(1)", "other(1, 19)", "bit32.unknown(1)"] {
        let source = format!("local shift, other = bit32.lshift, bit32.lshift\nother = f\nlocal a = {other}\n");
        assert!(is_full(&format!("{source}{}f(a)\n", both(199, 0))).is_some(), "{other}");
    }
    // But not if it changes, needs something that isn't fixed, or comes from a call.
    for other in ["a = 5\na = 6", "a, b = f(), 1", "a = f", "a = {}", "a, b = f()", "a = 1, f()"] {
        assert!(is_full(&format!("local {other}\n{}f(a)\n", both(199, 0))).is_some(), "{other}");
    }
    assert_eq!(is_full(&format!("local a = 5\n{}a = 6\n", both(199, 0))), Some(201));
    // One that nothing uses any more makes room, except in the middle of a statement, or if a function keeps it.
    assert_eq!(is_full(&made(300, 0)), None);
    assert_eq!(is_full(&format!("local a = f()\nf(a)\n{}", both(199, 0))), None);
    assert!(is_full(&format!("local a = f()\nlocal function own() return a end\nown()\n{}", both(199, 0))).is_some());
    assert!(is_full(&format!("local a = f()\nif f(a) then\n{}end\n", both(199, 0))).is_some());
    // Each function has its own, and a block gives them back.
    assert_eq!(is_full(&format!("{}do\n{}end\n{}{}", made(100, 0), both(99, 100), both(99, 200), used(100, 0))), None);
    assert_eq!(
        is_full(&format!("{}local function own()\n{}end\nown()\n{}", made(150, 0), both(150, 200), used(150, 0))),
        None
    );
    assert!(is_full(&format!("local function own(a, b)\n{}end\nown()\n", both(199, 0))).is_some());
    assert!(is_full(&format!("for _, v in f() do\n{}end\n", both(199, 0))).is_some());
}

#[test]
fn every_library_with_the_name_is_proposed() {
    let told = |source: &str| check(source.as_bytes())[0].message.clone();
    assert_eq!(told("print(floor(1.5))"), "'floor' does not exist here: did you mean 'math.floor' or 'vector.floor'?");
    assert_eq!(
        told("print(create(1))"),
        "'create' does not exist here: did you mean 'buffer.create', 'coroutine.create', 'table.create' or 'vector.create'?"
    );
    assert_eq!(told("print(lshift(1, 2))"), "'lshift' does not exist here: did you mean 'bit32.lshift'?");
}

/// Which declaration the message names, and what may be meant.
#[test]
fn a_name_that_is_declared_elsewhere() {
    let told = |source: &str| check(source.as_bytes())[0].message.clone();
    let later = "local function first()\n\tlocal render = 1\n\tprint(render)\nend\nreturn function()\n\
        \tlocal clear = function()\n\t\trender()\n\tend\n\tlocal function render()\n\t\tprint(first)\n\tend\n\
        \tclear()\n\trender()\nend";
    assert_eq!(
        told(later),
        "'render' does not exist here: its declaration on line 9 comes later; move that above this line"
    );
    // The later one is in another part of the same "if".
    let beside = "return function(is)\n\tif is == 1 then\n\t\tlocal size = 1\n\t\tprint(size)\n\
        \telseif is == 2 then\n\t\tprint(size + 1)\n\telse\n\t\tlocal size = 2\n\t\tprint(size)\n\tend\nend";
    assert_eq!(told(beside), "'size' does not exist here: the one declared on line 3 only exists inside its own block");
    // vector.angle is a function, and this is something with a method.
    assert_eq!(told("print(angle:map(print))"), "'angle' does not exist here: nothing in this script sets it");
    assert_eq!(told("print(angle(1, 2))"), "'angle' does not exist here: did you mean 'vector.angle'?");
}

#[test]
fn a_function_that_loads_a_module_needs_one() {
    let source = "local Loader = {}\nfunction Loader:wrap(module)\n\treturn { require(module) }\nend\n\
        function Loader:open(module)\n\tif type(module) == \"table\" then\n\t\treturn Loader:wrap(module)\n\tend\n\
        \treturn nil\nend\nreturn Loader";
    let told: Vec<String> = check(source.as_bytes()).into_iter().map(|one| one.message).collect();
    assert_eq!(told, ["'wrap' needs a module as its 'module' because of line 3, but gets a table"]);
}
