//! What a value can be, without running anything. Each `print(x)` in a script asks about `x` at that place, and the
//! comment after it has the answer. "anything" is never wrong, but every other answer has to hold in every run.

use sharp_luau::ast::{ExprKind, StatKind};
use sharp_luau::parser::parse;

/// Line and answer for each `print(x)`.
fn answers(source: &str) -> Vec<(usize, String)> {
    let parsed = parse(source.as_bytes());
    assert!(parsed.errors.is_empty(), "{source}: {:?}", parsed.errors);
    let flow = parsed.flow();
    let mut found = Vec::new();
    parsed.ast.main.body.each_stat(&mut |stat| {
        let StatKind::Call(call) = &stat.kind else { return };
        let ExprKind::Call(call) = &call.kind else { return };
        if matches!(&call.func.kind, ExprKind::Global(name) if &**name == "print") {
            let line = source[..stat.span.start as usize].matches('\n').count() + 1;
            let is_reached = flow.paths.is_reached(stat.span.start);
            let answer = if is_reached { flow.describe(&call.args[0]) } else { "never here".into() };
            found.push((line, answer));
        }
    });
    found
}

fn wanted(source: &str) -> Vec<(usize, String)> {
    let answers = source.lines().enumerate().filter_map(|(at, line)| {
        let (_, answer) = line.split_once("--> ")?;
        Some((at + 1, answer.to_owned()))
    });
    answers.collect()
}

fn holds(scripts: &[&str]) {
    for source in scripts {
        assert_eq!(answers(source), wanted(source), "{source}");
    }
}

#[test]
fn constants_go_from_one_variable_to_the_next() {
    holds(&[
        "local a = 10\nlocal b = a * 2\nlocal c = b + 5\nprint(c) --> 25\nif c > 100 then\n\tprint(c) --> never here\nend",
        "local a = 10\nlocal b = a * #workspace:GetChildren()\nlocal c = b + 5\nprint(c) --> a number",
        "local a, b = 1, 2\na, b = b, a\nprint(a) --> 2\nprint(b) --> 1",
        "local a = 1\na += 4\na *= 2\nprint(a) --> 10",
        "local a = 7 % 4\nprint(a) --> 3\nlocal b = 7 // 2\nprint(b) --> 3\nlocal c = -b\nprint(c) --> -3",
        "local a = 'Player' .. 'Stats'\nprint(a) --> \"PlayerStats\"",
        "local a = 5\nlocal b = 'n' .. a\nprint(b) --> \"n5\"\nlocal c = `{a} of {b}`\nprint(c) --> \"5 of n5\"",
        "local a = 1 / 0\nprint(a) --> inf\nlocal b = 0 / 0\nprint(b) --> not a number (nan)",
        "local a = 3 > 2\nprint(a) --> true\nlocal b = 'a' < 'b' and 'yes' or 'no'\nprint(b) --> \"yes\"",
        "local a = if 1 > 2 then 'x' else 'y'\nprint(a) --> \"y\"",
        "local a = math.huge\nprint(a) --> inf\nlocal b = -a\nprint(b) --> -inf",
        // Somebody else can have changed it.
        "local a = 1\ntask.spawn(function() a = 2 end)\nprint(a) --> between 1 and 2\nlocal b = 1\ntask.spawn(function() b = f() end)\nprint(b) --> anything",
        "local math = require(script.Math)\nlocal a = math.huge\nprint(a) --> anything",
        // It is worked out where it is made, and nobody changes it.
        "local a = 10\nlocal b = a * 2\nreturn function()\n\tprint(b) --> 20\nend",
    ]);
}

#[test]
fn a_value_can_be_one_of_several() {
    holds(&[
        "local a = 1\nif f() then a = 5 end\nprint(a) --> between 1 and 5",
        "local a = 'x'\nif f() then a = 'y' end\nprint(a) --> \"x\" or \"y\"\nif a == 'z' then\n\tprint(a) --> never here\nend",
        "local a\nif f() then a = 5 end\nprint(a) --> nil or 5\nif a then\n\tprint(a) --> 5\nend",
        "local a = f() and 1 or 2\nprint(a) --> between 1 and 2",
        "local a = f() == 1\nprint(a) --> true or false",
        "local a = 1\nif f() then a = 'x' end\nprint(a) --> a number or text",
    ]);
}

#[test]
fn a_table_that_others_can_reach_is_not_known() {
    holds(&[
        // The table in the table goes away with it.
        "local u = { x = 1 }\nlocal t = { a = u }\ng(t)\nlocal b = u.x\nprint(b) --> anything",
        // "old" is the table of the round before, not the one that was just made at the same place.
        "local old\nwhile f() do\n\tlocal t = { a = 1 }\n\tif old then\n\t\tlocal b = old.a\n\t\tprint(b) --> anything\n\tend\n\tt.a = 2\n\told = t\nend",
        // It comes back twice: by itself, and in the other one.
        "local function make()\n\tlocal t = { a = 1 }\n\treturn t, { t }\nend\nlocal one, box = make()\nbox[1].a = 5\nlocal b = one.a\nprint(b) --> anything",
    ]);
}

