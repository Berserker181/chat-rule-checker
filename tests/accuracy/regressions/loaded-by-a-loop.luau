--@ family: messages between scripts
--@ about: A script that loads whatever is in a folder doesn't say the names of the modules, but what they send is sent all the same.
--@@ StarterPlayer.StarterPlayerScripts.Client (LocalScript)
local Start = require(game:GetService("ReplicatedStorage").Start)
Start.all(script:FindFirstChild("parts"))
--@@ StarterPlayer.StarterPlayerScripts.Client.parts.Scenes (ModuleScript)
local storage = game:GetService("ReplicatedStorage")
local Scenes = {}
function Scenes.start()
	storage.Remotes.SceneDone:FireServer() --! unheard-remote: confirmed | another script loads all that is in this folder
end
return Scenes
--@@ ReplicatedStorage.Start (ModuleScript)
local Start = {}
function Start.all(folder)
	for _, part in folder:GetChildren() do
		if part:IsA("ModuleScript") then
			require(part).start()
		end
	end
end
return Start
