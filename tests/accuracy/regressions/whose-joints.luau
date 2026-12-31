--@ family: characters
--@ about: Whose joints a script means follows from where the body comes from, not from the name of a variable. Found in 20 public projects.
--@@ StarterPlayer.StarterPlayerScripts.BossFight (LocalScript)
local BossController = require(script.Parent.BossController)
local function loosen(character)
	for _, joint in ipairs(character:GetDescendants()) do
		if not joint:IsA("Motor6D") then --! feb-2027: fine | both calls below give it the game's own boss
			continue
		end
		joint.Enabled = false
	end
end
local function start()
	local character = BossController.GetRig()
	if character then
		loosen(character)
	end
end
start()
--@@ StarterPlayer.StarterPlayerScripts.BossController (ModuleScript)
local BossController = {}
function BossController.GetRig()
	return workspace:FindFirstChild("Boss")
end
return BossController
--@@ StarterPlayer.StarterPlayerScripts.Falling (LocalScript)
local function loosen(character)
	for _, joint in ipairs(character:GetDescendants()) do
		if joint:IsA("Motor6D") then --! feb-2027: confirmed | one of the calls gives it the avatar of the player
			joint.Enabled = false
		end
	end
end
loosen(workspace.Statue)
loosen(game:GetService("Players").LocalPlayer.Character)
--@@ ServerScriptService.Mech (Script)
local mech = workspace.WalkingMech
local parts = mech:GetDescendants()
local joints = {}
for _, joint in pairs(parts) do
	if joint:IsA("Motor6D") then --! feb-2027: fine | a machine that stands in the place
		joints[joint.Name] = joint
	end
end
joints.LeftHip.Enabled = false
--@@ ServerScriptService.Everybody (Script)
local joints = {}
for _, body in workspace.Alive:GetChildren() do
	for _, joint in body:GetDescendants() do
		if joint:IsA("Motor6D") then --! feb-2027: confirmed | players can be in such a folder
			joints[joint.Name] = joint
		end
	end
end
joints.LeftHip.Enabled = false
--@@ ServerScriptService.Showcase (Script)
local kart = game:GetService("ReplicatedStorage").Karts.Racer
local function strip(model)
	for _, joint in model:GetDescendants() do
		if joint:IsA("Motor6D") then --! feb-2027: fine | a copy of something from the storage
			joint:Destroy()
		end
	end
end
local shown = kart:Clone()
strip(shown)
shown.Parent = workspace
game:GetService("Players").PlayerAdded:Connect(function(player)
	print(player.Character)
end)
--@@ ServerScriptService.Corpses (Script)
game:GetService("Players").PlayerAdded:Connect(function(player)
	player.CharacterAdded:Connect(function(character)
		character.Archivable = true
		local corpse = character:Clone()
		for _, joint in corpse:GetDescendants() do
			if joint:IsA("Motor6D") then --! feb-2027: confirmed | a copy of the avatar has the same joints
				joint.Enabled = false
			end
		end
		corpse.Parent = workspace
	end)
end)
--@@ ServerScriptService.Mount (ModuleScript)
local Body = {}
Body.__index = Body
function Body.new(character)
	return setmetatable({ character = character }, Body)
end
function Body:mount(rig)
	rig = rig:Clone()
	for _, joint in rig:GetDescendants() do
		if joint:IsA("Motor6D") then --! feb-2027: fine | avatars can't be copied before somebody sets Archivable
			joint.Part0 = self.character.HumanoidRootPart
		end
	end
	rig.Parent = self.character
end
return Body
--@@ StarterPlayer.StarterPlayerScripts.Gnomes (LocalScript)
local CollectionService = game:GetService("CollectionService")
local gnomes = {}
local function read(gnome)
	for _, joint in gnome.model:GetDescendants() do
		if joint:IsA("Motor6D") then --! feb-2027: fine | only what has the tag of a gnome comes here
			gnome.joints[joint.Name] = joint
		end
	end
end
local function track(model)
	local gnome = { model = model, joints = {} }
	gnomes[model] = gnome
	read(gnome)
	gnome.joints.RightShoulder.Transform = CFrame.identity
	model.DescendantAdded:Connect(function(part)
		if part:IsA("Motor6D") then --! feb-2027: fine | a part that this gnome gets later
			read(gnome)
		end
	end)
