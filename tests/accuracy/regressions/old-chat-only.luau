--@ family: chat
--@ about: Calls of the old chat that only run in games that still have it, or if the new one doesn't answer. Found in 2 public projects.
--@@ ReplicatedStorage.Legacy (ModuleScript)
local TextChatService = game:GetService("TextChatService")
local StarterGui = game:GetService("StarterGui")
local Chat = game:GetService("Chat")
return function(method, ...)
	if TextChatService.ChatVersion == Enum.ChatVersion.TextChatService then
		return false
	end
	if method == "Announce" then
		StarterGui:SetCore("ChatMakeSystemMessage", { Text = "Hi" }) --! old-chat-call: fine | games with the new chat leave above
	elseif method == "Bubble" then
		Chat:Chat(...) --! old-chat-call: fine
	end
	return true
end
--@@ ReplicatedStorage.Turned (ModuleScript)
local TextChatService = game:GetService("TextChatService")
local StarterGui = game:GetService("StarterGui")
return function()
	if TextChatService.ChatVersion == Enum.ChatVersion.LegacyChatService then
		return false
	end
	StarterGui:SetCore("ChatMakeSystemMessage", { Text = "Hi" }) --! old-chat-call: confirmed | only games with the new chat get here
	return true
end
--@@ ReplicatedStorage.Noted (ModuleScript)
local TextChatService = game:GetService("TextChatService")
local Chat = game:GetService("Chat")
return function(head)
	if TextChatService.ChatVersion == Enum.ChatVersion.TextChatService then
		print("The new chat")
	end
	Chat:Chat(head, "Hi") --! old-chat-call: confirmed | it goes on with either chat
	if TextChatService.ChatVersion == Enum.ChatVersion.LegacyChatService then
		Chat:Chat(head, "Hi") --! old-chat-call: fine | only in games with the old one
	else
		Chat:Chat(head, "Hi") --! old-chat-call: confirmed
	end
end
--@@ StarterPlayer.StarterPlayerScripts.Messages (LocalScript)
local TextChatService = game:GetService("TextChatService")
local StarterGui = game:GetService("StarterGui")
local function show(text)
	local channels = TextChatService:FindFirstChild("TextChannels")
	local general = channels and channels:FindFirstChild("RBXGeneral")
	if general then
		general:DisplaySystemMessage(text)
		return
	end
	pcall(function()
		StarterGui:SetCore("ChatMakeSystemMessage", { Text = text }) --! old-chat-call: fine | the new chat was asked first
	end)
end
local function tell(text)
	StarterGui:SetCore("ChatMakeSystemMessage", { Text = text }) --! old-chat-call: confirmed | nothing here asks the new one
end
show("Hi")
tell("Hi")
