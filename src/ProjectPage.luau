-- The page to look around the game: search for something, see where it is used and what a change would do. Everything it
-- says comes from the checker program, one question for each step.

local History = require("./History")
local Report = require("./Report")

local ProjectPage = {}

-- Of any list. The rest is only built when somebody asks for it.
local ROWS_SHOWN = 20
local DAYS_SHOWN = 5
local STEPS_BACK = 50
-- The words that the program uses for how sure it is.
local SURE = {
	{ name = "exact", title = "Uses it" },
	{ name = "worked out", title = "Uses it, worked out from other lines" },
	{ name = "possible", title = "May use it" },
	{ name = "can't be followed", title = "Can't be followed" },
}
local DOES = {
	["defines"] = "It is made here",
	["loads"] = "Loads it",
	["reads"] = "Reads it",
	["writes"] = "Changes it",
	["calls"] = "Calls it",
	["listens"] = "Waits for it",
	["goes through"] = "Goes through it",
}
local FILTERS = {
	{ name = "Scripts", fits = function(one: any): boolean
		return one.script ~= nil and one.kind == "thing"
	end },
	{ name = "In modules", fits = function(one: any): boolean
		return one.kind == "field"
	end },
	{ name = "Other things", fits = function(one: any): boolean
		return one.script == nil and one.kind == "thing"
	end },
	{ name = "Attributes and tags", fits = function(one: any): boolean
		return one.kind == "attribute" or one.kind == "tag" or one.kind == "shared"
	end },
}
-- What can be asked about each kind of thing. The names are those of sharp-luau/src/server/questions.rs.
local CHANGES: { [string]: { string } } = {
	thing = { "rename", "move", "delete" },
	field = { "rename", "parameters", "remove", "value" },
	attribute = { "rename" },
	shared = { "value" },
	at = { "rename" },
}
local CHANGE_WORDS = { rename = "Another name", move = "Another place", delete = "Delete it", parameters = "Other parameters", remove = "Take it out", value = "Another value" }

local function trim(text: string): string
	return (string.gsub(text, "^%s*(.-)%s*$", "%1"))
end
local function several(count: number, one: string, many: string): string
	return `{count} {if count == 1 then one else many}`
end

