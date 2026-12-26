-- Runs the look test for the real Studio (studio-look.luau) in the stand-in. `PLACE` is the look place's file.
-- It proves that every state is reached. Only Studio shows what they look like.
local studio = newStudio({ name = "LookGame", legacyChat = true })
for name, source in string.gmatch(PLACE, '<string name="Name">([^<]*)</string><ProtectedString name="Source"><!%[CDATA%[(.-)%]%]>') do
	studio.new(if string.find(source, "\nreturn %w+$") then "ModuleScript" else "Script", name, studio.services.ServerScriptService, { Source = source })
end
studio.new("Folder", "ChatRuleCheckerLookPlace", studio.services.ServerStorage)
local original = studio.globals.settings
function studio.globals.settings()
	local themes = {}
	for index, name in { "Dark", "Light" } do
		themes[index] = { Name = name, GetColor = function(_, color)
			studio.theme = name
			return original().Studio.Theme:GetColor(color)
		end }
	end
	return { Studio = { Theme = themes[1], ThemeChanged = studio.themeChanged, GetAvailableThemes = function() return themes end } }
end
local makeInstance = studio.globals.Instance.new
studio.globals.Instance = { new = function(class: string): any
	return if class == "BindableEvent" then { Event = studio.themeChanged, Fire = function() studio.themeChanged.fire() end } else makeInstance(class)
end }
-- The test tells how long the list is.
local fromOffset = studio.globals.UDim2.fromOffset
function studio.globals.UDim2.fromOffset(x: number, y: number): any
	local made = fromOffset(x, y)
	made.Y = { Offset = y }
	return made
end
local done, failed = false, false
function studio.print(...)
	local line = tostring((...))
	print(line)
	if string.find(line, "^CRC DONE") then done, failed = true, not string.find(line, " 0 failed", 1, true) end
end
startPlugin(studio)
for _ = 1, 3000 do
	studio.wait(0.2)
	if done then break end
end
for _, problem in studio.errors do print("ERROR " .. problem) end
assert(done, "the look test didn't end")
assert(not failed and #studio.errors == 0, "the look test failed")