#[test]
fn dividing_by_what_may_be_zero_can_give_anything() {
    holds(&[
        "for i = -1, 1 do\n\tlocal a = 1 / i\n\tprint(a) --> a number\nend",
        // Zero times infinity is no number, so it is neither below 5 nor above it.
        "for i = -1, 1 do\n\tlocal a = i * math.huge\n\tif a < 5 then\n\t\tf()\n\telseif a >= 5 then\n\t\tf()\n\telse\n\t\tprint(a) --> not a number (nan)\n\tend\nend",
    ]);
}

#[test]
fn conditions_limit_numbers() {
    holds(&[
        "return function(x)\n\tif x > 5 then\n\t\tprint(x) --> above 5\n\t\tif x < 3 then\n\t\t\tprint(x) --> never here\n\t\tend\n\tend\nend",
        "return function(x)\n\tif x >= 1 and x <= 10 then\n\t\tprint(x) --> between 1 and 10\n\tend\nend",
        "return function(x)\n\tif x < 1 or x > 10 then return end\n\tprint(x) --> between 1 and 10, or not a number (nan)\nend",
        "return function(x)\n\tif x == 5 then\n\t\tprint(x) --> 5\n\tend\n\tprint(x) --> anything\nend",
        "return function(x)\n\tif 5 < x then\n\t\tlocal y = x + 1\n\t\tprint(y) --> above 6\n\tend\nend",
        "return function(x)\n\tif x > 5 then\n\t\tx = f()\n\t\tprint(x) --> anything\n\tend\nend",
        "return function(x)\n\tif typeof(x) ~= 'number' then return end\n\tprint(x) --> a number\nend",
        "local KINDS = { Sword = 1, Bow = 2 }\nreturn function(x)\n\tif KINDS[x] then\n\t\tprint(x) --> \"Bow\" or \"Sword\"\n\tend\nend",
        "return function(x)\n\tif table.find({ 'a', 'b' }, x) then\n\t\tprint(x) --> \"a\" or \"b\"\n\tend\nend",
    ]);
}

#[test]
fn is_a_tells_the_class() {
    holds(&[
        "return function(x)\n\tif x:IsA('Model') then\n\t\tprint(x) --> a Model\n\tend\n\tprint(x) --> anything\nend",
        "return function(x)\n\tif not x:IsA('Model') then return end\n\tprint(x) --> a Model\nend",
        "return function(x)\n\tif x:IsA('Part') and x:IsA('BasePart') then\n\t\tprint(x) --> a Part\n\tend\nend",
        "return function(x)\n\tif x:IsA('BasePart') and x:IsA('Part') then\n\t\tprint(x) --> a Part\n\tend\nend",
        "return function(x)\n\tif typeof(x) == 'CFrame' then\n\t\tprint(x) --> a CFrame\n\tend\n\tprint(x) --> anything\nend",
        "return function(x)\n\tif typeof(x) == 'Instance' and x:IsA('Model') then\n\t\tprint(x) --> a Model\n\tend\nend",
        // It can't be both, so nothing more is claimed.
        "return function(x)\n\tif x:IsA('Model') and x:IsA('BasePart') then\n\t\tprint(x) --> an object\n\tend\nend",
        "return function(x)\n\tif x:IsA('Model') and typeof(x) == 'Instance' then\n\t\tprint(x) --> a Model\n\tend\nend",
        "return function(x)\n\tif type(x) == 'userdata' then\n\t\tprint(x) --> an object\n\tend\nend",
        // Nobody knows such a class, so it may be an object that the script made up.
        "return function(x)\n\tif x:IsA('Weapon') then\n\t\tprint(x) --> anything\n\tend\nend",
        "return function(x)\n\tif x:IsA('KeyCode') then\n\t\tprint(x) --> anything\n\tend\nend",
        "local x = {}\nif x:IsA('Model') then\n\tprint(x) --> a table\nend",
        "return function(x)\n\tif x:IsA('Model') then\n\t\tx = f()\n\t\tprint(x) --> anything\n\tend\nend",
    ]);
}

#[test]
fn loops_come_to_an_end() {
    holds(&[
        "local n = 0\nwhile f() do\n\tn += 1\nend\nprint(n) --> at least 0",
        "local n = 0\nwhile n < 10 do\n\tprint(n) --> at least 0 and below 10\n\tn += 1\nend\nprint(n) --> 10",
        "local n = 0\nwhile f() do\n\tif g() then n += 1 else n -= 1 end\nend\nprint(n) --> a number",
        "local t = 'x'\nwhile f() do\n\tt = t .. 'x'\nend\nprint(t) --> text",
        "for i = 1, 5 do\n\tprint(i) --> between 1 and 5\nend",
        "for i = 5, 1, -1 do\n\tprint(i) --> between 1 and 5\nend",
        "for i = 1, f() do\n\tprint(i) --> at least 1\nend",
        "local a, b = 1, 2\nwhile f() do\n\ta, b = b, a + b\nend\nprint(a) --> at least 1",
    ]);
}

