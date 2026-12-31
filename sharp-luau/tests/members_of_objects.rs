//! What is asked of an object of Roblox that its class doesn't have.

use sharp_luau::game::side::Runs;
use sharp_luau::game::{check, Script};

fn errors(source: &str) -> Vec<(u32, String)> {
    let lines = |at: u32| source[..at as usize].matches('\n').count() as u32 + 1;
    sharp_luau::lint::check_errors(source.as_bytes())
        .into_iter()
        .map(|found| (lines(found.span.start), found.message))
        .collect()
}

fn is_wrong(source: &str, line: u32, message: &str) {
    assert_eq!(errors(source), [(line, message.to_owned())], "{source}");
}

fn is_right(source: &str) {
    assert_eq!(errors(source), [], "{source}");
}

#[test]
fn a_misspelled_event() {
    // It would be a child with that name, and no object of Roblox has a function "Connect".
    is_wrong(
        "local remote = Instance.new(\"RemoteEvent\")\nremote.OnClientEvents:Connect(print)",
        2,
        "RemoteEvent has no 'OnClientEvents', and a child has no function 'Connect'; did you mean 'OnClientEvent'?",
    );
    is_wrong(
        "local Players = game:GetService(\"Players\")\nPlayers.PlayerJoined:Connect(print)",
        2,
        "Players has no 'PlayerJoined', and a child has no function 'Connect'",
    );
    is_wrong(
        "game:GetService(\"RunService\").HeartBeats:Wait()",
        1,
        "RunService has no 'HeartBeats', and a child has no function 'Wait'; did you mean 'Heartbeat'?",
    );
}

#[test]
fn an_event_of_another_class() {
    is_wrong(
        "local storage = game:GetService(\"ReplicatedStorage\")\nstorage.Heartbeat:Connect(print)",
        2,
        "ReplicatedStorage has no 'Heartbeat', and a child has no function 'Connect'",
    );
    // An old name of an event, which still works, on an object that the script names otherwise.
    is_right("local storage = game:GetService(\"ReplicatedStorage\")\nstorage.onServerEvent:Connect(print)");
}

#[test]
fn a_module_that_nobody_loaded() {
    is_wrong(
        "local storage = game:GetService(\"ReplicatedStorage\")\nstorage.Shop:OpenWindow()",
        2,
        "ReplicatedStorage has no 'Shop', and a child has no function 'OpenWindow'",
    );
}

#[test]
fn a_child_or_a_member_of_a_more_specific_class() {
    is_right(
        "local storage = game:GetService(\"ReplicatedStorage\")\nstorage.Shop:FireServer(1)\nstorage.Door:Destroy()",
    );
    // The parent can be a button.
    is_right("script.Parent.Activated:Connect(print)");
    is_right("local Players = game:GetService(\"Players\")\nPlayers.PlayerAdded:Connect(print)");
    // Whoever made this knows what it is.
    is_right("local game = require(script.Game)\ngame.Started:Connect(print)");
    // Some names from the first years still work.
    is_right("local function on(player: Player)\n\tplayer.characterAdded:Connect(print)\nend\nreturn on");
    is_right("local function on(button)\n\tbutton.Clicked:Connect(print)\nend\nreturn on");
}

#[test]
fn a_property_that_no_object_has() {
    is_wrong(
        "local input = game:GetService(\"UserInputService\")\ninput:GetPropertyChangedSignal(\"CurrentInputType\"):Connect(print)",
        2,
        "UserInputService has no property 'CurrentInputType', so asking for its signal fails",
    );
    is_wrong(
        "local part = Instance.new(\"Part\")\npart:GetPropertyChangedSignal(\"Transparancy\"):Connect(print)",
        2,
        "Part has no property 'Transparancy', so asking for its signal fails; did you mean 'Transparency'?",
    );
    is_right("local part = Instance.new(\"Part\")\npart:GetPropertyChangedSignal(\"Transparency\"):Connect(print)");
    is_right("script.Parent:GetPropertyChangedSignal(\"Text\"):Connect(print)");
    is_right("local part = Instance.new(\"Part\")\npart:GetAttributeChangedSignal(\"Health\"):Connect(print)");
}

