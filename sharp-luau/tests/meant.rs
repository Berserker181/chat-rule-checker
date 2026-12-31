//! Lines that can't do what they are written for, and what a game isn't allowed to do.

fn found(source: &str) -> Vec<(u32, String)> {
    let line = |at: u32| source[..at as usize].matches('\n').count() as u32 + 1;
    let all = sharp_luau::lint::check(source.as_bytes());
    let style = ["LocalUnused", "ImportUnused", "FunctionUnused", "DeprecatedApi", "UnusedResult"];
    all.into_iter()
        .filter(|found| !style.contains(&found.rule))
        .map(|found| (line(found.span.start), found.message))
        .collect()
}

fn says(source: &str, text: &str) {
    let found = found(source);
    assert!(found.len() == 1 && found[0].1.contains(text), "{source}\n{found:?}");
}

fn is_right(source: &str) {
    assert_eq!(found(source), [], "{source}");
}

#[test]
fn what_only_studio_may_do() {
    says("game:GetService('Lighting').Technology = Enum.Technology.Future", "change 'Technology' of Lighting");
    says("workspace.StreamingEnabled = true", "change 'StreamingEnabled' of Workspace");
    is_right("print(workspace.StreamingEnabled)");
    is_right("local model = Instance.new('Model')\nmodel:BreakJoints()");
    is_right("local ok = pcall(function()\n\tworkspace.StreamingEnabled = true\nend)\nprint(ok)");
    is_right("local function set()\n\tworkspace.StreamingEnabled = true\nend\nprint(pcall(set))");
    // Scripts that start Roblox's own server may do more than those of a game.
    let own =
        "game:GetService('HttpService').HttpEnabled = true\ngame:GetService('ScriptContext').ScriptsDisabled = true";
    is_right(own);
    // Tools that somebody runs in Studio while building.
    is_right("-- One-shot, Edit mode\nworkspace.StreamingEnabled = false");
    is_right("-- Run: py studio_mcp.py luau Streaming.luau\nworkspace.StreamingEnabled = false");
    is_right("return function(part: MeshPart)\n\tpart.CollisionFidelity = Enum.CollisionFidelity.Hull\nend");
    is_right("local bar = plugin:CreateToolbar('Doors')\nworkspace.StreamingEnabled = true\nprint(bar)");
    is_right("-- Paste this into the command bar.\nworkspace.StreamingEnabled = true");
}

#[test]
fn the_type_of_a_comparison() {
    says("return function(s)\n\tif type(s.Prefix == 'table') then print(s) end\nend", "always gives 'boolean'");
    says("return function(s)\n\treturn typeof(s.scope) == nil\nend", "gives a text, which is never nil");
    is_right("return function(s)\n\treturn type(s.Prefix) == 'table' or typeof(s.scope) == 'nil'\nend");
    is_right("return function(a, b)\n\treturn type(a == b) == 'boolean'\nend");
}

#[test]
fn methods_of_objects_without_a_colon() {
    let dot = "return function(guard)\n\treturn guard.GetPropertyChangedSignal('Parent')\nend";
    says(dot, "':GetPropertyChangedSignal(...)'");
    says("return function(guard)\n\treturn guard.FindFirstChild('Door')\nend", "':FindFirstChild(...)'");
    is_right("return function(guard)\n\treturn guard.FindFirstChild(guard, 'Door')\nend");
    is_right("return function(guard, name)\n\treturn guard.FindFirstChild(name)\nend");
    is_right("local Util = require(script.Util)\nreturn Util.FindFirstChild('Door')");
    is_right(
        "local own = {}\nfunction own.IsA(name) return name end\nreturn function(part) return part.IsA('Part') end",
    );
}

#[test]
fn the_answer_of_a_comparison_joined_to_text() {
    let text = "return function(arg)\n\treturn 'now ' .. (arg == 'on' or arg == 'true' and 'locked' or 'open')\nend";
    says(text, "can be true");
    is_right("return function(arg)\n\treturn 'now ' .. ((arg == 'on' or arg == 'true') and 'locked' or 'open')\nend");
    is_right("return function(arg)\n\treturn 'now ' .. (arg == 'on' and 'locked' or arg or 'open')\nend");
}

