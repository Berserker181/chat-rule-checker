-- Starts everything, and connects the window with the checked game.

local ChangeHistoryService = game:GetService("ChangeHistoryService")
local HttpService = game:GetService("HttpService")
local RunService = game:GetService("RunService")
local ScriptEditorService = game:GetService("ScriptEditorService")
local Selection = game:GetService("Selection")

local Cleaner = require("./Cleaner")
local History = require("./History")
local Paths = require("./Paths")
local Playtest = require("./Playtest")
local Program = require("./Program")
local Report = require("./Report")
local Scanner = require("./Scanner")
local Session = require("./Session")
local Settings = require("./Settings")
local Watcher = require("./Watcher")
local Window = require("./Window")

-- build.mjs puts the version from sharp-luau/Cargo.toml here.
local VERSION = "unbuilt"
-- How long to work before Studio gets a turn. Less for what happens while the person does something else.
local SECONDS_PER_STEP, SECONDS_PER_QUIET_STEP = 0.03, 0.005
-- How often to look for what Studio doesn't tell, such as a new name. Looking may take a tenth of the time at most.
-- A script that is broken because somebody is in the middle of a line gets this long before the list tells.
local SECONDS_BROKEN = 4
local LOOK_EVERY, LOOK_SHARE = 3, 10
-- What makes a model that was just added worth a warning.
local MODEL_LABELS = { ["Hidden code"] = true, ["Hackable"] = true }
local MOST_MODELS = 5
-- How often the summary of the day is written while the person works. Each check that they ask for writes it too.
local SECONDS_PER_SUMMARY = 300

-- A plugin that isn't from the store can only show pictures that come with Studio.
local ICON = "rbxasset://textures/ui/LegacyRbxGui/popup_greenCheckCircle.png"
local toolbar = plugin:CreateToolbar("Chat Rule Checker")
local openButton = toolbar:CreateButton("ChatRuleCheckerOpen", "Find bugs, hackable code, hidden code and chat rule problems", ICON, "Check game")
openButton.ClickableWhenViewportHidden = true

local widget = plugin:CreateDockWidgetPluginGuiAsync(
	"ChatRuleChecker",
	DockWidgetPluginGuiInfo.new(Enum.InitialDockState.Right, false, false, 380, 560, 280, 240)
)
widget.Title = "Chat Rule Checker"

local cleaner = Cleaner.new()
plugin.Unloading:Connect(function()
	cleaner:clean()
end)

-- Games that were never published all have the number 0, so they are told apart by name.
local settingsStore = Settings.new(plugin, if game.GameId ~= 0 then tostring(game.GameId) else "0_" .. Settings.code(game.Name))
local session = Session.new()
local function applyWishes()
	session:wish({
		interpreter = if settingsStore:get("evaluate") then string.lower(settingsStore:get("depth")) else "off",
		ways = settingsStore:get("names"),
		hints = settingsStore:get("hints"),
		settings = settingsStore:gameText() or "",
	})
end
applyWishes()
local window

-- One thing at a time ----------------------------------------------------------

local busy, isQuiet, isWaiting, cancelled = false, false, false, false
local STOPPED = "Stopped."
local check
local lastProblem = "none" -- For the details that somebody can send when asking for help.

-- Runs something that takes a while. An error ends up on screen. Returns false if something else is running.
-- `quiet` is for work that nobody asked for. What the person clicks waits for it, instead of being ignored.
local function run(work: () -> (), quiet: boolean?): boolean
	if busy and isQuiet and not quiet and not isWaiting then
		isWaiting = true
		while busy do
			task.wait()
		end
		isWaiting = false
	end
	if busy then
		return false
	end
	busy, isQuiet, cancelled = true, quiet == true, false
	local ok, problem = pcall(work)
	busy, isQuiet = false, false
	if not quiet then
		window.setBusy(false)
	end
	if not ok then
		lastProblem = tostring(problem)
		if lastProblem == STOPPED then
			window.say(lastProblem, "info")
		elseif string.find(lastProblem, Program.NOT_RUNNING, 1, true) then
			window.say(lastProblem, "error", { text = "Try again", onClick = check })
		else
			window.say(lastProblem, "error")
		end
	end
	return true