/// What Roblox's own list says is certain, and it knows the right name. That nothing in the game has such a function is
/// less.
#[test]
fn what_roblox_says_comes_first() {
    let source =
        "local Players = game:GetService(\"Players\")\nfor _, player in Players:GetPlayers() do\n\tplayer:Kik()\nend";
    let runs = Runs::new("Script", None, None, Some("ServerScriptService"));
    let script = Script { name: Some("Main"), path: Some("ServerScriptService.Main"), source, runs };
    let found = check(&[script], &[]);
    let told: Vec<_> = found.iter().map(|one| (one.rule.name, one.place.line)).collect();
    assert_eq!(told, [("failing-line", 3)]);
    assert!(found[0].note.as_ref().is_some_and(|note| note.contains("did you mean 'Kick'?")));
}

#[test]
fn a_child_is_no_function() {
    let called = "'start' is an Instance, and calling it fails";
    is_wrong(
        "local parts = script.Parts\nfor _, start in pairs(parts:GetChildren()) do\n\tstart(parts)\nend",
        3,
        called,
    );
    is_wrong("for _, start in script.Parent.Parts:GetChildren() do\n\tstart()\nend", 2, called);
    is_wrong("local start = script.Parts.StartGame\nstart()", 2, called);
    is_wrong(
        "local list = script.Parts\nfor name in list do\n\tprint(name)\nend",
        2,
        "This loop goes through an Instance, which is not possible; did you mean to add ':GetChildren()'?",
    );
    is_right("for _, module in pairs(script.Parts:GetChildren()) do\n\trequire(module)(script)\nend");
    is_wrong(
        "local time = script.Parent.Minutes\nprint(time * 2)",
        2,
        "This is an Instance, and calculating with it fails",
    );
    is_wrong(
        "print(\"Left: \" .. script.Parent.Minutes)",
        1,
        "Joining an Instance to text fails; use tostring() or a `text {value}` string",
    );
    is_right("print(script.Parent.Minutes.Value * 2, script.Parent.Position + Vector3.one, workspace.Gravity * 2)");
    // The object can be of a class with this property that Roblox made later.
    is_right("print(script.Parent.IsDirty == true)");
    // Somebody else can have made this list.
    is_right("return function(parts)\n\tfor _, start in pairs(parts:GetChildren()) do\n\t\tstart(parts)\n\tend\nend");
    // This only looks like an object of Roblox.
    is_right("workspace.Door.__open()");
    is_right("return function(door: Model)\n\tdoor.Open()\nend");
}

#[test]
fn an_event_in_a_variable() {
    is_wrong(
        "local remote = script.Parent.Remotes.Buy\nremote:Connect(print)",
        2,
        "'remote' is an Instance, which has no function 'Connect'; only its events have it",
    );
    is_right("local remote = script.Parent.Remotes.Buy\nremote.OnServerEvent:Connect(print)\nremote:FireAllClients()");
    is_right("local changed = script.Parent.Changed\nchanged:Connect(print)");
}