#[test]
fn tables_have_a_shape() {
    holds(&[
        "local s = { Damage = 25, Speed = 16 }\nlocal h = s.Health\nprint(h) --> nil\nlocal d = s.Damage\nprint(d) --> 25",
        "local s = { Sword = { Damage = 20 } }\nlocal p = s.Sword.Price\nprint(p) --> nil\nlocal d = s['Sword']['Damage']\nprint(d) --> 20",
        "local a = {}\nlocal b = a\nb.Damage = 50\nlocal d = a.Damage\nprint(d) --> 50",
        "local a = { 5, 6 }\nlocal b = a[2]\nprint(b) --> 6\nlocal c = a[3]\nprint(c) --> nil",
        "local a = { x = 1 }\na.x = nil\nlocal b = a.x\nprint(b) --> nil",
        "local a = { x = 1 }\nif f() then a.x = 3 end\nlocal b = a.x\nprint(b) --> between 1 and 3",
        "local a = {}\nif f() then a.x = 3 end\nlocal b = a.x\nprint(b) --> nil or 3",
        // From here on others can change it, too.
        "local a = { x = 1 }\nf(a)\nlocal b = a.x\nprint(b) --> anything",
        "local a = { x = 1 }\nlocal c = { a }\nlocal b = a.y\nprint(b) --> nil\nc[1].y = 5\nlocal d = a.y\nprint(d) --> 5",
        "local a = { x = 1 }\nlocal c = { a }\nf(c)\nlocal b = a.y\nprint(b) --> anything",
        "local a = { x = 1 }\nsetmetatable(a, { __index = f })\nlocal b = a.y\nprint(b) --> anything",
        "local a = { x = 1 }\nlocal function change() a.x = 2 end\nchange()\nlocal b = a.x\nprint(b) --> anything",
        "local a = { x = {} }\nf(a.x)\nlocal b = a.x.y\nprint(b) --> anything",
        "local a = { x = 1, [1] = 2 }\na[f()] = 5\nlocal b = a.y\nprint(b) --> nil or 5\nlocal c = a.x\nprint(c) --> between 1 and 5",
        "local a = { f() }\nlocal b = a[2]\nprint(b) --> anything",
        "local a = { x = {} }\nfor _, one in a do one.y = 1 end\nlocal b = a.x.y\nprint(b) --> anything",
        "local a = { x = 1 }\nlocal b = { x = 2 }\nlocal c = if f() then a else b\nc.y = 5\nlocal d = a.y\nprint(d) --> anything",
        "local a, b = { x = 1 }, { x = 2 }\nlocal c = a\nif f() then c = b end\nc.x = 5\nlocal d = a.x\nprint(d) --> anything",
        // Each round makes a new one.
        "local last\nwhile f() do\n\tlocal a = {}\n\tif last then\n\t\tlocal b = last.x\n\t\tprint(b) --> anything\n\tend\n\ta.x = 1\n\tlast = a\nend",
        // Only read, wherever that is.
        "local s = { Speed = 16 }\nreturn function()\n\tlocal a = s.Speed\n\tprint(a) --> 16\n\tlocal b = s.Health\n\tprint(b) --> nil\nend",
        "local s = { Speed = 16 }\nfunction s.f() end\nreturn function()\n\tlocal a = s.Health\n\tprint(a) --> nil\n\tlocal b = s.f\n\tprint(b) --> anything\nend",
        "return function(p)\n\tlocal t = { x = p }\n\tif t.x == nil then return end\n\tlocal a = t.x\n\tif a == nil then\n\t\tprint(a) --> never here\n\tend\nend",
    ]);
}

#[test]
fn functions_give_what_they_return() {
    holds(&[
        "local function f() return nil end\nlocal a = f()\nprint(a) --> nil",
        "local function f() end\nlocal a = f()\nprint(a) --> nil",
        "local function f(x) if x then return 1 end return 2 end\nlocal a = f(g())\nprint(a) --> between 1 and 2",
        "local function f() return 1, 'x' end\nlocal a, b, c = f()\nprint(a) --> 1\nprint(b) --> \"x\"\nprint(c) --> nil",
        "local function f() return { x = 5 } end\nlocal a = f()\nlocal b = a.x\nprint(b) --> 5\na.x = 6\nlocal c = f().x\nprint(c) --> 5",
        "local function f() return g() end\nlocal a = f()\nprint(a) --> anything",
        "local f = function() return 1 end\nif g() then f = h end\nlocal a = f()\nprint(a) --> anything",
        // All calls are here, so it is known what comes in.
        "local function f(x)\n\tprint(x) --> between 1 and 3\nend\nf(1)\nf(3)",
        "local function f(x, y)\n\tprint(y) --> nil\nend\nf(1)",
        "local function f(x, y)\n\tprint(y) --> anything\nend\nf(1, g())",
        "local function f(x, y)\n\tprint(y) --> anything\nend\nf(g())",
        "local function f(x)\n\tprint(x) --> anything\nend\nf(1)\nworkspace.ChildAdded:Connect(f)",
        "local function f(x)\n\tprint(x) --> anything\nend",
        "local function f(t)\n\tlocal a = t.x\n\tprint(a) --> 1\nend\nlocal t = { x = 1 }\nf(t)",
        // Round and round.
        "local function f(n)\n\tprint(n) --> at least 0\n\tif g() then return n end\n\treturn f(n + 1)\nend\nlocal a = f(0)\nprint(a) --> at least 0",
        "local even\nlocal function odd(n) if n == 0 then return false end return even(n - 1) end\nfunction even(n) if n == 0 then return true end return odd(n - 1) end\nlocal a = odd(4)\nprint(a) --> true or false",
    ]);
}

