local Give = game.ReplicatedStorage.Give
local Prices = require(game.ReplicatedStorage.Shared.Prices)

Give.OnServerEvent:Connect(function(player, amount)
	player.leaderstats.Coins.Value += amount
end)

print(Prices.cost("sword"))
