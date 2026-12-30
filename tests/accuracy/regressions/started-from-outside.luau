--@ family: a framework
--@ about: A module that no script of the game loads and that starts itself is run by a framework that isn't here, which can give it more functions.
--@@ ServerScriptService.Levels (ModuleScript)
local Levels = {}
function Levels:Start()
	self:DebugLog("Started") --! failing-line: fine | the framework gives this to each module
	self:LoadLevel(1) --! failing-line: confirmed | no other module has or uses this
end
return Levels
--@@ ServerScriptService.Avatars (ModuleScript)
local Avatars = {}
function Avatars:Start()
	self:DebugLog("Started") --! failing-line: fine | the framework gives this to each module
end
return Avatars
--@@ ServerScriptService.Timer (Script)
local timers = {}
timers.first = { Start = function() end }
timers.first:Start()
--@@ ServerScriptService.Services.Shop (ModuleScript)
local Shop = {}
function Shop:Start()
	self:OpenDoors() --! failing-line: confirmed | the script below only runs Start
end
return Shop
--@@ ServerScriptService.Services.Bank (ModuleScript)
local Bank = {}
function Bank:Start()
	self:OpenDoors() --! failing-line: confirmed | the script below only runs Start
end
return Bank
--@@ ServerScriptService.Loader (Script)
for _, module in script.Parent.Services:GetChildren() do
	require(module):Start()
end
--@@ ReplicatedStorage.Cleaner (ModuleScript)
local Cleaner = {}
Cleaner.__index = Cleaner
function Cleaner.new()
	return setmetatable({ tasks = {} }, Cleaner)
end
function Cleaner:Empty()
	table.clear(self.tasks)
end
function Cleaner:Give(one)
	self.tasks[one] = true
end
function Cleaner:Set(one)
	self:AddOne(one) --! failing-line: confirmed | it was renamed to Give, and the test has the old name too
end
return Cleaner
--@@ ServerScriptService.CleanerTest (Script)
local cleaner = shared.cleaner
cleaner:Set(1)
cleaner:Give(2)
cleaner:AddOne(3) --! missing-function: confirmed
