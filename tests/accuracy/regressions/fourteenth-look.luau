--@ family: weapons and combat
--@ about: More that public projects got wrong warnings for: chosen names of an interface, a message that the caller picks, joints of any model.
--@@ ServerScriptService.Screens (Script)
local remotes = game:GetService("ReplicatedStorage").Remotes
remotes.Open.OnServerEvent:Connect(function(player, uiState: string)
	remotes.Opened:FireAllClients(player, uiState) --! unfiltered-text: fine | one of the states of the interface
end)
remotes.Tab.OnServerEvent:Connect(function(player, vehicleName: string)
	remotes.Shown:FireAllClients(player, vehicleName) --! unfiltered-text: fine | one of the game's cars
end)
remotes.Shout.OnServerEvent:Connect(function(player, menuMessage: string)
	remotes.Shouted:FireAllClients(player, menuMessage) --! unfiltered-text: confirmed | everybody sees what a player typed
end)
--@@ ReplicatedStorage.Steps (ModuleScript)
local Steps = {}
function Steps.send(step)
	local sent = step.Event
	if sent:IsA("RemoteEvent") then
		sent:FireServer(step.Time) --! unheard-remote: fine | whoever writes the steps picks the message
	end
end
return Steps
--@@ StarterGui.Buy (LocalScript)
local remotes = game:GetService("ReplicatedStorage"):WaitForChild("Remotes")
local buy = remotes:WaitForChild("BuyLantern")
if buy:IsA("RemoteEvent") then
	buy:FireServer(1) --! unheard-remote: confirmed | no script listens to it
end
--@@ ServerScriptService.Parts (Script)
local function holder(model)
	for _, joint in model:GetDescendants() do
		if joint:IsA("Motor6D") or joint:IsA("Weld") or joint:IsA("WeldConstraint") then --! feb-2027: fine | whatever holds a model together
			return joint.Part0
		end
	end
	return nil
end
print(holder(workspace.Lantern))
local function loosen(character)
	for _, joint in character:GetDescendants() do
		if joint:IsA("Motor6D") or joint:IsA("Weld") then --! feb-2027: confirmed | the new joints of a player stay as they are
			joint:Destroy()
		end
	end
end
game:GetService("Players").PlayerAdded:Connect(function(player)
	player.CharacterAdded:Connect(loosen)
end)