#[test]
fn a_table_of_properties() {
    let element = |table: &str| {
        format!("local Roact = require(script.Roact)\nlocal e = Roact.createElement\nreturn e(\"TextLabel\", {table})")
    };
    let missing = "TextLabel has no member 'Color3', according to Roblox's list";
    is_wrong(&element("{ Color3 = Color3.new() }"), 3, missing);
    is_wrong(&element("{ Color3 = Color3.new() }, { Child = e(\"Frame\") }"), 3, missing);
    is_wrong(&element("{ AnchorPoint = UDim.new(1, 0.5) }"), 3, "'AnchorPoint' takes a Vector2, but this is a UDim");
    is_wrong(&element("{ TextBounds = Vector2.new() }"), 3, "'TextBounds' of TextLabel cannot be changed by scripts");
    is_right(&element("{ Text = \"Hi\", TextColor3 = Color3.new(), key = 1, ref = Roact.createRef() }"));
    is_right(&element("{ [Roact.Event.Changed] = print, Text = script.Name, Size = Roact.createBinding(1) }"));
    is_wrong(
        "local Fusion = require(script.Fusion)\nlocal New = Fusion.New\nreturn New \"UIFlexItem\" { GrowRato = 1 }",
        3,
        "UIFlexItem has no member 'GrowRato'; did you mean 'GrowRatio'?",
    );
    is_wrong(
        "return function(scope)\n\treturn scope:New \"UIFlexItem\" { GrowRato = 1 }\nend",
        2,
        "UIFlexItem has no member 'GrowRato'; did you mean 'GrowRatio'?",
    );
    is_wrong(
        "local vide = require(script.vide)\nlocal create = vide.create\nreturn create \"TextLabel\" { Color3 = Color3.new() }",
        3,
        missing,
    );
    // Vide connects to events, and takes functions that give the value.
    is_right(
        "local vide = require(script.vide)\nreturn vide.create \"TextButton\" { Activated = print, Text = function() return \"\" end }",
    );
    is_right(&element("{ Color3 = nil }"));
    // The tests of such a library make things that only look like those of Roblox.
    is_right(&format!("local Instance = require(script.mock).Instance\n{}", element("{ Color3 = 1 }")));
    // Nobody knows what these do with a table.
    is_right("local Echo = require(script.Echo)\nreturn Echo.createElement(\"Sound\", { Handle = 1 })");
    is_right("local New = require(script.New)\nreturn New(\"TextLabel\", { ThemeTag = 1, Corner = 8 })");
    is_right("local New = require(script.New)\nreturn New \"TextLabel\" { ThemeTag = 1, Corner = 8 }");
    is_right("local function createElement(class, about)\n\treturn about\nend\nreturn createElement(\"Frame\", { Corner = 8 })");
}

/// A test without Roblox gives its own objects in place of those of Roblox.
#[test]
fn a_stand_in_for_something_of_roblox() {
    let store = "local Store = game:GetService(\"DataStoreService\")\n";
    let unknown = "Roblox's list has no method 'Install' for DataStoreService";
    is_wrong(&format!("{store}Store:Install(1)"), 2, unknown);
    // This only runs if it isn't what Roblox gives.
    is_right(&format!("{store}if typeof(Store) ~= \"Instance\" then\n\tStore:Install(1)\nend"));
    is_right(&format!("{store}if not (typeof(Store) == \"Instance\") then\n\tStore:Install(1)\nend"));
    let asks = "local function isMock(service: any): boolean\n\treturn typeof(service) ~= \"Instance\"\nend\n";
    is_right(&format!("{asks}{store}if isMock(Store) and script then\n\tStore:Install(1)\nend"));
    // This runs with the one of Roblox, and so does what comes after it.
    is_wrong(&format!("{store}if typeof(Store) == \"Instance\" then\n\tStore:Install(1)\nend"), 3, unknown);
    is_wrong(&format!("{asks}{store}if not isMock(Store) then\n\tStore:Install(1)\nend"), 6, unknown);
    is_wrong(&format!("{store}if typeof(Store) ~= \"Instance\" then\n\tprint(1)\nend\nStore:Install(1)"), 5, unknown);
    // "type" says "userdata" for everything of Roblox, so this always runs.
    is_wrong(&format!("{store}if type(Store) ~= \"Instance\" then\n\tStore:Install(1)\nend"), 3, unknown);
    // It can be missing, and then this runs.
    let door = "local door = workspace:FindFirstChildOfClass(\"Model\")\nif typeof(door) ~= \"Instance\" then";
    is_wrong(&format!("{door}\n\tdoor:Open()\nend"), 3, "Roblox's list has no method 'Open' for Model");
}

