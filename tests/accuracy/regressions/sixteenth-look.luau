--@ family: events and classes
--@ about: An own Connect that takes a name first, a handler that a metatable takes off, and fields and functions that nothing ever gives.
--@@ ReplicatedStorage.Net (ModuleScript)
local Net = {}
function Net:Connect(name, handler)
	print(name, handler)
end
return Net
--@@ ReplicatedStorage.Event (ModuleScript)
local Event = {}
Event.__index = Event
Event.__add = function(self, handler)
	self.handlers[handler] = true
	return self
end
Event.__sub = function(self, handler)
	self.handlers[handler] = nil
	return self
end
function Event.new()
	return setmetatable({ handlers = {} }, Event)
end
function Event:once(handler)
	local event = self
	local function only()
		event -= only --! failing-line: fine | __sub takes the handler off
		handler()
	end
	event += only --! failing-line: fine | __add puts it in
end
return Event
--@@ ServerScriptService.Start (Script)
local Storage = game:GetService("ReplicatedStorage")
local Net = require(Storage.Net)
local Event = require(Storage.Event)
Net:Connect("opened", print) --! failing-line: fine | the module's own function takes a name first
local event = Event.new()
event:once(print)
--@@ ReplicatedStorage.Screen (ModuleScript)
local Screen = {}
Screen.__index = Screen
function Screen.new()
	local self = setmetatable({}, Screen)
	self.parts = {}
	self.action = game:GetService("ReplicatedStorage"):WaitForChild("Remotes"):WaitForChild("Action")
	return self
end
function Screen:draw()
	print(self.parts)
end
function Screen:clear(name)
	self.parts[name] = nil --! failing-line: fine | "new" gives it
	self.action:Destroy() --! failing-line: fine | "new" gives it
	self.changed:Disconnect() --! failing-line: confirmed | nothing ever gives an object "changed"
	self.draw() --! wrong-call: confirmed | "draw" needs the object
end
function Screen.wrap(graph)
	graph:walkAll() --! failing-line: confirmed | nothing in the game has a function "walkAll"
	return Screen.make(graph) --! failing-line: confirmed | the module only has "new"
end
return Screen
--@@ ServerScriptService.Show (Script)
local Screen = require(game:GetService("ReplicatedStorage").Screen)
Screen.new():clear("a")
Screen.wrap(_G.graph)
