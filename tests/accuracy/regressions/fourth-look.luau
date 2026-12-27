--@ family: others
--@ about: Warnings that were wrong in 346 public projects when they were looked at once more: text that everybody can read, bytes that are no text, joints of R6 avatars, data stores that are only made up for tests, a value that takes a long way.
--@@ ServerScriptService.CanLoad (Script)
local canLoad = pcall(loadstring, "return true") --! hidden-code: fine | everybody can read what it runs
local loads = pcall(loadstring, "require(99118822)") --! hidden-code: confirmed
print(canLoad, loads)
--@@ ServerScriptService.Bytes (Script)
local picture = string.char(137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99) --! scrambled-code: fine | the bytes of a picture
local words = string.char(114, 101, 113, 117, 105, 114, 101, 40, 57, 57, 49, 49, 56, 56, 50, 50, 41, 32, 112, 114, 105, 110, 116, 40, 34, 104, 101, 108, 108, 111, 34, 41, 32, 112, 114, 105, 110, 116, 40, 49, 41, 32, 45, 45) --! scrambled-code: confirmed
print(picture, words)
--@@ ServerScriptService.Environments (Script)
local Keys = {}
Keys.Story = "__story"
local env = (getfenv :: any)(0)
env[Keys.Story] = true --! hidden-code: fine | the name stands in this script
local isPlugin = getfenv and getfenv(0).plugin --! hidden-code: fine
print(isPlugin)
--@@ ServerScriptService.OldBodies (Script)
local function copyJoints(character, template)
	local torso, other = character:FindFirstChild("Torso"), template:FindFirstChild("Torso")
	for _, joint in other:GetChildren() do
		if joint:IsA("Motor6D") then --! feb-2027: fine | only R6 avatars have a part called Torso
			torso[joint.Name].C0 = joint.C0
		end
	end
end
local function freeze(character)
	for _, joint in character.UpperTorso:GetChildren() do
		if joint:IsA("Motor6D") then --! feb-2027: confirmed
			joint.Enabled = false
		end
	end
end
local function aim(character, Neck)
	if character.Humanoid.RigType == Enum.HumanoidRigType.R6 then
		Neck.C0 = CFrame.new(0, 1, 0) --! feb-2027: fine | only for R6 avatars
	else
		Neck.C0 = CFrame.new(0, 2, 0) --! feb-2027: confirmed | the others
	end
end
return { copyJoints, freeze, aim }
--@@ ServerScriptService.Plants (ModuleScript)
return function(character)
	for _, part in character:GetDescendants() do
		if part:IsA("Motor6D") and string.sub(part.Name, 1, 6) == "Joint_" then --! feb-2027: fine | the game's own joints
			part.Enabled = false
		end
	end
	return character.UpperTorso
end
--@@ ServerScriptService.BothChats (Script)
local TextChatService = game:GetService("TextChatService")
game:GetService("Players").PlayerAdded:Connect(function(player)
	if TextChatService.ChatVersion ~= Enum.ChatVersion.TextChatService then
		player.Chatted:Connect(print) --! may-2027: fine | only for games that still have the old chat
	end
	player.Chatted:Connect(warn) --! may-2027: confirmed
end)
--@@ ServerScriptService.Asks (Script)
local ask = game:GetService("ReplicatedStorage").Ask
return function(player, answer)
	task.spawn(function()
		local reply = ask:InvokeClient(player) --! invoke-client: fine | only this thread waits
		answer(reply)
	end)
	local other = ask:InvokeClient(player) --! invoke-client: confirmed
	return other
end
--@@ ServerScriptService.Gives (Script)
local AUTHORIZED = { [1] = true }
local give = game:GetService("ReplicatedStorage").Give
give.OnServerEvent:Connect(function(sender, name)
	if not AUTHORIZED[sender.UserId] then
		return
	end
	local tool = game:GetService("ServerStorage").Tools:FindFirstChild(name)
	if tool then
		tool:Clone().Parent = sender.Backpack --! free-item: fine | only for those on the list
	end
end)
--@@ ServerScriptService.SaveTests (Script)
local Mock = require(script.Mock)
local service = Mock.New({ Throttled = false })
local store = service:GetDataStore("Meeting")
store:SetAsync("count", 1) --! unprotected-save: fine | this store is only made up
local real = game:GetService("DataStoreService"):GetDataStore("Meeting")
real:SetAsync("count", 1) --! unprotected-save: confirmed
--@@ ServerScriptService.Queued (ModuleScript)
local Queue = require(script.RequestQueue)
local coins = game:GetService("DataStoreService"):GetDataStore("Coins")
return function(key, value)
	Queue.AddRequest(key, function()
		return coins:SetAsync(key, value) --! unprotected-save: fine | the queue runs it, and tries it again
	end)
end
--@@ ServerScriptService.Combat (Script)
local remotes = game:GetService("ReplicatedStorage").Remotes
remotes.Move.OnServerEvent:Connect(function(player, moveName)
	if typeof(moveName) ~= "string" then
		return
	end
	remotes.Effects:FireAllClients("Impact", player, moveName) --! unfiltered-text: fine | which move of the game it is
end)
local stock = { sword = 3 }
remotes.Buy.OnServerEvent:Connect(function(player, word)
	if typeof(word) ~= "string" then
		return
	end
	local left = stock[word]
	if left == nil then
		return
	end
	remotes.Notify:FireAllClients(`{player.Name} bought {word}`) --! unfiltered-text: fine | only words of the list come here
end)
