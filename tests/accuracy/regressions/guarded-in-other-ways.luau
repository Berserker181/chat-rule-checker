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
--@@ ReplicatedStorage.Tools (ModuleScript)
return {
	Retry = require(script:WaitForChild("Retry")),
	Always = require(script:WaitForChild("Always")),
}
--@@ ReplicatedStorage.Tools.Retry (ModuleScript)
local function Retry(callback, attempts, ...)
	for attempt = 1, attempts or 3 do
		local results = table.pack(pcall(callback, ...))
		if results[1] or attempt == attempts then
			return table.unpack(results, 1, results.n)
		end
		task.wait(attempt)
	end
	return false
end
return Retry
--@@ ReplicatedStorage.Tools.Always (ModuleScript)
return function(callback)
	return callback()
end
--@@ ServerScriptService.Migration (Script)
local Tools = require(game:GetService("ReplicatedStorage"):WaitForChild("Tools"))
local store = game:GetService("DataStoreService"):GetDataStore("Old")
local function attempt(run, ...)
	local worked, result = coroutine.resume(coroutine.create(run), ...)
	if not worked then
		warn("It didn't work: " .. tostring(result))
	end
	return worked, result
end
local found, data = Tools.Retry(function()
	return store:GetAsync("Save") --! unprotected-save: fine | Retry is the function that the module gives, and it uses pcall
end)
local again = Tools.Always(function()
	return store:GetAsync("Again") --! unprotected-save: confirmed | this one only calls the function
end)
attempt(function()
	store:SetAsync("New", data) --! unprotected-save: fine | coroutine.resume tells if it worked
end)
coroutine.resume(coroutine.create(function()
	store:SetAsync("Seen", found and again) --! unprotected-save: confirmed | nobody hears about the error
end))
