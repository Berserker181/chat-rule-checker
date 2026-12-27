--@ family: inventory and shop
--@ about: A limit can be checked on a rounded copy, or only for the makers of the game. Found in 4 public projects.
--@@ ServerScriptService.Casino (Script)
local remotes = game:GetService("ReplicatedStorage").Remotes
local RunService = game:GetService("RunService")
local MAKERS = { 1, 2 }
local function take(player, amount)
	player.leaderstats.Coins.Value -= amount
end
local function bet(player, raw)
	local amount = math.floor(raw)
	if amount < 50 or amount > 25000 then
		return
	end
	local owned = player.leaderstats.Coins.Value
	if amount > owned then
		return
	end
	take(player, amount)
	player.leaderstats.Coins.Value += amount * math.random(0, 2)
end
remotes.Bet.OnServerEvent:Connect(function(player, amount)
	bet(player, amount) --! client-amount: fine | the limits are checked on the rounded copy
end)
local offers = {}
remotes.Start.OnServerEvent:Connect(function(player)
	offers[player.UserId] = {}
end)
remotes.Offer.OnServerEvent:Connect(function(player, amount)
	local offer = offers[player.UserId]
	local clean = math.floor(amount)
	if clean < 100 or clean > player.leaderstats.Coins.Value then
		return
	end
	offer.amount = clean --! client-amount: fine | the same
end)
remotes.Accept.OnServerEvent:Connect(function(player, id)
	local offer = offers[player.UserId]
	player.leaderstats.Coins.Value += offer.amount
end)
local function isMaker(player)
	return RunService:IsStudio() or table.find(MAKERS, player.UserId) ~= nil
end
local function number(value)
	value = tonumber(value)
	if not value or value <= 0 then
		return nil
	end
	return math.floor(value)
end
remotes.Maker.OnServerInvoke = function(player, action, value)
	if not isMaker(player) then
		return false
	end
	if action == "coins" then
		local coins = number(value)
		if coins then
			player.leaderstats.Coins.Value += coins --! client-amount: fine | only for the makers of the game
		end
	end
	return true
end
remotes.Free.OnServerEvent:Connect(function(player, value)
	player.leaderstats.Coins.Value += math.floor(value) --! client-amount: confirmed
end)
