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
--@@ ServerScriptService.Grips (Script)
local character = script.Parent.Character
character.RightHand.ChildAdded:Connect(function(child)
	if child.Name == "ToolGrip" and child:IsA("Motor6D") then --! feb-2027: fine | the name comes first, and avatars have no such joint
		child.Enabled = false
	end
end)
character.UpperTorso.ChildAdded:Connect(function(child)
	if child.Name ~= "ToolGrip" or not child:IsA("Motor6D") then --! feb-2027: fine | everything else goes away here
		return
	end
	child:Destroy()
end)
character.LeftHand.ChildAdded:Connect(function(child)
	if not child:IsA("Motor6D") or child.Parent == nil or child.Name ~= "ToolGrip" then --! feb-2027: fine | the same the other way round
		return
	end
	child:Destroy()
end)
character.LowerTorso.ChildAdded:Connect(function(child)
	if (child.Name == "BagGrip" or child.Name == "HatGrip") and child:IsA("Motor6D") then --! feb-2027: fine | either name is one of the game
		child:Destroy()
	end
	if (child.Name == "BagGrip" or child.Name == "Root") and child:IsA("Motor6D") then --! feb-2027: confirmed | avatars have a joint called Root
		child:Destroy()
	end
	if child.Name ~= "BagGrip" and child:IsA("Motor6D") then --! feb-2027: confirmed | every other joint
		child:Destroy()
	end
	if child.Name == "BagGrip" or child:IsA("Motor6D") then --! feb-2027: confirmed | also every joint
		child:Destroy()
	end
	if child.Name == "Waist" and child:IsA("Motor6D") then --! feb-2027: confirmed | a joint of the avatar
		child:Destroy()
	end
end)
--@@ ServerScriptService.Wheels (Script)
local character = script.Parent.Character
for _, child in character.UpperTorso:GetDescendants() do
	if child:IsA("Motor6D") and string.match(child.Name, "_Wheel$") then --! feb-2027: fine | no joint of an avatar ends like this
		child.Enabled = false
	elseif child:IsA("Motor6D") and child.Name:find("Shoulder") then --! feb-2027: confirmed | those of avatars are called like this
		child.Enabled = false
	elseif child:IsA("Motor6D") and string.match(child.Name, "^%a+$") then --! feb-2027: confirmed | every name of letters
		child.Enabled = false
	elseif child:IsA("Motor6D") and child:GetAttribute("Speed") then --! feb-2027: fine | the joints of avatars have no attributes
		child.Enabled = false
	elseif child:IsA("Motor6D") and not child:GetAttribute("Speed") then --! feb-2027: confirmed | those without are the avatar's
		child.Enabled = false
	end
end
--@@ ServerScriptService.Monster (Script)
local character = script.Parent.Character
local function lookAt(joint)
	if joint and joint:IsA("Bone") then
		return joint.WorldPosition
	elseif joint and joint:IsA("Motor6D") then --! feb-2027: fine | something that can have bones is no avatar
		return joint.Part1.Position
	end
	return nil
end
for _, joint in character:GetDescendants() do
	if joint:IsA("Decal") then
		joint:Destroy()
	elseif joint:IsA("Motor6D") then --! feb-2027: confirmed | the avatar has pictures too
		print(lookAt(joint))
	end
end
--@@ ServerScriptService.Execute (Script)
local character = script.Parent.Character
local root = character.HumanoidRootPart
local joint = root:FindFirstChild(script.Name)
if not joint then
	joint = Instance.new("Motor6D")
	joint.Name = script.Name
	joint.Parent = root
end
if joint:IsA("Motor6D") then --! feb-2027: fine | the script makes this joint itself
	joint.Part0 = root
	joint.Part1 = character.UpperTorso
