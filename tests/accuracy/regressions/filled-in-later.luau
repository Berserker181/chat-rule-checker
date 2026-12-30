--@ family: a library of shared modules
--@ about: Fields that others fill in, and libraries that are only used if they are there.
--@@ ReplicatedStorage.Panel (ModuleScript)
local Panel = {
	is_open = nil :: any,
	is_shut = nil,
}
return Panel
--@@ ServerScriptService.Board (Script)
local Panel = require(game.ReplicatedStorage.Panel)
print(Panel.is_open()) --! failing-line: fine | the type says that somebody fills this in
print(Panel.is_shut()) --! failing-line: confirmed | nobody fills this in
--@@ ReplicatedStorage.FindPromise (ModuleScript)
local found = script.Parent:FindFirstChild("Promise")
return function()
	return found ~= nil, found
end
--@@ ReplicatedStorage.Cleaner (ModuleScript)
local findPromise = require(script.Parent.FindPromise)
local hasPromise, Promise = findPromise()
local Cleaner = {}
function Cleaner:Add(one)
	if hasPromise then
		return Promise.resolveAll(one) --! failing-line: fine | only runs if there is a Promise
	end
	return one
end
return Cleaner
--@@ ServerScriptService.Use (Script)
require(game.ReplicatedStorage.Cleaner):Add(5)
--@@ ServerScriptService.Plain (Script)
local findPromise = require(game.ReplicatedStorage.FindPromise)
local hasPromise, Promise = findPromise()
print(hasPromise, Promise.resolveNone(5)) --! failing-line: confirmed | nothing here has this function
--@@ ServerScriptService.Walk (ModuleScript)
return function(suite)
	suite:Test("walks to the door", function(t)
		t:setAttribute("Workspace.Door", "Reached", false) --! failing-line: fine | the same library has respawn
		t:respawnFirst()
	end)
	suite:Test("opens the door", function(door)
		print(door:GetDescendants())
		door:setAttribute("Reached", false) --! failing-line: confirmed | nothing says that this isn't a part
		door:WaitforChild("Prompt") --! failing-line: confirmed | and neither does another mistake
	end)
end
--@@ ServerScriptService.Sums (ModuleScript)
return function()
	it("adds", function()
		expect(1 + 1).to.equalTwo(2) --! failing-line: fine | who runs this gives it "it" and "expect"
	end)
	local sums = {}
	print(sums.of(1).equalTwo(2)) --! failing-line: confirmed | this table is made here
end
