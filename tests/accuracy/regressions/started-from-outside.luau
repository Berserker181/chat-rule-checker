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
