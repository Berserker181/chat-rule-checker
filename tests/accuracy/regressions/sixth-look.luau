--@ family: others
--@ about: What a trace of the last wrong warnings showed: a missing space before "end", a function that has the name of a store, a number that has the name of a function.
--@@ ReplicatedStorage.Frames (ModuleScript)
local function read(names, entries)
	local byName = {}
	for _, name in ipairs(names) do
		if not byName[name]then byName[name]={}end
		for _, entry in ipairs(entries) do byName[name][entry.key]=entry end --! failing-line: fine | the line above makes the table
	end
	return byName
end
local function readNone(names)
	local none
	for _, name in ipairs(names) do
		if not none then print(name)end
		none[name] = true --! failing-line: confirmed
	end
end
return { read, readNone }
--@@ ServerStorage.Session (ModuleScript)
local stores = game:GetService("DataStoreService")
local DataStore = {}
DataStore.__index = DataStore
function DataStore.new(name)
	local self = setmetatable({}, DataStore)
	self.DataStore = stores:GetDataStore(name)
	return self
end
function DataStore:GetAsync(key) --! unprotected-save: fine | this only says what the function does
	local ok, value = pcall(self.DataStore.GetAsync, self.DataStore, key)
	return if ok then value else nil
end
function DataStore:SetAsync(key, value)
	self.DataStore:SetAsync(key, value) --! unprotected-save: confirmed
end
return DataStore
--@@ ReplicatedStorage.Sounds (ModuleScript)
local Players = game:GetService("Players")
local Sounds = {}
local parts = { hit = { start = 1, stop = 2 } }
function Sounds.play(name)
	local part = parts[name]
	local region = part.start ~= nil and part.stop ~= nil
	print(region)
end
local function watch(character)
	character:GetAttributeChangedSignal("State"):Connect(function()
		Sounds.play("hit") --! stacking-loop: fine | "start" is a number here, not the function below
	end)
end
function Sounds.start()
	Players.LocalPlayer.CharacterAdded:Connect(watch)
	game:GetService("RunService").Heartbeat:Connect(function(passed)
		print(passed)
	end)
end
return Sounds
