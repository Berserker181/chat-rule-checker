--@ family: others
--@ about: Mistakes that 394 public games hide behind a table, a module or an object, and the wrong warnings that following them caused at first.
--@@ ServerScriptService.Shared (ModuleScript)
local Shared = {}
Shared.Services = setmetatable({}, { __index = function(_, name) return game:GetService(name) end })
Shared.Stores = {
	Coins = Shared.Services.DataStoreService:GetDataStore("Coins"),
	Ranks = game:GetService("DataStoreService"):GetOrderedDataStore("Ranks"),
}
Shared.Names = { Coins = "Coins" }
return Shared
--@@ ServerScriptService.Loads (Script)
local Shared = require(script.Parent.Shared)
game:GetService("Players").PlayerAdded:Connect(function(player)
	local coins = Shared.Stores.Coins:GetAsync(player.UserId) --! unprotected-save: confirmed
	local isLoaded, rank = pcall(function()
		return Shared.Stores.Ranks:GetAsync(player.UserId) --! unprotected-save: fine | pcall catches it
	end)
	print(coins, isLoaded, rank, Shared.Names.Coins:upper())
end)
--@@ ServerScriptService.Cart (ModuleScript)
local Cart = {}
Cart.__index = Cart
function Cart.new()
	local self = setmetatable({}, Cart)
	self.store = game:GetService("DataStoreService"):GetDataStore("Carts")
	return self
end
function Cart:save(key, value)
	self.store:SetAsync(key, value) --! unprotected-save: confirmed
end
return Cart
--@@ ReplicatedStorage.Kit (ModuleScript)
if game:GetService("RunService"):IsServer() then
	return require(script.Server)
end
return require(script.Client)
--@@ ReplicatedStorage.Kit.Server (ModuleScript)
return { listen = function() end }
--@@ ReplicatedStorage.Kit.Client (ModuleScript)
return { ask = function() end }
--@@ ReplicatedStorage.Copies (ModuleScript)
local Copies
if game:GetService("RunService"):IsServer() then
	Copies = require(script.Parent.Kit.Server)
else
	Copies = require(script.Parent.Kit.Client)
end
return Copies
--@@ ServerScriptService.UsesKit (Script)
local Kit = require(game.ReplicatedStorage.Kit)
local Copies = require(game.ReplicatedStorage.Copies)
local both = { kit = Kit, copies = Copies }
both.kit.listen() --! missing-function: fine | on the server it is there
both.copies.listen() --! missing-function: fine | on the server it is there
both.copies.ask() --! missing-function: fine | nobody follows which of the two it is
--@@ ReplicatedStorage.Shop (ModuleScript)
local Shop = {}
function Shop.open() end
return Shop
--@@ ServerScriptService.UsesShop (Script)
local all = { shop = require(game.ReplicatedStorage.Shop) }
all.shop.open()
all.shop.close() --! missing-function: confirmed
--@@ ReplicatedStorage.Names (ModuleScript)
return { Request = "Request" }
--@@ StarterPlayer.StarterPlayerScripts.Sends (LocalScript)
local folder = game:GetService("ReplicatedStorage").Remotes
local Names = require(game.ReplicatedStorage.Names)
local function make(kind, name)
	return folder:WaitForChild(kind .. name)
end
local all = { ask = folder:WaitForChild(Names.Request), made = make("RemoteFunction", "Buy"), sell = folder.Sell, trade = folder.Trade }
all.ask:FireServer() --! unheard-remote: fine | the name is worked out
all.made:InvokeServer() --! unheard-remote: fine | "RemoteFunction" isn't its name
all.sell:FireServer() --! unheard-remote: confirmed
all.trade:FireServer() --! unheard-remote: fine | the server listens to it
--@@ ServerScriptService.Listens (Script)
local folder = game:GetService("ReplicatedStorage").Remotes
folder.Trade.OnServerEvent:Connect(function(player)
	print(player.Name)
end)
