--@ family: a framework
--@ about: Names that mean something else than Roblox's: a method called InvokeClient, a remote called Chatted, a module with the name of another program's library. Found in 40 public projects that nobody had looked at.
--@@ ReplicatedStorage.Bridge (ModuleScript)
local Bridge = {}
Bridge.__index = Bridge
function Bridge.new(remote)
	return setmetatable({ remote = remote }, Bridge)
end
function Bridge:InvokeClient(player, ...) --! invoke-client: fine | this only gives the method its name
	return self.remote:InvokeClient(player, ...) --! invoke-client: confirmed | here the server waits
end
return Bridge
--@@ ServerScriptService.Talk (Script)
local remotes = game:GetService("ReplicatedStorage"):WaitForChild("Remotes")
remotes.Chatted.OnServerEvent:Connect(function(player) --! may-2027: fine | the game's own remote
	print(player.Name)
end)
remotes.Chatted:FireAllClients() --! may-2027: fine | the game's own remote
game:GetService("Players").PlayerAdded:Connect(function(player)
	player.Chatted:Connect(print) --! may-2027: confirmed | Roblox's own event
end)
--@@ ServerScriptService.Bans (Script)
local Players = game:GetService("Players")
workspace.Report.OnServerEvent:Connect(function(player, speed)
	if type(speed) == "number" then
		return
	end
	Players:BanAsync({ UserIds = { player.UserId }, Duration = 60, DisplayReason = "Speed", PrivateReason = "Speed" }) --! client-kick: fine | only the sender
end)
workspace.Ban.OnServerEvent:Connect(function(player, id)
	Players:BanAsync({ UserIds = { id }, Duration = 60, DisplayReason = "Speed", PrivateReason = "Speed" }) --! client-kick: confirmed | the player's device chooses who
end)
--@@ ReplicatedStorage.Net.fs (ModuleScript)
local process = require("@lune/process")
return { name = process.name }
--@@ ServerScriptService.Tool (Script)
local fs = require("@lune/fs")
print(fs.readFile("a.txt")) --! missing-function: fine | the library of another program, not the module fs
--@@ ReplicatedStorage.Member (ModuleScript)
local Member = {}
Member.__index = Member
function Member:Ask(player, ...)
	return self.remoting:InvokeClient(self.name, player, ...) --! invoke-client: fine | Roblox's own wants the player first; failing-line: confirmed | nothing ever gives a member its "remoting"
end
return Member
--@@ ServerScriptService.Ask (Script)
local control = workspace.Control
local function InvokeClient(player, value)
	return control:InvokeClient(player, value) --! invoke-client: confirmed | the function has the name, but this is the remote
end
workspace.Button.Triggered:Connect(function(player)
	print(InvokeClient(player, 1))
end)
--@@ ReplicatedStorage.gate (ModuleScript)
local Gate = require("@verify/src/gate") --! load-loop: fine | another module, in a folder with the short name "verify"
return Gate.open() --! missing-function: fine
--@@ ReplicatedStorage.door (ModuleScript)
local Hinge = require("@shared/parts/hinge")
return Hinge.turn() --! missing-function: confirmed | the module is there, and has no such function
--@@ ReplicatedStorage.parts.hinge (ModuleScript)
return { swing = print }
