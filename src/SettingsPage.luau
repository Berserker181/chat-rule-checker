-- The page with the settings, in groups of things that belong together.

local Look = require("./Look")

local SettingsPage = {}

local WORK = {
	{ name = "watch", text = "Check again by itself when a script changes" },
	{ name = "models", text = "Warn me when a model I add has hidden code" },
	{ name = "playtest", text = "Collect errors and wrong spawns during playtests" },
}
local WINDOW = {
	{ name = "tips", text = "Explain buttons when I point at them" },
	{ name = "motion", text = "Animations" },
}

-- The names are those of sharp-luau/src/playtest/report.rs.
local LIMITS = {
	{ name = "frame", text = "Time per frame in milliseconds (16.7 is 60 frames per second)" },
	{ name = "memory", text = "Memory in MB (with Studio's own)" },
	{ name = "instances", text = "Objects (with Studio's own)" },
	{ name = "draw.calls", text = "Draw calls" },
}
-- The names are those of sharp-luau/src/own/profiles.
local PROFILES = {
	{ name = nil, text = "None", says = "The list as it comes." },
	{ name = "beginner", text = "Beginner", says = "Bugs come first. What only might be a problem comes last, and nothing is said about tidying up." },
	{ name = "team", text = "Team", says = "Also tells about very long and very tangled functions. Tidying up comes last." },
	{ name = "strict", text = "Strict", says = "Hackable and hidden code come first. Also shows what could be tidied up, and has lower limits for functions." },
}
local CHANGES_SHOWN = 12
local DEPTHS = {
	{ name = "Fast", says = "Simple calculations inside one script." },
	{ name = "Balanced", says = "Also small functions, and values that come from your module scripts." },
	{ name = "Deep", says = "The same, but it tries harder and follows more module scripts. Checks can take longer." },
}