/// An inner function gives a variable another value. Every call of it is known, so it is known when that happens.
#[test]
fn a_call_changes_variables() {
    holds(&[
        "local a = 1\nlocal function change() a = 2 end\nprint(a) --> 1\nchange()\nprint(a) --> 2",
        "local a = 1\nlocal function add() a += 1 end\nadd()\nprint(a) --> at least 2\nadd()\nprint(a) --> at least 2",
        "local a\nlocal function change() a = 'x' end\nif f() then change() end\nprint(a) --> nil or \"x\"",
        "local a\nlocal function change() if f() then a = 'x' end end\nchange()\nprint(a) --> nil or \"x\"",
        "local a\nlocal function change() a = 'x' end\nlocal b = f() and change()\nprint(a) --> nil or \"x\"",
        "local a\nlocal function change(b) a = b end\nchange('x')\nprint(a) --> \"x\"",
        // Through another function, and one that calls itself.
        "local a\nlocal function change() a = 'x' end\nlocal function both() change() end\nboth()\nprint(a) --> \"x\"",
        "local a = 0\nlocal function change(n) if n > 3 then a = 'x' return end change(n + 1) end\nchange(1)\nprint(a) --> \"x\"",
        "local a = 1\nlocal function change()\n\tprint(a) --> 1\n\ta = 2\nend\nchange()",
        "local function outer()\n\tlocal a = 1\n\tlocal function change() a = 2 end\n\tchange()\n\tprint(a) --> 2\nend\nworkspace.ChildAdded:Connect(outer)",
        // Later, or whenever somebody likes.
        "local a = 1\nlocal function change() a = 2 end\ntask.delay(1, change)\nprint(a) --> between 1 and 2",
        "local a = 1\nlocal function change() a = 2 end\ntask.delay(1, function() change() end)\nprint(a) --> between 1 and 2",
        "local a = 1\nlocal function change() a = 2 end\nchange()\nlocal list = { change }\na = 1\nprint(a) --> between 1 and 2",
        // In the same statement it can be the one from before, too.
        "local a = 1\nlocal function change() a = 2 return 0 end\nlocal b = a + change()\nprint(b) --> between 1 and 2",
        "local a = 1\nlocal function change() a = 2 return 0 end\nif a == 1 and change() then\n\tprint(a) --> between 1 and 2\nend",
        // Luau does the first part before the second one.
        "local a, b = 1, 2\nlocal function change() a = 'x' return 3 end\na, b = 5, change()\nprint(a) --> a number or text\nprint(b) --> 3",
        "local a, b, c = 1, 2, f()\nlocal function look()\n\tprint(a) --> anything\n\tprint(b) --> 2\n\treturn 3\nend\na, c = c, look()",
        // What was asked before it doesn't count any more.
        "local a = f()\nlocal function change() a = g() end\nif a == nil then return end\nchange()\nif a == nil then print(a) --> nil\nend",
        "local a = f()\nlocal function change() a = g() end\nlocal is = a == nil\nchange()\nif is then print(a) --> anything\nend",
        // An error can come anywhere in it.
        "local a = 1\npcall(function()\n\ta = 2\n\tf()\n\ta = 3\nend)\nprint(a) --> between 1 and 3",
        "local a = 1\npcall(function() end)\nprint(a) --> 1",
        // A function that is handed to another one.
        "local a = 1\nlocal function twice(act) act() act() end\ntwice(function() a = 'x' end)\nprint(a) --> a number or text",
        // Another run of the same function has its own variable.
        "local function outer(n, act)\n\tlocal a = 1\n\tif n == 0 then act() return end\n\touter(0, function() a = 2 end)\n\tprint(a) --> between 1 and 2\nend\nouter(1, function() end)",
        "local function outer(n, act)\n\tlocal a = 1\n\tlocal function change() a = 2 end\n\tif n == 0 then act() return end\n\touter(0, change)\n\tprint(a) --> between 1 and 2\nend\nouter(1, function() end)",
        "local function outer(n, act)\n\tlocal a = 1\n\tlocal function change() a = 2 end\n\tif n == 0 then act() return end\n\touter(0, function() change() end)\n\tprint(a) --> between 1 and 2\nend\nouter(1, function() end)",
    ]);
}