end

local function stopIfCancelled()
	if cancelled then
		error(STOPPED, 0)
	end
end

-- Lets Studio breathe between small pieces of work. Returns whether there was a pause.
local function newBreather(seconds: number): () -> boolean
	local started = os.clock()
	return function()
		if os.clock() - started <= seconds then
			return false
		end
		task.wait()
		started = os.clock()
		return true
	end
end

local function isIgnored(finding: any): boolean
	return settingsStore:isIgnored(Report.exactKey(finding)) or settingsStore:isIgnored(Report.key(finding))
end

-- What the person wants to see, how much is ignored, and how much that matters most is hidden by a setting.
local function visible(): ({ any }, number, { any })
	local shown, ignored = {}, 0
	local hidden = if session.own then table.clone(session.own.hidden) else {}
	local function hide(what: string)
		for index, one in hidden do
			if one.what == what then
				hidden[index] = { what = what, count = one.count + 1 }
				return
			end
		end
		table.insert(hidden, { what = what, count = 1 })
	end
	for _, finding in session.findings do
		if settingsStore:isOff(finding.rule) then
			if finding.rule == "broken-script" then
				hide("Broken scripts")
			elseif MODEL_LABELS[finding.label] then
				hide(finding.label)
			end
			continue
		elseif isIgnored(finding) then
			ignored += 1
		else
			table.insert(shown, finding)
		end
	end
	return Report.holdBack(shown), ignored, hidden
end

-- Since when each broken script is broken. The ones that the list already tells of have 0.
local brokenSince: { [any]: number } = {}

-- How long the list should wait, because a script only just broke.
local function patience(): number
	local since, wait = {}, 0
	for _, finding in session.findings do
		if finding.rule == "broken-script" and finding.target then
			since[finding.target] = brokenSince[finding.target] or os.clock()
			wait = math.max(wait, since[finding.target] + SECONDS_BROKEN - os.clock())
		end
	end
	brokenSince = since
	return wait
end

local nextSummary = 0
-- Writes the summary of today, if the person wants one.
local function summarize()
	if not settingsStore:get("history") or session:isEmpty() or isQuiet and os.clock() < nextSummary then
		return
	end
	nextSummary = os.clock() + SECONDS_PER_SUMMARY
	settingsStore:loadHistory()
	local wishes = session.wishes
	-- The settings of a game can be long, and only have to be told apart.
	local ways = Settings.code(`{VERSION} {wishes.interpreter} {wishes.ways} {wishes.settings}`)
	History.add(settingsStore.history, os.date("%Y-%m-%d") :: string, session.findings, session.scripts, function(finding)
		return settingsStore:isOff(finding.rule) or isIgnored(finding)
	end, ways, Settings.code)
	settingsStore:keepHistory()
end

