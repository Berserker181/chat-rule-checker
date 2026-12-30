--@ family: a framework
--@ about: A library that isn't in the game can have a function called like one of Roblox, and the game itself can't have another one.
--@@ ServerScriptService.Services (Script)
local Library = require(game.ReplicatedStorage.Packages.Library)
print(Library.GetService("Shop")) --! failing-line: fine | the library isn't here, and can have it
print(game.GetService("Players")) --! failing-line: confirmed | this is the game itself
