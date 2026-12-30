--@ family: remotes
--@ about: Remotes that a script keeps in fields of a table and listens to there, also in a function that a variable holds, next to one that nobody listens to.
--@@ ReplicatedStorage.Shop (ModuleScript)
local RunService = game:GetService("RunService")
local assets = {}
assets.folder = script:WaitForChild("Assets")
assets.buy = assets.folder:WaitForChild("Buy")
assets.sell = assets.folder:WaitForChild("Sell")
local connectAll
connectAll = function()
	if RunService:IsServer() then
		assets.buy.OnServerEvent:Connect(function(player, id)
			print(player, id)
		end)
	end
end
task.defer(connectAll)
local Shop = {}
function Shop.buy(id)
	assets.buy:FireServer(id) --! unheard-remote: fine | the deferred function listens
end
function Shop.sell(id)
	assets.sell:FireServer(id) --! unheard-remote: confirmed | nobody listens to "Sell"
end
return Shop
--@@ StarterPlayer.StarterPlayerScripts.Input (LocalScript)
local Shop = require(game:GetService("ReplicatedStorage").Shop)
Shop.buy("a")
Shop.sell("a")