#[test]
fn a_type_that_says_that_it_can_be_anything() {
    is_right("local Present: any = game:GetService(\"Players\")\nPresent:Joins(1)");
    is_right("local step = game:GetService(\"RunService\").Heartbeat :: any\nstep:Fire(1)");
    is_right("(game:GetService(\"Players\") :: any):Joins(1)");
    // A slip is still one.
    is_wrong(
        "local Present: any = game:GetService(\"Players\")\nPresent:GetPlayer(1)",
        2,
        "Players has no method 'GetPlayer'; did you mean 'GetPlayers'?",
    );
    is_wrong(
        "local Present: Players = game:GetService(\"Players\")\nPresent:Joins(1)",
        2,
        "Roblox's list has no method 'Joins' for Players",
    );
}

/// A class that makes two events and uses them in `work`.
fn a_class_with_events(work: &str) -> String {
    format!(
        "local Broker = {{}}\nBroker.__index = Broker\nfunction Broker.new()\n\treturn setmetatable({{ _ready = \
         Instance.new(\"BindableEvent\"), _count = 0 }}, Broker)\nend\nfunction Broker:work()\n\t{work}\nend\n\
         return Broker"
    )
}

#[test]
fn what_a_class_keeps_in_a_field() {
    is_wrong(
        &a_class_with_events("self._ready:Connect(print)"),
        7,
        "Roblox's list has no method 'Connect' for BindableEvent",
    );
    is_wrong(
        &a_class_with_events("task.delay(1, function() self._ready.Event:Fire() end)"),
        7,
        "Roblox's list has no method 'Fire' for RBXScriptSignal",
    );
    is_right(&a_class_with_events("self._ready.Event:Connect(print)\n\tself._ready:Fire(self._count)"));
    let filter = "local Box = {}\nBox.__index = Box\nfunction Box.new()\n\tlocal self = setmetatable({}, Box)\n\tself.Params = \
                  OverlapParams.new()\n\treturn self\nend\nfunction Box:skip(it)\n\tself.Params.FilterDescendantsInstances = \
                  table.insert(self.Params.FilterDescendantsInstances or {}, it)\nend\nreturn Box";
    is_wrong(filter, 9, "'FilterDescendantsInstances' takes a list, but this is nil");
    // Letting go of it doesn't make it something else.
    is_wrong(
        &a_class_with_events("self._ready:Connect(print)\nend\nfunction Broker:stop()\n\tself._ready = nil"),
        7,
        "Roblox's list has no method 'Connect' for BindableEvent",
    );
}

#[test]
fn a_field_that_can_hold_something_else() {
    let twice = |more: &str| format!("self._ready:Connect(print)\nend\nfunction Broker:change(new, name)\n\t{more}");
    is_right(&a_class_with_events(&twice("self._ready = new")));
    is_right(&a_class_with_events(&twice("self._ready = self._ready.Event")));
    is_right(&a_class_with_events(&twice("self._count, self._ready = new()")));
    is_right(&a_class_with_events(&twice("self[name] = new")));
    is_right(&a_class_with_events(&twice("rawset(self, name, new)")));
    is_right(&a_class_with_events(&twice("return { _ready = new }")));
    is_right(&a_class_with_events(&twice("return { [\"_ready\"] = new }")));
    is_right(&a_class_with_events("self._ready:Connect(print)\nend\nfunction Broker:_ready()\n\treturn 1"));
    // A size is often only the start: whoever makes the box puts a number there for a ball.
    let size =
        "local Box = {}\nBox.__index = Box\nfunction Box.new()\n\tlocal self = setmetatable({}, Box)\n\tself.Size = \
                Vector3.new()\n\treturn self\nend\nfunction Box:look()\n\treturn \
                workspace:GetPartBoundsInRadius(Vector3.zero, self.Size)\nend\nreturn Box";
    is_right(size);
    // Nobody knows what this one is.
    is_right(&a_class_with_events("local other = self._other\n\tother._ready:Connect(print)"));
}