end
CollectionService:GetInstanceAddedSignal("Gnome"):Connect(track)
for _, model in CollectionService:GetTagged("Gnome") do
	track(model)
end
--@@ StarterPlayer.StarterPlayerScripts.Newcomers (LocalScript)
print(game:GetService("Players").LocalPlayer.Character)
workspace.DescendantAdded:Connect(function(part)
	if part:IsA("Motor6D") then --! feb-2027: confirmed | the avatars of players come to the workspace too
		part.Enabled = false
	end
end)
workspace.Alive.ChildAdded:Connect(function(body)
	for _, joint in body:GetDescendants() do
		if joint:IsA("Motor6D") then --! feb-2027: confirmed | players can come into such a folder
			joint.Enabled = false
		end
	end
end)
--@@ StarterPlayer.StarterPlayerScripts.Stunned (LocalScript)
local CollectionService = game:GetService("CollectionService")
for _, model in CollectionService:GetTagged("Stunned") do
	for _, joint in model:GetDescendants() do
		if joint:IsA("Motor6D") and joint.Name ~= "Waist" then --! feb-2027: confirmed | that can happen to players
			joint.Enabled = false
		end
	end
end
--@@ ServerScriptService.Enemies (ModuleScript)
local Players = game:GetService("Players")
local Enemies = {}
function Enemies.fall(state)
	for _, joint in state.npc:GetDescendants() do
		if joint:IsA("Motor6D") then --! feb-2027: fine | the figures of the game
			joint.Enabled = false
		end
	end
end
function Enemies.nearest(state)
	local best
	for _, player in Players:GetPlayers() do
		local character = player.Character
		if character then
			best = character
		end
	end
	return best
end
return Enemies
--@@ Workspace.Dummies.Dummy.Fall (Script)
local character = script.Parent
character:WaitForChild("Humanoid").Died:Connect(function()
	for _, joint in character:GetDescendants() do
		if joint.ClassName == "Motor6D" then --! feb-2027: fine | the script is in a figure that stands in the place
			joint:Destroy()
		end
	end
end)
--@@ ServerScriptService.PedestrianWalk (ModuleScript)
local figures = {}
return function(model)
	local joints = {}
	for _, joint in model.PrimaryPart:GetChildren() do
		if joint:IsA("Motor6D") then --! feb-2027: fine | the script is about pedestrians, and never about players
			joints[joint.Name] = joint
		end
	end
	joints.LeftHip.Transform = CFrame.identity
	figures[model] = joints
end
--@@ ServerScriptService.BossAttack (ModuleScript)
return function(player)
	for _, joint in player.Character:GetDescendants() do
		if joint:IsA("Motor6D") then --! feb-2027: confirmed | the boss hits a player
			joint.Enabled = false
		end
	end
end
--@@ ServerStorage.AI.Walker.Ragdoll (Script)
local body = script.Parent
body.Archivable = true
local function strip(list)
	for at = 1, #list do
		strip(list[at]:GetChildren())
		if list[at]:IsA("Motor6D") then --! feb-2027: fine | the script is in a figure of the game, and gives it a copy of that
			list[at]:Destroy()
		end
	end
end
script.Parent:WaitForChild("Humanoid").Died:Connect(function()
	local copy = body:Clone()
	strip(copy:GetChildren())
	copy.Parent = workspace
	print(game:GetService("Players"):GetPlayerFromCharacter(body))
end)
--@@ StarterPlayer.StarterCharacterScripts.Ragdoll (Script)
local body = script.Parent
body.Archivable = true
local function strip(list)
	for at = 1, #list do
		strip(list[at]:GetChildren())
		if list[at]:IsA("Motor6D") then --! feb-2027: confirmed | the same in the avatar of a player
			list[at]:Destroy()
		end
	end
end
script.Parent:WaitForChild("Humanoid").Died:Connect(function()
	local copy = body:Clone()
	strip(copy:GetChildren())
	copy.Parent = workspace
end)
