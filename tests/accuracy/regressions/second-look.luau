--@ family: modular
--@ about: False alarms found in 138 public projects that nobody had looked at before.
--@@ ReplicatedStorage.Trains (ModuleScript)
local Trains = {}
function Trains.start() end
return Trains
--@@ ReplicatedStorage.Rails (ModuleScript)
local Rails = {}
function Rails.lay(length) return length end
return Rails
--@@ ReplicatedStorage.Moves (ModuleScript)
local function pair()
	return print, warn
end
local Moves = {}
Moves.begin, Moves.finish = pair()
return Moves
--@@ ServerScriptService.Station (Script)
local Trains, Rails = require(game.ReplicatedStorage.Trains), require(game.ReplicatedStorage.Rails)
local Moves = require(game.ReplicatedStorage.Moves)
Trains.start()
Rails.lay(5) --! missing-function: fine | the second name gets the second module
Trains.stop() --! missing-function: confirmed
Moves.begin() --! missing-function: fine | two fields set in one line
--@@ ServerScriptService.Words (Script)
local Help = { loadstring = "runs a text", getfenv = "gives all names" }
print(Help.loadstring, Help.getfenv) --! hidden-code: fine | only a field with this name
local Pool = {}
function Pool:GetObjects() --! hidden-code: fine | a function of the game itself
	return {}
end
function Pool:RequestAsync(request) --! sends-data: fine | the same
	return request
end
local env = getfenv(1) --! hidden-code: fine | only asks which names there are
for _, name in { "warn", "print" } do
	if typeof(env[name]) ~= "function" then
		print("missing", name)
	end
end
print(Pool)
--@@ ServerScriptService.Maybe (Script)
if saveinstance then
	saveinstance() --! failing-line: fine | asks first whether it exists
end
if readall and typeof(readall) == "function" then
	readall() --! failing-line: fine
end
sendall() --! failing-line: confirmed
--@@ ServerScriptService.Meshes (Script)
local EncodingService = game:GetService("EncodingService")
local shape = "AQIAALrXju0DAH7Xoe39/37Xeu2TA8HbB1rA4LaZu28A4LaqOwuBmfdL8BabbiPChBqbb1e8vCE/f6vISCJPdd/NLCJPdXfJHDUTem/EpDQbcUvJlDQbAQIAALrXju0DAH7Xoe39/37Xeu2TA8HbB1rA4LaZu28A4LaqOwuBmfdL8BabbiPChBqbb1e8vCE/f6vISCJPdd/NLCJPdXfJHDUTem/EpDQbcUvJlDQbAQIAALrXju0DAH7Xoe39/37Xeu2TA8HbB1rA4LaZu28A4LaqOwuBmfdL8BabbiPChBqbb1e8vCE/f6vISCJPdd/NLCJPdXfJHDUTem/EpDQbcUvJlDQbAQIAALrXju0DAH7Xoe39/37Xeu2TA8HbB1rA4LaZu28A4LaqOwuBmfdL8BabbiPChBqbb1e8vCE/f6vISCJPdd/NLCJPdXfJHDUTem/EpDQbcUvJlDQbAQIAALrXju0DAH7Xoe39/37Xeu2TA8HbB1rA4LaZu28A4LaqOwuBmfdL8BabbiPChBqbb1e8vCE/f6vISCJPdd/NLCJPdXfJHDUTem/EpDQbcUvJlDQbAQIAALrXju0DAH7Xoe39/37Xeu2TA8HbB1rA4LaZu28A4LaqOwuBmfdL8BabbiPChBqbb1e8vCE/f6vISCJPdd/NLCJPdXfJHDUTem/EpDQbcUvJlDQbAQIAALrXju0DAH7Xoe39/37Xeu2TA8HbB1rA4LaZu28A4LaqOwuBmfdL8BabbiPChBqbb1e8vCE/f6vISCJPdd/NLCJPdXfJHDUTem/EpDQbcUvJlDQbAQIAALrXju0DAH7Xoe39/37Xeu2TA8HbB1rA4LaZu28A4LaqOwuBmfdL8BabbiPChBqbb1e8vCE/f6vISCJPdd/NLCJPdXfJHDUTem/EpDQbcUvJlDQb" --! scrambled-code: fine | the points of a mesh
print(EncodingService:Base64Decode(buffer.fromstring(shape)))
--@@ ServerScriptService.Asks (Script)
local remotes = game.ReplicatedStorage.Remotes
game.Players.PlayerAdded:Connect(function(player)
	task.spawn(function()
		pcall(function()
			remotes.OpenShop:InvokeClient(player) --! invoke-client: fine | nobody waits for the answer
		end)
	end)
	local answer = remotes.AskName:InvokeClient(player) --! invoke-client: confirmed
	print(answer)
end)
--@@ ServerScriptService.Panel (Script)
local remotes = game.ReplicatedStorage.Remotes
local function run(player, message)
	local function reply(...)
		remotes.Told:FireClient(player, ...)
	end
	local function piece(part)
		remotes.Piece:FireClient(player, message .. part) --! unfiltered-text: fine | back to the one who typed it
	end
	piece("!")
	reply("done")
