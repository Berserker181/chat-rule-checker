--@ family: shared module library
--@ about: The fourth measurement. getfenv and setfenv by themselves hide nothing. Taking out a function that loads code, or calling one whose name is worked out, does.
--@@ ReplicatedStorage.Interface.Dialogue (ModuleScript)
local engineTask = (getfenv() :: any).task --! hidden-code: fine; unclear-names: fine | a written type changes nothing
local Content = (getfenv(1) :: any).Content --! hidden-code: fine; unclear-names: fine
local function later(callback)
	engineTask.defer(callback, Content)
end
return later
--@@ ReplicatedStorage.Interface.Runner (ModuleScript)
return function(factory, names)
	if setfenv ~= nil then
		(setfenv :: any)(factory, names) --! hidden-code: fine; unclear-names: fine | gives another function its names
	end
	return factory()
end
--@@ ReplicatedStorage.Interface.Terminal (ModuleScript)
return function(data, env)
	setfenv(1, env) --! hidden-code: fine; unclear-names: confirmed | the names come from another script
	return data
end
--@@ ServerScriptService.HandsOn (Script)
local Sandbox = require(game:GetService("ReplicatedStorage").Interface.Runner)
Sandbox(print, getfenv()) --! hidden-code: fine; unclear-names: confirmed
--@@ ServerScriptService.Reads (Script)
local function find(name)
	return getfenv(0)[name] --! hidden-code: fine; unclear-names: confirmed | nobody can see here which one
