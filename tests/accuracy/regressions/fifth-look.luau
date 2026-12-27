--@ family: others
--@ about: Warnings that were wrong in 177 public projects that nobody had looked at: several names set in one line, an environment that is only read by name, a chain of calls, threads of their own, events that are named by a text.
--@@ ReplicatedStorage.Kit (ModuleScript)
local Kit = {}
Kit.Parts = require(script.Parent.Parts)
Kit.Windows = require(script.Parent.Windows)
return Kit
--@@ ReplicatedStorage.Parts (ModuleScript)
local Parts = {}
function Parts.frame(size)
	return size
end
return Parts
--@@ ReplicatedStorage.Windows (ModuleScript)
local Windows = {}
function Windows.register(window)
	return window
end
return Windows
--@@ ReplicatedStorage.Codec (ModuleScript)
local function pack(value)
	return tostring(value)
end
return { ["pack"] = pack, ["size"] = 5 }
--@@ ReplicatedStorage.Uses (ModuleScript)
local Kit = require(script.Parent.Kit)
local Codec = require(script.Parent.Codec)
local Plain = require(script.Parent.Parts)
local Parts, Windows = Kit.Parts, Kit.Windows
Windows.register({ id = "Shop" }) --! missing-function: fine | the second name gets the second value
Codec.pack(5) --! missing-function: fine | its name stands in brackets
Codec.unpack("5") --! missing-function: confirmed
Plain.round(5) --! missing-function: confirmed
if type(Kit.start) == "function" then
	Kit.start() --! missing-function: fine | asked in the line before
end
return Parts
--@@ ReplicatedStorage.Builder (ModuleScript)
local Builder = {}
Builder.__index = Builder
function Builder.new()
	return setmetatable({ title = "" }, Builder)
end
function Builder:withTitle(title)
	self.title = title
	return self
end
function Builder:create(part)
	local prompt = Instance.new("ProximityPrompt")
	prompt.Parent = part
	return prompt
end
return Builder
--@@ ServerScriptService.Prompts (Script)
local Builder = require(game:GetService("ReplicatedStorage").Builder)
local prompt = Builder.new():withTitle("Open"):create(workspace.Door)
prompt:InputHoldBegin() --! missing-function: fine | "create" gives something else
local builder = Builder.new()
builder:withName("Door") --! missing-function: confirmed
--@@ ServerScriptService.Names (Script)
local Globals = getfenv(1) --! hidden-code: fine | it only asks which names there are
local function isGlobal(value)
	for name, other in Globals do
		if other == value then
			return name
		end
	end
	return nil
end
print(isGlobal(print))
for _, module in pairs(getfenv()) do --! hidden-code: fine
	if type(module) == "table" and type(module.Init) == "function" then
		module.Init()
	end
end
--@@ ServerScriptService.Quiet (Script)
getfenv().warn = function() end --! hidden-code: fine | everybody can read which name it changes
getfenv()[script.Word.Value](99118822) --! hidden-code: confirmed
--@@ ServerScriptService.Compiles (Script)
for _, item in script.Parent:GetChildren() do
	local compiled, problem = loadstring(item.Source) --! hidden-code: fine | it only looks whether the text is a program
	if not compiled then
		warn(problem)
	end
end
local run, problem = loadstring(script.Code.Value) --! hidden-code: confirmed
if run then
	run()
end
print(problem)
--@@ ServerScriptService.NoNumber (Script)
local found = game:GetService("ReplicatedStorage"):FindFirstChild("Packages")
local Package = require(found:FindFirstChild("Shop") or 0000000000) --! hidden-code: fine | no model has the number 0
local Other = require(found:FindFirstChild("Shop") or 99118822) --! hidden-code: confirmed
print(Package, Other)
--@@ ServerScriptService.OwnChat (Script)
local commands = {}
function commands.Chatted(player, text)
	print(player, text)
end
_G.OnChatted = commands.Chatted --! may-2027: fine | a function of this script
game:GetService("Players").PlayerAdded:Connect(function(player)
	player.Chatted:Connect(print) --! may-2027: confirmed
end)
--@@ StarterPlayer.StarterPlayerScripts.Says (LocalScript)
local StarterGui = game:GetService("StarterGui")
if game:GetService("TextChatService").ChatVersion == Enum.ChatVersion.LegacyChatService then
	StarterGui:SetCore("ChatMakeSystemMessage", { Text = "Hello" }) --! old-chat-call: fine | only in games with the old chat
end
StarterGui:SetCore("ChatMakeSystemMessage", { Text = "Hello" }) --! old-chat-call: confirmed
--@@ ServerScriptService.Asks (Script)
local ask = game:GetService("ReplicatedStorage").Ask
local function withLimit(player, seconds)
	local answer
	local thread = coroutine.create(function()
		answer = ask:InvokeClient(player) --! invoke-client: fine | the loop below ends without an answer
	end)
	coroutine.resume(thread)
	local start = os.clock()
	repeat
		task.wait()
	until answer or os.clock() - start > seconds
	return answer
end
return withLimit
--@@ ServerScriptService.Creeper (Script)
local function creep(character)
	character:FindFirstChildOfClass("Humanoid").HipHeight = 0
	local torso = character:FindFirstChild("Torso")
	local neck, shoulder = torso:FindFirstChild("Neck"), torso:FindFirstChild("Right Shoulder")
	neck.C0 = CFrame.new(0, 1, 0) --! feb-2027: fine | only R6 avatars have a joint called "Right Shoulder"
	shoulder.C0 = CFrame.new(0, -1, 0)
end
local function look(character)
	character.Head.Neck.C0 = CFrame.new(0, 1, 0) --! feb-2027: confirmed
	return character.UpperTorso
end
return { creep, look }
--@@ ServerScriptService.Repeats (Script)
local store = game:GetService("DataStoreService"):GetDataStore("Visits")
local function repeatPcall(times, run, ...)
	for _ = 1, times do
		local ok, result = pcall(run, ...)
		if ok then
			return result
		end
		task.wait(1)
	end
	return nil
end
task.spawn(repeatPcall, 5, function()
	store:UpdateAsync("all", function(old) --! unprotected-save: fine | the function that runs it uses pcall
		return (old or 0) + 1
	end)
end)
task.spawn(function()
	store:UpdateAsync("all", function(old) --! unprotected-save: confirmed
		return (old or 0) + 1
	end)
end)
--@@ ServerScriptService.OldTypes (Script)
local function tree(...: number)
	return { ... }
end
local function query(found: typeof(tree(...)), name: string): typeof(tree(...)) --! broken-script: fine | "..." may stand in a type
	print(name)
	return found
end
query(tree(1), "x")
--@@ ServerScriptService.Shown (Script)
local parent = pcall(gethui) and gethui() or workspace --! failing-line: fine | only called if it is there
print(parent)
print(getui()) --! failing-line: confirmed