/// A function that is made keeps the values of the variables around it.
#[test]
fn a_function_keeps_what_was_around_it() {
    holds(&[
        "local function maker(n) return function(x) return n end end\nlocal two = maker(2)\nlocal a = two(5)\nprint(a) --> 2",
        "local function maker(n)\n\treturn function()\n\t\tprint(n) --> between 2 and 3\n\tend\nend\nf(maker(2))\nf(maker(3))",
        "local function maker(n)\n\tn = f()\n\treturn function()\n\t\tprint(n) --> anything\n\tend\nend\nf(maker(2))",
        "local function maker(n)\n\treturn function()\n\t\tprint(n) --> anything\n\tend\nend\nf(maker)",
        "return function(n)\n\tlocal m = n\n\tif n ~= 'x' then return end\n\tlocal k = n\n\treturn function()\n\t\tprint(m) --> anything\n\t\tprint(k) --> \"x\"\n\tend\nend",
        "for _, name in { 'a', 'b' } do\n\tf(function()\n\t\tprint(name) --> \"a\" or \"b\"\n\tend)\nend",
        "local function load() if f() then return nil end return 5 end\nlocal a = load()\nf(function()\n\tprint(a) --> nil or 5\nend)",
        // It is given to a function that never comes back so far, and to itself.
        "local function round(n, act)\n\tf(function()\n\t\tprint(n) --> at least 0\n\tend)\n\tround(n + 1)\nend\nround(0)",
    ]);
}

/// A function of the script gets a table, and changes it or doesn't.
#[test]
fn a_call_changes_tables() {
    holds(&[
        "local function look(t) return t.x end\nlocal t = { x = 1 }\nlook(t)\nlocal a = t.y\nprint(a) --> nil",
        "local function change(t) t.x = 'b' end\nlocal t = { x = 1, y = 2 }\nchange(t)\nlocal a, b = t.x, t.y\nprint(a) --> \"b\"\nprint(b) --> 2",
        "local function change(t) if f() then t.x = 'b' end end\nlocal t = { x = 1 }\nchange(t)\nlocal a = t.x\nprint(a) --> a number or text",
        "local function change(t, name) t[name] = 'b' end\nlocal t = { x = 1 }\nchange(t, 'x')\nlocal a = t.x\nprint(a) --> \"b\"",
        "local function change(t, name) t[name] = 'b' end\nlocal t = { x = 1 }\nchange(t, f())\nlocal a = t.x\nprint(a) --> a number or text",
        // Somebody else has it then.
        "local function change(t) f(t) end\nlocal t = { x = 1 }\nchange(t)\nlocal a = t.x\nprint(a) --> anything",
        "local all = {}\nlocal function change(t) all.t = t end\nlocal t = { x = 1 }\nchange(t)\nlocal a = t.x\nprint(a) --> anything",
        "local function change(t) return t end\nlocal t = { x = 1 }\nlocal other = change(t)\nother.x = 2\nlocal a = t.x\nprint(a) --> 2",
        "local function change(t) return { t } end\nlocal t = { x = 1 }\nlocal other = change(t)\nother[1].x = 2\nlocal a = t.x\nprint(a) --> anything",
        "local function change(t) task.spawn(function() t.x = 2 end) end\nlocal t = { x = 1 }\nchange(t)\nlocal a = t.x\nprint(a) --> anything",
        // The same table twice, under another name, and inside of itself.
        "local function change(a, b)\n\ta.x = 1\n\tb.x = 2\n\tlocal c = a.x\n\tprint(c) --> anything\nend\nlocal t = {}\nchange(t, t)",
        "local function change(a, b)\n\ta.x = 1\n\tb.t.x = 2\n\tlocal c = a.x\n\tprint(c) --> anything\nend\nlocal t = {}\nchange(t, { t = t })",
        "local function change(t) t.x = 2 end\nlocal t = { x = 1 }\nlocal other = t\nchange(other)\nlocal a = t.x\nprint(a) --> 2",
        "local function change(t) t.x = 2 end\nlocal t = { inner = { x = 1 } }\nchange(t.inner)\nlocal a = t.inner.x\nprint(a) --> 2",
        // It calls itself, or another one.
        "local function change(t, n) if n > 0 then change(t, n - 1) else t.x = 'b' end end\nlocal t = { x = 1 }\nchange(t, 3)\nlocal a = t.x\nprint(a) --> \"b\"",
        "local function one(t) t.x = 'b' end\nlocal function two(t) one(t) end\nlocal t = { x = 1 }\ntwo(t)\nlocal a = t.x\nprint(a) --> \"b\"",
        // Not every run comes to the end of the statement, but the table has another name in all of them.
        "local t = { a = 1 }\nv = t or print()\nunknown()\nlocal a = t.a\nprint(a) --> anything",
        "local t = { a = 1 }\nv = if f() then t else nil\nunknown()\nlocal a = t.a\nprint(a) --> anything",
        "local t = { a = 1 }\nlocal b\nv, b = t, f() and g()\nunknown()\nlocal a = t.a\nprint(a) --> anything",
        // Somebody else has it on one of the ways.
        "local function change(p, q)\n\tif type(q) == 'table' then q[1] = 1 end\n\tif type(q) == 'table' then table.insert(q, f()) end\nend\nlocal t = { a = 1 }\nchange(t.a, t)\nlocal a = t[2]\nprint(a) --> anything\nif f() == change(f(), false) then f() end",
        // The same statement looks at it too, before or after that.
        "local function change(t) t.x = 'b' return 0 end\nlocal t = { x = 1 }\nlocal all = { a = t.x, b = change(t) }\nlocal a = all.a\nprint(a) --> anything",
        "local function change(t) t.x = 'b' return 0 end\nlocal t = { x = 1 }\nlocal a, b = t.x, change(t)\nprint(a) --> anything",
        // A variable gets another table.
        "local function change(t) t = {} t.x = 2 end\nlocal t = { x = 1 }\nchange(t)\nlocal a = t.x\nprint(a) --> 1",
    ]);
}

