--@ family: persistence
--@ about: A failed load that gives the same as for a new player, as three public games had it before they corrected it, and what is right about code that looks alike.
--@@ ServerScriptService.Cached (Script)
local store = game:GetService("DataStoreService"):GetDataStore("Coins")
local cache = {}
local function fresh()
	return { coins = 0, level = 1 }
end
local function load(player)
	local success, data = pcall(function()
		return store:GetAsync(player.UserId)
	end)
	if success and data then --! ignored-load-error: confirmed | a failure and a new player both get the start values
		cache[player] = data
	else
		cache[player] = fresh()
		if not success then
			warn("Failed to load: " .. tostring(data))
		end
	end
	return cache[player]
end
local function save(player)
	pcall(function()
		store:SetAsync(player.UserId, cache[player])
	end)
end
return { load, save }
--@@ ServerScriptService.Given (Script)
local store = game:GetService("DataStoreService"):GetDataStore("Coins")
local START = { money = 50, rebirths = 0 }
local function load(player)
	local ok, result = pcall(function()
		return store:GetAsync(player.UserId)
	end)
	if not ok then --! ignored-load-error: confirmed | the caller can't tell this from a new player
		warn("Failed to load " .. player.Name .. ": " .. tostring(result))
		return { money = START.money, rebirths = START.rebirths }
	end
	if result == nil then
		return { money = START.money, rebirths = START.rebirths }
	end
	return result
end
local function save(player, data)
	pcall(function()
		store:SetAsync(player.UserId, data)
	end)
end
return { load, save }
--@@ ServerScriptService.Balance (Script)
local store = game:GetService("DataStoreService"):GetDataStore("Coins")
local balances = {}
local function load(userId)
	local value = nil
	local loaded, result = pcall(function()
		return store:GetAsync(tostring(userId))
	end)
	if loaded then --! ignored-load-error: confirmed | a failure isn't even written down, and counts as 0
		value = result
	end
	balances[userId] = if typeof(value) == "number" then value else 0
	return balances[userId]
end
local function save(userId)
	pcall(function()
		store:SetAsync(tostring(userId), balances[userId])
	end)
end
return { load, save }
--@@ ServerScriptService.Marked (Script)
local store = game:GetService("DataStoreService"):GetDataStore("Coins")
local cache, loaded = {}, {}
local function load(player)
	local success, data = pcall(function()
		return store:GetAsync(player.UserId)
	end)
	if success then --! ignored-load-error: fine | remembers whether loading worked
		cache[player] = data or { coins = 0 }
		loaded[player] = true
	else
		cache[player] = { coins = 0 }
	end
end
local function save(player)
	if loaded[player] then
		pcall(function()
			store:SetAsync(player.UserId, cache[player])
		end)
	end
end
return { load, save }
--@@ ServerScriptService.Told (Script)
local store = game:GetService("DataStoreService"):GetDataStore("Coins")
local function load(player)
	local success, data = pcall(function()
		return store:GetAsync(player.UserId)
	end)
	if not success then --! ignored-load-error: fine | the caller gets to know it
		warn(data)
		return { coins = 0 }, false
	end
	return data or { coins = 0 }, true
end
local function read(player)
	local success, data = pcall(function()
		return store:GetAsync(player.UserId)
	end)
	if not success then --! ignored-load-error: fine | the table says it
		return { coins = 0, failed = true }
	end
	return data
end
local function ask(player)
	local success, data = pcall(function()
		return store:GetAsync(player.UserId)
	end)
	if success then --! ignored-load-error: fine | gives nothing after a failure, and nil is not the same as a new player's table
		return data or { coins = 0 }
	end
	return nil
end
local function throw(player)
	local success, data = pcall(function()
		return store:GetAsync(player.UserId)
	end)
	if success and data then --! ignored-load-error: fine | the player has to leave
		return data
	elseif not success then
		player:Kick("Your progress couldn't be loaded")
	end
	return { coins = 0 }
end
local function save(player, data)
	pcall(function()
		store:SetAsync(player.UserId, data)
	end)
end
return { load, read, ask, throw, save }
--@@ ServerScriptService.Again (Script)
local store = game:GetService("DataStoreService"):GetDataStore("Coins")
local function load(player)
	for _ = 1, 3 do
		local success, data = pcall(function()
			return store:GetAsync(player.UserId)
		end)
		if success then --! ignored-load-error: fine | tries again, and stops with an error at the end
			return data or { coins = 0 }
		end
		task.wait(1)
	end
	error("The save system doesn't answer")
end
local function save(player, data)
	pcall(function()
		store:SetAsync(player.UserId, data)
	end)
end
return { load, save }
--@@ ServerScriptService.OnlyReads (Script)
local store = game:GetService("DataStoreService"):GetDataStore("Texts")
local function load()
	local success, data = pcall(function()
		return store:GetAsync("text")
	end)
	if success and data then --! ignored-load-error: fine | nothing is ever saved over it
		return data
	end
	return { text = "" }
end
return load
--@@ ServerScriptService.TriedStore (Script)
local service = game:GetService("DataStoreService")
local function try(name)
	local ok, store = pcall(function()
		return service:GetDataStore(name)
	end)
	return if ok then store else nil
end
local crowns = try("Crowns")
if crowns then
	crowns:SetAsync("best", 1) --! unprotected-save: confirmed | only getting the store was in a pcall
	pcall(function()
		crowns:SetAsync("best", 2) --! unprotected-save: fine
	end)
end
local ok, gems = pcall(service.GetDataStore, service, "Gems")
if ok then
	gems:SetAsync("best", 1) --! unprotected-save: confirmed
	pcall(gems.SetAsync, gems, "best", 2) --! unprotected-save: fine
end
local done, folder = pcall(function()
	return workspace.Gems
end)
folder:SetAsync("best", 1) --! unprotected-save: fine | no store
print(done)
--@@ ServerScriptService.Rest (Script)
local remotes = game.ReplicatedStorage.Remotes
remotes.Kick.OnServerEvent:Connect(function(player, ...)
	local target = ...
	target:Kick("Bye") --! client-kick: confirmed | "local target = ..." ends before the next line
end)
remotes.Clear.OnServerEvent:Connect(function(player, ...)
	local given = { ... }
	given[1]:Destroy() --! client-delete: unclear
	given[2]:Kick("Bye") --! client-kick: confirmed
end)
remotes.Remove.OnServerEvent:Connect(function(player, data)
	data.model:Destroy() --! client-delete: confirmed | whatever the player names
	if data.mine:GetAttribute("Owner") == player.UserId then
		data.mine:Destroy() --! client-delete: fine
	end
	player.Character:Destroy() --! client-delete: fine
	local toy = workspace.Toys:FindFirstChild(player.Name)
	toy:Destroy() --! client-delete: fine
end)
