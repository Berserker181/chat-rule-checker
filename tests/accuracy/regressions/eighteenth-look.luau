--@ family: what belongs to the game itself
--@ about: Joints of the game's own models, messages of modules that nobody loads, and things that only answer like a script.
--@@ StarterPlayer.StarterPlayerScripts.Drones (LocalScript)
local Players = game:GetService("Players")
local function count(model, character)
	local free = 0
	for _, joint in model:GetDescendants() do
		if joint:IsA("Motor6D") and joint.Part1 ~= nil then --! feb-2027: fine | only joints of the part "Rotor" count, and no avatar has one
			if string.sub(joint.Part1.Name, 1, 5) == "Rotor" then
				free += 1
			end
		end
		if joint:IsA("Motor6D") and joint.Part0 and joint.Part0.Name == "Propeller" then --! feb-2027: fine | the same in one line
			free += 1
		end
	end
	for _, joint in character:GetDescendants() do
		if joint:IsA("Motor6D") and joint.Part1 ~= nil then --! feb-2027: confirmed | the hand is a part of an avatar
			if joint.Part1.Name == "RightHand" then
				free += 1
			end
		end
		if joint:IsA("Motor6D") then --! feb-2027: confirmed | all of them are changed before it asks for the part
			joint.Transform = CFrame.identity
			if joint.Part1.Name == "Rotor" then
				free += 1
			end
		end
	end
	return free
end
print(count(workspace.Drone, Players.LocalPlayer.Character))
--@@ StarterPlayer.StarterPlayerScripts.Holding (LocalScript)
local character = game:GetService("Players").LocalPlayer.Character
local held = character:WaitForChild("WeaponModel")
local best = 0
for _, part in ipairs(held:GetDescendants()) do
	if part:IsA("BasePart") then
		for _, child in ipairs(part:GetChildren()) do
			if child:IsA("Motor6D") or child:IsA("Weld") then --! feb-2027: fine | they hold the weapon together
				best += 1
			end
		end
	end
end
for _, part in ipairs(character:GetDescendants()) do
	if part:IsA("BasePart") then
		for _, child in ipairs(part:GetChildren()) do
			if child:IsA("Motor6D") then --! feb-2027: confirmed | they hold the avatar together
				best += 1
			end
		end
	end
end
print(best)
--@@ ReplicatedStorage.Rows (ModuleScript)
local remotes = game:GetService("ReplicatedStorage").Remotes
local Rows = {}
function Rows.join(id)
	return remotes.JoinRoom:InvokeServer(id) --! unheard-remote: fine | nobody loads this module here, so nothing is sent
end
return Rows
--@@ ReplicatedStorage.Doors (ModuleScript)
local remotes = game:GetService("ReplicatedStorage").Remotes
local Doors = {}
function Doors.open(id)
	remotes.OpenDoor:FireServer(id) --! unheard-remote: confirmed | this one is loaded
end
return Doors
--@@ StarterPlayer.StarterPlayerScripts.Main (LocalScript)
local storage = game:GetService("ReplicatedStorage")
local Doors = require(storage.Doors)
local debugger = storage:FindFirstChild("STATE_DEBUGGER")
local lamp = storage:FindFirstChild("LampSwitch")
script.Parent.Touched:Connect(function(part)
	Doors.open(part.Name)
	if game:GetService("RunService"):IsStudio() and debugger then
		debugger:FireServer(part.Name) --! unheard-remote: fine | a plugin of Studio puts it there
	end
	if lamp then
		lamp:FireServer(part.Name) --! unheard-remote: confirmed | players send this one too
	end
end)
--@@ ServerScriptService.Loader (ModuleScript)
return function(value)
	if typeof(value) == "userdata" and value:IsA("ModuleScript") and typeof(value.unwrap) == "function" then
		return require(value.unwrap(script)) --! failing-line: fine | what has this function is no script, but something around one
	elseif typeof(value) == "Instance" and value:IsA("ModuleScript") and value.Name ~= "" then
		return value.unwrap(script) --! failing-line: confirmed | no script has it
	end
	return nil
end
