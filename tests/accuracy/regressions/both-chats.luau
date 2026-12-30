--@ family: chat
--@ about: A script that asks which chat the game has is ready for May 2027, wherever it asks. Found in a public project.
--@@ ServerScriptService.AsksInside (Script)
local TextChatService = game:GetService("TextChatService")
local function run(player, message)
	print(player.Name, #message)
end
local command = Instance.new("TextChatCommand")
command.PrimaryAlias = "/skate"
command.Triggered:Connect(function(source)
	run(game.Players:GetPlayerByUserId(source.UserId), "/skate")
end)
command.Parent = TextChatService
game.Players.PlayerAdded:Connect(function(player)
	player.Chatted:Connect(function(message) --! may-2027: fine | only does something in games with the old chat
		if TextChatService.ChatVersion ~= Enum.ChatVersion.TextChatService then
			run(player, message)
		end
	end)
	player.Chatted:Connect(function(message) --! may-2027: confirmed | this one needs the old event
		run(player, message)
	end)
end)