#[test]
fn nil_after_asking_for_it() {
    let nil = "local x = workspace:FindFirstChild('Hat')\nif x and x:IsA('Tool') or x:IsA('Model') then print(x) end";
    says(nil, "'x' is nil");
    // Nothing shows that these can be nil. Most who write this ask for something that is always there.
    is_right("return function(x)\n\tif x and x:IsA('Tool') or x:IsA('Model') then print(x) end\nend");
    is_right("local x = workspace\nif x and x:IsA('Tool') or x:IsA('Model') then print(x) end");
    is_right("return function(x)\n\tif x and (x:IsA('Tool') or x:IsA('Model')) then print(x) end\nend");
    is_right("return function(x)\n\treturn x and x:IsA('Tool') or x == 5\nend");
    is_right("return function(x)\n\tif not x then return end\n\treturn x.Kind and x.Kind.Name or x.Name\nend");
    is_right("return function(x, y)\n\treturn x and x.a or y and x.b\nend");
}

#[test]
fn the_first_value_of_stepped() {
    let run = "local RunService = game:GetService('RunService')\n";
    says(&format!("{run}RunService.Stepped:Connect(function(dt) print(dt) end)"), "how long the game runs");
    is_right(&format!("{run}RunService.Stepped:Connect(function(_, dt) print(dt) end)"));
    is_right(&format!("{run}RunService.Stepped:Connect(function(time) print(time) end)"));
    is_right(&format!("{run}RunService.Heartbeat:Connect(function(dt) print(dt) end)"));
}

#[test]
fn clamp_with_the_value_last() {
    says("return function(t)\n\treturn math.clamp(0, 1, t / 5)\nend", "the value comes first");
    is_right("return function(t)\n\treturn math.clamp(t / 5, 0, 1), math.clamp(0, t, 1), math.clamp(5, 0, 1)\nend");
}

#[test]
fn a_default_that_belongs_to_one_side() {
    let late = "return function(n)\n\tif n:GetAttribute('Until') or 0 > n.Level then print(n) end\nend";
    says(late, "the brackets are missing");
    is_right("return function(n)\n\tif (n:GetAttribute('Until') or 0) > n.Level then print(n) end\nend");
    is_right("return function(n, dead)\n\tif dead or 0 > n.Level or n.x == 1 or 0 > n.y then print(n) end\nend");
}

#[test]
fn properties_that_are_looked_for_as_children() {
    let players = "local player = game:GetService('Players').LocalPlayer\n";
    says(&format!("{players}print(player:FindFirstChild('Character'))"), "'Character' is a property");
    says(&format!("{players}player:WaitForChild('Character')"), "waits forever");
    says("workspace:WaitForChild('CurrentCamera')", "waits forever");
    is_right(&format!("{players}player:WaitForChild('PlayerGui')"));
    is_right(&format!("{players}print(player:FindFirstChild('Team'))"));
}

#[test]
fn a_property_that_gets_another_type() {
    says("return function(p)\n\tp.BrickColor = BrickColor.new('Red').Color\nend", "'BrickColor' takes a BrickColor");
    says("return function(p)\n\tp.BackgroundColor3 = BrickColor.new('Red')\nend", "'BackgroundColor3' takes a Color3");
    is_right("return function(p)\n\tp.Size = Vector3.one\n\tp.Position = UDim2.new()\n\tp.Delta = Vector2.zero\nend");
}

#[test]
fn a_tween_of_a_value() {
    let tween = "return function(bar)\n\tgame:GetService('TweenService'):Create(bar.Size, TweenInfo.new(1), {Size = UDim2.new()}):Play()\nend";
    says(tween, "leave out '.Size'");
    is_right(&tween.replace("bar.Size", "bar.Fill"));
    // Many keep a UIScale under this name.
    is_right(&tween.replace("bar.Size", "bar.Scale").replace("{Size = UDim2.new()}", "{Scale = 1}"));
}

#[test]
fn a_class_that_does_not_exist() {
    says("return function(map)\n\treturn map:FindFirstChildWhichIsA('ScriptBase')\nend", "no class 'ScriptBase'");
}

#[test]
fn select_without_a_list() {
    says("return function(i, ...)\n\tprint(select(i + 1))\nend", "'select' gets no list");
    is_right("return function(i, ...)\n\tprint(select(i + 1, ...), select(i()))\nend");
}
