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
