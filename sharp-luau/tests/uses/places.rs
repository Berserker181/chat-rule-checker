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
    let of_door = game.replace("Window:SetAttribute(\"Open\", true) --! exact writes", "Window:SetAttribute(\"Open\", true)");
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
