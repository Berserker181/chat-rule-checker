--@ family: event-driven
--@ about: Mistakes that nobody found before, although all of the code is here.
--@@ ServerScriptService.Speech (Script)
local TextService = game:GetService("TextService")
local remotes = game:GetService("ReplicatedStorage").Remotes
local last = {}
local function filter(player, words)
	last[player] = os.clock()
	local result = TextService:FilterStringAsync(words, player.UserId)
	return result:GetNonChatStringForBroadcastAsync()
end
remotes.Speak.OnServerEvent:Connect(function(player, words) --! no-minute-limit: confirmed | the time is written down, but nobody compares it
	workspace.Stage.Sign.Text = filter(player, words)
end)
remotes.Whisper.OnServerEvent:Connect(function(player, other, words)
	remotes.Heard:FireClient(other, words) --! unfiltered-text: confirmed
end)
remotes.Paint.OnServerEvent:Connect(function(player, name)
	workspace.Teams.Red.Team.Name = name --! unfiltered-text: fine | a part of the map
	game:GetService("Teams").Red.Name = name --! unfiltered-text: confirmed | the player list shows the name of the team
end)
--@@ ServerScriptService.Stars (Script)
local Players = game:GetService("Players")
Players.PlayerAdded:Connect(function(player)
	player.CharacterAdded:Connect(function(character)
		while true do --! stacking-loop: confirmed | one more after every respawn, for ever
			task.wait(1)
			local star = Instance.new("Part")
			star.Position = character:GetPivot().Position
			star.Parent = workspace
		end
	end)
	player.CharacterAdded:Connect(function(character)
		while true do --! stacking-loop: fine | ends when the character is gone
			task.wait(1)
			if not character.Parent then
				break
			end
		end
	end)
	player.CharacterAdded:Connect(function(character)
		while true do --! stacking-loop: fine | the error ends it, once the old character is gone
			task.wait(1)
			character.Head.Transparency = math.random()
		end
	end)
end)
--@@ ServerScriptService.Count (Script)
local doors = workspace.Doors:GetChildren()
print("doors: " .. doors) --! failing-line: confirmed | a list
print("doors: " .. #doors)
--@@ ServerScriptService.Saves (Script)
local store = game:GetService("DataStoreService"):GetDataStore("Coins")
game:GetService("Players").PlayerAdded:Connect(function(player)
	local coins = 0
	local ok, problem = pcall(function()
		coins = store:GetAsync(player.UserId) or 0
	end)
	if not ok then --! ignored-load-error: confirmed | goes on with 0, and saves that later
		warn(problem)
	end
	player:SetAttribute("Coins", coins)
end)
game:GetService("Players").PlayerRemoving:Connect(function(player)
	pcall(store.SetAsync, store, player.UserId, player:GetAttribute("Coins"))
end)
local function addTime(player, seconds)
	local ok, problem = pcall(function()
		local before = store:GetAsync(player.UserId) or 0
		store:SetAsync(player.UserId, before + seconds)
	end)
	if not ok then --! ignored-load-error: fine | nothing is saved then
		warn(problem)
	end
end
addTime(game:GetService("Players"):WaitForChild("Somebody"), 5)
game:BindToClose(function()
	task.wait(3)
end)
