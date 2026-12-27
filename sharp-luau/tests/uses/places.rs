//! Small games with a label at each place that an answer has to name.

use crate::small::{holds, Small};

const SHOP: &str = "
== ReplicatedStorage.Shop
local Shop = {}
function Shop.buy(item, count) --! exact defines
	return item, count
end
function Shop.sell(item)
	return Shop.buy(item, 1) --! exact calls
end
return Shop
";

#[test]
fn a_function_of_a_module() {
    holds(
        "field ReplicatedStorage.Shop buy",
        &(SHOP.to_owned()
            + r#"
== ServerScriptService.Main (Script)
local Shop = require(game.ReplicatedStorage.Shop)
Shop.buy("Sword", 1) --! exact calls
local buy = Shop.buy --! exact reads
buy("Sword", 2) --! worked out calls
print("Shop.buy") -- Shop.buy
local text = { buy = 1 }
print(text.buy)
"#),
    );
}

#[test]
fn a_table_that_is_written_down() {
    holds(
        "field ReplicatedStorage.Config Damage",
        r#"
== ReplicatedStorage.Config
return {
	Damage = 5, --! exact defines
	Speed = 2,
	["Range"] = 3,
	Boss = { Damage = 50 },
}
== ServerScriptService.Fight (Script)
local Config = require(game.ReplicatedStorage.Config)
print(Config.Damage) --! exact reads
print(Config["Damage"]) --! exact reads
print(Config.Boss.Damage)
Config.Damage = 6 --! exact writes
Config.Damage += 1 --! exact writes
local name = "Dam" .. "age"
print(Config[name]) --! worked out reads
"#,
    );
}

#[test]
fn something_in_a_field() {
    holds(
        "field ReplicatedStorage.Config Boss.Damage",
        r#"
== ReplicatedStorage.Config
return {
	Damage = 5,
	Boss = { Damage = 50 }, --! exact defines
}
== ServerScriptService.Fight (Script)
local Config = require(game.ReplicatedStorage.Config)
print(Config.Damage)
print(Config.Boss.Damage) --! exact reads
local boss = Config.Boss
print(boss.Damage) --! worked out reads
"#,
    );
}

#[test]
fn names_that_are_only_known_later() {
    holds(
        "field ReplicatedStorage.Config Damage",
        r#"
== ReplicatedStorage.Config
return {
	Damage = 5, --! exact defines
}
== ServerScriptService.Fight (Script)
local Config = require(game.ReplicatedStorage.Config)
local function get(name)
	return Config[name] --! can't be followed reads
end
for name, value in Config do --! can't be followed reads
	print(name, value)
end
for name in pairs(Config) do --! can't be followed reads
	print(name, get(name))
end
"#,
    );
}

/// A number, a yes or no, and a player's number are never the name of a field.
#[test]
fn a_key_that_is_no_name() {
    holds(
        "field ReplicatedStorage.Config Damage",
        r#"
== ReplicatedStorage.Config
return {
	Damage = 5, --! exact defines
}
== ServerScriptService.Fight (Script)
local Config = require(game.ReplicatedStorage.Config)
local function get(player, thing, name)
	print(Config[1], Config[true], Config[player.UserId], Config[#thing])
	print(thing[1], thing[player.UserId])
	print(Config[name]) --! can't be followed reads
end
for at = 1, 3 do
	print(Config[at])
end
get()
"#,
    );
}

/// Here nobody knows what `thing` is, and so its keys could be fields of any module. Numbers couldn't.
#[test]
fn keys_that_are_no_names_do_not_stop_a_new_name() {
    let can_be_renamed = |line: &str| {
        let mut game = Small::new(&format!(
            r#"
== ReplicatedStorage.Config
local Config = {{}}
function Config.damage()
end
return Config
== ServerScriptService.Fight (Script)
local Config = require(game.ReplicatedStorage.Config)
Config.damage()
require(script.Parent.Other)({{ Config }}, "damage", 1)
== ServerScriptService.Other
return function(things, name, player)
	for _, thing in things do
		{line}
	end
end
"#
        ));
        let about = game.about("field ReplicatedStorage.Config damage");
        game.rename(&about, "harm").why_not.is_none()
    };
    assert!(!can_be_renamed("thing[name]()"));
    assert!(can_be_renamed("thing[1](thing[player.UserId](), thing[#things]())"));
}

/// Where neither the thing nor the name is known, there is no place to show. It is counted instead.
#[test]
fn a_child_that_nobody_can_know_is_counted() {
    let count = |line: &str| {
        let mut game = Small::new(&format!(
            r#"
== ServerScriptService.Main (Script)
print(workspace.Door)
return function(part, name)
	{line}
end
"#
        ));
        let about = game.about("thing Workspace.Door");
        game.ask(&about).elsewhere
    };
    assert_eq!(count("print(part:FindFirstChild(name))"), 1);
    assert_eq!(count("print(part.Map:FindFirstChild(name))"), 1);
    assert_eq!(count("print(part:WaitForChild(\"Map\"):FindFirstChild(name))"), 1);
    assert_eq!(count("print(part.Map[name])"), 1);
    assert_eq!(count("print(part[1], part.Map:FindFirstChild(\"Window\"))"), 0);
}

#[test]
fn a_module_that_goes_to_somebody_else() {
    holds(
        "field ReplicatedStorage.Shop buy",
        &(SHOP.to_owned()
            + r#"
== ServerScriptService.Main (Script)
local Shop = require(game.ReplicatedStorage.Shop)
local Other = require(game.ReplicatedStorage.Other)
Other.use(Shop)
== ReplicatedStorage.Other
local Other = {}
function Other.use(shop)
	shop.buy("Sword") --! possible calls
end
return Other
"#),
    );
}

#[test]
fn a_module_that_stays_leaves_strangers_alone() {
    holds(
        "field ReplicatedStorage.Shop buy",
        &(SHOP.to_owned()
            + r#"
== ServerScriptService.Main (Script)
local Shop = require(game.ReplicatedStorage.Shop)
Shop.buy("Sword") --! exact calls
== ReplicatedStorage.Other
local Other = {}
function Other.use(shop)
	shop.buy("Sword")
end
return Other
"#),
    );
}

#[test]
fn modules_that_hand_it_on() {
    holds(
        "field ReplicatedStorage.Shop buy",
        &(SHOP.to_owned()
            + r#"
== ReplicatedStorage.All
return {
	Shop = require(script.Parent.Shop),
}
== ReplicatedStorage.Again
return require(script.Parent.Shop)
== ReplicatedStorage.Only
local Shop = require(script.Parent.Shop)
return {
	purchase = Shop.buy, --! exact reads
}
== ServerScriptService.Main (Script)
local All = require(game.ReplicatedStorage.All)
All.Shop.buy("Sword") --! worked out calls
local Again = require(game.ReplicatedStorage.Again)
Again.buy("Sword") --! worked out calls
local Only = require(game.ReplicatedStorage.Only)
Only.purchase("Sword") --! worked out calls
"#),
    );
}

#[test]
fn modules_that_need_each_other() {
    holds(
        "field ReplicatedStorage.One go",
        r#"
== ReplicatedStorage.One
local One = {}
local Two = require(script.Parent.Two)
function One.go() --! exact defines
	return Two.go()
end
return One
== ReplicatedStorage.Two
local Two = {}
function Two.go()
	return require(script.Parent.One).go() --! exact calls
end
return Two
"#,
    );
}

#[test]
fn a_class_and_its_objects() {
    holds(
        "field ReplicatedStorage.Cart add",
        r#"
== ReplicatedStorage.Cart
local Cart = {}
Cart.__index = Cart
function Cart.new()
	return setmetatable({ items = {} }, Cart)
end
function Cart:add(item) --! exact defines
	table.insert(self.items, item)
end
function Cart:addAll(items)
	for _, item in items do
		self:add(item) --! worked out calls
	end
end
return Cart
== ServerScriptService.Main (Script)
local Cart = require(game.ReplicatedStorage.Cart)
local cart = Cart.new()
cart:add("Sword") --! worked out calls
Cart.add(cart, "Shield") --! exact calls
"#,
    );
}

#[test]
fn hidden_and_captured_variables() {
    holds(
        "variable ServerScriptService.Main:1 count",
        r#"
== ServerScriptService.Main (Script)
local count = 0 --! exact defines
local function add()
	count += 1 --! exact writes
	local count = "another"
	print(count)
end
add()
for count = 1, 3 do
	print(count)
end
print(count, "count", { count = 1 }) --! exact reads
"#,
    );
}

#[test]
fn a_thing_in_the_game() {
    holds(
        "thing Workspace.Map.Door",
        r#"
== ServerScriptService.Main (Script)
local door = workspace.Map.Door --! exact reads
door.Transparency = 1 --! exact writes
door.Touched:Connect(print) --! exact listens
workspace.Map:WaitForChild("Door"):Destroy() --! exact calls
game.Workspace.Map["Door"].Handle.Size = 1 --! exact goes through
print(workspace.Map.Window, workspace.Door)
local map = workspace:FindFirstChild("Map")
map:FindFirstChild("Door").Name = "Gate" --! exact writes
local function open(part)
	part.Door.Transparency = 0 --! possible writes
	part.Window.Transparency = 0
	-- Many things have a "Map" in them. Naming these too would name half of all loops.
	print(part.Map:GetChildren())
end
open(map)
for _, one in workspace.Map:GetChildren() do --! can't be followed reads
	one:Destroy()
end
for _, one in workspace.Other:GetChildren() do
	one:Destroy()
end
"#,
    );
}

#[test]
fn a_thing_that_a_script_makes_is_only_possible() {
    holds(
        "thing Workspace.Door",
        r#"
== ServerScriptService.Main (Script)
local door = Instance.new("Part")
door.Name = "Door" --! possible writes
door.Parent = workspace
if door.Name == "Door" then --! possible reads
	print("Door")
end
"#,
    );
}

#[test]
fn twins_are_never_certain() {
    let mut game = Small::new(
        r#"
== ServerScriptService.Main (Script)
require(game.ReplicatedStorage.Shop) --! possible loads
== ReplicatedStorage.Shop
return { a = 1 }
== ReplicatedStorage.Shop
return { a = 2 }
"#,
    );
    game.holds("thing ReplicatedStorage.Shop");
}

#[test]
fn who_loads_a_module() {
    holds(
        "thing ReplicatedStorage.Items.Shop",
        r#"
== ReplicatedStorage.Items.Shop
return {}
== ReplicatedStorage.Items.Other
return require(script.Parent.Shop) --! exact loads
== ServerScriptService.Main (Script)
require(game.ReplicatedStorage.Items.Shop) --! exact loads
require("../ReplicatedStorage/Items/Shop") --! exact loads
local items = game:GetService("ReplicatedStorage").Items
require(items.Shop) --! exact loads
require(items:WaitForChild("Shop")) --! exact loads
"#,
    );
}

#[test]
fn attributes_and_tags() {
    let game = r#"
== ServerScriptService.Main (Script)
local door = workspace.Door
door:SetAttribute("Open", true) --! exact writes
print(door:GetAttribute("Open")) --! exact reads
door:GetAttributeChangedSignal("Open"):Connect(print) --! exact listens
door:SetAttribute("Closed", true)
workspace.Window:SetAttribute("Open", true) --! exact writes
local name = if math.random() > 0.5 then "Open" else "Closed"
door:SetAttribute(name, true) --! can't be followed writes
game:GetService("CollectionService"):AddTag(door, "Open")
"#;
    holds("attribute Open", game);
    let of_door =
        game.replace("Window:SetAttribute(\"Open\", true) --! exact writes", "Window:SetAttribute(\"Open\", true)");
    holds("attribute Open of Workspace.Door", &of_door);
    holds(
        "tag Door",
        r#"
== ServerScriptService.Main (Script)
local tags = game:GetService("CollectionService")
tags:AddTag(workspace.Door, "Door") --! exact writes
print(tags:HasTag(workspace.Door, "Door")) --! exact reads
for _, door in tags:GetTagged("Door") do --! exact reads
	print(door:HasTag("Window"), door:HasTag("Door")) --! exact reads
end
tags:GetInstanceAddedSignal("Door"):Connect(print) --! exact listens
"#,
    );
}

#[test]
fn what_all_scripts_share() {
    holds(
        "shared Coins",
        r#"
== ServerScriptService.One (Script)
_G.Coins = 5 --! exact writes
== ServerScriptService.Two (Script)
print(_G.Coins, _G.Other) --! exact reads
local all = _G
all.Coins += 1 --! exact writes
print(_G[tostring(1)]) --! can't be followed reads
"#,
    );
}

#[test]
fn a_module_in_the_module() {
    holds(
        "field ServerStorage.Tools buy",
        r#"
== ServerStorage.Tools
local Me = {}
function Me.buy(a, b) return a + b end --! exact defines
return Me
== ServerStorage.Tools.buy
local Tools = require(script.Parent)
local Me = {}
function Me.buy(a, b)
	return Tools.buy(a, b) --! exact calls
end
return Me
"#,
    );
}

const SERVICE: &str = "
== ServerScriptService.Services.Market
local Market = {}
function Market.start() --! exact defines
end
return Market
== ServerScriptService.Services.Other
return { stop = function() end }
";

/// How many real games start: every module of a folder is loaded, and then all have the same function called.
#[test]
fn all_services_are_loaded_in_a_loop() {
    holds(
        "field ServerScriptService.Services.Market start",
        &(SERVICE.to_owned()
            + r#"
== ServerScriptService.Main (Script)
local Services: { [string]: any } = {}
local folder = script.Parent:WaitForChild("Services")
for _, name in { "Market", "Other" } do
	Services[name] = require(folder:WaitForChild(name) :: ModuleScript)
end
for _, name in { "Market", "Other" } do
	local service = Services[name]
	if service.start then --! possible reads
		service.start() --! possible calls
	end
end
Services.Market.start() --! possible calls
"#),
    );
}

#[test]
fn all_services_are_loaded_from_the_children() {
    holds(
        "field ServerScriptService.Services.Market start",
        &(SERVICE.to_owned()
            + r#"
== ServerScriptService.Main (Script)
for _, module in script.Parent.Services:GetChildren() do
	local service = require(module)
	service.start() --! possible calls
end
for _, module in script.Parent.Services:GetChildren() do
	if module:IsA("ModuleScript") then
		require(module :: any).start() --! possible calls
	end
end
"#),
    );
}

#[test]
fn a_loaded_service_is_handed_to_another_script() {
    holds(
        "field ServerScriptService.Services.Market start",
        &(SERVICE.to_owned()
            + r#"
== ServerScriptService.Main (Script)
local S = {}
for _, name in { "Market", "Other" } do
	S[name] = require(script.Parent.Services:WaitForChild(name))
end
require(script.Parent.Receipts).init(S)
== ServerScriptService.Receipts
local Receipts = { cached = {} :: { [string]: any } }
local function services()
	return Receipts.cached
end
function Receipts.init(all)
	Receipts.cached = all
end
function Receipts.buy()
	services().Market.start() --! possible calls
end
return Receipts
"#),
    );
}

/// "require" is used in another way than by its name and brackets.
#[test]
fn services_are_loaded_with_a_cast() {
    for load in ["(require :: any)(module)", "load(module)", "others.load(module)"] {
        holds(
            "field ServerScriptService.Services.Market start",
            &(SERVICE.to_owned()
                + &r#"
== ServerScriptService.Main (Script)
local load = require
local others = { load = require }
local all: { { name: string, service: any } } = {}
for _, name in { "Market", "Other" } do
	local module = script.Parent.Services:WaitForChild(name) :: ModuleScript
	local service = LOAD :: any
	table.insert(all, { name = name, service = service })
end
for _, entry in all do
	pcall(entry.service.start) --! possible reads
end
"#
                .replace("LOAD", load)),
        );
    }
}

#[test]
fn services_are_loaded_with_pcall() {
    holds(
        "field ServerScriptService.Services.Market start",
        &(SERVICE.to_owned()
            + r#"
== ServerScriptService.Main (Script)
local services = {}
for _, module in script.Parent.Services:GetChildren() do
	local good, result = pcall(require, module)
	if good then
		services[module.Name] = result
	end
end
for _, service in services do
	service.all = services
end
== ServerScriptService.Shops
local Shops = {}
function Shops.go()
	Shops.all.Market.start() --! possible calls
end
return Shops
"#),
    );
}

/// The object goes from hand to hand, and nobody can follow it.
#[test]
fn an_object_is_handed_to_another_module() {
    holds(
        "field ServerScriptService.Squad report",
        r#"
== ServerScriptService.Squad
local Squad = {}
Squad.__index = Squad
function Squad.new(size: number): any
	return setmetatable({ size = size, seen = nil }, Squad) :: any
end
function Squad:report(who) --! exact defines
	self.seen = who
end
return Squad
== ServerScriptService.Bot
local Bot = {}
Bot.__index = Bot
function Bot.new(config)
	return setmetatable({ squad = config.squad }, Bot)
end
function Bot:look(who)
	self.squad:report(who) --! possible calls
end
return Bot
== ServerScriptService.Main (Script)
local Squad = require(script.Parent.Squad)
local Bot = require(script.Parent.Bot)
Bot.new({ squad = Squad.new(3) }):look(1)
"#,
    );
}

/// `service[phase]()` can call any function of a service.
#[test]
fn a_registry_calls_by_name() {
    let mut game = Small::new(
        &(SERVICE.replace("return Market", "require(script.Parent.Parent.Registry).add(Market)\nreturn Market")
            + r#"
== ServerScriptService.Registry
local Registry = {}
local all, by = {}, {}
function Registry.add(service)
	by[service.name] = service
	table.insert(all, service)
end
function Registry.go(phase)
	for _, service in all do
		service[phase]()
	end
	for _, name in { "Market" } do
		local service = by[name]
		service[phase](service)
	end
end
return Registry
"#),
    );
    let about = game.about("field ServerScriptService.Services.Market start");
    let uses = game.ask(&about);
    assert_eq!(uses.elsewhere, 2);
}

/// Everything in the game is around this thing.
#[test]
fn a_loop_over_the_whole_game() {
    holds(
        "thing Workspace.Door",
        r#"
== ServerScriptService.Main (Script)
for _, one in game:GetDescendants() do --! can't be followed reads
	print(one.ClassName)
end
"#,
    );
}

/// Scripts of a player are copied. Around the copy is the player, and not what is around them in Studio.
#[test]
fn what_is_around_a_copied_script_is_not_certain() {
    holds(
        "thing StarterPlayer.StarterCharacterScripts",
        r#"
== StarterPlayer.StarterPlayerScripts.Main (LocalScript)
print(game.StarterPlayer.StarterCharacterScripts) --! exact reads
print(script.Parent.Parent.StarterCharacterScripts) --! possible reads
"#,
    );
}

/// What a player sees is a copy of what is in StarterGui.
#[test]
fn a_copy_is_never_exact() {
    holds(
        "thing StarterGui.Shop",
        r#"
== StarterPlayer.StarterPlayerScripts.Main (LocalScript)
print(game.StarterGui.Shop) --! exact reads
print(game.Players.LocalPlayer.PlayerGui.Shop) --! worked out reads
"#,
    );
}

/// `workspace` is a name of its own for a service, and no text that is put together.
#[test]
fn a_service_is_not_put_together() {
    let mut game = Small::new("\n== ServerScriptService.Main (Script)\nprint(workspace, game.Workspace)\n");
    let about = game.about("thing Workspace");
    let places = game.ask(&about).places;
    assert_eq!(places.len(), 2);
    assert!(places.iter().all(|place| !place.is_built));
}