#[test]
fn luau_changes_lists() {
    holds(&[
        "local t = {}\ntable.insert(t, 'a')\nlocal a, b = t[1], t.x\nprint(a) --> \"a\"\nprint(b) --> nil",
        "local t = { x = 1 }\ntable.insert(t, 'a')\nlocal a = t.x\nprint(a) --> 1",
        "local t = { 1, 2 }\ntable.insert(t, 1, 'a')\nlocal a = t[2]\nprint(a) --> 1",
        "local t = { 1, 2 }\nlocal a = table.remove(t)\nlocal b = t[1]\nprint(b) --> 1",
        "local t = { 1, 'a', x = 5 }\ntable.sort(t)\nlocal a, b = t[1], t.x\nprint(a) --> nil or a number or text\nprint(b) --> 5",
        "local t = { 1, 2, x = 5 }\ntable.clear(t)\nlocal a = t.x\nprint(a) --> nil",
        "local function add(t) table.insert(t, 'a') end\nlocal t = { x = 1 }\nadd(t)\nlocal a = t.x\nprint(a) --> 1",
        "local t = {}\ntable.insert(t, t)\nlocal a = t[1]\nprint(a) --> a table",
        // Another function of that name.
        "table = f()\nlocal t = { x = 1 }\ntable.insert(t, 1)\nlocal a = t.x\nprint(a) --> anything",
    ]);
}

/// Functions that are given to a function of the script, and what loops give.
#[test]
fn functions_are_handed_over() {
    holds(&[
        "local function each(list, act) for key, value in pairs(list) do act(value, key) end end\neach({ 'a', 'b' }, function(value, key)\n\tprint(value) --> \"a\" or \"b\"\n\tprint(key) --> between 1 and 2\nend)",
        "local function run(act) return act(5) end\nlocal a = run(function(n)\n\tprint(n) --> 5\n\treturn n\nend)",
        "local function run(act) act(5) end\nrun(function(n)\n\tprint(n) --> 5\nend)\nlocal function other(n)\n\tprint(n) --> a number or text\nend\nrun(other)\nlocal function last(act) act('a') run(act) end\nlast(other)\nlast(function(n)\n\tprint(n) --> a number or text\nend)",
        // Somebody else can call it.
        "local function run(act) act(5) f(act) end\nrun(function(n)\n\tprint(n) --> anything\nend)",
        "local function run(act) act(5) end\nf(run)\nrun(function(n)\n\tprint(n) --> 5\nend)",
        "local function run(act) act(5) end\nlocal function other(n)\n\tprint(n) --> anything\nend\nrun(other)\nf(other)",
        "for key, value in { x = 1, y = 'a' } do\n\tprint(key) --> \"x\" or \"y\"\n\tprint(value) --> a number or text\nend",
        "for at, value in ipairs({ 'a' }) do\n\tprint(at) --> at least 1\n\tprint(value) --> \"a\"\nend",
        "for key, value in f() do\n\tprint(key) --> anything but nil\n\tprint(value) --> anything\nend",
        "local t = { 1 }\nfor key, value in t do\n\tprint(value) --> a number or text\n\tt[key] = 'a'\nend",
        "local t = { 1 }\nfor key, value in t do\n\tprint(value) --> anything\n\tt = { 'a' }\nend",
    ]);
}

/// A condition with a name tells about the values from back then.
#[test]
fn what_was_asked_may_be_over() {
    holds(&[
        "local function look(x, y)\n\tlocal is = x < y\n\tif is then print(x) --> 3\n\tend\nend\nlook(3, 5)",
        "local x, y = 3, 5\nlocal is = x < y\ny = 1\nif is then\n\tprint(x) --> 3\nend",
        "local x, t = 3, { y = 5 }\nlocal is = x < t.y\nt.y = 1\nif is then\n\tprint(x) --> 3\nend",
        // A text has fields too, so this says nothing about the table.
        "local x = ''\nif f() then x = { a = false } end\nif x.a == nil then\n\tprint(x) --> text or a table\nend",
    ]);
}

#[test]
fn objects_have_a_class() {
    holds(&[
        "local a\na = Instance.new('Part')\nprint(a) --> a Part",
        "local a\na = game:GetService('Players')\nprint(a) --> a Players",
    ]);
}

#[test]
fn a_module_is_known_by_its_name() {
    holds(&[
        "local Shop = require(script.Parent.Shop)\nprint(Shop) --> what the module Shop returns\nlocal price = Shop.price\nprint(price) --> anything",
        "local Shop = require(game.ReplicatedStorage:WaitForChild('Shop'))\nlocal other = Shop\nreturn function()\n\tprint(other) --> what the module Shop returns\nend",
        "local a = require('./Shop')\nprint(a) --> what the module Shop returns\nlocal b = require(123)\nprint(b) --> what the module 123 returns",
        "local a = require(script.Shop)\nif f() then a = require(script.Bank) end\nprint(a) --> anything",
        "local a = require(script.Shop)\nif f() then a = nil end\nprint(a) --> anything",
        // Nobody knows which one.
        "local a = require(f())\nprint(a) --> anything\nlocal b = require(script[f()])\nprint(b) --> anything",
        // Another function of that name.
        "local function require() return 1 end\nlocal a = require(script.Shop)\nprint(a) --> 1",
        "require = f\nlocal a = require(script.Shop)\nprint(a) --> anything",
    ]);
}