-- `actions` is Window.Actions, and `say` shows a message at the top of the window.
function SettingsPage.new(page: any, look: any, controls: any, actions: any, say: (text: string, kind: string?) -> ())
	local self = {}
	local view: any = { off = {}, ignored = 0 }
	local refreshers: { () -> () } = {}

	local function section(name: string, order: number): any
		local card = controls.card(page, order, 6)
		controls.title(name, card, 1)
		return card
	end
	local function addSwitches(list: { { name: string, text: string } }, card: any)
		for index, option in list do
			table.insert(refreshers, controls.switch(option.text, card, 10 + index, function()
				return actions.getSetting(option.name)
			end, function(on)
				actions.setSetting(option.name, on)
			end))
		end
	end

	addSwitches(WORK, section("While you work", 1))

	local measuring = section("Measure playtests (experimental)", 2)
	controls.text("Looks once per second at memory, objects and speed while you playtest, and says what keeps growing, what is left behind and when it was slow. It never changes your game. Everything stays on this computer.", measuring, 2)
	addSwitches({ { name = "measure", text = "Measure my playtests (new)" } }, measuring)
	controls.text("Tell me when one of these is passed. Leave empty what you don't mind.", measuring, 20)
	local limitBoxes: { [string]: any } = {}
	local function savePlan()
		local plan = { limits = {}, markOn = (string.gsub(limitBoxes.markOn.Text, "^%s*(.-)%s*$", "%1")) }
		for _, limit in LIMITS do
			local text = string.gsub(limitBoxes[limit.name].Text, ",", ".")
			plan.limits[limit.name] = tonumber(text)
		end
		actions.setPlan(plan)
	end
	for index, limit in LIMITS do
		controls.small(limit.text, measuring, 20 + index * 2)
		limitBoxes[limit.name] = controls.input(measuring, 21 + index * 2, "No limit")
	end
	controls.small("If your game has rounds: an attribute of Workspace that changes with each round. What is left after each one is then compared.", measuring, 40)
	limitBoxes.markOn = controls.input(measuring, 41, "No attribute")
	local function showPlan()
		local plan = actions.getPlan()
		for name, box in limitBoxes do
			box.Text = if name == "markOn" then plan.markOn elseif plan.limits[name] then tostring(plan.limits[name]) else ""
		end
	end
	for _, box in limitBoxes do
		box.FocusLost:Connect(function()
			savePlan()
			showPlan()
		end)
	end
	table.insert(refreshers, showPlan)
	controls.quiet("Forget my earlier playtests", measuring, 42, function()
		actions.forgetPlaytests()
		say("Forgotten. The next playtest starts a new comparison.", "success")
	end, "The numbers of your last playtests, which new ones are compared with")

	local work = section("Find more mistakes (experimental)", 3)
	controls.text("The checker program can work out safe calculations in your scripts, like 16 * 2, and use the results to find mistakes before you press Play. Your scripts never run for this.", work, 2)
	table.insert(refreshers, controls.switch("Work out safe calculations", work, 3, function()
		return actions.getSetting("evaluate")
	end, function(on)
		actions.setSetting("evaluate", on)
	end))
	local depths = controls.area(work, 4, 6, true)
	local depthSays = controls.small("", work, 5)
	local function showDepths()
		look.clear(depths)
		for index, depth in DEPTHS do
			local isChosen = actions.getSetting("depth") == depth.name
			controls.chip(depth.name, depths, index, isChosen, nil, function()
				actions.setSetting("depth", depth.name)
				showDepths()
			end)
			if isChosen then
				depthSays.Text = depth.says
			end
		end
	end
	showDepths()
	table.insert(refreshers, showDepths)
	controls.text("Scripts go to things by their names, like workspace.Door.Handle. This looks whether something with that name is there right now.", work, 6)
	addSwitches({ { name = "names", text = "Look for names that aren't in the game (new)" } }, work)

	local tidy = section("Tidy up", 4)
	controls.text("Code that nothing uses or reaches, old functions, lines that look like a small mistake, and code that can be written in a simpler way. They come last on the list, and don't count as problems.", tidy, 2)
	addSwitches({ { name = "hints", text = "Also show what I could tidy up" } }, tidy)

	local project = section("Project", 5)
	controls.text("For the page Project, where you see what is used where.", project, 2)
	addSwitches({
		{ name = "rename", text = "Offer to rename things in all scripts (new)" },
		{ name = "history", text = "Keep a short summary of each day (new)" },
	}, project)

	local own = section("Rules for this game", 6)
	controls.text("What you set here counts only in this game, and comes after everything else. A problem always keeps its own label.", own, 2)
	local profiles = controls.area(own, 3, 6, true)
	local profileSays = controls.small("", own, 4)
	local ownList = controls.area(own, 5, 6)
	local ownRow = controls.area(own, 6, 8, true)
	controls.button("Describe a library", "button", ownRow, 1, actions.describeLibrary, "Select a ModuleScript in the Explorer first. Then the checker knows what it gives and takes, and tells you where a script uses it in another way.")
	local clearButton = controls.button("Back to the start", "button", ownRow, 2, actions.clearGame, "Takes away all that is set for this game. You can undo it.")
	controls.small('You can also write rules of your own, such as "every module in this folder has a function Start". Copy your settings as text below, write the rules under "game", and paste the text again. The guide has examples.', own, 7)
	local function showProfiles()
		look.clear(profiles)
		for index, profile in PROFILES do
			local isChosen = actions.getProfile() == profile.name
			controls.chip(profile.text, profiles, index, isChosen, nil, function()
				if not isChosen then
					actions.setProfile(profile.name)
				end
			end)
			if isChosen then
				profileSays.Text = profile.says
			end
		end
	end
	local lastLook = 0
	local function showOwn()
		showProfiles()
		lastLook += 1
		local this = lastLook
		-- The words come from the checker program, and that takes a moment.
		task.spawn(function()
			local opinion = actions.gameSettings()
			if this ~= lastLook then
				return
			end
			look.clear(ownList)
			clearButton.Visible = opinion ~= nil
			if not opinion then
				controls.text("Nothing is set for this game.", ownList, 1, "dim")
				return
			end
			for index, problem in opinion.problems do
				controls.text(problem, ownList, index)
			end
			for index, word in opinion.words or {} do
				local area = controls.area(ownList, 100 + index, 0)
				controls.text(word.says, area, 1)
				controls.small(if word.from == "profile" then "From the profile" else "Set by you", area, 2)
				local number = word.rule
				if number then
					controls.quiet("Take this away", area, 3, function()
						actions.showHere(number)
					end)
				end
			end
			for index, note in if view.own then view.own.notes else {} do
				controls.text(note, ownList, 100_000 + index, "dim")
			end
			controls.redraw(ownList)
		end)
	end
	table.insert(refreshers, showOwn)

	local window = section("This window", 7)
	controls.text("Text size", window, 2)
	local sizes = controls.area(window, 3, 6, true)
	local function showSizes()
		look.clear(sizes)
		for index, choice in Look.TEXT_SIZES do
			controls.chip(choice, sizes, index, actions.getSetting("textSize") == choice, nil, function()
				actions.setSetting("textSize", choice)
				showSizes()
			end)
		end
	end
	showSizes()
	table.insert(refreshers, showSizes)
	addSwitches(WINDOW, window)
	controls.small("The colours follow the theme that you chose for Studio.", window, 20)

	local hidden = section("Hidden problems", 8)
	local hiddenList = controls.area(hidden, 2, 6)

	local move = section("On another computer", 9)
	controls.text("Settings, the rules for this game, saved searches and what you ignored in it, as text.", move, 2)
	local settingsBox, pasteArea, pasteBox
	local row = controls.area(move, 3, 8, true)
	controls.button("Copy my settings", "button", row, 1, function()
		controls.selectAll(settingsBox, actions.exportSettings())
		say("Press Ctrl+C (Cmd+C on Mac), then paste it on the other computer.")
	end)
	controls.button("Paste settings", "button", row, 2, function()
		pasteArea.Visible = true
		pasteBox:CaptureFocus()
	end)
	settingsBox = controls.box(move, 4)
	pasteArea = controls.area(move, 5, 6)
	pasteArea.Visible = false
	pasteBox = controls.input(pasteArea, 1, "", true)
	pasteBox.MultiLine = true
	controls.small("You see first what would change. What you ignored and saved here stays.", pasteArea, 2)
	local mistakes
	controls.button("Use these settings", "main", pasteArea, 3, function()
		local text = pasteBox.Text
		look.clear(mistakes)
		local opinion = actions.previewSettings(text)
		if not opinion then
			return
		elseif not opinion.good then
			say("Nothing was changed. The mistakes in this text are listed under it.", "error")
			for index, problem in opinion.problems do
				controls.text(problem, mistakes, index)
			end
		elseif #opinion.changes == 0 then
			say("Nothing in this text is different from what is set here.")
		else
			local lines = table.move(opinion.changes, 1, CHANGES_SHOWN, 1, {})
			if #opinion.changes > CHANGES_SHOWN then
				table.insert(lines, `And {#opinion.changes - CHANGES_SHOWN} more.`)
			end
			controls.ask("Use these settings?", table.concat(lines, "\n"), "Yes, use them", function()
				actions.importSettings(text)
			end)
		end
	end)
	mistakes = controls.area(pasteArea, 4, 4)

	local function refresh()
		for _, showSetting in refreshers do
			showSetting()
		end
		look.clear(hiddenList)
		if #view.off == 0 and view.ignored == 0 then
			controls.text("Nothing. What you ignore and the checks that you turn off are listed here.", hiddenList, 1, "dim")
		end
		if view.ignored > 0 then
			controls.text(`Ignored in this game: {view.ignored}`, hiddenList, 1)
			controls.button("Show ignored problems", "button", hiddenList, 2, actions.showIgnored)
		end
		for index, check in view.off do
			controls.text(`Turned off: {check.title}`, hiddenList, index * 2 + 1)
			controls.button("Turn on again", "button", hiddenList, index * 2 + 2, function()
				actions.turnOff(check.rule, check.title, false)
			end)
		end
	end
	function self.show(new: any)
		view = new
		refresh()
	end
	refresh()

	return self
end

return SettingsPage
