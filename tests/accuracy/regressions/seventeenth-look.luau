--@ family: an ordinary game
--@ about: Wrong warnings from games that nobody had looked at before the third round.
--@@ ServerScriptService.SaveQueue (ModuleScript)
local SaveQueue = {}
function SaveQueue.new(backend)
	local self, slots = {}, {}
	local function run(slot)
		backend.spawn(function()
			local write = slot.next
			local ok, err = pcall(function()
				write()
			end)
			if not ok then
				warn(err)
			end
		end)
	end
	function self.submitAndWait(_self, key, write)
		slots[key] = { next = write }
		run(slots[key])
		return true
	end
	function self.later(_self, key, write)
		slots[key] = { next = write }
		write()
		return true
	end
	return self
end
return SaveQueue
--@@ ServerScriptService.Coordinator (ModuleScript)
local SaveQueue = require(script.Parent.SaveQueue)
local Coordinator = {}
Coordinator.line = SaveQueue.new(task)
return Coordinator
--@@ ServerScriptService.Settings (Script)
local Coordinator = require(script.Parent.Coordinator)
local store = game:GetService("DataStoreService"):GetDataStore("Settings")
local saves = Coordinator.line
saves:submitAndWait("one", function()
	store:SetAsync("one", 1) --! unprotected-save: fine | what gets this function runs it in pcall
end)
saves:later("two", function()
	store:SetAsync("two", 2) --! unprotected-save: confirmed | this one runs it without
end)
