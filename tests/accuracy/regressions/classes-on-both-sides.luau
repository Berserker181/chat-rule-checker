--@ family: client-server
--@ about: A class in ReplicatedStorage can be used by both sides. One method that asks for the LocalPlayer doesn't make the others run on the player's device. Found in a public project.
--@@ ReplicatedStorage.Classes.Fighter (ModuleScript)
local Players = game:GetService("Players")
local Fighter = {}
Fighter.__index = Fighter
function Fighter.new(player)
	return setmetatable({ player = player }, Fighter)
end
function Fighter:lockCamera()
	local player = Players.LocalPlayer
	player.CameraMode = Enum.CameraMode.LockFirstPerson
end
function Fighter:countDeaths()
	self.player.CharacterAdded:Connect(function(character)
		character:WaitForChild("Humanoid").Died:Connect(function()
			self.player.leaderstats.Deaths.Value += 1 --! client-stats: fine | only a script on the server calls this method
		end)
	end)
end
return Fighter
--@@ ServerScriptService.Deaths (Script)
local Fighter = require(game:GetService("ReplicatedStorage").Classes.Fighter)
game:GetService("Players").PlayerAdded:Connect(function(player)
	Fighter.new(player):countDeaths()
end)
--@@ StarterPlayer.StarterPlayerScripts.Camera (LocalScript)
local Fighter = require(game:GetService("ReplicatedStorage").Classes.Fighter)
Fighter.new(game:GetService("Players").LocalPlayer):lockCamera()
--@@ ReplicatedStorage.Classes.Wallet (ModuleScript)
local Players = game:GetService("Players")
local Wallet = {}
Wallet.__index = Wallet
function Wallet.new()
	local self = setmetatable({}, Wallet)
	self.player = Players.LocalPlayer
	return self
end
function Wallet:add(coins)
	self.player.leaderstats.Coins.Value += coins --! client-stats: confirmed | here the player always is the one at this device
end
return Wallet
--@@ ReplicatedStorage.Classes.Purse (ModuleScript)
local Players = game:GetService("Players")
local me = Players.LocalPlayer
local Purse = {}
function Purse.add(coins)
	me.leaderstats.Coins.Value += coins --! client-stats: confirmed | the whole module is for the player's device
end
function Purse.addTo(player, coins)
	player.leaderstats.Coins.Value += coins
end
return Purse
--@@ ReplicatedStorage.Classes.Shop (ModuleScript)
local Players = game:GetService("Players")
local Shop = {}
function Shop.sell(price)
	local player = Players.LocalPlayer
	task.delay(1, function()
		player.leaderstats.Coins.Value += price --! client-stats: confirmed | the LocalPlayer is asked for in the same function
	end)
end
return Shop
