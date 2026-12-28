--@ family: others
--@ about: Names of keys and functions that a player's device sends are no typed text, and four mistakes that developers corrected in public projects, written again in our own words.
--@@ ServerScriptService.Keys (Script)
local remotes = game.ReplicatedStorage.Remotes
remotes.Key.OnServerEvent:Connect(function(player, keyName)
	player.Character:SetAttribute("Key", keyName) --! unfiltered-text: fine | the name of a key, nobody types it
end)
remotes.Show.OnServerEvent:Connect(function(player, functionName, message)
	remotes.Show:FireAllClients(functionName, message) --! unfiltered-text: confirmed | the message is typed
end)
remotes.Play.OnServerEvent:Connect(function(player, functionName)
	remotes.Play:FireAllClients(player, functionName) --! unfiltered-text: fine
end)
remotes.Pet.OnServerEvent:Connect(function(player, petName)
	remotes.Pet:FireAllClients(player, petName) --! unfiltered-text: confirmed
end)
--@@ StarterPlayer.StarterPlayerScripts.Panel (LocalScript)
local States = Enum.PlaybackState
local label = Instance.new("TextLabel")
local round = Font.fromName("Nunito")
label.FontFace = round --! failing-line: fine
label.Font = round --! failing-line: confirmed | the older property takes an Enum.Font
local list = {}
table.insert(list, (string.gsub(label.Text, " ", ""))) --! failing-line: fine
table.insert(list, string.gsub(label.Text, " ", "")) --! failing-line: confirmed | gsub gives two values
local tween = game:GetService("TweenService"):Create(label, TweenInfo.new(1), { TextSize = 3 })
tween.Completed:Connect(function(state)
	if state == States.Canceled then --! failing-line: confirmed | it is written Cancelled
		print(list)
	end
end)