end
--@@ ServerScriptService.OldTorso (Script)
local function stopAnimation(character)
	local torso = character:FindFirstChild("Torso")
	for _, joint in torso:GetChildren() do
		if joint:IsA("Motor6D") then --! feb-2027: fine | only R6 avatars have a part with this name
			joint.Enabled = false
		end
	end
	local root = character:FindFirstChild("LowerTorso")
	for _, joint in root:GetChildren() do
		if joint:IsA("Motor6D") then --! feb-2027: confirmed | R15 avatars have this one
			joint.Enabled = false
		end
	end
end
stopAnimation(script.Parent.Character)
--@@ ServerScriptService.Bow (Script)
local function bow(character)
	if character.Humanoid.RigType == Enum.HumanoidRigType.R15 then
		print("Not all avatars can bow")
	end
	local torso = character:FindFirstChild("Torso")
	local neck = torso and torso:FindFirstChild("Neck")
	if neck then
		neck.C0 = CFrame.new(0, 1, 0) --! feb-2027: fine | the neck in the part of an R6 avatar
	end
	local head = character:FindFirstChild("Head")
	local other = head:FindFirstChild("Neck")
	if other then
		other.C0 = CFrame.new(0, 1, 0) --! feb-2027: confirmed | the neck of an R15 avatar
	end
end
bow(script.Parent.Character)
--@@ ReplicatedStorage.Singer (ModuleScript)
local JOINTS = {
	{ "Waist", "LowerTorso", "UpperTorso" },
	{ "Neck", "UpperTorso", "Head" },
}
local Singer = {}
function Singer.new(character)
	local motors = {}
	for _, joint in JOINTS do
		local motor = Instance.new("Motor6D")
		motor.Name = joint[1]
		motor.Part0 = character[joint[2]]
		motor.Part1 = character[joint[3]]
		motor.Parent = motor.Part1
		motors[joint[1]] = motor
	end
	return { motors = motors, model = character }
end
function Singer.show(singer, name)
	local part = singer.model:FindFirstChild(name)
	if part and part:IsA("BasePart") then
		part.Transparency = 0
	end
end
function Singer.breathe(singer, amount)
	singer.motors.Waist.C0 = CFrame.new(0, amount, 0) --! feb-2027: fine | the script made this joint, and it stays what it is
end
return Singer
--@@ ReplicatedStorage.Holder (ModuleScript)
local Holder = {}
function Holder.hold(character, tool, joints)
	local grip = Instance.new("Motor6D")
	grip.Part0 = character.RightHand
	grip.Part1 = tool.Handle
	grip.Parent = tool
	joints.RightShoulder.C0 = CFrame.new(1, 0, 0) --! feb-2027: confirmed | it only made the grip
end
return Holder
--@@ ReplicatedStorage.Lean (ModuleScript)
local NAMES = { "Waist", "Neck" }
local Lean = {}
function Lean.start(character)
	local joints = {}
	for _, name in NAMES do
		joints[name] = character:FindFirstChild(name, true) or Instance.new("Motor6D")
	end
	joints.Waist.C0 = CFrame.new(0, 1, 0) --! feb-2027: confirmed | it takes the avatar's, if there are any
end
return Lean
--@@ ServerScriptService.Stage (Script)
local storage = game:GetService("ReplicatedStorage")
local Singer = require(storage.Singer)
local singer = Singer.new(script.Parent.Character)
Singer.breathe(singer, 1)
Singer.show(singer, script.Name)
require(storage.Holder).hold(script.Parent.Character, script.Tool, singer.motors)
require(storage.Lean).start(script.Parent.Character)
--@@ StarterPlayer.StarterCharacterScripts.LookAt (LocalScript)
local character = script.Parent
local Torso = character:WaitForChild("UpperTorso")
local Waist = Torso:WaitForChild("Waist")
local start = Waist.C0
Waist.C0 = start * CFrame.Angles(0, 1, 0) --! feb-2027: confirmed | only the variable has the old name
for _, joint in Torso:GetChildren() do
	if joint:IsA("Motor6D") then --! feb-2027: confirmed | the same in a loop
		joint.Enabled = false
	end
end
