--@ family: names and signs
--@ about: A minute between two changes is for text that somebody types and can change. Somebody who can give a name only once has none to change, and a door's number is no text.
--@@ ServerScriptService.Signs (Script)
local TextService = game:GetService("TextService")
local remotes = game:GetService("ReplicatedStorage").Remotes
local profiles = require(script.Parent.Profiles)
local COOLDOWN = 1 --! short-limit: fine | a studio gets its name only once
local lastName = {}
local function filter(player, text)
	return TextService:FilterStringAsync(text, player.UserId):GetNonChatStringForBroadcastAsync()
end
local function hasName(profile)
	local name = profile.studioName
	return type(name) == "string" and name ~= ""
end
remotes.NameStudio.OnServerEvent:Connect(function(player, text)
	local profile = profiles.get(player)
	if type(text) ~= "string" or not profile or hasName(profile) then
		return
	end
	if lastName[player] and os.clock() - lastName[player] < COOLDOWN then
		return
	end
	lastName[player] = os.clock()
	local ok, result = pcall(filter, player, text)
	if ok then
		profile.studioName = result
		workspace.Signs[player.Name].Label.Text = result
	end
end)
--@@ ServerScriptService.Pets (Script)
local TextService = game:GetService("TextService")
local remotes = game:GetService("ReplicatedStorage").Remotes
local profiles = require(script.Parent.Profiles)
local COOLDOWN = 1 --! short-limit: confirmed | the same name isn't taken twice, but another one is
local lastPet = {}
remotes.NamePet.OnServerEvent:Connect(function(player, text)
	local profile = profiles.get(player)
	if type(text) ~= "string" or not profile or profile.petName == text then
		return
	end
	if lastPet[player] and os.clock() - lastPet[player] < COOLDOWN then
		return
	end
	lastPet[player] = os.clock()
	local ok, result = pcall(function()
		return TextService:FilterStringAsync(text, player.UserId):GetNonChatStringForBroadcastAsync()
	end)
	if ok then
		profile.petName = result
		workspace.Pets[player.Name].Label.Text = result
	end
end)
--@@ ServerScriptService.Boats (Script)
local TextService = game:GetService("TextService")
local remotes = game:GetService("ReplicatedStorage").Remotes
local profiles = require(script.Parent.Profiles)
local COOLDOWN = 5 --! short-limit: confirmed | it is only for as long as the filter takes
remotes.NameBoat.OnServerEvent:Connect(function(player, text)
	local profile = profiles.get(player)
	if type(text) ~= "string" or profile.isNaming or os.clock() - profile.namedAt < COOLDOWN then
		return
	end
	profile.isNaming = true
	profile.namedAt = os.clock()
	local ok, result = pcall(function()
		return TextService:FilterStringAsync(text, player.UserId):GetNonChatStringForBroadcastAsync()
	end)
	profile.isNaming = false
	if ok then
		workspace.Boats[player.Name].Label.Text = result
	end
end)
--@@ ServerScriptService.Doors (Script)
local remotes = game:GetService("ReplicatedStorage").Remotes
local TextService = game:GetService("TextService")
local COOLDOWN = 0.05 --! short-limit: fine | the scripts of the players send the number of a door and one of two words
local waits = {}
local function log(player, text)
	print(TextService:FilterStringAsync(text, player.UserId))
end
remotes.Door.OnServerInvoke = function(player, door, way)
	if waits[player] then
		return false
	end
	waits[player] = true
	task.delay(COOLDOWN, function()
		waits[player] = nil
	end)
	log(player, player.DisplayName)
	return workspace.Doors:FindFirstChild(door) ~= nil and way == "Open"
end
--@@ StarterPlayer.StarterPlayerScripts.Send (LocalScript)
local remotes = game:GetService("ReplicatedStorage").Remotes
local gui = script.Parent.Gui
gui.Studio.FocusLost:Connect(function()
	remotes.NameStudio:FireServer(gui.Studio.Text)
end)
gui.Pet.FocusLost:Connect(function()
	remotes.NamePet:FireServer(gui.Pet.Text)
end)
gui.Boat.FocusLost:Connect(function()
	remotes.NameBoat:FireServer(gui.Boat.Text)
end)
gui.Open.Activated:Connect(function()
	remotes.Door:InvokeServer(gui.Open:GetAttribute("Door"), "Open")
end)
gui.Close.Activated:Connect(function()
	remotes.Door:InvokeServer(gui.Close:GetAttribute("Door"), "Close")
end)
--@@ ServerScriptService.Profiles (ModuleScript)
local all = {}
game:GetService("Players").PlayerAdded:Connect(function(player)
	all[player] = { studioName = nil, petName = "", namedAt = 0, isNaming = false }
end)
return {
	get = function(player)
		return all[player]
	end,
}