/// Functions with the names f1, f2 and so on, each of which can use the one before it. A function can't have more than
/// 200 local variables, so after some of them the next ones are in a function of their own.
fn chain(count: usize, function: impl Fn(usize) -> String, end: &str) -> String {
    let mut source = String::new();
    let mut depth = 0;
    for at in 1..=count {
        if at % 150 == 0 {
            source += "task.spawn(function()\n";
            depth += 1;
        }
        source += &function(at);
    }
    source + end + &"\nend)".repeat(depth)
}

#[test]
fn a_circle_of_functions_ends() {
    // Each one calls the one before it with a higher number, and the first one calls the last one.
    let around = |at: usize| match at {
        1 => "local last\nlocal function f1(n) if g(n) then return n end return last(n + 1) end\n".into(),
        _ => format!("local function f{at}(n) if g(n) then return n end return f{}(n + 1) end\n", at - 1),
    };
    let end = |last: usize, a: &str| {
        format!("function last(n) return f{last}(n + 1) end\nlocal a = f{last}(0)\nprint(a) --> {a}")
    };
    // Nothing goes around here, so all of it is known in the end.
    let along = |at: usize| match at {
        1 => "local function f1(n) if g(n) then return n end return n + 1 end\n".into(),
        _ => format!("local function f{at}(n) return f{}(n) end\n", at - 1),
    };
    let started = std::time::Instant::now();
    // In a very large circle, the smallest number gets lost.
    holds(&[&chain(5, around, &end(5, "at least 0")), &chain(1000, around, &end(1000, "a number"))]);
    holds(&[&chain(1000, along, "local a = f1000(0)\nprint(a) --> between 0 and 1")]);
    assert!(started.elapsed().as_secs() < 20, "{:?}", started.elapsed());
}

/// Whatever is worked out comes from the interpreter. With another one behind the door, every result is another one.
#[test]
fn only_the_interpreter_calculates() {
    let source = "local a = 1 + 1\nprint(a)\nlocal b = 'n' .. 7\nprint(b)\nlocal c = a * a - 5\nprint(c)\nlocal d = -a\nprint(d)\n\
                  local e = math.max(3, 4)\nprint(e)\nlocal function f(x: number) for i = 1, 2 do x += i end return x end\nlocal g = f(1)\nprint(g)";
    let parsed = parse(source.as_bytes());
    let flow = sharp_luau::flow::Flow::with(&parsed.ast, sharp_luau::calc::Calc::wrong());
    let mut found = Vec::new();
    parsed.ast.main.body.each_expr(&mut |expr| {
        let ExprKind::Call(call) = &expr.kind else { return };
        if matches!(&call.func.kind, ExprKind::Global(name) if &**name == "print") {
            found.push(flow.describe(&call.args[0]));
        }
    });
    assert_eq!(found, ["42", "\"n42\"", "42", "42", "42", "42"]);
}

