local Give = game.ReplicatedStorage.Give
local Prices = require(game.ReplicatedStorage.Shared.Prices)

Give.OnServerEvent:Connect(function(player, target)
	target.Humanoid:TakeDamage(10)
end)

print(Prices.cost("sword"))
