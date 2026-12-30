--@ family: event-driven
--@ about: What a script finds out about the kind of a value holds only in the branch that asked, not in the whole function.
--@@ ServerScriptService.Nozzle (Script)
local remote = game.ReplicatedStorage.Nozzle
remote.OnServerEvent:Connect(function(player, control, value)
	local nozzle = player.Character:FindFirstChild("Nozzle")
	if control == "Open" and typeof(value) == "boolean" then
		nozzle:SetAttribute("Open", value) --! unfiltered-text: fine | here it is true or false
	elseif control == "Flow" and type(value) == "number" then
		nozzle:SetAttribute("Flow", value) --! unfiltered-text: fine | here it is a number
	elseif control == "Label" and typeof(value) == "string" then
		nozzle:SetAttribute("Label", value) --! unfiltered-text: confirmed | here it is a text
	end
end)
--@@ ServerScriptService.TextFirst (Script)
local remote = game.ReplicatedStorage.TextFirst
remote.OnServerEvent:Connect(function(player, value)
	local sign = player.Character:FindFirstChild("Sign")
	if typeof(value) == "string" then
		sign:SetAttribute("Label", value) --! unfiltered-text: confirmed | the number is in the other branch
	elseif typeof(value) == "number" then
		sign:SetAttribute("Size", value) --! unfiltered-text: fine | a number
	end
end)
--@@ ServerScriptService.EarlyReturn (Script)
local remote = game.ReplicatedStorage.EarlyReturn
remote.OnServerEvent:Connect(function(player, value)
	local sign = player.Character:FindFirstChild("Sign")
	if typeof(value) == "string" then
		sign:SetAttribute("Label", value) --! unfiltered-text: confirmed | a text of the player
		return
	end
	if type(value) ~= "boolean" then
		return
	end
	sign:SetAttribute("On", value) --! unfiltered-text: fine | everything else went away before
end)
--@@ ServerScriptService.Setting (Script)
local remote = game.ReplicatedStorage.Setting
remote.OnServerEvent:Connect(function(player, value)
	local sign = player.Character:FindFirstChild("Sign")
	if typeof(value) == "number" then
		value = tostring(value)
	elseif typeof(value) ~= "string" then
		return
	end
	sign:SetAttribute("Label", value) --! unfiltered-text: confirmed | a text of the player, or a number as one
end)
--@@ ReplicatedStorage.Send (ModuleScript)
return function(...)
	for _, remote in game.ReplicatedStorage:GetChildren() do
		if remote:IsA("RemoteEvent") then
			remote:FireServer(...)
		end
	end
end
--@@ ServerScriptService.Crates (Script)
local remote = game.ReplicatedStorage.Order
remote.OnServerEvent:Connect(function(player, labels)
	for number, label in ipairs(labels) do
		local crate = script.Crate:Clone()
		crate:SetAttribute("Slot", tostring(number)) --! unfiltered-text: fine | the place in a list is a number
		crate:SetAttribute("Label", tostring(label)) --! unfiltered-text: confirmed | what is there is a text
		crate.Parent = workspace
	end
end)
