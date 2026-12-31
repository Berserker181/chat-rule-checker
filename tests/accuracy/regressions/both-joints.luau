--@ family: characters
--@ about: Scripts that already work with the new joints of avatars, or only ask in the part for R6 avatars. Found in 12 public projects.
--@@ StarterPlayer.StarterCharacterScripts.Arms (LocalScript)
local character = script.Parent
local humanoid = character:WaitForChild("Humanoid")
local root = character:WaitForChild("HumanoidRootPart")
local smooth = script:GetAttribute("Smooth")
local waist, hip, start
if humanoid.RigType == Enum.HumanoidRigType.R15 then
	waist = character:WaitForChild("UpperTorso"):WaitForChild("Waist")
	if smooth then
		start = waist.Transform
	else
		start = CFrame.identity
	end
	for _, part in character:GetChildren() do
		print(part)
	end
else
	hip = root:FindFirstChildOfClass("Motor6D") --! feb-2027: fine | the other part is for R15 avatars
	start = hip.C0
end
if humanoid.RigType == Enum.HumanoidRigType.R15 then
	hip = root:FindFirstChildOfClass("Motor6D") --! feb-2027: confirmed | this one is for them
end
print(waist, hip, start)
--@@ ReplicatedStorage.Rig (ModuleScript)
local Rig = {}
function Rig.ends(joint)
	if joint.driver:IsA("AnimationConstraint") then
		return joint.driver.Attachment0, joint.driver.Attachment1
	end
	return nil, nil
end
function Rig.frames(joint)
	if joint.driver:IsA("Motor6D") then --! feb-2027: fine | the function above has the answer for the new ones
		return joint.driver.C0, joint.driver.C1
	end
	return nil, nil
end
function Rig.shoulder(character)
	local arm = { driver = character.RightUpperArm.RightShoulder }
	if arm.driver:IsA("Motor6D") then --! feb-2027: confirmed | nobody asks for anything else here
		return arm.driver
	end
	return nil
end
return Rig
--@@ ReplicatedStorage.Aim (ModuleScript)
local starts = {}
local function reset(joint: Instance?)
	if not joint then
		return
	end
	local any = joint :: any
	any.Transform = CFrame.identity
	if joint:IsA("Motor6D") then --! feb-2027: fine | both kinds have the Transform from above, only the old one has a C0 too
		any.C0 = starts[joint]
	end
end
local function turn(joint: Instance?, offset)
	if joint and joint:IsA("Motor6D") then --! feb-2027: confirmed | the new ones stay as they are
		joint.Transform = offset
	end
end
return function(character)
	reset(character.UpperTorso.Waist)
	turn(character.UpperTorso.Waist, CFrame.new(0, 1, 0))
end
--@@ ReplicatedStorage.Body (ModuleScript)
local Body = {}
function Body.new(character)
	local self = { character = character, waist = character.UpperTorso.Waist, useIK = false }
	if not self.waist:IsA("Motor6D") then --! feb-2027: fine | then it goes another way
		self.useIK = true
	end
	return self
end
function Body.neck(character)
	local neck = character.Head.Neck
	if not neck:IsA("Motor6D") then --! feb-2027: confirmed | then nothing happens any more
		warn("No neck")
		return nil
	end
	return neck
end
return Body
--@@ ReplicatedStorage.Pose (ModuleScript)
local function find(character, name)
	for _, thing in character:GetDescendants() do
		if thing.Name == name and thing:IsA("AnimationConstraint") then
			return thing.Attachment0
		end
	end
	return character:FindFirstChild(name, true)
end
return function(character)
	local pose = { joints = {}, isOld = {} }
	for _, name in { "Waist", "RightShoulder" } do
		local joint = find(character, name)
		if joint then
			pose.joints[name] = joint
			pose.isOld[name] = joint:IsA("Motor6D") --! feb-2027: fine | it keeps the answer, and has a way for both
		end
	end
	return pose
end
--@@ ReplicatedStorage.Socket (ModuleScript)
return function(character, object)
	local hand = character.RightHand
	local joint = hand:FindFirstChild(object.Name)
	if not joint or not joint:IsA("Motor6D") then --! feb-2027: fine | the script makes this joint itself
		local made = Instance.new("Motor6D")
		made.Name = object.Name
		made.Parent = hand
		joint = made
	end
	joint.Part1 = object
	return joint
end
--@@ StarterPlayer.StarterPlayerScripts.Lean (LocalScript)
local character = game:GetService("Players").LocalPlayer.Character
local root = character and character:FindFirstChild("HumanoidRootPart")
local options = require(script.Options)
local joint = if options.lean and root then root:FindFirstChild("RootJoint") else nil
local start = if joint and joint:IsA("Motor6D") then joint.C0 else nil --! feb-2027: fine | only the old avatars have a RootJoint
local waist = if options.lean then character:FindFirstChild("Waist", true) else nil
local turn = if waist and waist:IsA("Motor6D") then waist.C0 else nil --! feb-2027: confirmed | the waist is a joint of the new ones
local first = if options.old then root:FindFirstChild("RootJoint") else character:FindFirstChild("Root", true)
local move = if first and first:IsA("Motor6D") then first.C0 else nil --! feb-2027: confirmed | it can be either of the two
print(start, turn, move)
--@@ StarterPlayer.StarterPlayerScripts.Lean.Options (ModuleScript)
return { lean = true, old = false }
