--@ family: others
--@ about: What was still wrong among the judged warnings of three measurements, and what must stay reported next to it.
--@@ ServerScriptService.Promises (Script)
local Promise = require(script.Promise)
local store = game:GetService("DataStoreService"):GetDataStore("Coins")
local function load(key)
	return Promise.defer(function(resolve)
		resolve(store:GetAsync(key)) --! unprotected-save: fine | a promise catches it
	end)
end
local function save(key)
	return load(key):andThen(function(coins)
		store:SetAsync(key, coins + 1) --! unprotected-save: fine
	end)
end
local function plain(key)
	task.defer(function()
		store:SetAsync(key, 1) --! unprotected-save: confirmed
	end)
end
return { save, plain }
--@@ ServerScriptService.Promises.Promise (ModuleScript)
return require(script.Parent.Parent.Packages.Promise)
--@@ ServerScriptService.Yields (Script)
local create, pause = coroutine.create, coroutine.yield
local function forever()
	local rest = pause
	while true do --! freezing-loop: fine | "rest" is coroutine.yield
		rest()
	end
end
local function never()
	local rest = create
	while true do --! freezing-loop: confirmed
		rest(print)
	end
end
print(forever, never)
--@@ ServerScriptService.Chat (Script)
local TextService = game:GetService("TextService")
local events = game:GetService("ReplicatedStorage").Events
events.ChatEvent.OnServerEvent:Connect(function(player, message) --! no-minute-limit: fine | a chat, no name that stays
	local result = TextService:FilterStringAsync(message, player.UserId)
	events.ChatEvent:FireAllClients(result:GetNonChatStringForBroadcastAsync())
end)
events.PetName.OnServerEvent:Connect(function(player, text) --! no-minute-limit: confirmed
	local result = TextService:FilterStringAsync(text, player.UserId)
	workspace.Pet.Name = result:GetNonChatStringForBroadcastAsync()
end)
--@@ StarterPlayer.StarterPlayerScripts.Creatures (LocalScript)
local rig, avatar = {}, {}
local function track(model)
	for _, joint in model:GetDescendants() do
		if joint:IsA("Motor6D") or joint:IsA("Bone") then --! feb-2027: fine | avatars have no bones, so this is about the game's own creatures
			table.insert(rig, joint)
		end
	end
end
local function trackAvatar(character)
	for _, joint in character:GetDescendants() do
		if joint:IsA("Motor6D") then --! feb-2027: confirmed
			table.insert(avatar, joint)
		end
	end
end
return { track, trackAvatar }
--@@ ServerScriptService.Ranks (Script)
local store = game:GetService("DataStoreService"):GetDataStore("Ranks")
local function rank(player)
	local _, found = xpcall(function() --! ignored-load-error: fine | the second function says what counts then
		return store:GetAsync(player.UserId)
	end, function()
		return { isAdmin = false }
	end)
	return found.isAdmin
end
local function coins(player)
	local _, found = pcall(function() --! ignored-load-error: confirmed
		return store:GetAsync(player.UserId)
	end)
	return found
end
local function save(player, value)
	pcall(store.SetAsync, store, player.UserId, value)
end
return { rank, coins, save }
--@@ ReplicatedStorage.TextField (ModuleScript)
local TextField = {}
TextField.__index = TextField
function TextField.new(prefix)
	local self = setmetatable({}, TextField)
	self.PrefixText = prefix --! may-2027: fine | a field of its own
	return self
end
return TextField
--@@ StarterPlayer.StarterPlayerScripts.Tags (LocalScript)
game:GetService("TextChatService").OnIncomingMessage = function(message) --! may-2027: confirmed
	message.PrefixText = "[VIP]" .. message.PrefixText --! may-2027: confirmed
end
