--@ family: characters
--@ about: In February 2027 only the joints of R15 avatars change. Other models keep their Motor6Ds. Found in 12 public projects.
--@@ ServerScriptService.Doors (Script)
local function open(door)
	for _, part in door:GetDescendants() do
		if part:IsA("Motor6D") then --! feb-2027: fine | the hinges of a door
			part.Enabled = false
		end
	end
end
open(workspace.Door)
--@@ ServerScriptService.OldRig (Script)
local function pose(torso)
	local RightShoulder = torso["Right Shoulder"]
	RightShoulder.C0 = CFrame.new(1, 0.5, 0) --! feb-2027: fine | the joint of an R6 avatar, only the variable has the new name
end
pose(workspace.Statue.Torso)
--@@ ServerScriptService.Ragdoll (Script)
game:GetService("Players").PlayerAdded:Connect(function(player)
	player.CharacterAdded:Connect(function(character)
		for _, joint in character:GetDescendants() do
			if joint:IsA("Motor6D") then --! feb-2027: confirmed | the joints of the player's avatar
				joint.Enabled = false
			end
		end
	end)
end)
--@@ ServerScriptService.Hammer (Script)
game:GetService("Players").PlayerAdded:Connect(function(player)
	player.CharacterAdded:Connect(function(character)
		local hammer = workspace.Hammer:Clone()
		local motor = hammer:FindFirstChildWhichIsA("Motor6D", true) --! feb-2027: fine | the joint of the game's own hammer
		motor.Part0 = character.RightHand
		local waist = character.UpperTorso:FindFirstChildWhichIsA("Motor6D") --! feb-2027: confirmed
		waist:Destroy()
	end)
end)
--@@ StarterPlayer.StarterCharacterScripts.Fall (Script)
local humanoid = script.Parent:WaitForChild("Humanoid")
humanoid.Died:Connect(function()
	for _, joint in script.Parent:GetDescendants() do
		if joint:IsA("Motor6D") then --! feb-2027: confirmed | a script inside the avatar
			joint:Destroy()
		end
	end
end)
--@@ StarterPlayer.StarterCharacterScripts.R6Ragdoll (Script)
script.Parent:WaitForChild("Humanoid").Died:Connect(function()
	for _, joint in script.Parent:GetDescendants() do
		if joint:IsA("Motor6D") then --! feb-2027: fine | the name of the script says that it's for R6 avatars
			joint:Destroy()
		end
	end
end)
--@@ ServerScriptService.CarryBag (Script)
local character = script.Parent.Character
local handle = character.Bag:Clone()
for _, child in ipairs(handle:GetChildren()) do
	if child:IsA("JointInstance") or child:IsA("Motor6D") then --! feb-2027: fine | the handle of a tool
		child:Destroy()
	end
end
handle.Parent = character
--@@ ServerScriptService.Animator (Script)
local character = script.Parent.Character
local joints = {}
for _, joint in character:GetDescendants() do
	if joint:IsA("Motor6D") then --! feb-2027: fine | the new ones follow below
		joints[joint.Name] = joint
	elseif joint:IsA("AnimationConstraint") then
		joints[joint.Name] = joint.Attachment0
	end
end
local function pose(name, offset)
	local joint = joints[name]
	if joint:IsA("Motor6D") then --! feb-2027: fine | an attachment stands for a new joint
		joint.C0 = offset
	elseif joint:IsA("Attachment") then
		joint.CFrame = offset
	end
end
pose("Waist", CFrame.identity)
