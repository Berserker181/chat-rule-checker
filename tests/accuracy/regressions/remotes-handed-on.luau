--@ family: wrapper around remotes
--@ about: The script that makes a remote gives it to a module that listens to it.
--@@ ReplicatedStorage.Combat (ModuleScript)
export type Options = { remote: RemoteEvent, rate: number }
local Combat = {}
function Combat.start(options: Options)
	options.remote.OnServerEvent:Connect(function(player, action)
		print(player.Name, action == "swing")
	end)
end
return Combat
--@@ ServerScriptService.Setup (Script)
local ReplicatedStorage = game:GetService("ReplicatedStorage")
local Combat = require(ReplicatedStorage.Combat)
local remote = Instance.new("RemoteEvent")
remote.Name = "SwingRemote"
remote.Parent = ReplicatedStorage
Combat.start({ remote = remote, rate = 1 })
local forgotten = Instance.new("RemoteEvent")
forgotten.Name = "ParryRemote"
forgotten.Parent = ReplicatedStorage
--@@ StarterPlayer.StarterPlayerScripts.Input (LocalScript)
local ReplicatedStorage = game:GetService("ReplicatedStorage")
ReplicatedStorage:WaitForChild("SwingRemote"):FireServer("swing") --! unheard-remote: fine | the module gets this remote
ReplicatedStorage:WaitForChild("ParryRemote"):FireServer("parry") --! unheard-remote: confirmed | nobody gets this one
