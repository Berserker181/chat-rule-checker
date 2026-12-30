--@ family: values
--@ about: A module's value is nil until something gives it, and a question about it says what holds after it.
--@@ ReplicatedStorage.Settings (ModuleScript)
local Settings = {}
Settings.studio = nil
return Settings
--@@ ServerScriptService.Main (Script)
local studio = require(game.ReplicatedStorage.Settings).studio
if studio then
	studio:Leave() --! failing-line: fine | it is only used when it is there
end
if studio == nil then
	studio:Leave() --! failing-line: confirmed | it is nil here
end
