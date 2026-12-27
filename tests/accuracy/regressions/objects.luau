--@ family: object-oriented
--@ about: Calls to objects of a class whose whole code is here.
--@@ ReplicatedStorage.Cart (ModuleScript)
local Cart = {}
Cart.__index = Cart
function Cart.new(owner)
	local self = setmetatable({ owner = owner, onEmpty = print }, Cart)
	self.things = {}
	self.onFull = print
	return self
end
function Cart:put(thing)
	table.insert(self.things, thing)
end
function Cart.count()
	return "none"
end
return Cart
--@@ ReplicatedStorage.Magic (ModuleScript)
local Magic = {}
Magic.__index = Magic
function Magic.new()
	return setmetatable({}, Magic)
end
for _, name in { "run", "stop" } do
	Magic[name] = print
end
return Magic
--@@ ReplicatedStorage.Child (ModuleScript)
local Cart = require(script.Parent.Cart)
local Child = setmetatable({}, Cart)
Child.__index = Child
function Child.new(owner)
	return setmetatable(Cart.new(owner), Child)
end
return Child
--@@ ServerScriptService.Carts (Script)
local Cart = require(game.ReplicatedStorage.Cart)
local Magic = require(game.ReplicatedStorage.Magic)
local Child = require(game.ReplicatedStorage.Child)
local cart = Cart.new(1)
cart:put("apple")
cart:take("apple") --! missing-function: confirmed
cart.onFull("full")
cart.onEmpty("empty")
cart.put("apple") --! wrong-call: confirmed
local magic = Magic.new()
magic:run() --! missing-function: fine | set in a loop
magic:jump() --! missing-function: fine | nobody knows what the loop sets
local child = Child.new(2)
child:put("pear") --! missing-function: fine | from the class that it is built on
local word = Cart.count()
print(word:upper()) --! missing-function: fine | not every function of a class makes an object
local other = Cart.new(3)
other = { take = print }
other:take() --! missing-function: fine | it is something else by now
local carts = {}
game.Players.PlayerAdded:Connect(function(player)
	carts[player] = Cart.new(player)
	carts[player]:put("bread")
	carts[player]:sell("bread") --! missing-function: confirmed
	carts[player].put("bread") --! wrong-call: confirmed
end)
game.Players.PlayerRemoving:Connect(function(player)
	carts[player] = nil
end)
local mixed = {}
mixed.a = { sell = print }
mixed["b"] = Cart.new(5)
mixed[1] = { sell = print }
mixed[1]:sell() --! missing-function: fine | not everything in it is a cart
local fast = Cart.new(6)
setmetatable(fast, { __index = function() return print end })
fast:race() --! missing-function: fine | another metatable
local slow = Cart.new(7)
slow.crawl = print
slow:crawl() --! missing-function: fine | set right here
