--@ family: data persistence
--@ about: A failed load is only a problem if a player loses something. Trying again until it works, and lists for everybody, are fine.
--@@ ServerScriptService.TryAgain (Script)
local store = game:GetService("DataStoreService"):GetDataStore("Coins")
local coins = {}
game.Players.PlayerAdded:Connect(function(player)
	local success, saved
	while not success do
		success, saved = pcall(store.GetAsync, store, player.UserId)
		if not success then --! ignored-load-error: fine | it tries again until it works
			warn("Loading failed: " .. tostring(saved))
		end
	end
	coins[player] = saved or 0
end)
game.Players.PlayerRemoving:Connect(function(player)
	pcall(store.SetAsync, store, player.UserId, coins[player])
end)
game:BindToClose(function()
	task.wait(5)
end)
--@@ ServerScriptService.TryUntil (Script)
local store = game:GetService("DataStoreService"):GetDataStore("Gems")
local gems = {}
game.Players.PlayerAdded:Connect(function(player)
	local success, saved
	repeat
		success, saved = pcall(store.GetAsync, store, player.UserId)
		if not success then --! ignored-load-error: fine | the same with repeat
			warn("Loading failed: " .. tostring(saved))
		end
	until success
	gems[player] = saved or 0
end)
game.Players.PlayerRemoving:Connect(function(player)
	pcall(store.SetAsync, store, player.UserId, gems[player])
end)
--@@ ServerScriptService.OtherLoop (Script)
local store = game:GetService("DataStoreService"):GetDataStore("Wins")
local wins = {}
game.Players.PlayerAdded:Connect(function(player)
	while not wins[player] do
		local success, saved = pcall(store.GetAsync, store, player.UserId)
		if not success then --! ignored-load-error: confirmed | the loop ends also if loading failed
			warn("Loading failed: " .. tostring(saved))
		end
		wins[player] = saved or 0
	end
end)
game.Players.PlayerRemoving:Connect(function(player)
	pcall(store.SetAsync, store, player.UserId, wins[player])
end)
--@@ ServerScriptService.Board (Script)
local best = game:GetService("DataStoreService"):GetOrderedDataStore("Best")
local board = {}
local function refresh()
	local success, problem = pcall(function()
		local pages = best:GetSortedAsync(false, 10)
		for place, entry in pages:GetCurrentPage() do
			board[place] = entry.value
		end
	end)
	if not success then --! ignored-load-error: fine | the list of the best is for everybody, and nobody saves it
		warn(problem)
	end
end
refresh()
game.Players.PlayerRemoving:Connect(function(player)
	pcall(best.SetAsync, best, player.UserId, player.leaderstats.Wins.Value)
end)
