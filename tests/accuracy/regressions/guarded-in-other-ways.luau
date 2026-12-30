--@ family: data persistence
--@ about: pcall that another function calls, and functions called "try" of libraries that aren't in the game.
--@@ ServerScriptService.Handed (Script)
local store = game:GetService("DataStoreService"):GetDataStore("Coins")
local function save()
	store:SetAsync("named", 1) --! unprotected-save: fine | spawn gives it to pcall
end
task.spawn(pcall, save)
task.spawn(pcall, function()
	store:SetAsync("spawn", 1) --! unprotected-save: fine | the same with a function that has no name
end)
task.defer(xpcall, function()
	store:SetAsync("defer", 1) --! unprotected-save: fine | the same with xpcall
end, warn)
task.delay(5, pcall, function()
	store:SetAsync("delay", 1) --! unprotected-save: fine | the time comes first
end)
coroutine.wrap(pcall)(function()
	store:SetAsync("wrap", 1) --! unprotected-save: fine | what wrap makes is pcall
end)
coroutine.resume(coroutine.create(pcall), function()
	store:SetAsync("create", 1) --! unprotected-save: fine | the same with resume
end)
task.spawn(print, function()
	store:SetAsync("print", 1) --! unprotected-save: confirmed | nothing with pcall
end)
task.spawn(function()
	store:SetAsync("alone", 1) --! unprotected-save: confirmed | the error stops this function
end, pcall)
--@@ ServerScriptService.Library (Script)
local Future = require(game.ReplicatedStorage.Packages.Future)
local store = game:GetService("DataStoreService"):GetDataStore("Coins")
Future.Try(function()
	return store:SetAsync("try", 1) --! unprotected-save: fine | to try something is to catch what goes wrong
end):After(print)
Future.new(function()
	return store:SetAsync("new", 1) --! unprotected-save: confirmed | nobody knows what this one does with errors
end)
--@@ ServerScriptService.OwnTry (Script)
local Tools = {}
function Tools.try(work)
	return work()
end
local store = game:GetService("DataStoreService"):GetDataStore("Coins")
Tools.try(function()
	return store:SetAsync("try", 1) --! unprotected-save: confirmed | this one catches nothing
end)
--@@ ServerScriptService.OwnThread (Script)
local store = game:GetService("DataStoreService"):GetDataStore("Coins")
local function saveAtOnce()
	store:SetAsync("once", 1) --! unprotected-save: fine | pcall runs this function
end
local function saveLoop()
	task.spawn(function()
		while task.wait(60) do
			store:SetAsync("loop", 1) --! unprotected-save: confirmed | it runs in a thread of its own, where nobody waits for it
		end
	end)
	game.Players.PlayerRemoving:Connect(function(player)
		store:SetAsync("leaves", 1) --! unprotected-save: confirmed; no-shutdown-save: confirmed | it runs much later, when nobody waits for it
	end)
	task.delay(5, function()
		pcall(function()
			store:SetAsync("inner", 1) --! unprotected-save: fine | with a pcall of its own
		end)
	end)
end
local isDone, problem = pcall(function()
	saveAtOnce()
	saveLoop()
end)
if not isDone then
	warn(problem)
end
