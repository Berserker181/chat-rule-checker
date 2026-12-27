--@ family: others
--@ about: What the third measurement showed: things that share a name with the chat event, with the script itself, or with a number somewhere else in the script.
--@@ ServerScriptService.OwnChat (Script)
local ReplicatedStorage = game:GetService("ReplicatedStorage")
local Players = game:GetService("Players")
local connections = {}
ReplicatedStorage.Chatted.Extra:Fire("ready") --! may-2027: fine | an own thing in ReplicatedStorage
local function watch(player)
	if connections.Chatted then --! may-2027: fine | the same table
		connections.Chatted() --! may-2027: fine | an own function in an own table
	end
	connections.Chatted = nil --! may-2027: fine | the same table
	player.Chatted:Connect(print) --! may-2027: confirmed
	player.Chatted:Once(print) --! may-2027: confirmed
	print(player.Chatted:Wait()) --! may-2027: confirmed
	local event = player.Chatted --! may-2027: confirmed
	event:Connect(print)
end
Players.PlayerAdded:Connect(watch)
--@@ ServerScriptService.Stamps (Script)
for _, script in workspace.Stamps:GetChildren() do
	local parent = script.Parent
	script.Parent = nil
	script:Clone().Parent = parent --! self-copy: fine | "script" is a thing in the folder here
end
--@@ ServerScriptService.Spreads (Script)
for _, thing in workspace:GetDescendants() do
	script:Clone().Parent = thing --! self-copy: confirmed
end
--@@ ServerScriptService.Sequence (Script)
local ReplicatedStorage = game:GetService("ReplicatedStorage")
local Combat = ReplicatedStorage:WaitForChild("Combat")
local Sequence = require(Combat.Sequence) --! hidden-code: fine | a module in the folder, and no number
print(Sequence, { Frame = 1, Sequence = 4294967296 })
--@@ ServerScriptService.Loads (Script)
local settings = { Sequence = 1234567890 }
local Sequence = require(settings.Sequence) --! hidden-code: confirmed
print(Sequence)
--@@ ReplicatedStorage.Combat.Sequence (ModuleScript)
return {}
