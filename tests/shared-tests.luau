-- Tests of the parts that need no window. They run in the stand-in and in the real Studio.
-- `P` holds the plugin's modules.
do
	local function finding(props: any): any
		local made = { rule = "r", label = "Bug", title = "A title", why = "Because.", todo = "Do it.", where = "A.B", line = 1, code = "x()" }
		for key, value in props do made[key] = value end
		return made
	end
	local everything = { text = "", new = false }

	-- Look
	test("randomized", "any colour becomes readable on any background that allows it", function()
		local random = Random.new(7)
		local function any(): any return Color3.new(random:NextNumber(), random:NextNumber(), random:NextNumber()) end
		for _ = 1, 500 do
			local color, behind = any(), any()
			assert(P.Look.contrast(P.Look.readable(color, { behind }), behind) >= 4.5)
		end
	end)
	test("unit", "a colour that is readable already stays as it is", function()
		local color, white = Color3.fromRGB(20, 40, 160), Color3.new(1, 1, 1)
		local kept = P.Look.readable(color, { white })
		equal({ kept.R, kept.G, kept.B }, { color.R, color.G, color.B })
		assert(math.abs(P.Look.contrast(Color3.new(0, 0, 0), white) - 21) < 0.01)
	end)

	-- Report
	test("unit", "a key ignores the line, so edits above don't bring a problem back", function()
		equal(P.Report.key(finding({ line = 1 })), P.Report.key(finding({ line = 99 })))
	end)
	test("unit", "a key differs by rule, place and code", function()
		local keys = {}
		for _, props in { {}, { rule = "s" }, { where = "A.C" }, { code = "y()" } } do keys[P.Report.key(finding(props))] = true end
		local count = 0
		for _ in keys do count += 1 end
		equal(count, 4)
	end)
	test("unit", "equal lines get numbers from top to bottom, and a problem without one stands for itself", function()
		local list = { finding({ line = 9 }), finding({ line = 2 }), finding({ line = 5, code = "y()" }) }
		P.Report.number(list)
		equal({ list[1].number, list[2].number, list[3].number }, { 2, 1, 1 })
		assert(P.Report.exactKey(list[1]) ~= P.Report.exactKey(list[2]))
		equal(P.Report.key(list[1]), P.Report.key(list[2]))
	end)

	-- Changes
	-- `text` is what the script holds: one letter for each line. Upper case letters are problems.
	local function listOf(text: string, more: any?): { any }
		local item, list = { source = table.concat(string.split(text, ""), "\n") }, {}
		for line = 1, #text do
			local letter = string.sub(text, line, line)
			if string.find(letter, "%u") then
				local one = finding({ script = 1, item = item, line = line, code = letter })
				for key, value in more or {} do one[key] = value end
				table.insert(list, one)
			end
		end
		P.Report.number(list)
		return list
	end
	-- What is said about each problem after these texts, and how many are solved. A text with "!" comes from the button.
	local function follow(texts: { string }): string
		local changes, last = nil :: any, nil :: any
		for _, text in texts do
			local pressed = string.sub(text, 1, 1) == "!"
			last = listOf((string.gsub(text, "!", "")))
			changes = P.Changes.compare(changes, last, function() return false end, pressed)
		end
		local words = {}
		for _, one in last do table.insert(words, one.code .. (if one.change then "=" .. one.change else "")) end
		return `{table.concat(words, " ")} -{#changes.solved}`
	end
	for _, case in {
		{ "nothing is new at first", { "!aBcD" }, "B D -0" },
		{ "what comes is new until the next check", { "!aB", "aBC" }, "B C=new -0" },
		{ "a check takes the marks away", { "!aB", "aBC", "!aBC" }, "B C -0" },
		{ "what goes is solved", { "!aBC", "aB" }, "B -1" },
		{ "a solved problem that returns came back", { "!aBC", "aB", "aBC" }, "B C=back -0" },
		{ "it came back after another check too", { "!aBC", "!aB", "aBC" }, "B C=back -0" },
		{ "a line that is written differently is changed, not new and solved", { "!aBc", "aDc" }, "D=changed -0" },
		{ "a changed one that is changed back is as before", { "!aBc", "aDc", "aBc" }, "B -0" },
		{ "a new one that is changed stays new", { "!ac", "aBc", "aDc" }, "D=new -0" },
		{ "only what is in the text that was written can be a changed one", { "!Babc", "BabD" }, "B D=new -0" },
		{ "two equal lines are two problems", { "!Bab", "BaB" }, "B B=new -0" },
		{ "solving one of two equal lines leaves one", { "!BaB", "aB" }, "B -1" },
		{ "the second of two equal lines can come back", { "!BaB", "Ba", "BaB" }, "B B=back -0" },
	} do
		test("unit", "changes: " .. (case[1] :: string), function() equal(follow(case[2] :: any), case[3]) end)
	end
	test("unit", "changes: a script with another name keeps what is known about its problems", function()
		local changes = P.Changes.compare(nil, listOf("aB"), function() return false end, true)
		local later = listOf("aBC")
		changes = P.Changes.compare(changes, later, function() return false end, false)
		later = listOf("aBC", { where = "A.Renamed" })
		changes = P.Changes.compare(changes, later, function() return false end, false)
		equal({ later[1].change or "", later[2].change, #changes.solved }, { "", "new", 0 })
	end)
	test("unit", "changes: what can't be known right now is neither solved nor back", function()
		local function no() return false end
		local changes = P.Changes.compare(nil, listOf("aBC"), no, true)
		changes = P.Changes.compare(changes, {}, function() return true end, false)
		equal(#changes.solved, 0)
		local later = listOf("aBC")
		changes = P.Changes.compare(changes, later, no, false)
		equal({ later[1].change or "", later[2].change or "", #changes.solved }, { "", "", 0 })
	end)
	test("unit", "problems with one cause are one entry, where the first of them is", function()
		local function missing(where: string): any return finding({ rule = "failing-line", note = "'Config' does not exist here", where = where }) end
		local cause = { where = "A", line = 1, script = 1, code = "local t = {}", says = "'t' has no 'x'" }
		local function because(where: string): any return finding({ rule = "failing-line", where = where, path = { { where = where, line = 5, code = "" }, cause } }) end
		local list = { missing("A"), finding({ rule = "failing-line", where = "B" }), missing("C"), because("D"), because("E"), missing("F"), because("G") }
		local group = P.Report.group(list)[1]
		local shape = {}
		for _, entry in group.entries do
			local names = {}
			for _, place in entry.places do table.insert(names, place.where) end
			table.insert(shape, table.concat(names, ""))
		end
		equal(shape, { "ACF", "B", "DEG" })
		equal({ group.entries[1].isOne, group.entries[2].isOne }, { true, false })
		equal(P.Report.causeText(group.entries[1]), "3 places with the same cause: 'Config' does not exist here")
		equal(group.entries[3].step, cause)
		equal(P.Report.headline(list), "7 problems from 3 causes")
		equal(P.Report.headline({ missing("A"), missing("B") }), "2 problems", "two are shown one by one")
		local text = P.Report.toText(list, 7, 0)
		for _, line in { "- 3 places with the same cause: 'Config' does not exist here\n    - A, line 1: x()", "because of A, line 1: 't' has no 'x'" } do
			assert(string.find(text, line, 1, true), line)
		end
	end)
	test("unit", "broken scripts don't share a cause because Studio says the same about them", function()
		local list = {}
		for index = 1, 4 do list[index] = finding({ rule = "broken-script", note = "Expected 'end'", where = "S" .. index }) end
		equal(P.Report.headline(list), "4 problems")
	end)
	test("unit", "what a broken script makes uncertain is held back, but no hidden code", function()
		local broken = finding({ rule = "broken-script", script = 1 })
		local hidden = finding({ rule = "hidden-code", label = "Hidden code", script = 1 })
		local through = finding({ script = 2, path = { { script = 2, where = "B", line = 1 }, { script = 1, where = "A", line = 4 } } })
		local apart = finding({ script = 3 })
		equal(P.Report.holdBack({ broken, hidden, finding({ script = 1 }), through, apart }), { broken, hidden, apart })
		equal(broken.holds, 2)
		equal(P.Report.holdBack({ through, apart }), { through, apart })
	end)
	test("unit", "what wasn't checked is told by reason, and an empty list says so", function()
		local broken, unread = finding({ rule = "broken-script" }), finding({ rule = "unread-script" })
		local gaps = P.Report.gaps({ { why = "missing", count = 7, places = {} }, { why = "text", count = 1, places = {} }, { why = "something new", count = 1, places = {} } }, { broken, unread, finding({}) })
		local shape = {}
		for _, gap in gaps do table.insert(shape, `{gap.title} {gap.count}`) end
		equal(shape, { "Code that is made while the game runs 1", "Modules that aren't in the game 7", "Scripts that are broken 1", "Scripts that couldn't be read 1" })
		equal(P.Report.gapsText(gaps), "What wasn't checked (10)")
		equal(P.Report.headline({}, gaps), "No problems found in what could be checked")
		equal(P.Report.headline({}, {}), "No problems found")
		assert(string.find(P.Report.toText({}, 1, 0, gaps), "What wasn't checked (10)\n- Code that is made", 1, true))
		equal(P.Report.callsText({ all = 5, open = 0 }), nil)
	end)
	test("unit", "what could be tidied up doesn't count as a problem", function()
		local tidy = finding({ rule = "unused-code", label = "Tidy up", note = "'x' is never used" })
		equal(P.Report.headline({ tidy, tidy, tidy }), "No problems found, 3 to tidy up")
		equal(P.Report.headline({ tidy, finding({}) }), "1 problem, 1 to tidy up")
		equal(#P.Report.group({ tidy, tidy, tidy })[1].entries, 3, "one name in three scripts has no common cause")
	end)
	test("unit", "what is only maybe wrong is counted apart from the problems", function()
		local maybe, tidy = finding({ rule = "missing-function", label = "Maybe" }), finding({ rule = "unused-code", label = "Tidy up" })
		equal(P.Report.headline({ maybe, maybe }), "No problems found, 2 maybe")
		equal(P.Report.headline({ maybe, finding({}), tidy }), "1 problem, 1 maybe, 1 to tidy up")
		equal(P.Report.problems({ maybe, finding({}), tidy }), 1)
		local groups = P.Report.group({ maybe, finding({ rule = "z", label = "May 2027" }) })
		equal({ groups[1].label, groups[2].label }, { "May 2027", "Maybe" })
		equal(P.History.count({ kinds = { Maybe = { ["missing-function"] = 3 }, Bug = { ["failing-line"] = 2 } } } :: any), 2)
	end)
	test("unit", "a simpler way to write something is no fix for a problem", function()
		local simpler, problem = finding({ rule = "simpler-code", label = "Tidy up", fixable = true }), finding({ fixable = true })
		equal(P.Report.solves(simpler), false)
		equal(P.Report.solves(problem), true)
		equal(P.Report.solves(finding({})), false)
		equal(P.Report.matches(simpler, { text = "", new = false, fixable = true }), false)
		equal(P.Report.matches(problem, { text = "", new = false, fixable = true }), true)
		equal(P.Report.advice({ simpler, simpler, finding({}) }).fixable, nil)
	end)
	test("unit", "a long change is shown in part", function()
		local long = string.rep("a\n", 29) .. "a"
		local edits = { { start = 0, ["end"] = #long, old = long, text = "b", line = 3 } }
		local shown = P.Fixes.preview(edits, 5)
		equal(shown, "Line 3: change this\na\na\na\na\na\n... and 25 more lines\nto this\nb")
		equal(P.Fixes.preview(edits), `Line 3: change this\n{long}\nto this\nb`)
	end)
	test("unit", "changes: other settings make nothing new and solve nothing", function()
		local function no() return false end
		local changes = P.Changes.compare(nil, listOf("aBC"), no, true)
		local later = listOf("aBcD")
		changes = P.Changes.compare(changes, later, no, false, true)
		equal({ later[1].change or "", later[2].change or "", #changes.solved }, { "", "", 0 })
		changes = P.Changes.compare(changes, listOf("aBcd"), no, false)
		equal(#changes.solved, 1)
	end)
	test("unit", "changes are told in one line, and nothing if there are none", function()
		local list = { finding({ change = "new" }), finding({ change = "new" }), finding({ change = "back" }), finding({}) }
		equal(P.Report.since(list, 3), "Since the last check: 2 new, 1 came back, 3 solved.")
		equal(P.Report.since({ finding({ change = "changed" }) }, 0), "Since the last check: 1 changed.")
		equal(P.Report.since({ finding({}) }, 0), nil)
	end)
	test("unit", "problems are grouped, most urgent first", function()
		local groups = P.Report.group({ finding({ rule = "a", label = "Check this" }), finding({ rule = "b", label = "Fix this" }), finding({ rule = "a", label = "Check this" }) })
		equal({ groups[1].label, #groups[1].places, groups[2].label, #groups[2].places }, { "Fix this", 1, "Check this", 2 })
	end)
	test("accuracy", "grouping keeps the order of equally urgent problems", function()
		local list = {}
		for index = 1, 30 do table.insert(list, finding({ rule = "r" .. index })) end
		for index, group in P.Report.group(list) do equal(group.places[1].finding.rule, "r" .. index) end
	end)
	test("unit", "a place where three problems meet is pointed out, two are not", function()
		local function make(count)
			local list = {}
			for _ = 1, count do table.insert(list, finding({ path = { { where = "A", line = 1 }, { where = "Bank", line = 3 } } })) end
			return P.Report.group(list)[1].meet
		end
		equal(make(2), nil)
		local meet = make(3)
		equal({ meet.where, meet.line, meet.count }, { "Bank", 3, 3 })
	end)
	test("unit", "search finds every word in any order", function()
		local one = finding({ title = "Endless loop", where = "Workspace.Door" })
		for text, wanted in { ["door loop"] = true, ["LOOP DOOR"] = true, ["door cat"] = false, ["   "] = true, [""] = true } do
			equal(P.Report.matches(one, { text = text, new = false }), wanted, text)
		end
	end)
	test("edge case", "search treats special characters as plain text", function()
		equal(P.Report.matches(finding({ code = "a.b[1] % (c)" }), { text = "[1] % (c)", new = false }), true)
		equal(P.Report.matches(finding({ code = "abc" }), { text = "a.c", new = false }), false)
	end)
	test("unit", "a label filter and the new filter work together", function()
		local one = finding({ label = "Hackable", new = true })
		equal(P.Report.matches(one, { text = "", label = "Hackable", new = true }), true)
		equal(P.Report.matches(one, { text = "", label = "Bug", new = true }), false)
		equal(P.Report.matches(finding({ label = "Hackable", new = false }), { text = "", label = "Hackable", new = true }), false)
	end)
	test("unit", "only what is inside the selection is shown", function()
		local folder, other = Instance.new("Folder"), Instance.new("Folder")
		local inner = Instance.new("Folder")
		inner.Parent = folder
		local one = finding({ target = inner })
		equal(P.Report.matches(one, { text = "", new = false, inside = { folder } }), true, "around it")
		equal(P.Report.matches(one, { text = "", new = false, inside = { inner } }), true, "itself")
		equal(P.Report.matches(one, { text = "", new = false, inside = { other } }), false, "elsewhere")
		equal(P.Report.matches(one, { text = "", new = false, inside = { other, folder } }), true, "one of two")
		equal(P.Report.matches(one, { text = "", new = false, inside = {} }), false, "empty selection")
		equal(P.Report.matches(finding({}), { text = "", new = false, inside = { folder } }), false, "without a target")
	end)
	test("edge case", "a problem without place, code or note can be searched and shown", function()
		local bare = { rule = "r", label = "Bug", title = "T", why = "W", todo = "D" }
		equal(P.Report.matches(bare, { text = "zzz", new = false }), false)
		equal(P.Report.matches(bare, everything), true)
		equal(type(P.Report.toText({ bare }, 1, 0)), "string")
	end)
	test("unit", "labels are counted, most urgent first", function()
		equal(P.Report.count({ finding({}), finding({ label = "Fix this" }), finding({}) }), { { label = "Fix this", count = 1 }, { label = "Bug", count = 2 } })
		equal(P.Report.count({}), {})
	end)
	test("unit", "the summary counts scripts in proper English", function()
		equal(P.Report.summary({}, 1, 0), "Checked 1 script. Nothing found by these checks. That doesn't mean Roblox will agree.")
		equal(P.Report.summary({ finding({}) }, 2, 1), "Checked 2 scripts. 1 likely to cause bugs. 1 script couldn't be read.")
	end)
	test("unit", "the report has the problem, the place, the note and the way through scripts", function()
		local text = P.Report.toText({ finding({ note = "a note", path = { { where = "A.B", line = 1, code = "x()" }, { where = "C", line = 7, code = "y()" } } }) }, 1, 0)
		for _, part in { "BUG: A title", "What to do: Do it.", "- A.B, line 1", "    a note", "    x()", "then C, line 7", "y()" } do
			assert(string.find(text, part, 1, true), "missing: " .. part)
		end
	end)
	test("unit", "reasons are shown as reasons, not as a way through scripts", function()
		local because = {
			{ where = "A.B", line = 9, code = "if c > 100 then" },
			{ where = "A.B", line = 3, code = "local c = 25", says = "'c' is 25 from here on" },
		}
		local list = {}
		for _ = 1, 3 do table.insert(list, finding({ line = 9, path = because })) end
		equal(P.Report.stepText(because[2]), "because of line 3: 'c' is 25 from here on")
		equal(P.Report.group(list)[1].meet, nil, "one fix there solves nothing")
		assert(string.find(P.Report.toText(list, 1, 0), "    because of line 3: 'c' is 25 from here on\n        local c = 25", 1, true))
		local text = P.Report.askAI("a", list[1], function() return "the whole script" end)
		assert(string.find(text, "Why the checker thinks so:\n- line 3, `local c = 25`: 'c' is 25 from here on", 1, true), text)
		assert(not string.find(text, "Then it goes", 1, true) and not string.find(text, "the whole script", 1, true), text)
	end)
	test("unit", "the question for an AI has the code around the problem", function()
		local lines = {}
		for index = 1, 100 do lines[index] = `line{index}()` end
		local text = P.Report.askAI(table.concat(lines, "\n"), finding({ line = 50 }), function() return nil end)
		assert(string.find(text, "Lines 35 to 65", 1, true) and string.find(text, "line50()", 1, true) and not string.find(text, "line66()", 1, true), text)
	end)
	test("edge case", "the question for an AI works at the first and last line, and past the end", function()
		for _, line in { 1, 3, 500 } do
			equal(type(P.Report.askAI("a\nb\nc", finding({ line = line }), function() return nil end)), "string")
		end
	end)
	test("accuracy", "the same problems always give the same report", function()
		local list = {}
		for index = 1, 50 do table.insert(list, finding({ rule = "r" .. index % 7, where = "S" .. index, label = if index % 2 == 0 then "Bug" else "Hackable" })) end
		local first = P.Report.toText(list, 50, 0)
		for _ = 1, 5 do equal(P.Report.toText(list, 50, 0), first) end
	end)
	test("randomized", "no problem is lost or doubled by grouping, for 200 random lists", function()
		local random = Random.new(7)
		local labels = { "Fix this", "Hackable", "Hidden code", "Bug", "Check this", "February 2027", "May 2027", "Maybe", "Tidy up" }
		for _ = 1, 200 do
			local list, seen = {}, {}
			for index = 1, random:NextInteger(0, 40) do
				table.insert(list, finding({ rule = "r" .. random:NextInteger(1, 6), label = labels[random:NextInteger(1, #labels)], line = index }))
			end
			local count = 0
			for _, group in P.Report.group(list) do
				for _, place in group.places do
					assert(not seen[place.finding], "doubled")
					seen[place.finding] = true
					count += 1
				end
			end
			equal(count, #list)
			local total = 0
			for _, entry in P.Report.count(list) do total += entry.count end
			equal(total, #list)
		end
	end)

	-- Settings
	local function store(files: any): any
		return {
			files = files,
			GetSetting = function(_, key) return files[key] end,
			SetSetting = function(_, key, value) files[key] = value end,
		}
	end
	test("persistence", "settings start on, and are remembered", function()
		local disk = store({})
		local first = P.Settings.new(disk, "1")
		equal({ first:get("watch"), first:get("models"), first:get("playtest") }, { true, true, true })
		first:set("watch", false)
		equal(P.Settings.new(disk, "1"):get("watch"), false)
		equal(P.Settings.new(disk, "2"):get("watch"), false, "another game shares the settings")
	end)
	test("persistence", "ignored problems are remembered for each game", function()
		local disk = store({})
		P.Settings.new(disk, "1"):ignore("a")
		equal(P.Settings.new(disk, "1"):isIgnored("a"), true)
		equal(P.Settings.new(disk, "1"):isIgnored("b"), false)
		equal(P.Settings.new(disk, "2"):isIgnored("a"), false)
	end)
	test("persistence", "showing ignored problems again is remembered", function()
		local disk = store({})
		local settings = P.Settings.new(disk, "1")
		settings:ignore("a")
		settings:showIgnored()
		equal(P.Settings.new(disk, "1"):isIgnored("a"), false)
	end)
	test("regression", "ignored code with quotes, dots and line ends can't damage the settings file", function()
		local disk = store({})
		P.Settings.new(disk, "1"):ignore('r|A.B|print("a.b")\n\\')
		for key, value in disk.files do
			assert(not string.find(key, '[."\n\\]'), key)
			for inner in value do assert(not string.find(inner, '[."\n\\]'), inner) end
		end
		equal(P.Settings.new(disk, "1"):isIgnored('r|A.B|print("a.b")\n\\'), true)
	end)
	test("compatibility", "what older versions ignored stays ignored", function()
		equal(P.Settings.new(store({ ChatRuleChecker_Ignored_1 = { ["r|A.B|x()"] = true } }), "1"):isIgnored("r|A.B|x()"), true)
	end)
	test("regression", "damaged saved data gives the standard settings instead of an error", function()
		for _, bad in { "text", 5, true, { 1, 2 }, { watch = "yes", [3] = {} } } :: { any } do
			local settings = P.Settings.new(store({ ChatRuleChecker_Settings = bad, ChatRuleChecker_Ignored_1 = bad }), "1")
			equal(settings:get("watch"), true)
			equal(settings:isIgnored("x"), false)
			settings:ignore("x")
			equal(settings:isIgnored("x"), true)
		end
	end)
	test("failure recovery", "a disk that fails doesn't stop the plugin", function()
		local broken = { GetSetting = function() error("disk") end, SetSetting = function() error("disk") end }
		local settings = P.Settings.new(broken, "1")
		settings:set("watch", false)
		settings:ignore("x")
		equal({ settings:get("watch"), settings:isIgnored("x") }, { false, true })
	end)
	test("invalid input", "unknown settings and wrong types are refused", function()
		local settings = P.Settings.new(store({}), "1")
		equal(pcall(settings.set, settings, "nope", true), false)
		equal(pcall(settings.set, settings, "watch", "yes" :: any), false)
		equal(settings:get("watch"), true)
	end)
	test("randomized", "20,000 similar texts get different codes", function()
		local seen = {}
		for index = 1, 20000 do
			local code = P.Settings.code("rule|Workspace.Part" .. index .. "|x()")
			assert(#code == 16 and not string.find(code, "%X"), code)
			assert(not seen[code], "two texts share " .. code)
			seen[code] = true
		end
	end)

	-- Paths
	test("unit", "a path has every name, and spells out blank ones", function()
		local folder = Instance.new("Folder")
		folder.Name = "  "
		local inner = Instance.new("Folder")
		inner.Name, inner.Parent = "In.ner", folder
		equal(P.Paths.of(inner), "(blank name).In.ner")
	end)
	test("scalability", "a path through 2,000 folders works", function()
		local at = Instance.new("Folder")
		for _ = 1, 2000 do
			local inner = Instance.new("Folder")
			inner.Parent = at
			at = inner
		end
		equal(#string.split(P.Paths.of(at), "."), 2001)
	end)
	test("unit", "a player's copies lead back to the originals", function()
		equal(P.Paths.original("Players.Ann.PlayerGui.Shop.Buy"), "StarterGui.Shop.Buy")
		equal(P.Paths.original("Players.Ann.Backpack.Sword.Hit"), "StarterPack.Sword.Hit")
		equal(P.Paths.original("Players.Ann.PlayerScripts.Sprint"), "StarterPlayer.StarterPlayerScripts.Sprint")
		equal(P.Paths.original("ServerScriptService.Shop"), "ServerScriptService.Shop")
		equal(P.Paths.original(""), "")
	end)

	-- Names
	test("accuracy", "only names of known admin tools count", function()
		for name, wanted in { Adonis_Loader = true, ["Kohl's Admin Infinite"] = true, ["HD Admin"] = true, AdminDoor = false, Shop = false, [""] = false } do
			equal(P.Objects.isAdminTool(name), wanted, name)
			equal(P.Objects.isAdminTool(name), wanted, name .. " the second time")
		end
	end)
	test("accuracy", "only blank names and names of known viruses are odd", function()
		for name, wanted in { ["   "] = true, [""] = true, Vaccine = true, ["Anti-Lag"] = true, Main = false, SpreadShot = false } do
			equal(P.Objects.isSuspiciousName(name), wanted, name)
		end
	end)
	test("unit", "a tool needs a handle only if it says so", function()
		local tool = Instance.new("Tool")
		equal(P.Objects.isToolWithoutHandle(tool), true)
		tool.RequiresHandle = false
		equal(P.Objects.isToolWithoutHandle(tool), false)
		tool.RequiresHandle = true
		local handle = Instance.new("Part")
		handle.Name, handle.Parent = "Handle", tool
		equal(P.Objects.isToolWithoutHandle(tool), false)
	end)

	-- Errors from playtests
	test("unit", "errors in playtests are read, with their script and line", function()
		local event = P.Playtest.readError("ServerScriptService.Shop:12: attempt to index nil with 'Value'", "", nil)
		equal(event, { rule = "test-error", where = "ServerScriptService.Shop", line = 12, note = "attempt to index nil with 'Value'" })
	end)
	test("unit", "errors without a place are found in the trace", function()
		local event = P.Playtest.readError("Out of money", "ReplicatedStorage.Bank, line 7 - function give\nServerScriptService.Shop, line 3", nil)
		equal({ event.where, event.line, event.note }, { "ReplicatedStorage.Bank", 7, "Out of money" })
	end)
	test("accuracy", "errors of plugins and Studio itself are left out", function()
		for _, message in { "user_MyPlugin.rbxmx.Main:5: oops", "cloud_123.Plugin:1: x", "HTTP 403 (Forbidden)", "", ":::", "a:b" } do
			equal(P.Playtest.readError(message, "", nil), nil, message)
		end
	end)
	test("edge case", "a very long error is cut", function()
		equal(#P.Playtest.readError("Workspace.A:1: " .. string.rep("x", 100000), "", nil).note, 300)
	end)

	-- Cleaner
	test("lifecycle", "cleaning up runs everything once, newest first, even if one part fails", function()
		local cleaner, ran = P.Cleaner.new(), {}
		cleaner:add(function() table.insert(ran, 1) end)
		cleaner:add(function() error("broken") end)
		cleaner:add(function() table.insert(ran, 3) end)
		cleaner:clean()
		cleaner:clean()
		equal(ran, { 3, 1 })
	end)

	-- Text that is sent
	test("invalid input", "text that isn't valid is made valid, valid text stays the same", function()
		equal(P.Paths.clean("a\255b"), "a?b")
		equal(P.Paths.clean("caf\u{e9} \u{1F600}"), "caf\u{e9} \u{1F600}")
		equal(P.Paths.clean(""), "")
	end)
	test("randomized", "300 random texts are always valid afterwards, and cleaning twice changes nothing", function()
		local random = Random.new(3)
		for _ = 1, 300 do
			local bytes = {}
			for _ = 1, random:NextInteger(0, 60) do table.insert(bytes, string.char(random:NextInteger(0, 255))) end
			local once = P.Paths.clean(table.concat(bytes))
			assert(utf8.len(once), "still not valid")
			equal(P.Paths.clean(once), once)
		end
	end)

	-- Fixes
	test("unit", "edits are put in from any order, and only where the old text is", function()
		local edits = { { start = 6, ["end"] = 7, old = "c", text = "C!", line = 1 }, { start = 0, ["end"] = 0, old = "", text = "> ", line = 1 } }
		equal(P.Fixes.apply("a b x\nc d", edits), "> a b x\nC! d")
		equal(P.Fixes.apply("a b xc d", edits), nil)
		equal(P.Fixes.apply("abc", {}), "abc")
	end)
	test("invalid input", "edits that overlap, run past the end or lie about their length are refused", function()
		for _, edits in {
			{ { start = 0, ["end"] = 2, old = "ab", text = "x", line = 1 }, { start = 1, ["end"] = 3, old = "bc", text = "y", line = 1 } },
			{ { start = 2, ["end"] = 9, old = "c", text = "x", line = 1 } },
			{ { start = 9, ["end"] = 9, old = "", text = "x", line = 1 } },
		} do
			equal(P.Fixes.apply("abc", edits :: any), nil)
		end
	end)
	test("unit", "a preview says what is added and what is changed", function()
		equal(P.Fixes.preview({ { start = 0, ["end"] = 0, old = "", text = " new()\n", line = 3 }, { start = 5, ["end"] = 6, old = "5", text = "60", line = 4 } }), "Line 3: add this\nnew()\n\nLine 4: change this\n5\nto this\n60")
	end)

	-- Search words
	test("unit", "a minus leaves something out, and quotes keep words together", function()
		local one = finding({ title = "Endless loop", where = "Workspace.Door", code = "while true do" })
		for text, wanted in {
			["loop -door"] = false, ["loop -window"] = true, ['"true do"'] = true, ['"do true"'] = false, ['-"true do"'] = false,
			["-"] = true, ['"'] = true, ['"endless'] = true, ["--"] = true,
		} do
			equal(P.Report.matches(one, { text = text, new = false }), wanted, text)
		end
	end)

	-- Saved searches and moving settings
	local view = { name = 'a "b" \\ c', text = 'a "b" \\ c\n.', labels = { "Bug" }, new = true, fixable = false }
	test("persistence", "saved searches with any text come back the same, and don't damage the file", function()
		local disk = store({})
		P.Settings.new(disk, "1"):saveView(view)
		local function look(value)
			if type(value) == "table" then
				for key, inner in value do look(key) look(inner) end
			elseif type(value) == "string" then
				assert(not string.find(value, '["\n\\]'), value)
			end
		end
		look(disk.files)
		equal(P.Settings.new(disk, "2").views, { view })
	end)
	test("edge case", "saving the same search twice keeps one, and there is a limit", function()
		local settings = P.Settings.new(store({}), "1")
		settings:saveView(view)
		settings:saveView(view)
		equal(#settings.views, 1)
		for index = 1, 50 do settings:saveView({ name = "n" .. index, text = "", labels = {}, new = false, fixable = false }) end
		equal(#settings.views, 20)
		equal(settings.views[20].name, "n50")
	end)
	test("persistence", "exported settings can be imported, and add to what is ignored", function()
		local first, second = P.Settings.new(store({}), "1"), P.Settings.new(store({}), "1")
		first:set("watch", false)
		first:turnOff("odd-name", true)
		first:saveView(view)
		first:ignore("a")
		second:ignore("b")
		equal(second:import(first:export()), true)
		equal({ second:get("watch"), second:get("models"), second:isOff("odd-name"), second:isIgnored("a"), second:isIgnored("b") }, { false, true, true, true, true })
		equal(second.views, { view })
		equal(second:import("  \n" .. first:export() .. "\n"), true, "with space around it")
	end)
	test("invalid input", "damaged exports are refused completely, or only their good parts are used", function()
		local settings = P.Settings.new(store({}), "1")
		for _, text in { "", "x", "null", "[]", "{}", '{"chatRuleChecker":3}', '{"chatRuleChecker":0}', '{"chatRuleChecker":"2"}', string.rep("[", 5000) } do equal(settings:import(text), false, text) end
		equal(settings:import('{"chatRuleChecker":1,"values":{"watch":"no","models":false,"evil":true},"off":[5,"odd-name","../x"],"views":[1,{"name":5}],"ignored":["zz",7]}'), true)
		equal({ settings:get("watch"), settings:get("models"), settings:isOff("odd-name"), #settings.views }, { true, false, true, 0 })
	end)

	local GAME = { profile = "team", rules = { { label = "Bug", ["in"] = 'A."b"\\', show = false } } }
	test("persistence", "what is set for a game stays in that game, and doesn't damage the file", function()
		local disk = store({})
		local first = P.Settings.new(disk, "1")
		equal(first:gameText(), nil)
		first:setGame(GAME)
		equal(P.Settings.new(disk, "1").game, GAME)
		equal(P.Settings.new(disk, "2").game, {}, "another game")
		first:setGame({})
		equal(P.Settings.new(disk, "1"):gameText(), nil)
		for _, bad in { 5, "x", { game = 5 }, { game = "%7b" }, { game = "%5" } } :: { any } do
			equal(P.Settings.new(store({ ChatRuleChecker_Game_1 = bad }), "1").game, {})
		end
	end)
	test("persistence", "the settings of a game go along, with the limits for playtests, and can be taken back", function()
		local first, second = P.Settings.new(store({}), "1"), P.Settings.new(store({}), "1")
		first:setGame(GAME)
		first:setPlan({ limits = { memory = 2000 }, markOn = "Round" })
		second:setPlan({ limits = { frame = 20 }, markOn = "Mine" })
		second:ignore("b")
		local before = second:keep()
		equal(second:import(first:export()), true)
		equal(second.game, GAME)
		equal(second.plan, { limits = { memory = 2000 }, markOn = "Mine" })
		second:restore(before)
		equal({ second.game, second.plan, second:isIgnored("b") }, { {}, { limits = { frame = 20 }, markOn = "Mine" }, true })
		-- A text from before there was anything for a game says nothing about it.
		first:import('{"chatRuleChecker":1,"values":{"watch":false}}')
		equal({ first.game, first.plan.limits, first:get("watch") }, { GAME, { memory = 2000 }, false })
	end)
	test("unit", "own order comes before the usual one, and the label stays", function()
		local groups = P.Report.group({ finding({ rule = "a", order = "last", label = "Fix this" }), finding({ rule = "b" }), finding({ rule = "c", label = "Your rule", order = "first" }), finding({ rule = "b", order = "first" }) })
		local seen = {}
		for index, group in groups do seen[index] = `{group.places[1].finding.rule} {group.label} {group.order}` end
		equal(seen, { `b {finding({}).label} first`, "c Your rule first", `b {finding({}).label} nil`, "a Fix this last" })
	end)
	test("unit", "folders to hide something in", function()
		local places = {}
		for index, where in { "A.B.C", "A.B.D", "A.X", "A.*.Y", "Workspace" } do places[index] = { where = where } end
		equal(P.Report.folders(places, 5), { "A.B", "A" })
		equal(P.Report.folders(places, 1), { "A.B" })
	end)

	-- Where to start
	test("unit", "the advice picks the most useful first step", function()
		local broken = finding({ rule = "broken-script", where = "A.Half", line = 7 })
		local hidden = finding({ rule = "hidden-code", label = "Hidden code", where = "A.Car" })
		local easy = finding({ fixable = true })
		equal(P.Report.advice({}), nil)
		equal(P.Report.advice({ finding({}) }), nil, "one problem needs no advice")
		equal(P.Report.advice({ finding({}), hidden, broken }).place.finding, broken)
		equal(P.Report.advice({ finding({}), easy, easy, hidden }).place.finding, hidden)
		equal(P.Report.advice({ finding({}), easy, easy }).fixable, true)
		equal(P.Report.advice({ finding({}), finding({ rule = "s", label = "Hackable", where = "A.Shop" }) }).place.where, "A.Shop")
	end)
end
