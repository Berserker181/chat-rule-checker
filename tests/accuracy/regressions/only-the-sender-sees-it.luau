--@ family: text for others
--@ about: Text of a player that only gets back to the same player, or that nobody ever sees, next to text that reaches others.
--@@ ServerScriptService.Api (ModuleScript)
local Api = {}
Api.__index = Api
function Api.hint(to: Player | string, from: string, content: string)
	local attachment = { From = from, Content = content }
	if tostring(to):lower() == "all" then
		game.ReplicatedStorage.Event:FireAllClients("newHint", attachment)
	else
		game.ReplicatedStorage.Event:FireClient(to, "newHint", attachment)
	end
end
function Api.say(player: Player?, text: string)
	if player then
		game.ReplicatedStorage.Event:FireClient(player, text)
	else
		game.ReplicatedStorage.Event:FireAllClients(text)
	end
end
function Api.tell(to, text: string)
	if typeof(to) == "Instance" and to:IsA("Player") then
		game.ReplicatedStorage.Event:FireClient(to, text)
	elseif to == nil then
		game.ReplicatedStorage.Event:FireAllClients(text)
	end
end
function Api.send(name, to, message: string)
	game.ReplicatedStorage[name]:FireClient(to, message)
end
function Api:notify(text: string)
	game.ReplicatedStorage.Event:FireClient(self.player, text)
end
local all = {}
function Api.add(player)
	all[player.UserId] = setmetatable({ player = player }, Api)
end
function Api.get(userId)
	return all[userId]
end
return Api
--@@ ServerScriptService.Asks (Script)
local Api = require(script.Parent.Api)
local Remotes = game:GetService("ReplicatedStorage").Remotes
game.Players.PlayerAdded:Connect(Api.add)
Remotes.Ask.OnServerEvent:Connect(function(player, text: string)
	Api.hint(player, "System", "failed to deliver " .. text) --! unfiltered-text: fine | only the sender gets it
	Api.say(player, text) --! unfiltered-text: fine | there is a player, so not everybody gets it
	Api.tell(player, text) --! unfiltered-text: fine | the same
	Api.send("Result", player, "Done: " .. text) --! unfiltered-text: fine | the helper sends it to that player
	local own = Api.get(player.UserId)
	own:notify(text) --! unfiltered-text: fine | the sender's own object
end)
Remotes.Ask2.OnServerEvent:Connect(function(player, target, text: string)
	Api.hint("all", "System", text) --! unfiltered-text: confirmed | everybody gets it
	Api.say(nil, text) --! unfiltered-text: confirmed | without a player everybody gets it
	Api.send("Result", target, "Done: " .. text) --! unfiltered-text: confirmed | somebody else gets it
	local other = Api.get(target.UserId)
	other:notify(text) --! unfiltered-text: confirmed | somebody else's object
end)
--@@ StarterPlayer.StarterPlayerScripts.Panel (LocalScript)
game.ReplicatedStorage.Result.OnClientEvent:Connect(function(message)
	script.Parent.Panel.Result.Text = message
end)
--@@ ServerScriptService.Footer (ModuleScript)
local Footer = {}
Footer.__index = Footer
function Footer.new(text: string)
	local self = setmetatable({}, Footer)
	self.Text = text --! unfiltered-text: fine | a table, and nothing on screen
	return self
end
function Footer.show(label: TextLabel, text: string)
	label.Text = text
end
return Footer
--@@ ServerScriptService.Mailer (Script)
local Footer = require(script.Parent.Footer)
local Remotes = game:GetService("ReplicatedStorage").Remotes
Remotes.Feedback.OnServerEvent:Connect(function(player, message: string)
	local footer = Footer.new(message) --! unfiltered-text: fine | nobody shows what is in it
	print(footer)
end)
Remotes.Sign.OnServerEvent:Connect(function(player, message: string)
	Footer.show(workspace.Sign.Label, message) --! unfiltered-text: confirmed | a sign that everybody sees
end)
--@@ ServerScriptService.Marks (Script)
local Remotes = game:GetService("ReplicatedStorage").Remotes
Remotes.Key.OnServerEvent:Connect(function(player, key: string)
	player:SetAttribute("JumpKey", key) --! unfiltered-text: fine | nobody shows this attribute
end)
Remotes.Mood.OnServerEvent:Connect(function(player, mood: string)
	player:SetAttribute("Mood", mood) --! unfiltered-text: confirmed | a sign over the head shows it
end)
Remotes.Weapon.OnServerEvent:Connect(function(player, weapon: string)
	player:SetAttribute("Weapon", weapon) --! unfiltered-text: fine | only the player's own screen shows it
end)
Remotes.Curse.OnServerEvent:Connect(function(player, target, curse: string)
	target:SetAttribute("Curse", curse) --! unfiltered-text: confirmed | the other player's screen shows it
end)
Remotes.Motto.OnServerEvent:Connect(function(player, words: string)
	player:SetAttribute("StatusMessage", words) --! unfiltered-text: confirmed | its name says that it is for people
end)
Remotes.Drop.OnServerEvent:Connect(function(player, words: { string }, message: string)
	local list = { message }
	for place, one in list do
		workspace.Crate:SetAttribute("TitleText", tostring(place)) --! unfiltered-text: fine | a number
	end
	for place, one in words do
		workspace.Crate:SetAttribute("TitleText", tostring(place)) --! unfiltered-text: confirmed | the player sent the list, with any names in it
	end
end)
--@@ StarterPlayer.StarterPlayerScripts.Moods (LocalScript)
local function show(player: Player, label: TextLabel)
	label.Text = player:GetAttribute("Mood")
end
show(game.Players:GetPlayers()[1], workspace.Board.Label)
local player = game.Players.LocalPlayer
script.Parent.Weapon.Label.Text = player:GetAttribute("Weapon")
script.Parent.Curse.Label.Text = player:GetAttribute("Curse")
--@@ ServerScriptService.Recipes (ModuleScript)
return { soup = { water = 1 }, cake = { flour = 2 } }
--@@ ServerScriptService.Kitchen (Script)
local recipes = require(script.Parent.Recipes)
local Remotes = game:GetService("ReplicatedStorage").Remotes
Remotes.Cook.OnServerEvent:Connect(function(player, name: string)
	local recipe = recipes[name]
	if type(recipe) ~= "table" then
		return
	end
	Remotes.Cooked:FireAllClients(name) --! unfiltered-text: fine | one of the recipes
end)
Remotes.Cook2.OnServerEvent:Connect(function(player, name: string)
	local recipe = recipes[name]
	if type(recipe) == "table" then
		return
	end
	Remotes.Cooked:FireAllClients(name) --! unfiltered-text: confirmed | anything but a recipe
end)
--@@ ServerScriptService.Numbers (Script)
local Remotes = game:GetService("ReplicatedStorage").Remotes
local function hash(text: string): number
	local sum = 5381
	for i = 1, #text do
		sum = (sum * 33 + string.byte(text, i)) % 4294967296
	end
	return sum
end
Remotes.Count.OnServerEvent:Connect(function(player, message: string, other: string)
	Remotes.Counted:FireAllClients(hash(message)) --! unfiltered-text: fine | a number
	Remotes.Counted:FireAllClients(message:len(), utf8.len(message)) --! unfiltered-text: fine | numbers
	Remotes.Counted:FireAllClients(message:upper()) --! unfiltered-text: confirmed | still the text
end)