-- Shows the list as it is now. `text` is the answer to what the person clicked, and `offer` something to do about it.
-- An update that nobody asked for has only a note, so that it doesn't wipe an answer.
local function show(text: string?, kind: string?, offer: any?, note: string?)
	local shown, ignored, hidden = visible()
	local titles, off = {}, {}
	for _, finding in session.findings do
		titles[finding.rule] = finding.title
	end
	for rule in settingsStore.off do
		table.insert(off, { rule = rule, title = titles[rule] or rule })
	end
	table.sort(off, function(one, other)
		return one.rule < other.rule
	end)
	patience()
	for target in brokenSince do
		brokenSince[target] = 0
	end
	local solved = 0
	for _, finding in if session.changes then session.changes.solved else {} do
		solved += if settingsStore:isOff(finding.rule) or isIgnored(finding) then 0 else 1
	end
	summarize()
	window.show({ revision = session.revision, shown = shown, solved = solved, gaps = Report.gaps(session.gaps, session.findings), calls = session.calls, ignored = ignored, undo = #session.done, redo = #session.undone, off = off, views = settingsStore.views, scripts = session.scripts, unread = session.unread, own = session.own, hidden = hidden, note = note, tellsNew = isQuiet })
	if text then
		window.say(text, kind, offer)
	elseif not isQuiet then
		window.hush()
	end
end

-- Checking ---------------------------------------------------------------------

local function scan()
	Window.loadFonts()
	settingsStore:load() -- Another window can have changed them.
	applyWishes()
	window.goToTop()
	window.setBusy(true, nil, "Reading...")
	local breathe = newBreather(SECONDS_PER_STEP)
	local ok, problem = pcall(session.scan, session, function(count)
		if breathe() and not cancelled then
			window.setBusy(true, nil, `Reading... {count} scripts so far`)
		end
		stopIfCancelled()
	end, function(sent, all)
		stopIfCancelled()
		window.setBusy(true, sent / math.max(all, 1), `Checking... {sent} of {all} scripts sent`)
	end)
	if not ok then
		problem = if cancelled then STOPPED else problem -- The program says it in other words.
		error(tostring(problem) .. (if session:isEmpty() then "" else " The results below are from the check before."), 0)
	end
	show()
end

-- In a playtest the scripts are copies, and what is changed in them is gone afterwards.
local function isPlaying(): boolean
	if RunService:IsRunning() then
		window.say("Stop the playtest first, then try again.", "warning")
		return true
	end
	return false
end

function check()
	run(function()
		if not isPlaying() then
			scan()
		end
	end)
end

-- Returns whether it worked.
local function openPlace(place: any): boolean
	local target = place.target
	if not target and place.finding and place.finding.measured then
		window.say("This was measured for the whole game, so there is no single place to open.")
		return false
	end
	if not target or (target ~= workspace and not target.Parent) then
		window.say("That item isn't in the game any more. Check again to refresh the list.", "warning")
		return false
	end
	window.hush()
	if target:IsA("LuaSourceContainer") and place.line then
		local options = { HighlightRange = { Start = { Line = place.line, Character = 1 }, End = { Line = place.line, Character = 1 } } }
		local ok, opened, problem = pcall(function()
			return ScriptEditorService:OpenScriptDocumentAsync(target, options)
		end)
		if not ok or not opened then
			window.say("Studio couldn't open that script: " .. tostring(if ok then problem else opened), "error")
			return false
		end
	else
		Selection:Set({ target })
	end
	return true
end

-- Says how it went to move changes back or forward.
local function tellMoved(back: boolean, moved: number, all: number, problem: any)
	local word = if moved == 0 then nil elseif back then "Undone." else "Done again."
	if moved < all then
		local left = all - moved
		show((if word then word .. " " else "") .. `Couldn't change {left} {if left == 1 then "script" else "scripts"} back: edited after the fix, or locked. Your edits are still there.`, "warning")
	else
		show(if problem then `{word} The list below is older. {problem}` else word, if problem then "warning" else "success")
	end
end

local function move(back: boolean)
	run(function()
		if isPlaying() then
			return
		end
		local moved, all, problem
		if back then
			moved, all, problem = session:undo()
		else
			moved, all, problem = session:redo()
		end
		if all == 0 then
			window.say(if back then "There is no fix to undo." else "There is no fix to do again.")
			return
		end
		tellMoved(back, moved, all, problem)
	end)
end

local function fix(findings: { any })
	run(function()
		if isPlaying() then
			return
		end
		local fixed, problem, reason = session:fix(findings, function(done)
			if #findings > 1 then
				window.setBusy(true, done / #findings, `Fixing... {done} of {#findings}`)
				task.wait()
				stopIfCancelled()
			end
		end)
		if problem then
			lastProblem = tostring(problem)
			show(lastProblem .. (if fixed > 0 then ` {fixed} of {#findings} {if fixed == 1 then "is" else "are"} fixed. You can undo that.` else ""), if lastProblem == STOPPED then "info" else "error")
		elseif fixed == 0 then
			show(`Nothing was changed: {reason or "the script may have changed since the check. Check your game again."}`, "warning")
		else
			local left = if reason then ` At least one was left alone: {reason}` else ""
			local did = if Report.solves(findings[1]) then "Fixed" else "Changed"
			show(if #findings == 1 then `{did}. Playtest it to make sure it works.` else `{did} {fixed} of {#findings}. Playtest your game to make sure it works.{left}`, if reason then "warning" else "success")
		end
	end)
end

-- What somebody who helps needs to know. No code and no names from the game.
local function details(): string
	local answers, problem = pcall(function()
		Program.finish(Program.start())
	end)
	local studio = "unknown"
	pcall(function()
		studio = version()
	end)
	local fixes = 0
	for _, finding in session.findings do
		fixes += if Report.solves(finding) then 1 else 0
	end
	return table.concat({
		`Chat Rule Checker {VERSION}`,
		`Studio {studio}`,
		`Checker program: {if answers then "answers" else "doesn't answer. " .. tostring(problem)}`,
		`Last check: {session.scripts} {if session.scripts == 1 then "script" else "scripts"}, {session.unread} not read, {Report.problems(session.findings)} problems, {fixes} with a fix`,
		`List is up to date: {if session:isBehind() then "no" else "yes"}`,
		`Settings: watch {settingsStore:get("watch")}, models {settingsStore:get("models")}, playtest {settingsStore:get("playtest")}, measure {settingsStore:get("measure")}, calculations {session.wishes.interpreter}, names {session.wishes.ways}, hints {session.wishes.hints}`,
		`Last message: {if string.find(lastProblem, "^The checker program") or lastProblem == STOPPED or lastProblem == "none" then lastProblem else "another error"}`,
	}, "\n")
end

-- Uses other settings right away. `before` is what Settings.keep gave, for whoever changes their mind.
local function useSettings(text: string, before: any)
	window.applySettings()
	applyWishes()
	run(function()
		local ok, problem = true, nil
		if not session:isEmpty() and not RunService:IsRunning() then
			ok, problem = pcall(session.update, session, {})
		end
		show(if ok then text else `{text} The list below is older. {problem}`, if ok then "success" else "warning", if before then { text = "Undo", onClick = function()
			settingsStore:restore(before)
			useSettings("Undone.", nil)
		end } else nil)
	end)
end
local function changeGame(game: any, text: string)
	local before = settingsStore:keep()
	settingsStore:setGame(game)
	useSettings(text, before)
end

local selectionOnly = false
local function applySelection()
	window.setInside(if selectionOnly then Selection:Get() else nil)
end

window = Window.new(widget, cleaner, {
	check = check,
	cancel = function()
		cancelled = true
		window.setBusy(true, nil, "Stopping...")
		session:stop()
	end,
	undo = function()
		move(true)
	end,
	redo = function()
		move(false)
	end,
	open = openPlace,
	-- Brings the list up to date if this problem's script changed since. Returns false if it did that.
	freshen = function(finding): boolean
		local wasCurrent = true
		run(function()
			if not session:isCurrent(finding) and not isPlaying() then
				wasCurrent = false
				session:update({})
				show("This script changed since the check. The list is up to date again.", "info")
			end
		end)
		return wasCurrent
	end,
	fix = fix,
	askAI = function(place)
		local source = Scanner.read(place.target)
		if not source then
			window.say("That script can't be read any more. Check your game again.", "warning")
			return nil
		end
		return Report.askAI(source, place.finding, function(step)
			return Scanner.read(step.target)
		end)
	end,
	ignore = function(findings)
		local keys = {}
		for _, finding in findings do
			table.insert(keys, Report.exactKey(finding))
		end
		settingsStore:ignore(keys)
		show(if #keys == 1 then "Ignored." else `Ignored {#keys} problems.`, "success", { text = "Undo", onClick = function()
			settingsStore:stopIgnoring(keys)
			show()
		end })
	end,
	showIgnored = function()
		settingsStore:showIgnored()
		show()
	end,
	select = function(places)
		local objects = {}
		for _, place in places do
			if place.target and (place.target == workspace or place.target.Parent) then
				table.insert(objects, place.target)
			end
		end
		Selection:Set(objects)
		window.say(`Selected {#objects} in the Explorer.`, "success")
	end,
	turnOff = function(rule, title, off)
		settingsStore:turnOff(rule, off)
		show(if off then `"{title}" is turned off. You can turn it on again in Settings.` else `"{title}" is turned on again.`, "success", if off then { text = "Undo", onClick = function()
			settingsStore:turnOff(rule, false)
			show()
		end } else nil)
	end,
	report = function(findings)
		return Report.toText(findings, session.scripts, session.unread, Report.gaps(session.gaps, session.findings))
	end,
	details = details,
	saveView = function(view)
		settingsStore:saveView(view)
		show("Saved. It is under More filters.", "success")
	end,
	removeView = function(name)
		local removed
		for _, view in settingsStore.views do
			removed = if view.name == name then view else removed
		end
		settingsStore:removeView(name)
		show("Removed the saved search.", "success", if removed then { text = "Undo", onClick = function()
			settingsStore:saveView(removed)
			show()
		end } else nil)
	end,
	exportSettings = function()
		local text = settingsStore:export()
		-- The program can write it in lines, but it is the same without.
		local ok, opinion = pcall(Program.settings, text)
		return if ok and opinion.good then opinion.text else text
	end,
	previewSettings = function(text)
		local opinion = nil
		run(function()
			opinion = Program.settings(text, settingsStore:export())
		end)
		return opinion
	end,
	importSettings = function(text)
		local before = settingsStore:keep()
		if settingsStore:import(text) then
			useSettings("These settings are used now.", before)
		end
	end,
	gameSettings = function()
		local text = settingsStore:gameText()
		if not text then
			return nil
		end
		local ok, opinion = pcall(Program.settings, text)
		return if ok then opinion else { good = false, problems = { tostring(opinion) } }
	end,
	getProfile = function()
		return settingsStore.game.profile
	end,
	setProfile = function(name)
		local game = table.clone(settingsStore.game)
		game.profile = name
		changeGame(game, if name then "This profile is used in this game now. What you set yourself stays." else "No profile is used in this game any more.")
	end,
	hideHere = function(rule, title, place)
		local game, rules = settingsStore:gameWith("rules")
		table.insert(rules, { rule = rule, ["in"] = place, show = false })
		changeGame(game, `"{title}" is hidden in {place or "this game"}.`)
	end,
	showHere = function(number)
		local game, rules = settingsStore:gameWith("rules")
		table.remove(rules, number)
		game.rules = if #rules > 0 then rules else nil
		changeGame(game, "Taken away.")
	end,
	clearGame = function()
		local before = settingsStore:keep()
		settingsStore:setPlan({ limits = {}, markOn = settingsStore.plan.markOn })
		settingsStore:setGame({})
		useSettings("Nothing is set for this game any more.", before)
	end,
	describeLibrary = function()
		local described, name = nil, ""
		run(function()
			local target = Selection:Get()[1]
			if not target or not target:IsA("ModuleScript") then
				window.say("Select a ModuleScript in the Explorer first, and press this again.", "warning")
				return
			end
			if not session:isEmpty() then
				session:update({})
			end
			local text = session:describe(target)
			if not text then
				window.say("Check your game first, and press this again.", "warning")
				return
			end
			described, name = HttpService:JSONDecode(text).game.libraries[1], target.Name
		end)
		if not described then
			return
		end
		local game, libraries = settingsStore:gameWith("libraries")
		for index = #libraries, 1, -1 do
			if libraries[index].module == described.module then
				table.remove(libraries, index)
			end
		end
		table.insert(libraries, described)
		changeGame(game, `"{name}" is described now. Copy my settings has the text, if you want to say more about its types.`)
	end,
	getSetting = function(name)
		return settingsStore:get(name)
	end,
	setSetting = function(name, value)
		settingsStore:set(name, value)
		applyWishes()
	end,
	selectionOnly = function(on)
		selectionOnly = on
		applySelection()
	end,
	getPlan = function()
		return settingsStore.plan
	end,
	setPlan = function(plan)
		settingsStore:setPlan(plan)
	end,
	forgetPlaytests = function()
		settingsStore:forgetPlaytests()
	end,
	ask = function(path, question)
		local answer = nil
		run(function()
			if isPlaying() then
				return
			end
			local new, updated = session:ask(path, question, newBreather(SECONDS_PER_STEP))
			answer = new
			if updated then
				show(nil, nil, nil, "Updated.")
			end
		end)
		return answer
	end,
	atCursor = function()
		local target, line, column = nil, 0, 0
		pcall(function()
			local StudioService = game:GetService("StudioService")
			target = StudioService.ActiveScript
			line, column = ScriptEditorService:FindScriptDocument(target):GetSelectionStart()
		end)
		local id = if target then session:numberOf(target) else nil
		if not id then
			window.say(if session:isEmpty() then "Check your game first, and try again." else "Open a script and click on a name in it. Then press this again.", "warning")
			return nil
		end
		return { kind = "at", script = id, line = line, column = column }
	end,
	selectedPlace = function()
		local target = Selection:Get()[1]
		if not target or not target:IsDescendantOf(game) then
			window.say("Select the new place in the Explorer first, and press this again.", "warning")
			return nil
		end
		local names, at = {}, target
		while at and at ~= game do
			table.insert(names, 1, Paths.clean(at.Name))
			at = at.Parent
		end
		return { names = names, id = session:numberOf(target) }
	end,
	readSource = Scanner.read,
	rename = function(plan, thing, to)
		local isDone = false
		run(function()
			if isPlaying() then
				return
			end
			local scripts, problem = session:rename(plan.edits, thing, to)
			if not scripts then
				window.say(`Nothing was changed. {problem}`, "warning")
				return
			end
			isDone = true
			show(if problem then `Renamed. The list of problems is older. {problem}` else `Renamed in {scripts} {if scripts == 1 then "script" else "scripts"}. Playtest your game to make sure it works.`, if problem then "warning" else "success", { text = "Undo", onClick = function()
				move(true)
			end })
		end)
		return isDone
	end,
	callWrong = function(finding)
		settingsStore:loadHistory()
		History.addWrong(settingsStore.history, finding, VERSION)
		settingsStore:keepHistory()
		local key = Report.exactKey(finding)
		settingsStore:ignore({ key })
		show("Hidden and remembered. The page Project can copy it as text.", "success", { text = "Undo", onClick = function()
			settingsStore:stopIgnoring({ key })
			settingsStore:loadHistory()
			table.remove(settingsStore.history.wrong)
			settingsStore:keepHistory()
			show()
		end })
	end,
	getHistory = function()
		return settingsStore.history
	end,
	forgetHistory = function()
		settingsStore:forgetHistory()
	end,
})
cleaner:listen(Selection.SelectionChanged, function()
	if selectionOnly then
		applySelection()
	end
end)
-- Studio versions without this service just don't offer the filter.
pcall(function()
	local StudioService = game:GetService("StudioService")
	local function look()
		window.setOpenScript(StudioService.ActiveScript)
	end
	cleaner:listen(StudioService:GetPropertyChangedSignal("ActiveScript"), look)
	look()
end)

openButton.Click:Connect(function()
	widget.Enabled = not widget.Enabled
end)
widget:GetPropertyChangedSignal("Enabled"):Connect(function()
	openButton:SetActive(widget.Enabled)
end)
openButton:SetActive(widget.Enabled)

-- What the person can do while a playtest is measured, in the copy of the plugin that runs in it.
local measuring: any = nil

-- Actions can get a key in Studio's shortcut settings.
for id, action in {
	Check = { "Check my game", "Check the whole game with Chat Rule Checker", function()
		widget.Enabled = true
		check()
	end },
	Next = { "Next problem", "Open the next problem that Chat Rule Checker found", function()
		window.step(1)
	end },
	Search = { "Search problems", "Go to the search box of Chat Rule Checker", function()
		widget.Enabled = true
		window.search()
	end },
	Undo = { "Undo last fix", "Take back the last fix of Chat Rule Checker", function()
		move(true)
	end },
	Redo = { "Redo fix", "Do the last undone fix of Chat Rule Checker again", function()
		move(false)
	end },
	Mark = { "Mark this moment", "While Chat Rule Checker measures a playtest: a round ended, or a window was closed", function()
		if measuring then
			measuring.mark("mark")
		end
	end },
	Previous = { "Previous problem", "Open the problem before this one", function()
		window.step(-1)
	end },
} do
	local created = plugin:CreatePluginAction("ChatRuleChecker_" .. id, action[1], action[2], ICON, true)
	cleaner:listen(created.Triggered, action[3])
end

-- While the person works ---------------------------------------------------------

-- Takes the warning about a model away again.
local warnings: { [Instance]: () -> () } = {}
-- Looks at a model that was just added, and warns before it can do harm.
local function inspectModel(root: Instance)
	local ok, findings = pcall(Session.inspect, root)
	-- Nobody asked for this check, so without the program it stays quiet.
	if not ok then
		return
	end
	local reasons, bad = {}, {}
	for _, finding in findings do
		if MODEL_LABELS[finding.label] then
			table.insert(bad, finding)
			if not table.find(reasons, finding.title) then
				table.insert(reasons, finding.title)
			end
		end
	end
	if #bad == 0 or not root.Parent then
		return
	end
	widget.Enabled = true
	local first = bad[1]
	warnings[root] = window.alert(
		`"{root.Name}", which you just added, may not be safe`,
		`{table.concat(reasons, ". ")}. It is in {Paths.of(first.target)}{if first.line then `, line {first.line}` else ""}.{if first.code then "\n" .. first.code else ""}`,
		{
			{ text = "Show me", onClick = function()
				openPlace(first)
			end },
			{ text = "Remove it", ask = `Remove "{root.Name}" from your game?`, onClick = function()
				if root.Parent and Session.remove(root) then
					window.say(`Removed "{root.Name}". Press Ctrl+Z in Studio to bring it back.`, "success")
				end
			end },
			{ text = "Keep it" },
		}
	)
end

if RunService:IsRunning() then
	if settingsStore:get("playtest") or settingsStore:get("measure") then
		measuring = Playtest.watch(cleaner, if settingsStore:get("measure") then { markOn = settingsStore.plan.markOn } else nil)
		if measuring then
			window.showMeasuring(measuring)
		end
	end
else
	local missed: { [Instance]: boolean } = {}
	local isAway, nextLook = false, 0
	local isHeld = false -- Whether there is news that isn't shown yet.
	-- Brings the list up to date, if nothing else is going on. What can't be done now is done at the next look.
	local catchUp
	function catchUp()
		if busy or session:isEmpty() or not settingsStore:get("watch") or os.clock() < nextLook or RunService:IsRunning() then
			return
		end
		local changed = missed
		missed = {}
		local started, waited, breathe = os.clock(), Program.waited, newBreather(SECONDS_PER_QUIET_STEP)
		local ok, updated = true, nil
		run(function()
			-- The session keeps what it couldn't tell the program.
			ok, updated = pcall(session.update, session, changed, breathe)
			if ok and isAway then
				window.hush() -- It says that the program is gone, but the program is back.
			end
			isHeld = isHeld or (ok and (updated or isAway))
			local wait = if isHeld then patience() else 0
			if isHeld and wait <= 0 then
				isHeld = false
				show(nil, nil, nil, "Updated.")
			elseif isHeld then
				task.delay(wait, catchUp)
			end
		end, true)
		-- Waiting for a program that isn't there is no work, and must not put off the look that finds it again.
		local worked = os.clock() - started - (Program.waited - waited)
		nextLook = os.clock() + worked * LOOK_SHARE
		if not ok and not isAway then
			lastProblem = tostring(updated)
			window.say(`{lastProblem} The list below is older than your game.`, "error")
		end
		isAway = not ok
	end
	local isChanging = Watcher.start(cleaner, function(changed, roots)
		for root, dismiss in warnings do
			if not root:IsDescendantOf(game) then
				dismiss()
				warnings[root] = nil
			end
		end
		if settingsStore:get("models") then
			for index, root in roots do
				if index <= MOST_MODELS then
					inspectModel(root)
				end
			end
		end
		for target in changed do
			missed[target] = true
		end
		catchUp()
	end)
	local isRunning = true
	cleaner:add(function()
		isRunning = false
	end)
	task.spawn(function()
		while isRunning do
			task.wait(LOOK_EVERY)
			-- Nobody sees a closed window, and a big game takes some work.
			-- Half a line of code isn't worth a check.
			if isRunning and not isChanging() and (widget.Enabled or next(missed)) then
				catchUp()
			end
		end
	end)
	-- Studio's own Undo and Redo. The person can be quicker than the work, so the steps wait in a row.
	local pressed: { { name: string, undone: boolean } } = {}
	local isFollowing = false
	local function follow(name: string, undone: boolean)
		if not session:isStep(name) then
			catchUp()
			return
		end
		table.insert(pressed, { name = name, undone = undone })
		if isFollowing then
			return
		end
		isFollowing = true
		while pressed[1] and isRunning do
			local isDone = run(function()
				local step = table.remove(pressed, 1) :: any
				local back, moved, all, problem = session:follow(step.name, step.undone)
				if all > 0 then
					tellMoved(back, moved, all, problem)
				end
			end)
			if not isDone then
				task.wait(0.1)
			end
		end
		isFollowing = false
	end
	cleaner:listen(ChangeHistoryService.OnUndo, function(name)
		follow(name, true)
	end)
	cleaner:listen(ChangeHistoryService.OnRedo, function(name)
		follow(name, false)
	end)

	-- Studio says when a playtest starts and ends.
	local found, StudioTestService = pcall(function()
		return game:GetService("StudioTestService" :: any) :: any
	end)
	if found then
		local started = os.time()
		cleaner:listen(StudioTestService:GetPropertyChangedSignal("EditModeActive"), function()
			if not settingsStore:get("playtest") and not settingsStore:get("measure") then
				return
			end
			if not StudioTestService.EditModeActive then
				started = os.time()
				return
			end
			task.wait(1) -- The last news may still be on its way.
			-- Another window with this game can have had a playtest since.
			settingsStore:loadPlaytests()
			local ok, answer, left, unclear, playtest = pcall(Program.reports, settingsStore.plan.limits, settingsStore.playtests)
			if not ok or #Playtest.since({ playtest }, started) == 0 then
				playtest = nil
			end
			local events = if ok then Playtest.since(answer, started) else {}
			if not settingsStore:get("playtest") then
				-- Only the measurements were asked for.
				for index = #events, 1, -1 do
					if not events[index].measured then
						table.remove(events, index)
					end
				end
				left = {}
			end
			if ok and unclear > 0 then
				window.say("Your playtest told something, but it could also be from another Studio window that is open. Close the other one and playtest again.", "warning")
			end
			if #events == 0 and not playtest then
				return
			end
			while busy do
				task.wait(0.5)
			end
			run(function()
				if session:isEmpty() then
					scan()
				end
				session:setEvents(events, newBreather(SECONDS_PER_STEP))
				widget.Enabled = true
				if playtest then
					settingsStore:keepPlaytest(playtest.summary)
					for _, slow in playtest.slow do
						slow.target = session:find(slow.script)
						slow.source = if slow.target then Scanner.read(slow.target) else nil
					end
					window.showPlaytest(playtest)
				end
				if #events == 0 then
					show("Your playtest was measured. Nothing stood out.", "success")
					return
				end
				local more = Playtest.leftText(left, started)
				show(`Your playtest had {#events} {if #events == 1 then "problem" else "problems"}.{if more then " " .. more else ""}`, "warning")
			end)
		end)
	end
end
