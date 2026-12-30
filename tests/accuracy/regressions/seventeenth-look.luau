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
--@@ ServerScriptService.Bans (Script)
local store = game:GetService("DataStoreService"):GetDataStore("Bans")
game.Players.PlayerAdded:Connect(function(player)
	local ban
	local loaded, problem = pcall(function() --! ignored-load-error: fine | only a failure gives a second value
		ban = store:GetAsync(player.UserId)
	end)
	if not problem and ban then
		player:Kick("Banned")
	end
end)
game.Players.PlayerRemoving:Connect(function(player)
	local known, notes = pcall(function() --! ignored-load-error: confirmed | here it is what was loaded
		return store:GetAsync(player.UserId)
	end)
	notes = notes or {}
	notes.left = os.time()
	pcall(function()
		store:SetAsync(player.UserId, notes)
	end)
end)
game:BindToClose(function()
	task.wait(2)
end)
--@@ ServerScriptService.MockStores (ModuleScript)
local MockStores = {}
function MockStores.GetDataStore(_, name)
	local store, data = {}, {}
	function store:SetAsync(key, value)
		data[key] = value
	end
	function store:GetAsync(key)
		return data[key]
	end
	return store
end
return MockStores
--@@ ServerScriptService.Notes (Script)
local MockStores = require(script.Parent.MockStores)
local notes = MockStores.GetDataStore(MockStores, "Notes") --! unprotected-save: fine | this makes a store, and saves nothing
print(notes:GetAsync("one"))
local made, more = pcall(MockStores.GetDataStore, MockStores, "More")
print(made and more)
--@@ ServerScriptService.BestScore (Script)
local store = game:GetService("DataStoreService"):GetDataStore("BestScore")
local best = {}
local function load(player)
	local ok, value = pcall(function()
		return store:GetAsync(player.UserId)
	end)
	if not ok then --! ignored-load-error: fine | the save keeps the higher number
		warn(value)
		return 0
	end
	return if typeof(value) == "number" then value else 0
end
game.Players.PlayerAdded:Connect(function(player)
	best[player] = load(player)
end)
game.Players.PlayerRemoving:Connect(function(player)
	local score = best[player]
	pcall(function()
		store:UpdateAsync(player.UserId, function(old)
			return math.max(if typeof(old) == "number" then old else 0, score)
		end)
	end)
end)
--@@ ServerScriptService.LastScore (Script)
local store = game:GetService("DataStoreService"):GetDataStore("LastScore")
local best = {}
local function load(player)
	local ok, value = pcall(function()
		return store:GetAsync(player.UserId)
	end)
	if not ok then --! ignored-load-error: confirmed | the save only looks at the old number
		warn(value)
		return 0
	end
	return if typeof(value) == "number" then value else 0
end
game.Players.PlayerAdded:Connect(function(player)
	best[player] = load(player)
end)
game.Players.PlayerRemoving:Connect(function(player)
	local score = best[player]
	pcall(function()
		store:UpdateAsync(player.UserId, function(old)
			return if old == score then nil else score
		end)
	end)
end)
--@@ ServerScriptService.Measure (ModuleScript)
local Measure = {}
function Measure.of(run)
	local canMeasure = type(debug.iscoverageenabled) == "function"
	if not canMeasure or not debug.iscoverageenabled() then --! failing-line: fine | the script asks first whether there is one
		return nil
	end
	return run
end
function Measure.sum(list)
	local total = 0
	for _, one in list do
		total += math.weigh(one) --! failing-line: confirmed | nobody asks for this one
	end
	return total
end
return Measure
--@@ ServerScriptService.UsesMeasure (Script)
local Measure = require(script.Parent.Measure)
print(Measure.of(print), Measure.sum({ 1, 2 }))
