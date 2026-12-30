--@ family: text for others
--@ about: A loop that loads the modules of one folder and runs them for players says nothing about modules of another folder, or about those on a player's device.
--@@ ServerScriptService.Main (Script)
local commands = {}
for _, module in script.Parent.Commands:GetChildren() do
	commands[module.Name] = require(module)
end
game.ReplicatedStorage.Command.OnServerEvent:Connect(function(player, name, text)
	commands[name].run(player, text) --! unfiltered-text: confirmed | one of the commands shows it
end)
--@@ ServerScriptService.Commands.Shout (ModuleScript)
local Shout = {}
function Shout.run(player, text: string)
	workspace.Board.Label.Text = text --! unfiltered-text: confirmed | the loop above loads this one
end
return Shout
--@@ ServerScriptService.Parts.Sign (ModuleScript)
local Sign = {}
function Sign.run(sign, text: string)
	sign.Label.Text = text --! unfiltered-text: fine | nobody runs it for a player
end
return Sign
--@@ StarterGui.Panel.Button (ModuleScript)
local Button = {}
function Button.run(frame, text: string)
	frame.Label.Text = text --! unfiltered-text: fine | on the player's own screen
end
return Button
