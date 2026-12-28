--@ family: others
--@ about: Mistakes that public games had and corrected later, found in their history and in what the checker kept to itself. The code here is our own.
--@@ StarterPlayer.StarterPlayerScripts.Links (LocalScript)
local label = Instance.new("TextLabel")
label.MouseEnter:Connect(function()
	label.Font = Enum.Font.SourceSansUnderline --! failing-line: confirmed | no font is called that
end)
label.MouseLeave:Connect(function()
	label.Font = Enum.Font.SourceSans
end)
local kind = Enum.KeyCode.FromName --! failing-line: fine | a function that each enum has
print(kind(Enum.KeyCode, "E"), Enum.KeyCode.Unknown, Enum.RaycastFilterType.Blacklist)
--@@ ServerScriptService.Tells (Script)
local RunService = game:GetService("RunService")
local Players = game:GetService("Players")
local remote = game:GetService("ReplicatedStorage").Tell
local function tell(player, text)
	for _, other in RunService:GetPlayers() do --! failing-line: confirmed | Players has it, RunService hasn't
		if other ~= player then
			remote:FireClient(other, text)
		end
	end
end
local function tellAll(text)
	for _, other in Players:GetPlayers() do
		remote:FireClient(other, text)
	end
end
return { tell, tellAll }
--@@ ServerScriptService.Places (ModuleScript)
local Places = {}
function Places.of(thing)
	if thing:IsA("Attachment") then
		return thing.WorldPosition
	elseif thing:IsA("PVInstance") then
		return thing:GetPivot().CFrame --! failing-line: confirmed | what GetPivot gives already is the CFrame
	end
	return thing:GetPivot().Position
end
function Places.isTouch()
	local isKnown, platform = pcall(function()
		return game:GetService("UserInputService"):GetPlatform() --! failing-line: fine | it exists, and the script tries whether it may
	end)
	return isKnown and platform
end
return Places
--@@ ServerScriptService.Work (Script)
local state = SharedTable.new()
state.frame = 0 --! failing-line: fine | a shared table takes any name
state.frame += 1
game:GetService("SoundService").Volume = 1 --! failing-line: confirmed
game:GetService("SoundService").AmbientReverb = Enum.ReverbType.Cave
--@@ ServerScriptService.Party (ModuleScript)
local Party = { Queue = require(script.Parent.Queue) }
function Party.start(members)
	for _, member in members do
		if Party.Queue:has(member) then --! wrong-call: confirmed | declared with a dot
			return false
		end
	end
	return Party.Queue.has(members[1])
end
return Party
--@@ ServerScriptService.Queue (ModuleScript)
local Queue = {}
local waiting = {}
function Queue.has(player)
	return waiting[player] ~= nil
end
return Queue
