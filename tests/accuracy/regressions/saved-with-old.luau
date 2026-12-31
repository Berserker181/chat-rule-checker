--@ family: saving
--@ about: A failed load wipes nothing if the script only saves with UpdateAsync and goes on from what is there. And progress that is saved with every change needs no BindToClose. Found in 4 public projects.
--@@ ServerScriptService.Purchases (ModuleScript)
local purchases = game:GetService("DataStoreService"):GetDataStore("Purchases")
local Purchases = {}
function Purchases.setUp(player, coins)
	local ok, saved = pcall(function()
		return purchases:GetAsync(tostring(player.UserId))
	end)
	if ok and type(saved) == "table" then --! ignored-load-error: fine | grant adds to what is saved
		coins.Value = saved.coins
	end
end
function Purchases.grant(player, amount)
	return pcall(function()
		purchases:UpdateAsync(tostring(player.UserId), function(old)
			local data = if type(old) == "table" then old else { coins = 0 }
			data.coins += amount
			return data
		end)
	end)
end
return Purchases
--@@ ServerScriptService.Weeks (ModuleScript)
local weeks = game:GetService("DataStoreService"):GetDataStore("Weeks")
local memory = {}
local Weeks = {}
function Weeks.load(player)
	local profile = { day = 1 }
	local ok, data = pcall(function()
		return weeks:GetAsync(tostring(player.UserId))
	end)
	if ok and typeof(data) == "table" then --! ignored-load-error: fine
		profile.day = data.day
	end
	memory[player] = profile
end
function Weeks.claim(player)
	pcall(function()
		weeks:UpdateAsync(tostring(player.UserId), function(old)
			local current = { day = 1 }
			if typeof(old) == "table" then
				local day = old.day
				current.day = day
			end
			return { day = current.day + 1 }
		end)
	end)
end
return Weeks
--@@ ServerScriptService.Villages (ModuleScript)
local villages = game:GetService("DataStoreService"):GetDataStore("Villages")
local memory = {}
local Villages = {}
function Villages.load(player)
	local village = { houses = 0 }
	local ok, data = pcall(function()
		return villages:GetAsync(tostring(player.UserId))
	end)
	if ok and typeof(data) == "table" then --! ignored-load-error: confirmed | saving puts the start values over the real ones
		village.houses = data.houses
	end
	memory[player] = village
end
function Villages.save(player)
	pcall(function()
		villages:UpdateAsync(tostring(player.UserId), function(old)
			if old and old.locked then
				return nil
			end
			return memory[player]
		end)
	end)
end
return Villages
--@@ ServerScriptService.Wins (Script)
local Players = game:GetService("Players")
local wins = game:GetService("DataStoreService"):GetDataStore("Wins")
local cache = {}
local function load(player)
	local ok, value = pcall(function()
		return wins:GetAsync(player.UserId)
	end)
	if not ok then
		player:Kick("Please join again")
		return 0
	end
	cache[player.UserId] = value or 0
	return cache[player.UserId]
end
local function save(player, count)
	cache[player.UserId] = count
	pcall(function()
		wins:SetAsync(player.UserId, count) --! no-shutdown-save: fine | every change goes through this function
	end)
end
local function addWin(player)
	save(player, (cache[player.UserId] or 0) + 1)
end
Players.PlayerAdded:Connect(load)
Players.PlayerRemoving:Connect(function(player)
	local count = cache[player.UserId]
	if count then
		save(player, count)
	end
end)
game:GetService("ServerStorage").Won.Event:Connect(addWin)
