-- The page with the problems: what to do first, search and filters, and a card for each kind of problem.

local Fixes = require("./Fixes")
local Report = require("./Report")

local ProblemsPage = {}

local PLACES_SHOWN, KINDS_SHOWN = 20, 30
-- Of many places with one cause.
local LINKS_SHOWN = 5
-- A longer way is folded, with its first and last step in sight.
local STEPS_SHOWN = 4
-- Of the folders in which a kind of problem can be hidden.
local FOLDERS_SHOWN = 5
local OPEN_AT_FIRST = 2
-- Of what a fix takes away, and of what it puts there.
local PREVIEW_LINES = 20
local WELCOME = "Finds bugs, broken scripts, hackable code, hidden code and chat rule problems. It never changes anything without asking you."
local STEPS = {
	"Press Check my game. Your code stays on your computer.",
	"Press a problem to read what it means, and press its place to open the script there.",
	"Fix it yourself, or let the plugin do it. You see each fix first, and you can undo it.",
}
local SEARCH_TIP = 'Several words find what has all of them. "Quotes" keep words together, and -word leaves out what has that word.'

-- `actions` is Window.Actions, and `say` shows a message at the top of the window.
function ProblemsPage.new(page: any, look: any, controls: any, actions: any, say: (text: string, kind: string?) -> ())
	local self = {}
	local view: any = nil
	local filter: Report.Filter = { text = "", label = nil, labels = nil, inside = nil, only = nil, new = false, fixable = false }
	local openScript: Instance? = nil -- The script whose tab is in front.
	local activeView: string? = nil -- The name of the preset or saved search that is on.
	local newBefore: { [string]: boolean } = {} -- The new problems that were on the page already.
	local isOpen: { [string]: boolean } = {} -- By group. What the person opened stays open after the next check.
	local limit: { [string]: number } = {} -- How many entries of a group are shown.
	local isWhole: { [string]: boolean } = {} -- By entry. Whether all links to places with one cause are shown.
	local isSplit: { [string]: boolean } = {} -- By entry. Whether each of these places is shown like any other.
	local kindsShown = KINDS_SHOWN
	-- Which fixes are being looked at. An update of the list must not close them.
	local isPreviewing: { [string]: boolean } = {}
	local matching: { any } = {} -- The findings that fit the filter.
	local selectionOn = false
	local render, renderResults, renderFilters

	-- From top to bottom -------------------------------------------------------------

	-- Empty areas are hidden, or they would leave a gap.
	local alerts = controls.area(page, 1, 8)
	alerts.Visible = false
	local welcome = controls.card(page, 2, 8)
	controls.title("Check your game", welcome, 1, "head")
	controls.text(WELCOME, welcome, 2)
	for index, step in STEPS do
		controls.text(`{index}. {step}`, welcome, 2 + index)
	end

	local top = controls.area(page, 3, 4)
	local headline = controls.title("", top, 1, "head")
	local coverage = controls.small("", top, 2)
	local sinceLine = controls.small("", top, 3)
	-- What the settings of the person do that nobody should forget.
	local ownLine = controls.text("", top, 3)
	local gapsButton
	local showsGaps = false
	local gapsArea = controls.area(top, 5, 6)
	local tools = controls.area(top, 6, 16, true)
	local reportBox
	local undoButton = controls.quiet("Undo last fix", tools, 1, actions.undo, "Puts back the text from before the last fix")
	local redoButton = controls.quiet("Redo", tools, 2, actions.redo, "Does the fix again that you just undid")
	local copyButton = controls.quiet("Copy report", tools, 3, function()
		controls.selectAll(reportBox, actions.report(matching))
		say("Press Ctrl+C (Cmd+C on Mac) to copy the report.")
	end, "The problems on this page as text, to send to somebody")
	reportBox = controls.box(top, 7)
	-- What wasn't checked: one line, until the person wants to know more.
	local function renderGaps()
		look.clear(gapsArea)
		gapsArea.Visible = showsGaps and #view.gaps > 0
		if not gapsArea.Visible then
			return
		end
		local card = controls.card(gapsArea, 1, 8)
		controls.text("This is no problem by itself. It only says where one could hide.", card, 0, "dim")
		for order, gap in view.gaps do
			local area = controls.area(card, order, 2)
			controls.title(`{gap.title} ({gap.count})`, area, 1, "text")
			controls.text(gap.why, area, 2)
			for index, place in gap.places do
				if index > LINKS_SHOWN then
					break
				end
				controls.link(Report.placeText(place), area, 2 + index, function()
					actions.open(place)
				end)
			end
			if gap.count > LINKS_SHOWN then
				controls.small(`And {gap.count - LINKS_SHOWN} more.`, area, 100)
			end
		end
		local calls = Report.callsText(view.calls)
		if calls then
			controls.text(calls, card, 100, "dim")
		end
	end
	gapsButton = controls.quiet("", top, 4, function()
		showsGaps = not showsGaps
		renderGaps()
		controls.redraw(gapsArea)
	end, "Shows what the checker couldn't look into, and why")

	local advice = controls.area(page, 4, 0)

	-- What the last playtest measured, or during a playtest what the person can do.
	local playtestArea = controls.area(page, 5, 8)
	playtestArea.Visible = false
	local searchArea = controls.area(page, 6, 8)
	local searchRow = Instance.new("Frame")
	searchRow.BackgroundTransparency = 1
	searchRow.Size = UDim2.fromScale(1, 0)
	searchRow.AutomaticSize = Enum.AutomaticSize.Y
	searchRow.LayoutOrder = 1
	searchRow.Parent = searchArea
	local search = controls.input(searchRow, 1, "Search problems, scripts and code")
	local clearSearch = Instance.new("TextButton") :: any
	clearSearch.Text = "×"
	clearSearch.Font = Enum.Font.SourceSansBold
	clearSearch.BackgroundTransparency = 1
	clearSearch.AnchorPoint = Vector2.new(1, 0.5)
	clearSearch.Position = UDim2.new(1, -4, 0.5, 0)
	clearSearch.Size = UDim2.fromOffset(24, 24)
	clearSearch.ZIndex = 2
	clearSearch.Visible = false
	look.size(clearSearch, "title")
	look.paint(clearSearch, "TextColor3", "dim")
	clearSearch.Parent = searchRow
	clearSearch.Activated:Connect(function()
		search.Text = ""
	end)
	controls.tip(clearSearch, "Clear the search")
	local chips = controls.area(searchArea, 2, 6, true)
	local more = controls.card(searchArea, 3, 8)
	local count = controls.area(searchArea, 4, 14, true)
	local results = controls.area(page, 7, 8)
	local bottom = controls.area(page, 8, 6, true)
	local ignoredButton = controls.quiet("", bottom, 1, actions.showIgnored)

	local waitingToSearch = false
	search:GetPropertyChangedSignal("Text"):Connect(function()
		clearSearch.Visible = search.Text ~= ""
		if filter.text == search.Text then
			return
		end
		filter.text = search.Text
		-- Typing fast must not build the whole list for each letter.
		if not waitingToSearch then
			waitingToSearch = true
			task.delay(0.15, function()
				waitingToSearch = false
				renderFilters()
				renderResults()
			end)
		end
	end)

	-- One problem ----------------------------------------------------------------------

	-- `refresh` builds the group again.
	local function addPlace(place: Report.Place, parent: Instance, order: number, refresh: () -> ())
		local finding = place.finding
		local area = controls.area(parent, order, 4)
		controls.divider(area, 0)
		controls.link(Report.changeText(finding) .. Report.placeText(place), area, 1, function()
			actions.open(place)
		end, if place.line then "Open the script at this line" else "Select it in the Explorer")
		if finding.note then
			controls.text(finding.note, area, 2)
		end
		if finding.measured then
			controls.text(Report.measuredText(finding.measured), area, 3, "dim")
		end
		if finding.code then
			controls.code(finding.code, area, 3)
		end
		if (finding.holds or 0) > 0 then
			controls.text(Report.holdsText(finding.holds), area, 4, "dim")
		end
		-- Every script the problem passes through on its way, each one a click away.
		local steps, key = finding.path or {}, Report.exactKey(finding)
		local isFolded = #steps > STEPS_SHOWN + 1 and not isWhole[key]
		for index, step in steps do
			if isFolded and index == 3 then
				controls.quiet(`Show the {#steps - 3} steps between`, area, 9, function()
					isWhole[key] = true
					refresh()
				end)
			elseif index > 1 and (not isFolded or index == 2 or index == #steps) then
				controls.link(Report.stepText(step, finding.script), area, 3 + index * 2, function()
					actions.open({ target = step.target, line = step.line })
				end)
				controls.code(step.code, area, 4 + index * 2)
			end
		end
		local buttons = controls.area(area, 1000, 14, true)
		-- Most of these are never opened, and a page can have hundreds.
		local box: any = nil
		local function getBox(): any
			box = box or controls.box(area, 1002)
			return box
		end
		if finding.fixable then
			local isProblem = Report.solves(finding)
			local confirm: any = nil
			local setPreview
			function setPreview(on: boolean)
				isPreviewing[key] = if on then true else nil
				if confirm then
					look.remove(confirm)
					confirm = nil
				end
				if not on then
					if box then
						box.Visible = false
					end
					return
				end
				getBox().Text = Fixes.preview(finding.edits, PREVIEW_LINES)
				box.Visible = true
				confirm = controls.area(area, 1001, 8, true)
				controls.button(if isProblem then "Apply this fix" else "Apply this change", "main", confirm, 1, function()
					isPreviewing[key] = nil
					actions.fix({ finding })
				end)
				controls.button("Cancel", "button", confirm, 2, function()
					setPreview(false)
				end)
			end
			if isPreviewing[key] then
				setPreview(true)
			end
			controls.button(if isProblem then "Fix it" else "Make it simpler", "button", buttons, 1, function()
				isPreviewing[key] = true -- For the new list, if there has to be one.
				if actions.freshen(finding) then
					setPreview(true)
					controls.reveal(area)
				end
			end, "Shows what will change. Nothing is changed yet.")
		end
		if place.line and finding.script then
			controls.quiet("Ask your AI", buttons, 2, function()
				local question = actions.askAI(place)
				if question then
					controls.selectAll(getBox(), question)
					controls.reveal(area)
					say("Press Ctrl+C (Cmd+C on Mac), then paste it into your AI.")
				end
			end, "Makes a question with the code around this line. You paste it into the AI you use.")
		end
		controls.quiet("Ignore", buttons, 3, function()
			actions.ignore({ finding })
		end, "Hides this problem in this game. You can get it back.")
		if finding.script and not finding.measured then
			controls.quiet("This is wrong", buttons, 4, function()
				actions.callWrong(finding)
			end, "Hides it too, and remembers it on this computer. On the page Project you can copy all of these as text, to tell the makers of this plugin.")
		end
	end

	local function askToIgnore(findings: { any }, title: string)
		controls.ask(`Ignore {#findings} problems?`, `"{title}" is hidden in {#findings} places of this game. New ones still show up.`, "Ignore them", function()
			actions.ignore(findings)
		end)
	end

	-- Many places with one cause: the cause, and a link to each place.
	local function addCause(entry: Report.Entry, isOnly: boolean, parent: Instance, order: number, refresh: () -> ())
		local area = controls.area(parent, order, 4)
		controls.divider(area, 0)
		controls.text(Report.causeText(entry), area, 1)
		local step = entry.step
		if step then
			controls.link(Report.stepText(step), area, 2, function()
				actions.open(step)
			end, "Open the script at this line")
			controls.code(step.code, area, 3)
		end
		for index, place in entry.places do
			if index > LINKS_SHOWN and not isWhole[entry.key] then
				break
			end
			controls.link(Report.changeText(place.finding) .. Report.placeText(place), area, 10 + index, function()
				actions.open(place)
			end)
		end
		local buttons = controls.area(area, 1e6, 14, true)
		if #entry.places > LINKS_SHOWN and not isWhole[entry.key] then
			controls.quiet(`Show all {#entry.places}`, buttons, 1, function()
				isWhole[entry.key] = true
				refresh()
			end)
		end
		controls.quiet("Show each one", buttons, 2, function()
			isSplit[entry.key] = true
			refresh()
		end, "With its code, and what you can do about it")
		if not isOnly then
			controls.quiet(`Ignore these {#entry.places}`, buttons, 3, function()
				local findings = {}
				for index, place in entry.places do
					findings[index] = place.finding
				end
				askToIgnore(findings, findings[1].title)
			end)
		end
	end

	local function addFixAll(findings: { any }, what: string, parent: Instance, order: number)
		if not Report.solves(findings[1]) then
			controls.button(`Change all {#findings}`, "button", parent, order, function()
				controls.ask(
					`Change {#findings} places?`,
					`Nothing is wrong with them. This writes up to {#findings} places in a simpler way. "Make it simpler" under each place shows how. You can undo it.`,
					`Apply {#findings} changes`,
					function()
						actions.fix(findings)
					end
				)
			end)
			return
		end
		controls.button(`Fix all {#findings}{what}`, "button", parent, order, function()
			controls.ask(
				`Fix {#findings} problems?`,
				`This changes up to {#findings} places in your scripts. "Fix it" under each place shows what it does. You can undo it.`,
				`Apply {#findings} fixes`,
				function()
					actions.fix(findings)
				end
			)
		end)
	end

	-- One kind of problem --------------------------------------------------------------

	local function addGroup(group: Report.Group, order: number)
		local card = controls.area(results, order, 0)
		card.BackgroundTransparency = 0
		look.paint(card, "BackgroundColor3", "card")
		controls.round(card)

		-- The whole top of the card opens and closes it.
		local head = Instance.new("TextButton") :: any
		head.Text = ""
		head.BorderSizePixel = 0
		head.Size = UDim2.fromScale(1, 0)
		head.AutomaticSize = Enum.AutomaticSize.Y
		head.LayoutOrder = 1
		head.Parent = card
		controls.followMouse(head, nil, "cardHover", "cardHover")
		controls.pad(head, 10, 12)
		controls.round(head)
		local words = controls.area(head, 1, 4)
		words.Size = UDim2.new(1, -24, 0, 0)
		controls.pill(`{group.label} ({#group.places})`, group.label, words, 1)
		controls.title(group.title, words, 2)
		local arrow = controls.small("", head, 3)
		arrow.AnchorPoint = Vector2.new(1, 0)
		arrow.Position = UDim2.fromScale(1, 0)
		arrow.TextXAlignment = Enum.TextXAlignment.Right
		arrow.Size = UDim2.fromOffset(20, 0)

		local body: any = nil
		-- The inside is only built when it's opened. A big game can have thousands of places.
		local function setOpen(open: boolean)
			arrow.Text = if open then "▼" else "▶"
			if body then
				look.remove(body)
				body = nil
			end
			if not open then
				return
			end
			body = controls.area(card, 2, 8)
			controls.pad(body, 0, 12).PaddingBottom = UDim.new(0, 12)
			controls.text(group.why, body, 1)
			local orderText = Report.orderText(group)
			if orderText then
				controls.small(orderText, body, 1)
			end
			local todo = controls.area(body, 2, 2)
			controls.title("What to do", todo, 1, "text")
			controls.text(group.todo, todo, 2)
			local sure = Report.sureText(group.places[1].finding)
			if sure then
				controls.small(sure, body, 3)
			end
			local meet = group.meet
			if meet then
				controls.link(Report.meetText(meet), body, 4, function()
					actions.open(meet)
				end)
			end
			local fixable, all = {}, {}
			for _, place in group.places do
				table.insert(all, place.finding)
				if place.finding.fixable then
					table.insert(fixable, place.finding)
				end
			end
			local together = controls.area(body, 5, 14, true)
			together.Visible = #all > 1
			if #fixable > 1 then
				addFixAll(fixable, "", together, 1)
			end
			if #all > 1 then
				controls.quiet(`Select all {#all}`, together, 2, function()
					actions.select(group.places)
				end, "Selects them in the Explorer")
				controls.quiet(`Ignore all {#all}`, together, 3, function()
					askToIgnore(all, group.title)
				end, "Hides all of these in this game. You can get them back.")
			end
			controls.divider(body, 1e6)
			local last = controls.area(body, 1e6 + 1, 14, true)
			local rule = group.places[1].finding.rule
			local where
			-- Rules of the person are only in this game.
			if group.label ~= "Your rule" then
				controls.quiet("Turn this check off", last, 1, function()
					actions.turnOff(rule, group.title, true)
				end, "Never look for this again, in all your games. Settings can turn it on again.")
			end
			controls.quiet("Hide it only here", last, 1, function()
				where.Visible = not where.Visible
				if where.Visible and #where:GetChildren() == 1 then
					controls.chip("This game", where, 1, false, nil, function()
						actions.hideHere(rule, group.title, nil)
					end)
					for index, folder in Report.folders(group.places, FOLDERS_SHOWN) do
						controls.chip(folder, where, 1 + index, false, nil, function()
							actions.hideHere(rule, group.title, folder)
						end)
					end
				end
				controls.reveal(where)
			end, "Hides this kind of problem in this game, or in one folder of it. Settings can show it again.")
			where = controls.area(body, 1e6 + 3, 6, true)
			where.Visible = false
			local details
			controls.quiet("Technical details", last, 2, function()
				details.Visible = not details.Visible
			end)
			details = controls.text(Report.technical(group), body, 1e6 + 2, "dim")
			details.Visible = false
			local shown = limit[group.key] or PLACES_SHOWN
			local function refresh()
				setOpen(true)
			end
			local order, left = 10, #group.places
			for _, entry in group.entries do
				for index, place in entry.places do
					if order >= 10 + shown then
						controls.button(`Show more ({left} left)`, "button", body, order + 1, function()
							limit[group.key] = shown + PLACES_SHOWN
							refresh()
						end)
						return
					end
					order += 1
					if entry.isOne and not isSplit[entry.key] then
						addCause(entry, #group.entries == 1, body, order, refresh)
						left -= #entry.places
						break
					end
					addPlace(place, body, order, refresh)
					left -= 1
					if entry.isOne and index == #entry.places then
						order += 1
						controls.quiet("Show them as one", body, order, function()
							isSplit[entry.key] = nil
							refresh()
						end)
					end
				end
			end
		end
		head.Activated:Connect(function()
			isOpen[group.key] = not isOpen[group.key]
			setOpen(isOpen[group.key])
		end)
		-- Only a choice of the person closes a kind for good. Otherwise a filter could leave nothing but closed ones.
		if isOpen[group.key] == nil and order <= OPEN_AT_FIRST then
			isOpen[group.key] = true
		end
		setOpen(isOpen[group.key] == true)
	end

	-- What is shown now, in the order of the page.
	local places: { Report.Place } = {}
	local lastPlace = 0

	local function isFiltering(): boolean
		return string.find(filter.text, "%S") ~= nil or filter.label ~= nil or filter.labels ~= nil or filter.new or filter.fixable == true or filter.only ~= nil or filter.inside ~= nil
	end

	-- Says how much of the list is hidden, so that nobody takes a filtered page for the whole list.
	local function renderCount()
		look.clear(count)
		count.Visible = isFiltering()
		if not count.Visible then
			return
		end
		local isSaved, isPreset = false, false
		for _, one in view.views do
			isSaved = isSaved or (activeView == one.name and filter.text == one.text)
		end
		for _, one in Report.PRESETS do
			isPreset = isPreset or (activeView == one.name and filter.text == one.text)
		end
		controls.small(`Showing {#matching} of {#view.shown}`, count, 1, true)
		controls.quiet("Show everything", count, 2, function()
			if selectionOn then
				selectionOn = false
				actions.selectionOnly(false)
			end
			self.useView(nil)
		end)
		if isSaved then
			controls.quiet("Remove this saved search", count, 3, function()
				local name = activeView :: string
				self.useView(nil)
				actions.removeView(name)
			end)
		elseif not isPreset and (filter.text ~= "" or filter.label or filter.labels or filter.new or filter.fixable) then
			controls.quiet("Save this search", count, 3, function()
				local labels = if filter.label then { filter.label } else filter.labels or {}
				local parts = { filter.text, table.concat(labels, ", "), if filter.new then "New" else "", if filter.fixable then "Can be fixed" else "" }
				for index = #parts, 1, -1 do
					if parts[index] == "" then
						table.remove(parts, index)
					end
				end
				activeView = table.concat(parts, ", ")
				-- That is where the saved search will be.
				actions.setSetting("filters", true)
				actions.saveView({ name = activeView, text = filter.text, labels = labels, new = filter.new, fixable = filter.fixable == true })
			end, "Keeps this search under More filters, in all your games")
		end
	end

	function renderResults()
		controls.hideTip()
		look.clear(results)
		local shown, fixable = {}, {}
		for _, finding in view.shown do
			if Report.matches(finding, filter) then
				table.insert(shown, finding)
				if Report.solves(finding) then
					table.insert(fixable, finding)
				end
			end
		end
		matching = shown
		renderCount()
		places, lastPlace = {}, 0
		local groups = Report.group(if #shown == #view.shown then view.shown else shown)
		local kindsWithFix = 0
		for order, group in groups do
			if order <= kindsShown then
				addGroup(group, order)
			end
			local hasFix = false
			for _, place in group.places do
				table.insert(places, place)
				hasFix = hasFix or Report.solves(place.finding)
			end
			kindsWithFix += if hasFix then 1 else 0
		end
		if kindsWithFix > 1 then
			addFixAll(fixable, " problems that have a fix", results, 0)
		end
		if #groups > kindsShown then
			controls.button(`Show more kinds ({#groups - kindsShown} left)`, "button", results, #groups + 1, function()
				kindsShown += KINDS_SHOWN
				renderResults()
			end)
		end
		if #shown == 0 and #view.shown > 0 then
			controls.text("Nothing here matches. Try other words, or show everything.", results, 1, "dim")
		end
		controls.redraw(results)
	end

	-- Search and filters -------------------------------------------------------------------

	function renderFilters()
		controls.hideTip()
		look.clear(chips)
		look.clear(more)
		local counts = Report.count(view.shown)
		local new, fixable, inScript = 0, 0, 0
		for _, finding in view.shown do
			new += if finding.new then 1 else 0
			fixable += if Report.solves(finding) then 1 else 0
			inScript += if openScript and finding.target == openScript then 1 else 0
		end
		-- A filter that no longer has anything would leave an empty page.
		local exists = false
		for _, entry in counts do
			exists = exists or entry.label == filter.label
		end
		if not exists then
			filter.label = nil
		end
		filter.new = filter.new and new > 0
		filter.fixable = filter.fixable and fixable > 0
		filter.only = if filter.only and inScript > 0 then openScript else nil
		if #view.shown == 0 then
			return
		end
		-- One of these at a time. A saved search can have more.
		local function choose(part: { label: string?, new: boolean?, fixable: boolean?, only: Instance? })
			filter.label, filter.labels, filter.new, filter.fixable, filter.only = part.label, nil, part.new == true, part.fixable == true, part.only
			activeView = nil
			renderFilters()
			renderResults()
		end
		controls.chip(`All {#view.shown}`, chips, 1, not (filter.label or filter.labels or filter.new or filter.fixable or filter.only), nil, function()
			choose({})
		end)
		if inScript > 0 then
			controls.chip(`Open script {inScript}`, chips, 2, filter.only ~= nil, nil, function()
				choose({ only = openScript })
			end, "Only the script that you are looking at")
		end
		if new > 0 then
			controls.chip(`New {new}`, chips, 3, filter.new, nil, function()
				choose({ new = true })
			end, "Problems that came since the last check")
		end
		if fixable > 0 then
			controls.chip(`Can be fixed {fixable}`, chips, 4, filter.fixable == true, nil, function()
				choose({ fixable = true })
			end, "Problems that the plugin can fix for you")
		end
		for index, entry in counts do
			controls.chip(`{entry.label} {entry.count}`, chips, 4 + index, filter.label == entry.label, entry.label, function()
				choose({ label = entry.label })
			end, Report.meaning(entry.label))
		end
		local showsMore = actions.getSetting("filters")
		controls.quiet(if showsMore then "Fewer filters" else "More filters", chips, 100, function()
			actions.setSetting("filters", not showsMore)
			renderFilters()
		end)

		more.Visible = showsMore
		if not showsMore then
			return
		end
		local function addViews(name: string, list: { any }, order: number)
			if #list == 0 then
				return
			end
			controls.small(name, more, order)
			local row = controls.area(more, order + 1, 6, true)
			for index, one in list do
				local isOn = activeView == one.name and filter.text == one.text
				controls.chip(one.name, row, index, isOn, nil, function()
					self.useView(if isOn then nil else one)
				end)
			end
		end
		addViews("Ready-made searches", Report.PRESETS, 1)
		addViews("Your saved searches", view.views, 3)
		controls.switch("Only what is selected in the Explorer", more, 5, function()
			return selectionOn
		end, function(on)
			selectionOn = on
			actions.selectionOnly(on)
		end)
		controls.small(SEARCH_TIP, more, 6)
	end

	function self.useView(chosen: any?)
		activeView = if chosen then chosen.name else nil
		filter.text = if chosen then chosen.text else ""
		filter.label, filter.only = nil, nil
		filter.labels = if chosen and #chosen.labels > 0 then chosen.labels else nil
		filter.new, filter.fixable = chosen ~= nil and chosen.new, chosen ~= nil and chosen.fixable
		search.Text = filter.text
		renderFilters()
		renderResults()
	end

	-- Playtests ----------------------------------------------------------------------------

	local playtest: any = nil
	local measuring: any = nil
	local showsNumbers = false
	local function renderPlaytest()
		look.clear(playtestArea)
		playtestArea.Visible = playtest ~= nil or measuring ~= nil
		if measuring then
			local card = controls.card(playtestArea, 1, 8)
			controls.title("This playtest is measured", card, 1)
			controls.text("Play for a few minutes, and leave the game alone for the last one. What was found is shown after you stop.", card, 2)
			local row = controls.area(card, 3, 8, true)
			controls.button("Mark", "main", row, 1, function()
				measuring.mark("mark")
				say("Marked. Do the same thing at least 5 times and press Mark after each, to see what it leaves behind.")
			end, "Press this after each round, or after closing a window. What is left after each mark is compared.")
			controls.button("Look what is still in memory", "button", row, 2, function()
				say("Looking. The game can stand still for a moment.")
				local problem = measuring.snapshot()
				say(problem or "Done. Do it once more later: the difference shows which script holds more and more.", if problem then "warning" else "success")
			end, "Asks Studio which scripts hold objects that aren't in the game any more")
			controls.button("Measure scripts for 5 seconds", "button", row, 3, function()
				say("Measuring the scripts of the server.")
				local problem = measuring.profile()
				say(problem or "Done. The slowest functions are shown after the playtest.", if problem then "warning" else "success")
			end, "Shows which functions take the most time. That makes the game a little slower while it runs.")
		end
		if not playtest then
			return
		end
		local card = controls.card(playtestArea, 2, 4)
		controls.title(Report.playtestTitle(playtest), card, 1)
		for index, line in Report.comparison(playtest) do
			controls.text(line, card, 1 + index)
		end
		if #playtest.slow > 0 then
			controls.title("Most time in scripts", card, 200, "text")
			for index, slow in playtest.slow do
				if slow.target and slow.line > 0 then
					controls.link(Report.slowText(slow), card, 200 + index, function()
						actions.open({ target = slow.target, line = slow.line })
					end, "Open the script at this line")
				else
					controls.text(Report.slowText(slow), card, 200 + index)
				end
			end
			controls.small("Each with the functions that it calls. Short functions can be counted in the one that calls them. From samples, so some can be missing.", card, 300)
		end
		controls.quiet(if showsNumbers then "Hide the numbers" else "Show the numbers", card, 301, function()
			showsNumbers = not showsNumbers
			renderPlaytest()
			controls.redraw(playtestArea)
		end)
		if showsNumbers then
			for index, side in playtest.sides do
				local area = controls.area(card, 301 + index, 2)
				controls.title(string.upper(string.sub(side.name, 1, 1)) .. string.sub(side.name, 2), area, 1, "text")
				for order, series in side.series do
					controls.text(Report.seriesText(series), area, 1 + order, if series.answer == "not measured" then "dim" else nil)
				end
				if side.gap > 0 then
					controls.text(`For {math.ceil(side.gap)} seconds nothing was heard, so something can be missing.`, area, 1000, "dim")
				end
			end
			controls.small("Measured in Studio on this computer, which is no phone. Studio and its plugins use memory too.", card, 1000)
		end
	end
	-- `new` is what the checker program made of the last playtest.
	function self.showPlaytest(new: any)
		playtest = new
		renderPlaytest()
	end
	-- `tools` is what a playtest that runs now can do.
	function self.showMeasuring(tools: any)
		measuring = tools
		renderPlaytest()
	end

	-- What the window can do with the page -------------------------------------------------

	function render()
		renderPlaytest()
		local isEmpty = view == nil
		welcome.Visible = isEmpty
		for _, area in { top, advice, searchArea, results, bottom } do
			area.Visible = not isEmpty
		end
		if isEmpty then
			return
		end
		local hasProblems = #view.shown > 0
		headline.Text = Report.headline(view.shown, view.gaps)
		gapsButton.Visible, gapsButton.Text = #view.gaps > 0, Report.gapsText(view.gaps)
		renderGaps()
		coverage.Text = (if view.note then view.note .. " " else "") .. Report.coverage(view.shown, view.scripts, view.unread)
		local since = Report.since(view.shown, view.solved)
		sinceLine.Text, sinceLine.Visible = since or "", since ~= nil
		local ownText = Report.ownText(view.own, view.hidden)
		ownLine.Text, ownLine.Visible = ownText or "", ownText ~= nil
		undoButton.Visible, redoButton.Visible, copyButton.Visible = view.undo > 0, view.redo > 0, hasProblems
		tools.Visible = undoButton.Visible or redoButton.Visible or hasProblems
		reportBox.Visible = false
		searchArea.Visible = hasProblems
		bottom.Visible = view.ignored > 0
		ignoredButton.Text = `{view.ignored} ignored. Show them again`
		look.clear(advice)
		local first = Report.advice(view.shown)
		advice.Visible = first ~= nil
		if first then
			local card = controls.card(advice, 1, 0, "info")
			local link = controls.link(first.text, card, 1, function()
				if first.fixable then
					self.useView({ name = "", text = "", labels = {}, new = false, fixable = true })
				else
					actions.open(first.place)
				end
			end)
			look.paint(link, "TextColor3", "infoText")
		end
		renderFilters()
		renderResults()
	end
	render()

	-- Opens the kinds of problems that just came up, and returns those problems.
	local function openNew(): { any }
		local arrived, new = {}, {}
		for _, finding in view.shown do
			if finding.new then
				local key = Report.exactKey(finding)
				new[key] = true
				if not newBefore[key] then
					table.insert(arrived, finding)
				end
			end
		end
		newBefore = new
		for index, finding in arrived do
			if index <= OPEN_AT_FIRST then
				isOpen[Report.groupKey(finding)] = true
			end
		end
		return arrived
	end

	function self.show(new: any)
		view = new
		local arrived = openNew()
		if view.tellsNew and #arrived > 0 then
			view.note = `Updated. {if #arrived == 1 then "1 new problem" else `{#arrived} new problems`}: {arrived[1].title}{if #arrived == 1 then "." else ", and more."}`
		end
		render()
	end

	function self.setOpenScript(script: Instance?)
		if script == openScript then
			return
		end
		openScript = script
		if view then
			local wasOnly = filter.only ~= nil
			renderFilters()
			if wasOnly then
				renderResults()
			end
		end
	end

	-- Goes to the search box. Returns false if there is none.
	function self.search(): boolean
		if not (view and searchArea.Visible) then
			return false
		end
		search:CaptureFocus()
		return true
	end

	function self.setInside(objects: { Instance }?)
		filter.inside = objects
		if view then
			renderResults()
		end
	end

	-- Opens the next problem on the page, or the one before it.
	function self.step(by: number)
		if #places == 0 then
			say("There is no problem to go to. Check your game first.")
			return
		end
		local index = if lastPlace == 0 and by < 0 then #places - 1 else lastPlace - 1 + by
		lastPlace = index % #places + 1
		local place = places[lastPlace]
		if actions.open(place) then
			say(`{lastPlace} of {#places}: {place.finding.title}`)
		end
	end

	-- A warning with buttons at the top of the page. It stays until the person answers it. A button with `ask` asks
	-- again before it does something. Returns a function that takes the warning away.
	function self.alert(title: string, text: string, buttons: { { text: string, ask: string?, onClick: (() -> ())? } }): () -> ()
		alerts.Visible = true
		local card = controls.card(alerts, -#alerts:GetChildren(), 6, "Hidden code")
		look.paint(controls.title(title, card, 1), "TextColor3", "Hidden codeText")
		look.paint(controls.text(text, card, 2), "TextColor3", "Hidden codeBody")
		local row = controls.area(card, 3, 8, true)
		local function dismiss()
			if card.Parent then
				look.remove(card)
				alerts.Visible = alerts:FindFirstChildOfClass("Frame") ~= nil
			end
		end
		for order, button in buttons do
			local function answer()
				dismiss()
				if button.onClick then
					button.onClick()
				end
			end
			local shown = controls.button(button.text, if order == 1 then "main" else "button", row, order, function()
				if button.ask then
					controls.ask(button.ask, "Ctrl+Z in Studio should bring it back.", "Yes, remove it", answer)
				else
					answer()
				end
			end)
			controls.outline(shown, "Hidden codeLine")
		end
		return dismiss
	end

	return self
end

return ProblemsPage
