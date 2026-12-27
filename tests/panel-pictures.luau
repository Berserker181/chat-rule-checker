-- Opens the plugin in the stand-in for Studio, brings it into a few states, and prints each one as a tree of
-- everything on screen. tests/panel-pictures.mjs draws them.
do
	local function value(it: any): any
		if type(it) ~= "table" then return it end
		-- Enums in the stand-in make up any member that is asked for.
		local kind = rawget(it, "kind")
		if kind == "Color3" then return { it.R, it.G, it.B } end
		if kind == "Vector2" then return { math.min(it.X, 1e6), math.min(it.Y, 1e6) } end
		if kind then
			local list = {}
			for index, part in ipairs(it) do list[index] = part end
			return list
		end
		return rawget(it, "Name")
	end
	local NAMES = { "Size", "Position", "AnchorPoint", "AutomaticSize", "BackgroundColor3", "BackgroundTransparency", "Visible", "ZIndex", "LayoutOrder", "Text", "Font", "TextSize", "TextWrapped",
		"TextXAlignment", "TextYAlignment", "TextColor3", "PlaceholderText", "PlaceholderColor3", "Padding", "FillDirection", "Wraps", "PaddingTop", "PaddingBottom", "PaddingLeft", "PaddingRight",
		"CornerRadius", "Color", "MaxSize", "FlexMode", "VerticalAlignment", "ScrollBarImageColor3" }
	local function dump(object: any): any
		local made: any = { class = object.ClassName, name = object.Name, children = {} }
		for _, name in NAMES do
			local ok, found = pcall(function() return object[name] end)
			if ok and found ~= "" then made[name] = value(found) end
		end
		for index, child in object:GetChildren() do made.children[index] = dump(child) end
		return made
	end
	local function picture(name: string, studio: any, width: number, height: number)
		print("PICTURE " .. Json.encode({ name = name, width = width, height = height, tree = dump(studio.widget) }))
	end
	local function open(theme: string, width: number, height: number): any
		local studio = newStudio({ theme = theme })
		local s, new = studio.services, studio.new
		new("SpawnLocation", "Spawn", s.Workspace, { Anchored = true })
		new("Script", "PetNames", s.ServerScriptService, { Source = "local remote, pet = script.Rename, workspace.Pet\nremote.OnServerEvent:Connect(function(player, petName)\n\tpet.Label.Text = petName\nend)" })
		new("Script", "ShopRemote", s.ServerScriptService, { Source = "local r, Wallet = script.Buy, require(script.Wallet)\nr.OnServerEvent:Connect(function(player, amount)\n\tWallet.add(player, amount)\nend)" })
		new("ModuleScript", "Wallet", s.ServerScriptService, { Source = "local Wallet = {}\nfunction Wallet.add(player, amount)\n\tplayer.leaderstats.Coins.Value += amount\nend\nreturn Wallet" })
		new("Script", "Setup", new("Model", "Sword", s.Workspace), { Source = "require(1234567890)" })
		new("Script", "Lock", new("Model", "Door", s.Workspace), { Source = "if script.Parent.Locked.Value then\n\tprint('locked')" })
		new("Script", "Spin", new("Model", "Fan", s.Workspace), { Source = "while true do\n\tscript.Parent.Blade.CFrame *= turn\nend" })
		new("TextBox", "Search", new("ScreenGui", "Shop", s.StarterGui))
		startPlugin(studio)
		studio.button.Click.fire()
		studio.resize(width, height)
		studio.wait(2)
		return studio
	end
	for _, theme in { "Dark", "Light" } do
		local name = string.lower(theme)
		local studio = open(theme, 380, 900)
		picture("1-start-" .. name, studio, 380, 900)
		studio.press("Check my game")
		picture("2-problems-" .. name, studio, 380, 900)
		studio.press("Fix it")
		picture("3-preview-" .. name, studio, 380, 900)
		studio.press("Apply this fix")
		picture("4-fixed-" .. name, studio, 380, 900)
		studio.press("More filters")
		studio.press("Security")
		picture("5-filters-" .. name, studio, 380, 900)
		studio.press("Show everything")
		studio.press("Settings")
		picture("6-settings-" .. name, studio, 380, 900)
		studio.press("Help")
		picture("7-help-" .. name, studio, 380, 900)
		studio.press("Problems")
		local model = studio.new("Model", "Free Car")
		studio.new("Script", "Engine", model, { Source = "require(987654321)" })
		model.Parent = studio.services.Workspace
		studio.wait(5)
		picture("8-warning-" .. name, studio, 380, 900)
		studio.press("Remove it")
		picture("9-question-" .. name, studio, 380, 900)
		studio.press("Cancel", "from your game?")
		studio.programRuns = false
		studio.press("Check my game")
		picture("10-error-" .. name, studio, 380, 900)
		studio.programRuns, studio.latency = true, 3
		studio.press("Check my game", nil, 4)
		picture("11-busy-" .. name, studio, 380, 900)
	end
	local narrow = open("Dark", 280, 700)
	narrow.press("Check my game")
	picture("12-narrow-dark", narrow, 280, 700)
	local tiny = open("Dark", 174, 224)
	picture("15-tiny-start-dark", tiny, 174, 224)
	tiny.press("Check my game")
	picture("16-tiny-problems-dark", tiny, 174, 224)
	tiny.programRuns = false
	tiny.press("Check my game")
	picture("17-tiny-error-dark", tiny, 174, 224)
	local wide = open("Light", 760, 700)
	wide.press("Check my game")
	picture("13-wide-light", wide, 760, 700)
	for _, theme in { "Dark", "Light" } do
		local name = string.lower(theme)
		local studio = open(theme, 380, 900)
		local s = studio.services
		for index = 1, 8 do
			studio.new("Script", "Buyer" .. index, s.ServerScriptService, { Source = `local Wallet = require(script.Parent.Wallet)\n{string.rep("print(1)\n", index)}Wallet.ad({index})` })
		end
		studio.new("Script", "Maker", s.ServerScriptService, { Source = "local old = 1\nloadstring(game.Name)()\nwait(1)" })
		studio.press("Settings")
		studio.press("Also show what I could tidy up")
		studio.press("Problems")
		studio.press("Check my game")
		studio.press("What wasn't checked")
		picture("18-not-checked-" .. name, studio, 380, 900)
		studio.press("What wasn't checked")
		studio.press("Bug ")
		picture("19-same-cause-" .. name, studio, 380, 1100)
		studio.press("Technical details")
		studio.press("Bug ")
		studio.press("Tidy up ")
		picture("20-tidy-up-" .. name, studio, 380, 1100)
	end
	-- A measured playtest: ten new characters, and each one leaves a sound behind.
	for _, theme in { "Dark", "Light" } do
		local name = string.lower(theme)
		local studio = open(theme, 380, 900)
		studio.press("Settings")
		studio.press("Measure my playtests (new)")
		picture("21-measure-settings-" .. name, studio, 380, 1750)
		studio.press("Problems")
		studio.press("Check my game")
		studio.setEditMode(false)
		studio.wait(2)
		local playing = newStudio({ theme = theme, running = true, files = studio.files, process = studio.process, startsAt = studio.now() })
		local s, new = playing.services, playing.new
		new("SpawnLocation", "Spawn", s.Workspace, { Anchored = true })
		startPlugin(playing)
		playing.button.Click.fire()
		playing.resize(380, 900)
		local character = new("Model", "Player", s.Workspace)
		new("Part", "HumanoidRootPart", character, { Position = Vector3.new(1, 3, 1) })
		new("Humanoid", "Humanoid", character)
		local player = new("Player", "Player", nil, { Character = character })
		player.Parent = s.Players
		s.Players.PlayerAdded.fire(player)
		for second = 1, 160 do
			if second % 15 == 0 then
				player.CharacterAdded.fire(character)
				new("Sound", "Boom", s.Workspace)
				playing.stats.InstanceCount += 1
			end
			for _ = 1, 4 do
				s.RunService.Heartbeat.fire(0.25)
				playing.wait(0.25)
			end
		end
		picture("22-measuring-" .. name, playing, 380, 500)
		playing.wait(10)
		playing.unloading.fire()
		studio.setEditMode(true)
		studio.wait(10)
		studio.press("Show the numbers")
		picture("23-measured-" .. name, studio, 380, 1500)
	end
	-- What is set for one game.
	for _, theme in { "Dark", "Light" } do
		local name = string.lower(theme)
		local studio = open(theme, 380, 900)
		studio.press("Check my game")
		studio.press("Hide it only here")
		picture("24-hide-here-" .. name, studio, 380, 900)
		studio.press("Settings")
		studio.press("Paste settings")
		studio.focus.Text = '{"chatRuleChecker": 2, "game": {"profile": "beginner", "rules": [{"label": "Hackable", "show": false}, {"rule": "freezing-loop", "in": "ServerScriptService", "order": "first"}], "own": [{"name": "main", "title": "A script has a clear name", "where": {"class": "Script"}, "must": {"style": "PascalCase"}}]}}'
		studio.press("Use these settings")
		picture("25-what-changes-" .. name, studio, 380, 900)
		studio.press("Yes, use them")
		picture("26-rules-for-this-game-" .. name, studio, 380, 2600)
		studio.press("Problems")
		picture("27-with-rules-" .. name, studio, 380, 900)
	end
	-- Looking around the project.
	local function type(studio: any, hint: string, text: string)
		for _, object in studio.widget:GetDescendants() do
			if object.ClassName == "TextBox" and object.PlaceholderText == hint then studio.fill(object, text) end
		end
	end
	for _, look in { { "Dark", 380 }, { "Light", 380 }, { "Dark", 280 }, { "Light", 760 } } :: { { any } } do
		local name, width = `{string.lower(look[1])}{if look[2] == 380 then "" else "-" .. look[2]}`, look[2]
		local studio = open(look[1], width, 900)
		local s = studio.services
		for index = 1, 3 do
			studio.new("Script", "Reward" .. index, s.ServerScriptService, { Source = "local Wallet = require(script.Parent.Wallet)\nlocal function give(player)\n\tWallet.add(player, 10)\nend\ngive(nil)" })
		end
		studio.new("ModuleScript", "OldShop", s.ServerStorage, { Source = "return {}" })
		studio.press("Check my game")
		studio.press("Settings")
		studio.press("Offer to rename things in all scripts")
		studio.press("Keep a short summary of each day")
		studio.press("Problems")
		for day, source in { "print(1)", "while true do\n\tprint(1)\nend", "while true do\n\tprint(1)\nend\nif x == nil then x.y = 1 end" } do
			studio.clockSet = day * 24 * 60 * 60
			studio.type(s.ServerScriptService:FindFirstChild("Reward1"), source)
			studio.press("Check my game")
		end
		studio.type(s.ServerScriptService:FindFirstChild("Reward1"), "local Wallet = require(script.Parent.Wallet)\nWallet.add(nil, 5)")
		studio.wait(5)
		studio.press("Project")
		type(studio, "Shop.buy, for example", "wall")
		studio.press("Look for it")
		studio.press("1 new")
		picture("28-project-" .. name, studio, width, 1500)
		studio.press("Wallet", "Attributes and tags")
		picture("29-script-" .. name, studio, width, 1500)
		studio.press("add(player, amount)")
		studio.press("Take it out")
		picture("30-what-breaks-" .. name, studio, width, 1700)
		studio.press("Another name")
		type(studio, "The new name", "deposit")
		studio.press("See what it does")
		picture("31-new-name-" .. name, studio, width, 1700)
	end
	local large = open("Dark", 380, 900)
	large.press("Settings")
	large.press("Extra large")
	large.press("Check my game")
	picture("14-large-text-dark", large, 380, 900)
end