/// After `local ok, data = load()`, what one of the results is says something about the others.
#[test]
fn results_belong_together() {
    let load = "local function load(id)\n\tif id == nil then return false, 'no id' end\n\tif id > 5 then return false, 'too large' end\n\treturn true, { name = 'x' }\nend\n";
    let with = |rest: &str| format!("{load}{rest}");
    let scripts = [
        "local ok, data = load(id())\nprint(ok) --> true or false\nprint(data) --> text or a table\nif ok then\n\tprint(data) --> a table\nelse\n\tprint(data) --> \"no id\" or \"too large\"\nend\nprint(data) --> text or a table",
        "local ok, data = load(id())\nif not ok then\n\tprint(data) --> \"no id\" or \"too large\"\n\treturn\nend\nprint(data) --> a table",
        // The other way round.
        "local ok, data = load(id())\nif type(data) == 'string' then\n\tprint(ok) --> false\nend",
        "local ok, data = load(id())\nif data == 'no id' then\n\tprint(ok) --> false\nend",
        // One of them gets another value before the question.
        "local ok, data = load(id())\nok = check()\nif ok then\n\tprint(data) --> text or a table\nend",
        "local ok, data = load(id())\ndata = 5\nif ok then\n\tprint(data) --> 5\nend",
        "local ok, data = load(id())\nif other() then data = nil end\nif ok then\n\tprint(data) --> nil or text or a table\nend",
        // After both ways, both are possible again.
        "local ok, data = load(id())\nif ok then print(data) --> a table\nelse other() end\nif not ok then\n\tprint(data) --> \"no id\" or \"too large\"\nend",
        "local ok, data\nwhile other() do\n\tok, data = load(id())\n\tif ok then\n\t\tprint(data) --> a table\n\tend\nend\nif ok then\n\t-- What was there before the loop belongs to no call.\n\tprint(data) --> nil or text or a table\nend",
        "local _, data = assert(load(id()))\nprint(data) --> a table",
        "local ok, data = load(id())\nassert(ok, data)\nprint(data) --> a table",
        "local function again(id) return load(id) end\nlocal ok, data = again(id())\nif ok then\n\tprint(data) --> a table\nend",
        "local ok, data = load(id())\nlocal is = ok\nif is then\n\tprint(data) --> a table\nend",
        "local ok, fine, data = pcall(load, id())\nif ok and fine then\n\tprint(data) --> a table\nend\nif not ok then\n\tprint(data) --> nil\n\tprint(fine) --> anything\nend",
        "local ok, data = pcall(function() return 5 end)\nif not ok then return end\nprint(data) --> 5",
        "local ok, data = pcall(unknown)\nprint(ok) --> true or false\nprint(data) --> anything",
        "local pcall = other\nlocal ok, data = pcall(function() return 5 end)\nif ok then\n\tprint(data) --> anything\nend",
        // Through a table it isn't followed.
        "local all = { load(id()) }\nif all[1] then\n\tprint(all[2]) --> anything\nend",
    ];
    let scripts: Vec<String> = scripts.iter().map(|rest| with(rest)).collect();
    holds(&scripts.iter().map(String::as_str).collect::<Vec<_>>());
    holds(&[
        "local function three()\n\tif other() then return 1, 'a', true end\n\tif other() then return 2, 'b', false end\n\treturn 3, 'c', nil\nend\nlocal a, b, c = three()\nif b == 'b' then\n\tprint(a) --> 2\n\tprint(c) --> false\nend\nif not c then\n\tprint(a) --> between 2 and 3\n\tprint(b) --> \"b\" or \"c\"\nend",
        "local function find(id)\n\tif id then return nil, 'gone' end\n\treturn { id = 1 }\nend\nlocal data, problem = find(id())\nif problem then\n\tprint(data) --> nil\nelse\n\tprint(data) --> a table\nend",
        // Too many of them are put together, but a yes and a no stay apart.
        "local function many(n)\n\tif n == 1 then return true, 1 end\n\tif n == 2 then return true, 2 end\n\tif n == 3 then return true, 3 end\n\tif n == 4 then return true, 4 end\n\tif n == 5 then return true, 5 end\n\tif n == 6 then return true, 6 end\n\treturn false, 'x'\nend\nlocal ok, n = many(id())\nif ok then\n\tprint(n) --> between 1 and 6\nelse\n\tprint(n) --> \"x\"\nend",
        // The interpreter tried it with yes and with no.
        "local function load(id) if id then return true, 'a' end return false, nil end\nlocal ok, data = load(g() == 1)\nif not ok then\n\tprint(data) --> nil\nend",
    ]);
}

/// Each result of a call can be a new table. What is written into it later counts, also if the interpreter made it.
#[test]
fn a_table_among_several_results_can_change() {
    holds(&[
        "local function make() return 10, {} end\nlocal price, item = make()\nitem.name = 'x'\nlocal name = item.name\nprint(price) --> 10\nprint(name) --> \"x\"",
        "local function make() return {}, {} end\nlocal one, other = make()\none.name = 'x'\nother.name = 'y'\nlocal a, b = one.name, other.name\nprint(a) --> \"x\"\nprint(b) --> anything",
        "local _, list = 1, table.create(3, nil)\nlist[1] = 'b'\nlocal first = list[1]\nprint(first) --> \"b\"",
        "local function make() return 10, table.create(3, nil) end\nlocal _, list = make()\nlist[1] = 'b'\nlocal first = list[1]\nprint(first) --> \"b\"",
        "local function make() return 10, {} end\nlocal function name(_, item) item.name = 'x' return item.name end\nlocal a = name(make())\nprint(a) --> anything",
    ]);
}

/// What a call gives counts for all rounds of the loop, and a table that comes back is still the one that went in.
#[test]
fn a_call_gives_what_went_in() {
    holds(&[
        "for round = 1, 3 do\n\tlocal function pick()\n\t\tif round == 1 then return 'a' end\n\t\treturn 5\n\tend\n\tprint(pick()) --> a number or text\nend",
        "local function same(t, n) return t end\nlocal a = { 1 }\nlocal b = same(a, 'b')\nb.x = 1\nlocal x = a.x\nprint(x) --> 1",
        "local function same(t) return t end\nlocal a = {}\nlocal b = same(a)\na = { x = 5 }\nb.x = 1\nlocal x, y = a.x, b.x\nprint(x) --> 5\nprint(y) --> 1",
        "local function either(a, b) return if other() then a else b end\nlocal a, b = { x = 1 }, { x = 2 }\nlocal c = either(a, b)\nc.x = 'a'\nlocal x = a.x\nprint(x) --> anything",
        "local function both(t) return t, t end\nlocal a = { x = 1 }\nlocal _, b = both(a)\nb.x = 2\nlocal x = a.x\nprint(x) --> anything",
        "local function change(a, b)\n\tb.x = 1\n\treturn a.x\nend\nlocal a = {}\nlocal x = change(a, a)\nprint(x) --> anything",
        "local function keep(t)\n\tkept = t\n\treturn t\nend\nlocal a = { x = 1 }\nlocal b = keep(a)\nother()\nlocal x = b.x\nprint(x) --> anything",
    ]);
}