end
remotes.Run.OnServerEvent:Connect(function(player, message)
	run(player, message)
end)
remotes.Report.OnServerEvent:Connect(function(_player, json: string)
	local holder = Instance.new("StringValue")
	holder.Value = json --! unfiltered-text: fine | numbers for a program
	holder.Parent = game.ReplicatedStorage
end)
remotes.Speed.OnServerEvent:Connect(function(player, payload)
	if typeof(payload) == "number" then
		player.Character.Humanoid.WalkSpeed = math.clamp(payload, 8, 16)
	end
end)
remotes.Slow.OnServerEvent:Connect(function(player)
	local humanoid = player.Character.Humanoid
	humanoid:SetAttribute("Before", humanoid.WalkSpeed) --! unfiltered-text: fine | a number
end)
--@@ ServerScriptService.Socket (Script)
local socket = game.ReplicatedStorage:WaitForChild("Socket")
local event = if game:GetService("RunService"):IsServer() then "OnServerEvent" else "OnClientEvent"
socket[event]:Connect(function(...)
	print(...)
end)
--@@ StarterGui.Talk (LocalScript)
local socket = game.ReplicatedStorage:WaitForChild("Socket")
socket:FireServer("sync") --! unheard-remote: fine | the other script picks the event by its name
--@@ ReplicatedStorage.Icons (ModuleScript)
local reference = game.ReplicatedStorage:FindFirstChild("IconsReference")
local lead = reference and reference.Value
if lead and lead.Icons ~= script then
	return require(lead.Icons) --! load-loop: fine | only if it's another one
end
return {}
--@@ StarterPlayer.StarterCharacterScripts.Arms (LocalScript)
local character = script.Parent
local root = character:WaitForChild("HumanoidRootPart")
local left = character:WaitForChild("Torso"):WaitForChild("Left Shoulder")
local joint = root:FindFirstChildOfClass("Motor6D") --! feb-2027: fine | a script for R6 avatars
joint.C0 = left.C0
--@@ ReplicatedStorage.Net (ModuleScript)
local folder = script.Parent.Remotes
local Net = {}
function Net.FireClient(name, player, ...)
	folder[name]:FireClient(player, ...)
end
return Net
--@@ ServerScriptService.Admin (Script)
local Net = require(game.ReplicatedStorage.Net)
local gems = {}
local function act(action)
	return "Unknown action " .. action
end
game.ReplicatedStorage.Remotes.Act.OnServerEvent:Connect(function(player, message)
	Net.FireClient("Acted", player, act(message)) --! unfiltered-text: fine | only the one who typed it sees it
end)
game.ReplicatedStorage.Remotes.Plant.OnServerEvent:Connect(function(player, gemName)
	if type(gemName) ~= "string" then
		return
	end
	gems[player] = { gem = gemName, coins = gemName } --! client-amount: fine | a text is no amount
end)
--@@ StarterGui.Panel.Client (LocalScript)
game.ReplicatedStorage.Remotes.Acted.OnClientEvent:Connect(function(text)
	script.Parent.Label.Text = text
end)
--@@ ReplicatedStorage.Shared (ModuleScript)
local remote = require(script.Parent.Red).Event("Ping")
local Shared = {}
function Shared.listen(func)
	remote:OnServer(func)
end
function Shared.ping()
	remote:FireServer("ping") --! unheard-remote: fine | a library with words of its own
end
return Shared
--@@ ReplicatedStorage.Dom (ModuleScript)
local Fault = require(script.Fault)
local function read()
	return Fault.new("Unknown") --! missing-function: fine | the table below doesn't give Fault another meaning
end
return {
	read = read,
	Fault = Fault,
	Encoded = require(script.Encoded),
	All = { Fault, require(script.Encoded) },
}
--@@ ReplicatedStorage.Dom.Fault (ModuleScript)
local Fault = {}
function Fault.new(kind)
	return { kind = kind }
end
return Fault
--@@ ReplicatedStorage.Dom.Encoded (ModuleScript)
return { encode = function(value) return value end }
