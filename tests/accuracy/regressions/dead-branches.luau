--@ family: beginner
--@ about: Variables that are still empty, and code that checks for that.
--@@ StarterPlayer.StarterPlayerScripts.Click (LocalScript)
local indicator = nil
local function clear()
	if indicator then
		indicator:Destroy() --! failing-line: fine | never runs while it is nil
	end
end
clear()
--@@ StarterPlayer.StarterPlayerScripts.Input (LocalScript)
local settings
task.spawn(function()
	if settings and settings.ready then
		settings.refresh() --! failing-line: fine
	end
	local size = settings and settings.size or 1 --! failing-line: fine
	print(size)
end)
--@@ StarterPlayer.StarterPlayerScripts.Early (LocalScript)
local resolve = nil
local function family(kind)
	if resolve == nil then
		return kind
	end
	return resolve(kind) --! failing-line: fine | it returned before
end
print(family(1))
--@@ StarterPlayer.StarterPlayerScripts.Real (LocalScript)
local target
target:Destroy() --! failing-line: confirmed
--@@ StarterPlayer.StarterPlayerScripts.Other (LocalScript)
local first = nil
if not first then
	first.Name = "x" --! failing-line: confirmed
end
--@@ StarterPlayer.StarterPlayerScripts.NotReturned (LocalScript)
local call = nil
if call == nil then
	print("nothing to call")
end
call() --! failing-line: confirmed
--@@ ServerScriptService.Orders (Script)
local RunService = game:GetService("RunService")
local orders = {}
local function updateSpeed(player)
	local state = orders[player]
	for _, order in if state then state.list else {} do
		print(order)
	end
	while if state then state.busy else false do
		task.wait(1)
	end
	repeat
		task.wait(1)
	until if state then state.done else true
	local all = { first = 1; if state then 2 else 3 }
	if if state then state.fast else false then
		print(all)
	end
	print(player.Name)
end
local Orders = {}
function Orders.start()
	RunService.Heartbeat:Connect(function(step) --! stacking-loop: fine | "updateSpeed" ended before this function
		print(step)
	end)
end
game.Players.PlayerAdded:Connect(function(player)
	orders[player] = { list = player:GetChildren(), busy = #player.Name > 9, done = player.Neutral, fast = #player.Name > 3 }
	player.CharacterAdded:Connect(function()
		task.defer(updateSpeed, player)
	end)
end)
Orders.start()
--@@ ServerScriptService.Texts (Script)
local RunService = game:GetService("RunService")
local function tell(player, count, wide)
	local width = if wide then 2 else 5.
	print(`{player.Name}{if count == 1 then "" else "s"} and {if wide then width else 0} more`)
	print("This goes on \z
		in the next line and has an end")
end
local function widest()
	return 5.
end
local Texts = {}
function Texts.start()
	RunService.Heartbeat:Connect(function(step) --! stacking-loop: fine | "tell" and "widest" ended before this function
		print(step)
	end)
end
game.Players.PlayerAdded:Connect(function(player)
	player.CharacterAdded:Connect(function()
		tell(player, widest(), true)
	end)
end)
Texts.start()