end
print(find("print"))
--@@ ServerScriptService.Sets (Script)
getfenv(1).x = 1 --! hidden-code: fine; unclear-names: confirmed
--@@ ServerScriptService.Asks (Script)
local ok, names = pcall(getfenv, 0) --! hidden-code: fine; unclear-names: confirmed
print(ok, names)
--@@ ServerScriptService.TypedCall (Script)
(getfenv() :: any)[script.Name](1234567) --! hidden-code: confirmed; unclear-names: fine | the type doesn't hide the call
--@@ ServerScriptService.TypedPower (Script)
local run = (getfenv(0) :: any).loadstring --! hidden-code: confirmed; unclear-names: fine
run("print(1)")()
--@@ ServerScriptService.Pieces (Script)
local get = getfenv()["req" .. "uire"] --! hidden-code: confirmed; unclear-names: fine | a name in pieces
get(1234567)
--@@ ServerScriptService.OtherName (Script)
local look = getfenv --! hidden-code: confirmed; unclear-names: fine
look()[script.Name](55)
--@@ ServerScriptService.InTwoSteps (Script)
local names = getfenv() --! hidden-code: confirmed; unclear-names: fine
local word = script.Name
names[word](1234567)
--@@ ServerScriptService.GivesPower (Script)
setfenv(1, { a = require, b = 99118822 }) --! hidden-code #own: confirmed
a(b) --! hidden-code #own: confirmed
--@@ ServerScriptService.OnlyGivesTo (Script)
getfenv().load = loadstring --! hidden-code: confirmed
load("print(1)")()
--@@ ServerScriptService.OneLine (Script)
local a, b = {}, {} a[1] = function(c) return c end; a[2] = function(c) return c end; a[3] = function(c) return c end; a[4] = function(c) return c end; a[5] = function(c) return c end; a[6] = function(c) return c end; a[7] = function(c) return c end; a[8] = function(c) return c end; a[9] = function(c) return c end; a[10] = function(c) return c end; a[11] = function(c) return c end; a[12] = function(c) return c end; a[13] = function(c) return c end; a[14] = function(c) return c end; a[15] = function(c) return c end; a[16] = function(c) return c end; a[17] = function(c) return c end; a[18] = function(c) return c end; a[19] = function(c) return c end; a[20] = function(c) return c end; a[21] = function(c) return c end; a[22] = function(c) return c end; a[23] = function(c) return c end; a[24] = function(c) return c end; a[25] = function(c) return c end; a[26] = function(c) return c end; a[27] = function(c) return c end; a[28] = function(c) return c end; a[29] = function(c) return c end; a[30] = function(c) return c end; a[31] = function(c) return c end; a[32] = function(c) return c end; a[33] = function(c) return c end; a[34] = function(c) return c end; a[35] = function(c) return c end; a[36] = function(c) return c end; a[37] = function(c) return c end; a[38] = function(c) return c end; a[39] = function(c) return c end; a[40] = function(c) return c end; a[41] = function(c) return c end; a[42] = function(c) return c end; a[43] = function(c) return c end; a[44] = function(c) return c end; a[45] = function(c) return c end; a[46] = function(c) return c end; a[47] = function(c) return c end; a[48] = function(c) return c end; a[49] = function(c) return c end; a[50] = function(c) return c end; a[51] = function(c) return c end; a[52] = function(c) return c end; a[53] = function(c) return c end; a[54] = function(c) return c end; a[55] = function(c) return c end; a[56] = function(c) return c end; a[57] = function(c) return c end; a[58] = function(c) return c end; a[59] = function(c) return c end a[1](getfenv()) --! hidden-code: confirmed; unclear-names: fine | nobody can read a line this long
--@@ ServerScriptService.OneLineToo (Script)
local a, b = {}, {} a[1] = function(c) return c end; a[2] = function(c) return c end; a[3] = function(c) return c end; a[4] = function(c) return c end; a[5] = function(c) return c end; a[6] = function(c) return c end; a[7] = function(c) return c end; a[8] = function(c) return c end; a[9] = function(c) return c end; a[10] = function(c) return c end; a[11] = function(c) return c end; a[12] = function(c) return c end; a[13] = function(c) return c end; a[14] = function(c) return c end; a[15] = function(c) return c end; a[16] = function(c) return c end; a[17] = function(c) return c end; a[18] = function(c) return c end; a[19] = function(c) return c end; a[20] = function(c) return c end; a[21] = function(c) return c end; a[22] = function(c) return c end; a[23] = function(c) return c end; a[24] = function(c) return c end; a[25] = function(c) return c end; a[26] = function(c) return c end; a[27] = function(c) return c end; a[28] = function(c) return c end; a[29] = function(c) return c end; a[30] = function(c) return c end; a[31] = function(c) return c end; a[32] = function(c) return c end; a[33] = function(c) return c end; a[34] = function(c) return c end; a[35] = function(c) return c end; a[36] = function(c) return c end; a[37] = function(c) return c end; a[38] = function(c) return c end; a[39] = function(c) return c end; a[40] = function(c) return c end; a[41] = function(c) return c end; a[42] = function(c) return c end; a[43] = function(c) return c end; a[44] = function(c) return c end; a[45] = function(c) return c end; a[46] = function(c) return c end; a[47] = function(c) return c end; a[48] = function(c) return c end; a[49] = function(c) return c end; a[50] = function(c) return c end; a[51] = function(c) return c end; a[52] = function(c) return c end; a[53] = function(c) return c end; a[54] = function(c) return c end; a[55] = function(c) return c end; a[56] = function(c) return c end; a[57] = function(c) return c end; a[58] = function(c) return c end; a[59] = function(c) return c end local n, e = 0, (getfenv()); a[1](e) --! hidden-code: confirmed; unclear-names: fine
--@@ ServerScriptService.OneLinePlain (Script)
local a, b = {}, {} a[1] = function(c) return c end; a[2] = function(c) return c end; a[3] = function(c) return c end; a[4] = function(c) return c end; a[5] = function(c) return c end; a[6] = function(c) return c end; a[7] = function(c) return c end; a[8] = function(c) return c end; a[9] = function(c) return c end; a[10] = function(c) return c end; a[11] = function(c) return c end; a[12] = function(c) return c end; a[13] = function(c) return c end; a[14] = function(c) return c end; a[15] = function(c) return c end; a[16] = function(c) return c end; a[17] = function(c) return c end; a[18] = function(c) return c end; a[19] = function(c) return c end; a[20] = function(c) return c end; a[21] = function(c) return c end; a[22] = function(c) return c end; a[23] = function(c) return c end; a[24] = function(c) return c end; a[25] = function(c) return c end; a[26] = function(c) return c end; a[27] = function(c) return c end; a[28] = function(c) return c end; a[29] = function(c) return c end; a[30] = function(c) return c end; a[31] = function(c) return c end; a[32] = function(c) return c end; a[33] = function(c) return c end; a[34] = function(c) return c end; a[35] = function(c) return c end; a[36] = function(c) return c end; a[37] = function(c) return c end; a[38] = function(c) return c end; a[39] = function(c) return c end; a[40] = function(c) return c end; a[41] = function(c) return c end; a[42] = function(c) return c end; a[43] = function(c) return c end; a[44] = function(c) return c end; a[45] = function(c) return c end; a[46] = function(c) return c end; a[47] = function(c) return c end; a[48] = function(c) return c end; a[49] = function(c) return c end; a[50] = function(c) return c end; a[51] = function(c) return c end; a[52] = function(c) return c end; a[53] = function(c) return c end; a[54] = function(c) return c end; a[55] = function(c) return c end; a[56] = function(c) return c end; a[57] = function(c) return c end; a[58] = function(c) return c end; a[59] = function(c) return c end local expect = getfenv().expect a[1](expect) --! hidden-code: fine; unclear-names: fine
--@@ ServerScriptService.Vaccine.spec (Script)
script.Parent.Helper:Fire(getfenv()) --! unclear-names: confirmed | a harmful script can have the name of a test
local word = ("eriuqer"):reverse() --! scrambled-code: confirmed
print(word)
--@@ ServerScriptService.OwnActions (ModuleScript)
local Actions = {}
function Actions.loadstring(player, source) --! hidden-code: fine | an own function with this name
	return Actions.run(player, source)
end
function Actions:getfenv() --! hidden-code: fine; unclear-names: fine
	return self.names
end
function Actions.run(player, source)
	return loadstring(source)() --! hidden-code: confirmed
end
return Actions
--@@ StarterPlayer.StarterCharacterScripts.HitEffects (LocalScript)
local hits = script.Parent:WaitForChild("HitCount")
hits.Changed:Connect(function(value)
	if value >= 3 then --! failing-line: fine | a NumberValue gives its new value, not the name of a property
		print("hurt")
	end
end)
Instance.new("Part").Changed:Connect(function(name)
	if name >= 3 then --! failing-line: confirmed
		print("never")
	end
end)
