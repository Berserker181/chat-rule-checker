--@ family: inventory and shop
--@ about: Names that pick one of the things of the game are no typed text, also if the server repeats them. Found in 11 public projects.
--@@ ServerScriptService.Shop (Script)
local remotes = game:GetService("ReplicatedStorage").Remotes
remotes.Equip.OnServerEvent:Connect(function(player, skinId, slot)
	remotes.Equipped:FireAllClients(player, "skin", tostring(skinId), slot) --! unfiltered-text: fine | the number of a skin
end)
local function reply(player, ok, itemName)
	remotes.Answer:FireClient(player, { ok = ok, item = "item " .. itemName })
end
remotes.Buy.OnServerEvent:Connect(function(player, itemName: string)
	reply(player, false, itemName) --! unfiltered-text: fine | goes back to the one who sent it
end)
remotes.Rename.OnServerEvent:Connect(function(player, petName: string)
	remotes.Renamed:FireAllClients(player, petName) --! unfiltered-text: confirmed | everybody sees what a player typed
end)
remotes.Vote.OnServerEvent:Connect(function(player, mapName: string)
	remotes.Voted:FireAllClients(player, mapName) --! unfiltered-text: fine | one of the game's maps
end)
local function tell(service, player, note)
	service.Told:FireClient(player, "Your note: " .. note)
end
remotes.Note.OnServerEvent:Connect(function(player, note)
	tell(remotes, player, note) --! unfiltered-text: fine | goes back to the one who sent it
end)
