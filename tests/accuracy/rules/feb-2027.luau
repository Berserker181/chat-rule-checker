--@@ found
local character = game.Players.LocalPlayer.Character
print(character.Head.Neck:IsA("Motor6D"))
--@@ quiet: both joints
local neck = workspace.Rig.Torso.Neck
print(neck:IsA("Motor6D") or neck:IsA("AnimationConstraint"))
--@@ quiet: a joint that only this game has
local joint = workspace.Rig:FindFirstChild("SwordJoint", true)
if joint and joint:IsA("Motor6D") then
	joint:Destroy()
end
--@@ quiet: a joint that only this game has, by its name
for _, part in workspace.Rig:GetDescendants() do
	if part:IsA("Motor6D") and part.Name == "SwordJoint" then
		part:Destroy()
	end
end
--@@ still: a joint that every avatar has
local joint = workspace.Rig:FindFirstChild("RightWrist", true)
if joint and joint:IsA("Motor6D") then
	joint:Destroy()
end
--@@ still: every joint but one
for _, part in script.Parent.Character:GetDescendants() do
	if part:IsA("Motor6D") and part.Name ~= "SwordJoint" then
		part:Destroy()
	end
end
--@@ quiet: joints that only R6 avatars have
local torso = workspace.Rig:WaitForChild("Torso")
local neck = torso:FindFirstChild("Neck")
neck.C0 = CFrame.Angles(0, 0.1, 0)
local turns = { ["Left Hip"] = 1, ["Right Hip"] = 2 }
for _, part in workspace.Rig:GetDescendants() do
	if part:IsA("Motor6D") and turns[part.Name] then
		part:Destroy()
	end
end
--@@ still: one R6 joint, and then every joint of any avatar
local hip = workspace.Shopkeeper.Torso:FindFirstChild("Left Hip")
print(hip)
for _, part in workspace.Rig:GetDescendants() do
	if part:IsA("Motor6D") then
		part:Destroy()
	end
end
--@@ still: joints of both kinds of avatars
local names = { "Left Hip", "LeftHip" }
for _, part in workspace.Rig:GetDescendants() do
	if part:IsA("Motor6D") and table.find(names, part.Name) then
		part:Destroy()
	end
end
--@@ still: asks which kind of avatar it is
local names = if workspace.Rig.Humanoid.RigType == Enum.HumanoidRigType.R15 then {} else { "Left Hip" }
for _, part in workspace.Rig:GetDescendants() do
	if part:IsA("Motor6D") then
		print(names, part)
	end
end
--@@ quiet: the joints of a door
for _, part in workspace.Door:GetDescendants() do
	if part:IsA("Motor6D") then
		part:Destroy()
	end
end
--@@ quiet: the other kind of joint gets its answer below
local function ends(joint)
	if joint:IsA("Motor6D") then
		return joint.Part0, joint.Part1
	end
	return joint.Attachment0.Parent, joint.Attachment1.Parent
end
print(ends(workspace.Rig.UpperTorso.Waist))
--@@ quiet: written for both kinds, as its type says
local function turn(joint: Motor6D | AnimationConstraint, by: CFrame)
	if joint:IsA("Motor6D") then
		joint.Transform = by
	else
		(joint :: any).Transform = by
	end
end
turn(workspace.Rig.UpperTorso.Waist, CFrame.identity)
--@@ quiet: the joints of a weapon in somebody's hand
local character = script.Parent.Character
local weapon = character:FindFirstChild("Blade")
for _, part in weapon:GetDescendants() do
	if part:IsA("Weld") or part:IsA("Motor6D") then
		part:Destroy()
	end
end
--@@ quiet: the neck of an avatar whose shoulders are those of R6
local function lie(torso)
	torso.Neck.C0 = CFrame.new(0, 1, 0)
	torso["Right Shoulder"].C0 = CFrame.new(0, -1.5, 0)
end
lie(script.Parent.Character.Torso)
local function stand(character)
	return character.UpperTorso.Position
end
print(stand(script.Parent.Character))
--@@ still: the attachments belong to a constraint, not to the joint
for _, thing in script.Parent.Character:GetDescendants() do
	if thing:IsA("BallSocketConstraint") then
		thing.Attachment0:Destroy()
	elseif thing:IsA("Motor6D") then
		thing.Enabled = true
	end
end
--@@ still: makes a new constraint for each joint
for _, joint in script.Parent.Character:GetDescendants() do
	if joint:IsA("Motor6D") then
		local socket = Instance.new("BallSocketConstraint")
		socket.Attachment0 = Instance.new("Attachment", joint.Part0)
	end
end
--@@ still: the necks of both kinds
local function lower(character)
	local shoulder = character:FindFirstChild("Right Shoulder", true) or character:FindFirstChild("RightShoulder", true)
	character.Head.Neck.C0 = CFrame.new(0, 1, 0)
	return shoulder
end
lower(script.Parent.Character)
