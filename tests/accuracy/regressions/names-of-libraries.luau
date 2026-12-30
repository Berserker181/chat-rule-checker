--@ family: object-oriented classes
--@ about: Functions of libraries that aren't in the game, with names near to those of Roblox.
--@@ ServerScriptService.Rounds (Script)
local Replication = require(game:GetService("ReplicatedStorage"):WaitForChild("Replication"))
local rounds = Replication:Shared():WaitForChildBy("Name", "Rounds") --! failing-line: fine | one word more is another function
for flag, value in pairs(Replication.Library():GetFlags()) do --! failing-line: fine | flags aren't tags
	print(flag, value, rounds)
end
for _, part in rounds:GetDecendants() do --! failing-line: confirmed | "GetDescendants" with a letter missing
	part:SetAtribute("Round", 1) --! failing-line: confirmed
	print(part:FindFirstChildofClas("Decal")) --! failing-line: confirmed
	print(part:WaitforChild("Decal")) --! failing-line: confirmed
end
--@@ ServerScriptService.Services.BeaconService (ModuleScript)
local BeaconService = {}
function BeaconService:OnLoad()
	self:TellFramework("loaded") --! failing-line: fine | only something that isn't here can run OnLoad, and it adds this
	self:CountBeacons() --! failing-line: confirmed | no other service has or uses this
end
return BeaconService
--@@ ServerScriptService.Services.FerryService (ModuleScript)
local FerryService = {}
function FerryService:OnLoad()
	self:TellFramework("loaded") --! failing-line: fine
end
return FerryService
--@@ ServerScriptService.Services.LanternService (ModuleScript)
local LanternService = {}
function LanternService:Prepare()
	self:LightAllOfThem() --! failing-line: confirmed | the script that loads this is here and adds nothing
end
return LanternService
--@@ ServerScriptService.Services.CandleService (ModuleScript)
local CandleService = {}
function CandleService:Prepare()
	self:LightAllOfThem() --! failing-line: confirmed
end
return CandleService
--@@ ServerScriptService.Lanterns (Script)
require(script.Parent.Services.LanternService):Prepare()
require(script.Parent.Services.CandleService):Prepare()
--@@ ReplicatedStorage.module (ModuleScript)
return {
	hello = function(name)
		return "Hello " .. name
	end,
}
--@@ ReplicatedStorage.Importer (ModuleScript)
local Importer = {}
function Importer.import(caller, module, ...)
	for _, name in { ... } do
		module = module:WaitForChild(name)
	end
	return require(module)
end
return Importer
--@@ StarterPlayer.StarterPlayerScripts.View (LocalScript)
local ReplicatedStorage = game:GetService("ReplicatedStorage")
local Importer = require(ReplicatedStorage:WaitForChild("Importer"))
local View = Importer.import(script, ReplicatedStorage.Packages, "View")
View.mount(View.createElement("Frame")) --! missing-function: fine | the module that is asked for, and not the one called "module"
require(ReplicatedStorage.module).goodbye("you") --! failing-line: confirmed
