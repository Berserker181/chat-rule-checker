--@ family: remotes with another name in a table
--@ about: A script keeps its remotes in a table, under names of its own. What the server hears is the name of the remote.
--@@ ReplicatedStorage.Shared.Remotes (ModuleScript)
local Remotes = {}
function Remotes.get(name)
	return script.Parent.Parent:WaitForChild("Events"):WaitForChild(name)
end
return Remotes
--@@ StarterPlayer.StarterPlayerScripts.Fight (LocalScript)
local Remotes = require(game.ReplicatedStorage.Shared.Remotes)
local remotes = {
	block = Remotes.get("BlockRequest"),
	dodge = Remotes.get("dodge"),
	kick = game.ReplicatedStorage.Events.kick, throw = Remotes.get("ThrowRequest"),
}
remotes.block:FireServer() --! unheard-remote: fine | the server hears BlockRequest
remotes.throw:FireServer() --! unheard-remote: fine | the server hears ThrowRequest
remotes.kick:FireServer() --! unheard-remote: probable | nobody hears it
--@@ ServerScriptService.Fight (Script)
local Remotes = require(game.ReplicatedStorage.Shared.Remotes)
Remotes.get("BlockRequest").OnServerEvent:Connect(function(player)
	print(player.Name, "blocks")
end)
Remotes.get("ThrowRequest").OnServerEvent:Connect(function(player)
	print(player.Name, "throws")
end)
