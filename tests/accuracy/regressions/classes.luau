--@ family: object-oriented
--@ about: A class that is built on one other class, and misspelt functions of both.
--@@ ReplicatedStorage.Cart (ModuleScript)
local Cart = {}
Cart.__index = Cart
function Cart.new(owner)
	return setmetatable({ owner = owner, things = {}, onFull = print }, Cart)
end
function Cart:put(thing)
	table.insert(self.things, thing)
	self:refresh() --! failing-line: fine | an object of Clever has a function for every name
end
function Cart:describe()
	return "a cart"
end
return Cart
--@@ ReplicatedStorage.Child (ModuleScript)
local Cart = require(script.Parent.Cart)
local Child = setmetatable({}, Cart)
Child.__index = Child
function Child.new(owner)
	local self = setmetatable(Cart.new(owner), Child)
	self.onSell = print
	return self
end
function Child:sell(thing)
	table.remove(self.things, table.find(self.things, thing))
end
function Child:sellAll()
	self:sel("all") --! failing-line: confirmed | Third could have it, but no script has a "sel"
end
return Child
--@@ ReplicatedStorage.Wagon (ModuleScript)
local Cart = require(script.Parent.Cart)
local Wagon = {}
Wagon.__index = Wagon
setmetatable(Wagon, { __index = Cart })
function Wagon.new(owner)
	local self = Cart.new(owner)
	setmetatable(self, Wagon)
	return self
end
function Wagon:pull() end
function Wagon:start()
	self.onStop = print
	self:pul() --! missing-function: confirmed
	self:pull() --! missing-function: fine
	self:put("nothing") --! missing-function: fine | from the other class
	self:onStop() --! missing-function: fine | a field
	self:close() --! missing-function: fine | nothing here is called nearly the same
end
return Wagon
--@@ ReplicatedStorage.Mixed (ModuleScript)
local Cart = require(script.Parent.Cart)
local Mixed = setmetatable({}, Cart)
Mixed.__index = Mixed
for name, value in { jump = print } do
	Mixed[name] = value
end
function Mixed.new(owner)
	return setmetatable(Cart.new(owner), Mixed)
end
return Mixed
--@@ ReplicatedStorage.Third (ModuleScript)
local Child = require(script.Parent.Child)
local Third = setmetatable({}, Child)
Third.__index = Third
function Third.new(owner)
	return setmetatable(Child.new(owner), Third)
end
return Third
--@@ ReplicatedStorage.Clever (ModuleScript)
local Cart = require(script.Parent.Cart)
local Clever = setmetatable({}, { __index = function(_, name) return Cart[name] or print end })
Clever.__index = Clever
function Clever.new(owner)
	return setmetatable(Cart.new(owner), Clever)
end
return Clever
--@@ ServerScriptService.Adds (Script)
local Child = require(game.ReplicatedStorage.Child)
function Child:paint(color)
	self.color = color
end
--@@ ServerScriptService.AddsToCart (Script)
local Cart = require(game.ReplicatedStorage.Cart)
function Cart:wash()
	self.isClean = true
end
--@@ ServerScriptService.Uses (Script)
local Child = require(game.ReplicatedStorage.Child)
local Wagon = require(game.ReplicatedStorage.Wagon)
local Mixed = require(game.ReplicatedStorage.Mixed)
local Third = require(game.ReplicatedStorage.Third)
local Clever = require(game.ReplicatedStorage.Clever)
local child = Child.new("a")
child:sell("apple")
child:put("apple")
child:sll("apple") --! missing-function: confirmed
child:puut("apple") --! missing-function: confirmed
child:paint("red") --! missing-function: fine | another script adds it
child:wash() --! missing-function: fine | another script adds it to the class below
child:onFull() --! missing-function: fine | a field that the other class sets
local wagon = Wagon.new("b")
wagon:pull()
wagon:put("pear")
wagon:pul() --! missing-function: confirmed
local mixed = Mixed.new("c")
mixed:jump() --! missing-function: fine | from the loop
local third = Third.new("d")
third:fly() --! failing-line: confirmed | no script has a "fly", and official Luau stops here
local clever = Clever.new("e")
clever:anything() --! missing-function: fine | a function gives it whatever is asked for
