--@ family: others
--@ about: Warnings that were wrong in 177 public games of the sixth measurement: a remote kept under another name, amounts that can only be a few fixed numbers, a start that only happens once, a pcall in a helper of another script, and what only the server tells a player's device.
--@@ StarterPlayer.StarterPlayerScripts.Menu (LocalScript)
local Events = game.ReplicatedStorage.Events
local Menu = {}
Menu.__index = Menu
function Menu.new(remotes)
	local Shop = remotes:WaitForChild("Shop")
	local self = setmetatable({
		shopRemote = Shop,
	}, Menu)
	self.SellItemsEvent = Events.SellItems
	self.Trade = Events.Trade
	return self
end
function Menu:sell(items)
	self.SellItemsEvent:FireServer(items) --! unheard-remote: fine | its real name is SellItems
	self.shopRemote:InvokeServer({ op = "buy" }) --! unheard-remote: fine | its real name is Shop
	self.Trade:FireServer(items) --! unheard-remote: confirmed
end
Menu.new(game.ReplicatedStorage):sell({})
--@@ ServerScriptService.Sell (Script)
local sell = game.ReplicatedStorage.Events.SellItems
sell.OnServerEvent:Connect(function(player, items)
	print(player, items)
end)
local shop = Instance.new("RemoteFunction")
shop.Name = "Shop"
shop.OnServerInvoke = function(player, request)
	return player ~= nil and request.op == "buy"
end
shop.Parent = game.ReplicatedStorage
--@@ ServerScriptService.Config (ModuleScript)
return { MultiSpin = 10 }
--@@ ServerScriptService.Spins (Script)
local Config = require(script.Parent.Config)
local Remotes = game.ReplicatedStorage.Remotes
Remotes.BuySpins.OnServerEvent:Connect(function(player, amount)
	if amount ~= 1 and amount ~= 10 then
		return
	end
	player.leaderstats.Gold.Value -= amount * 1000 --! client-amount: fine | only 1 and 10 get here
end)
local function spin(player, source, count)
	if (source ~= "Free" and source ~= "Cash") or (count ~= 1 and count ~= Config.MultiSpin) then
		return
	end
	player.leaderstats.Spins.Value -= count --! client-amount: fine | 1 or a number from the settings
end
Remotes.Spin.OnServerEvent:Connect(function(player, a, b)
	spin(player, a, b)
end)
Remotes.Bet.OnServerEvent:Connect(function(player, amount, highest)
	if amount ~= 1 and amount ~= highest then
		return
	end
	player.leaderstats.Gold.Value -= amount --! client-amount: confirmed | the player sends both
end)
Remotes.Pay.OnServerEvent:Connect(function(player, amount)
	if amount ~= 0 then
		player.leaderstats.Gold.Value -= amount --! client-amount: confirmed | -1000 isn't 0 either
	end
end)
--@@ ServerScriptService.Tools (ModuleScript)
local Tools = {}
function Tools.Try<T...>(name: string, func: () -> T...): (boolean, T...)
	for _ = 1, 3 do
		local result = table.pack(pcall(func))
		if result[1] then
			return table.unpack(result, 1, result.n)
		end
		task.wait(1)
	end
	warn(name)
	return false
end
function Tools.Time(name: string, func: () -> ())
	local start = os.clock()
	func()
	print(name, os.clock() - start)
end
return table.freeze(Tools)
--@@ ServerScriptService.Orders (ModuleScript)
local Store = game:GetService("DataStoreService"):GetDataStore("Orders")
local Tools = require(script.Parent:WaitForChild("Tools"))
local Try = Tools.Try
local Time = Tools.Time
local Orders = {}
function Orders.set(id, value)
	Try("order", function()
		Store:SetAsync(tostring(id), value) --! unprotected-save: fine | Try has a pcall
	end)
end
function Orders.clear(id)
	Time("order", function()
		Store:RemoveAsync(tostring(id)) --! unprotected-save: confirmed | Time has none
	end)
end
return Orders
--@@ ReplicatedStorage.Clock (ModuleScript)
local RunService = game:GetService("RunService")
local Clock = {}
local function tick(dt)
	print(dt)
end
function Clock.start()
	RunService.Heartbeat:Connect(tick)
end
function Clock.new()
	local self = {}
	self.run = function()
		RunService.Heartbeat:Connect(tick)
	end
	return self
end
return Clock
--@@ ServerScriptService.Records (ModuleScript)
local Clock = require(game.ReplicatedStorage.Clock)
local Records = {}
local started, ready = false, false
local driver = nil
function Records.first()
	if not started then
		started = true
		Clock.start()
	end
end
function Records.second()
	if ready then
		return
	end
	ready = true
	Clock.start()
end
function Records.third()
	local self = driver
	if self == nil then
		self = Clock.new()
		driver = self
	end
	return self
end
function Records.fourth()
	local isOpen = false
	if not isOpen then
		isOpen = true
		Clock.start()
	end
end
return Records
--@@ ServerScriptService.Joining (Script)
local Records = require(script.Parent.Records)
game.Players.PlayerAdded:Connect(function()
	Records.first() --! stacking-loop: fine | only the first player starts it
	Records.second() --! stacking-loop: fine | it leaves at once for the second player
	Records.third() --! stacking-loop: fine | there is only one driver
	Records.fourth() --! stacking-loop: confirmed | the variable is new each time
end)
--@@ ReplicatedStorage.Copies (ModuleScript)
local Copies = {}
function Copies.listen(remoteEvent)
	remoteEvent.OnClientEvent:Connect(function(player, model)
		print(player)
		model:Destroy() --! client-delete: fine | the server says so, and it is only gone on this device
	end)
end
return Copies