/// A script whose variables are only filled inside a function, and then used in another one.
fn a_filled_variable(fill: &str, more: &str) -> String {
    format!(
        "local root\nlocal character = ...\nlocal function fill(new)\n\t{fill}\nend\nlocal function move(by)\n\treturn root * \
         CFrame.new(0, 5, 0)\nend\nfill(...)\nmove(1)\n{more}"
    )
}

#[test]
fn a_variable_that_is_filled_in_a_function() {
    let message = "This is an Instance, and calculating with it fails";
    is_wrong(&a_filled_variable("root = character:WaitForChild(\"Root\")", ""), 7, message);
    is_wrong(
        &a_filled_variable("root = nil\n\troot = Instance.new(\"Part\")", ""),
        8,
        "This is a Part, and calculating with it fails",
    );
}

#[test]
fn a_variable_that_can_hold_something_else() {
    let wait = "root = character:WaitForChild(\"Root\")";
    is_right(&a_filled_variable(wait, "root = CFrame.new()"));
    is_right(&a_filled_variable(wait, "character, root = two()\nfunction two()\n\treturn 1, CFrame.new()\nend"));
    is_right(&a_filled_variable("root = character:WaitForChild(\"Root\").CFrame", ""));
    is_right(&a_filled_variable("root = new", ""));
    is_right(&a_filled_variable("for _, own in new do\n\t\troot = own\n\tend", ""));
    // Its own "WaitForChild" can give anything.
    is_right(&a_filled_variable(wait, "local own = {}\nfunction own:WaitForChild()\n\treturn CFrame.new()\nend"));
}

#[test]
fn a_part_that_the_game_wrapped() {
    // Two functions that no part has: it is something of the game's own, which answers "IsA" for the part inside.
    is_right(
        "return function(gui)\n\tlocal part = gui.Adornee\n\tif part:IsA(\"BasePart\") then\n\t\treturn \
         part:Project(1), part:GetWrappedInstance()\n\tend\nend",
    );
    // A single one can be a mistake, also if it is there twice.
    let once = "return function(gui)\n\tlocal part = gui.Adornee\n\tif part:IsA(\"BasePart\") then\n\t\treturn \
                part:Project(1), part:Project(2)\n\tend\nend";
    assert_eq!(errors(once).len(), 2);
    // This one was made here.
    assert_eq!(errors("local part = Instance.new(\"Part\")\npart:Project(1)\npart:Unwrap()").len(), 2);
}

#[test]
fn a_connection_that_a_class_keeps() {
    let kept = |stop: &str| {
        format!(
            "local RunService = game:GetService(\"RunService\")\nlocal Box = {{}}\nBox.__index = Box\nfunction Box:start()\n\t\
             self._loop = RunService.Heartbeat:Connect(print)\nend\nfunction Box:stop()\n\t{stop}\nend\nreturn Box"
        )
    };
    is_wrong(
        &kept("if self._loop then\n\t\tself._loop:Destroy()\n\tend"),
        9,
        "Roblox's list has no method 'Destroy' for RBXScriptConnection",
    );
    is_right(&kept("self._loop:Disconnect()"));
    is_right(&kept("self._loop = nil"));
    // A signal of the game's own gives whatever it wants.
    is_right(&kept("self._loop = self.Changed:Connect(print)\n\tself._loop:Destroy()"));
    // And in a variable.
    let variable = |stop: &str| {
        format!(
            "local loop\nlocal function start()\n\tloop = game:GetService(\"RunService\").Heartbeat:Connect(print)\nend\n\
             local function stop()\n\tloop:{stop}\nend\nreturn {{ start, stop }}"
        )
    };
    is_wrong(&variable("Destroy()"), 6, "Roblox's list has no method 'Destroy' for RBXScriptConnection");
    is_right(&variable("Disconnect()"));
}