-- `actions` is Window.Actions, and `say` shows a message at the top of the window.
function ProjectPage.new(page: any, look: any, controls: any, actions: any, say: (text: string, kind: string?) -> ())
	local self = {}
	local view: any = nil
	-- What the person looks at: something in the game, with the program's name for it, or nil for the search.
	local here: any = nil
	local before: { any } = {}
	local limit: { [string]: number } = {} -- How many rows of each list are shown.
	local asked, isOutdated = 0, false
	local notice: any = nil
	local render, go

	local start = controls.area(page, 1, 12)
	local detail = controls.area(page, 2, 12)

	-- Asks the program, and calls `use` with the answer, unless the person went on to something else.
	local function ask(path: string, question: any, use: (any) -> ())
		asked += 1
		local this = asked
		local wasOutdated = isOutdated
		local answer = actions.ask(path, question)
		-- These two say everything that the page shows at first. Others were asked about a page that is there already.
		isOutdated = if path == "/uses" or path == "/around" then false else isOutdated or wasOutdated
		if notice then
			notice.Visible = isOutdated
		end
		if this == asked and answer then
			use(answer)
		end
	end

	-- Shows the first rows of a list, and a button for more. `key` is the name of the list.
	local function rows(key: string, list: { any }, parent: any, order: number, add: (one: any, area: any) -> ())
		local area = controls.area(parent, order, 6)
		local function fill(from: number)
			local most = limit[key] or ROWS_SHOWN
			for index = from, math.min(#list, most) do
				local row = controls.area(area, index, 2)
				add(list[index], row)
			end
			if #list > most then
				local more
				more = controls.button(`Show more ({#list - most} left)`, "button", area, most + 1, function()
					look.remove(more)
					limit[key] = most + ROWS_SHOWN
					fill(most + 1)
					controls.redraw(area)
				end)
			end
		end
		fill(1)
	end
	local function openLink(one: any, parent: any, order: number)
		controls.link(Report.placeText(one), parent, order, function()
			actions.open(one)
		end, if one.line then "Open the script at this line" else "Select it in the Explorer")
	end
	local function addLink(one: any, row: any)
		openLink(one, row, 1)
	end
	-- One place in a script, with its line and what is said about it.
	local function addPlace(one: any, row: any)
		openLink(one, row, 1)
		if one.code then
			controls.code(one.code, row, 2)
		end
		for index, text in { one.says or DOES[one.does] or "", one.why or "" } do
			if text ~= "" then
				controls.small(text, row, 2 + index)
			end
		end
	end
	local function addList(title: string, list: { any }, parent: any, order: number, add: ((any, any) -> ())?)
		if #list == 0 then
			return
		end
		local area = controls.area(parent, order, 6)
		controls.title(`{title} ({#list})`, area, 1, "text")
		rows(title, list, area, 2, add or addPlace)
	end
	-- A script that leads on to its own page.
	local function addScript(one: any, row: any)
		controls.link(one.where, row, 1, function()
			go({ about = { kind = "thing", id = one.script }, script = one.script, name = string.match(one.where, "[^.]+$") or one.where, where = one.where, target = one.target })
		end, "Look at this script")
		if one.sure == "possible" then
			controls.small("Only maybe", row, 2)
		end
	end
	local function addUnread(answer: any, parent: any, order: number)
		addList("These scripts can't be read, so nobody knows what they use", answer.unread, parent, order, addLink)
	end

	-- The search ------------------------------------------------------------------------

	local intro = controls.card(start, 1, 8)
	controls.title("Look around your game", intro, 1)
	controls.text("Search for a script, a function in a module, a folder, an attribute or a tag. Then you see where it is used, and what a change would break.", intro, 2)
	local searchBox = controls.input(intro, 3, "Shop.buy, for example")
	local tools = controls.area(intro, 4, 8, true)
	controls.button("What my cursor is on", "button", tools, 1, function()
		local about = actions.atCursor()
		if about then
			go({ about = about, isAt = true })
		end
	end, "Click on a name in a script first, then press this")
	local chips = controls.area(intro, 5, 6, true)
	local results = controls.area(intro, 6, 6)
	local found: any, filter: any = nil, nil
	local function showFound()
		look.clear(chips)
		look.clear(results)
		chips.Visible = found ~= nil
		if not found then
			return
		end
		local function chip(name: string, order: number, one: any)
			controls.chip(name, chips, order, filter == one, nil, function()
				filter = one
				showFound()
			end)
		end
		chip("All", 1, nil)
		for index, one in FILTERS do
			chip(one.name, 1 + index, one)
		end
		local list = {}
		for _, one in found.found do
			if not filter or filter.fits(one) then
				table.insert(list, one)
			end
		end
		if #list == 0 then
			controls.text("Nothing like that is in your game.", results, 1, "dim")
		end
		rows("found", list, results, 2, function(one, row)
			controls.link(one.name, row, 1, function()
				local about = { kind = one.kind, id = one.id, script = one.script, path = one.path }
				if one.kind ~= "thing" and one.kind ~= "field" then
					about.name = one.name
				end
				go({ about = about, script = if one.kind == "thing" then one.script else nil, name = one.name, where = one.where, target = one.target, isFunction = one.class == "function", parameters = one.parameters })
			end)
			controls.small(if one.where == "" or one.where == one.name then one.class else `{one.class} in {one.where}`, row, 2)
		end)
		if found.more > 0 then
			controls.small(`And {found.more} more. A longer word finds less.`, results, 3)
		end
		controls.redraw(results)
	end
	local lastTyped = 0
	local function search()
		limit.found = nil
		ask("/find", { text = searchBox.Text }, function(answer)
			found = answer
			showFound()
		end)
	end
	searchBox:GetPropertyChangedSignal("Text"):Connect(function()
		lastTyped += 1
		local this = lastTyped
		-- Not for each letter of a word.
		task.delay(0.3, function()
			if this == lastTyped and view then
				search()
			end
		end)
	end)
	controls.button("Show all scripts", "button", tools, 2, function()
		lastTyped += 1
		searchBox.Text = ""
		lastTyped += 1
		search()
	end)

	-- Tidying up ------------------------------------------------------------------------

	local tidy = controls.card(start, 2, 8)
	controls.title("What nobody needs any more", tidy, 1)
	controls.text("Scripts without code, and modules that nothing we can see uses. Nothing is taken away by itself.", tidy, 2)
	local leftovers
	controls.button("Look for it", "button", tidy, 3, function()
		ask("/tidy", {}, function(answer)
			look.clear(leftovers)
			addList("Scripts without code", answer.empty, leftovers, 1, addLink)
			addList("Modules that nothing we can see uses", answer.unused, leftovers, 2, addScript)
			addList("Scripts that still have their first name", answer.plain, leftovers, 3, addLink)
			if answer.picks > 0 then
				controls.text(`Your scripts load modules by names that are only known while the game runs ({several(answer.picks, "place", "places")}). So nobody can say which modules aren't used.`, leftovers, 4)
			elseif #answer.empty + #answer.unused + #answer.plain == 0 then
				controls.text("There is nothing to tidy up.", leftovers, 4)
			elseif #answer.unused > 0 then
				controls.small("A module can still be used by something outside of this game, such as a plugin or another place.", leftovers, 4)
			end
			addUnread(answer, leftovers, 5)
			controls.redraw(leftovers)
		end)
	end)
	leftovers = controls.area(tidy, 4, 12)

	-- How the game develops ----------------------------------------------------------------

	local story = controls.card(start, 3, 8)
	local isOpen: { [string]: boolean } = {}
	local daysShown = DAYS_SHOWN
	local wrongBox: any = nil
	local renderStory
	local function toggle(text: string, key: string, parent: any, order: number)
		controls.quiet(`{if isOpen[key] then "▼" else "▶"} {text}`, parent, order, function()
			isOpen[key] = not isOpen[key]
			renderStory()
		end)
	end
	local function addNamed(list: { any }, left: number, titles: any, parent: any, order: number)
		local area = controls.area(parent, order, 4)
		for index, one in list do
			controls.small(`{if one.back then "Came back: " else ""}{titles[one.rule] or one.rule}. {one.where}`, area, index)
		end
		if left > 0 then
			controls.small(`And {left} more, whose names weren't kept.`, area, #list + 1)
		end
	end
	local function addDay(history: any, index: number, parent: any, order: number)
		local day = history.days[index]
		local area = controls.area(parent, order, 4)
		controls.divider(area, 0)
		controls.title(day.day, area, 1, "text")
		local count = History.count(day)
		toggle(`{several(count, "problem", "problems")} in {several(day.scripts, "script", "scripts")}`, day.day .. " all", area, 2)
		if isOpen[day.day .. " all"] then
			local list = controls.area(area, 3, 4)
			for place, label in Report.LABELS do
				local names = {}
				for rule in day.kinds[label.name] or {} do
					table.insert(names, rule)
				end
				table.sort(names)
				for at, rule in names do
					controls.small(`{label.name}: {history.titles[rule] or rule} ({day.kinds[label.name][rule]})`, list, place * 1000 + at)
				end
			end
			if index == #history.days then
				controls.quiet("Show the list", list, 100_000, function()
					actions.goTo("Problems")
				end)
			end
		end
		for place, part in { { "came", "new" }, { "went", "gone" } } do
			local list, left = day[part[1]], day.left[part[1]]
			if #list + left > 0 then
				toggle(`{#list + left} {part[2]}`, `{day.day} {part[1]}`, area, 2 + place * 2)
				if isOpen[`{day.day} {part[1]}`] then
					addNamed(list, left, history.titles, area, 3 + place * 2)
				end
			end
		end
		local reason = History.reason(history, index)
		if reason then
			controls.text(reason, area, 10)
		end
	end
	function renderStory()
		look.clear(story)
		wrongBox = nil
		controls.title("How your game develops", story, 1)
		local history, isOn = actions.getHistory(), actions.getSetting("history")
		if not isOn then
			controls.text("The plugin can keep a short summary of each day: how many problems there were, and which came and went. It stays on this computer.", story, 2)
			controls.button("Keep a summary of each day (new)", "button", story, 3, function()
				actions.setSetting("history", true)
				renderStory()
				say("The next check writes the first one.", "success")
			end)
		elseif #history.days == 0 then
			controls.text("The next check writes the first summary.", story, 2, "dim")
		end
		local first = math.max(1, #history.days - daysShown + 1)
		for index = #history.days, first, -1 do
			addDay(history, index, story, 10 + #history.days - index)
		end
		if first > 1 then
			controls.button(`Show more ({first - 1} left)`, "button", story, 1000, function()
				daysShown += DAYS_SHOWN
				renderStory()
			end)
		end
		local row = controls.area(story, 1001, 14, true)
		if #history.wrong > 0 then
			controls.quiet(`Copy what I called wrong ({#history.wrong})`, row, 1, function()
				wrongBox = wrongBox or controls.box(story, 1002)
				controls.selectAll(wrongBox, History.wrongText(history))
				say("Press Ctrl+C (Cmd+C on Mac). It has one line of code for each of them, so look at it before you send it to somebody.")
			end, "To tell the makers of this plugin. Nothing is sent by itself.")
		end
		if #history.days > 0 or #history.wrong > 0 then
			controls.quiet("Delete all of it", row, 2, function()
				controls.ask("Delete how this game developed?", "All summaries, what you called wrong, and the numbers of your playtests are deleted from this computer. This can't be undone.", "Yes, delete it", function()
					actions.forgetHistory()
					renderStory()
				end)
			end)
		end
		row.Visible = #history.days > 0 or #history.wrong > 0
	end

	-- One thing ------------------------------------------------------------------------------

	local function addEffect(answer: any, parent: any)
		local breaks, others = {}, {}
		for _, hit in answer.hits do
			table.insert(if hit.fails then breaks else others, hit)
		end
		local unknown = #answer.unclear + #answer.unread + answer.elsewhere
		if #answer.hits == 0 then
			controls.text(if unknown > 0 then "Nothing breaks that we can see, but some places can't be followed." else "Nothing breaks that we can see.", parent, 1)
		end
		addList("This would fail", breaks, parent, 2)
		addList("This would get something else", others, parent, 3)
		addList("These lines use what the ones above get", answer.follows, parent, 4)
		addList("Nobody can say what happens here", answer.unclear, parent, 5)
		if answer.elsewhere > 0 then
			controls.text(`{several(answer.elsewhere, "place looks", "places look")} something up by a name that is only known while the game runs.`, parent, 6)
		end
		if answer.effect and #answer.effect.new > 0 then
			addList("New problems that a check would find", answer.effect.new, parent, 7, function(one, row)
				openLink(one, row, 1)
				controls.small(`{one.label}: {one.title}`, row, 2)
			end)
		end
		addList("These scripts need one of the scripts above", answer.behind, parent, 8, addScript)
		addUnread(answer, parent, 9)
		controls.small("This was tried on a copy. Nothing in your game changed.", parent, 10)
	end
	-- Shows what a new name would change, and does it if the person wants that.
	local function addRename(to: string, plan: any, parent: any)
		if plan.why then
			controls.text(`It can't be renamed safely. {plan.why}`, parent, 1)
			addList("In the way", plan.unclear or {}, parent, 2)
			return
		end
		local count, places = 0, {}
		for _, one in plan.edits do
			local lines = string.split(actions.readSource(one.target) or "", "\n")
			local isShown: { [number]: boolean } = {}
			for _, edit in one.edits do
				count += 1
				if not isShown[edit.line] then
					isShown[edit.line] = true
					table.insert(places, { target = one.target, where = one.where, twin = one.twin, line = edit.line, code = trim(lines[edit.line] or "") })
				end
			end
		end
		controls.text(`{several(count, "place", "places")} in {several(#plan.edits, "script", "scripts")} would get the name "{to}".`, parent, 1)
		rows("rename", places, parent, 2, addPlace)
		if plan.elsewhere > 0 then
			controls.text(`{several(plan.elsewhere, "place looks", "places look")} something up by a name that is only known while the game runs. No script has the old name as text, so these most likely mean something else.`, parent, 3)
		end
		if actions.getSetting("rename") then
			controls.button("Rename it everywhere", "main", parent, 4, function()
				local about, target = here.about, here.target
				if actions.rename(plan, if about.kind == "thing" then target else nil, to) then
					-- The old name leads nowhere now.
					before = {}
					go(nil)
				end
			end, "Changes all of these at once. You can undo it.")
		else
			controls.small('The plugin can do this for you: turn on "Offer to rename things in all scripts" in Settings.', parent, 4)
		end
	end

	local function renderChanges(card: any)
		local about = here.about
		local names = CHANGES[about.kind]
		if not names then
			return
		end
		controls.title("What would a change do?", card, 1)
		local choices, form, outcome = controls.area(card, 2, 6, true), controls.area(card, 3, 6), controls.area(card, 4, 12)
		local chosen: string? = nil
		local function tryOut(change: any)
			change.about = about
			ask("/impact", { change = change }, function(answer)
				look.clear(outcome)
				addEffect(answer, outcome)
				controls.redraw(outcome)
			end)
		end
		local function tryName(to: string)
			if to == "" then
				say("Write the new name first.")
				return
			end
			look.clear(outcome)
			-- An attribute is changed in the Properties window, but what that would do can be said.
			if about.kind == "attribute" then
				tryOut({ kind = "rename", to = to })
				return
			end
			ask("/rename", { about = about, to = to }, function(plan)
				local first = controls.area(outcome, 1, 8)
				addRename(to, plan, first)
				controls.redraw(outcome)
				if about.kind ~= "thing" then
					return
				end
				ask("/impact", { change = { kind = "rename", about = about, to = to } }, function(answer)
					local second = controls.area(outcome, 2, 12)
					controls.title("If only the thing itself gets the new name", second, 0, "text")
					addEffect(answer, second)
				end)
			end)
		end
		local renderChoices
		local function choose(kind: string)
			chosen = kind
			form.Visible, outcome.Visible = kind == "rename" or kind == "parameters" or kind == "move", true
			renderChoices()
			look.clear(form)
			look.clear(outcome)
			if kind == "rename" or kind == "parameters" then
				local box = controls.input(form, 1, if kind == "rename" then "The new name" else "All parameters, like: player, item, count")
				local isMethod = false
				if kind == "parameters" and here.parameters then
					local parameters = table.clone(here.parameters)
					-- The one that nobody writes.
					if parameters[1] == "self" then
						isMethod = true
						table.remove(parameters, 1)
					end
					box.Text = table.concat(parameters, ", ")
				end
				controls.button("See what it does", "main", form, 2, function()
					if kind == "rename" then
						tryName(trim(box.Text))
						return
					end
					local parameters = {}
					for part in string.gmatch(box.Text, "[^,%s]+") do
						table.insert(parameters, part)
					end
					tryOut({ kind = kind, parameters = parameters, method = isMethod })
				end)
				box:CaptureFocus()
			elseif kind == "move" then
				controls.text("Select the new place in the Explorer, then press the button.", form, 1)
				controls.button("See what it does", "main", form, 2, function()
					local place = actions.selectedPlace()
					if place then
						tryOut({ kind = kind, into = place.names, id = place.id })
					end
				end)
			else
				tryOut({ kind = kind })
			end
		end
		function renderChoices()
			look.clear(choices)
			for index, name in names do
				if name ~= "parameters" or here.isFunction then
					controls.chip(CHANGE_WORDS[name], choices, index, chosen == name, nil, function()
						choose(name)
					end)
				end
			end
		end
		form.Visible, outcome.Visible = false, false
		renderChoices()
	end

	local function renderAround(answer: any, needs: any, gives: any)
		addList("Needs", answer.needs, needs, 1, addScript)
		addList("Is needed by", answer.neededBy, needs, 2, addScript)
		if #answer.needs + #answer.neededBy == 0 then
			controls.text("No other script that we can see needs it, and it needs none.", needs, 1, "dim")
		end
		if answer.picks > 0 then
			controls.small(`Your scripts also load modules by names that are only known while the game runs ({several(answer.picks, "place", "places")}). These can need it too.`, needs, 3)
		end
		gives.Visible = #answer.gives > 0
		addList("What it gives to others", answer.gives, gives, 1, function(one, row)
			local parameters = if one.parameters then `({table.concat(one.parameters, ", ")})` else ""
			local module = here
			controls.link(one.name .. parameters, row, 1, function()
				go({ about = { kind = "field", script = module.script, path = { one.name } }, name = `{module.name}.{one.name}`, where = module.where, target = module.target, line = one.line, isFunction = one["function"], parameters = one.parameters })
			end)
		end)
	end

	local function renderUses(answer: any, card: any)
		controls.title("Where it is used", card, 1)
		local count = 0
		for index, sure in SURE do
			local list = {}
			for _, place in answer.places do
				if place.sure == sure.name then
					table.insert(list, place)
				end
			end
			count += #list
			addList(sure.title, list, card, 1 + index)
		end
		if count == 0 then
			controls.text("Nothing that we can see uses it.", card, 2, "dim")
		end
		if answer.elsewhere > 0 then
			controls.text(`{several(answer.elsewhere, "place looks", "places look")} something up by a name that is only known while the game runs. These may use it too.`, card, 10)
		end
		addUnread(answer, card, 11)
	end

	function render()
		start.Visible, detail.Visible = here == nil, here ~= nil
		look.clear(detail)
		notice = nil
		if not here then
			renderStory()
			return
		end
		local this = here
		local top = controls.area(detail, 1, 6)
		local row = controls.area(top, 1, 14, true)
		controls.quiet("Back", row, 1, function()
			here = table.remove(before)
			render()
		end)
		if #before > 0 then
			controls.quiet("New search", row, 2, function()
				before = {}
				go(nil)
			end)
		end
		isOutdated = false
		notice = controls.quiet("Your game changed since. Look again", row, 3, render)
		notice.Visible = false
		local title = controls.title(this.name or "Looking...", top, 2, "head")
		local where = controls.area(top, 3, 0)
		local function showWhere()
			look.clear(where)
			if this.target and this.where and this.where ~= "" then
				openLink(this, where, 1)
			end
		end
		showWhere()
		local needs, gives = controls.card(detail, 2, 12), controls.card(detail, 3, 8)
		needs.Visible, gives.Visible = false, false
		local uses, changes = controls.card(detail, 4, 12), controls.card(detail, 5, 8)
		uses.Visible, changes.Visible = false, CHANGES[this.about.kind] ~= nil and not this.isAt
		if changes.Visible then
			renderChanges(changes)
		end
		local function askUses()
			ask("/uses", { about = this.about }, function(answer)
				if this.isAt then
					-- Now it is known what the cursor was on.
					this.about, this.name, this.isAt = answer.about, answer.name, nil
					this.where, this.target = answer.name, answer.about.target
					this.script = if answer.about.kind == "thing" and answer.about.target and answer.about.target:IsA("LuaSourceContainer") then answer.about.id else nil
					for _, place in answer.places do
						if place.does == "defines" and this.about.kind ~= "thing" then
							this.where, this.target, this.line = place.where, place.target, place.line
							break
						end
					end
					showWhere()
					title.Text = answer.name
					if CHANGES[this.about.kind] then
						changes.Visible = true
						renderChanges(changes)
					end
					if this.about.kind == "field" and #this.about.path == 1 then
						-- Only the module knows the parameters.
						task.spawn(ask, "/around", { script = this.about.script }, function(module)
							for _, one in module.gives do
								if one.name == this.about.path[1] and one["function"] then
									this.isFunction, this.parameters = true, one.parameters
									look.clear(changes)
									renderChanges(changes)
								end
							end
						end)
					end
				end
				uses.Visible = true
				renderUses(answer, uses)
				controls.redraw(detail)
			end)
		end
		if this.script then
			ask("/around", { script = this.script }, function(answer)
				needs.Visible = true
				renderAround(answer, needs, gives)
				askUses()
			end)
		else
			askUses()
		end
	end

	-- Shows something, or the search. Back leads to where the person was.
	function go(new: any)
		if here and new then
			table.insert(before, here)
			if #before > STEPS_BACK then
				table.remove(before, 1)
			end
		end
		here = new
		limit = { found = limit.found }
		page.Parent.Parent.CanvasPosition = Vector2.zero
		render()
	end

	-- A new list of problems. What this page shows was asked before, so it says that it is older.
	local revision = nil
	function self.show(new: any)
		view = new
		if new.revision ~= revision then
			revision = new.revision
			isOutdated = here ~= nil
			if notice and here then
				notice.Visible = true
			end
		end
		if not here then
			renderStory()
		end
	end
	render()

	return self
end

return ProjectPage
