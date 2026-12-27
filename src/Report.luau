-- Turns findings into groups, a one-line summary, plain text and a question for an AI.

local Paths = require("./Paths")

local Report = {}

-- Most urgent first, with how the summary counts them, and what they mean.
local LABELS = {
	{ name = "Fix this", count = "to fix", meaning = "Looks like something Roblox's written chat rules don't allow." },
	{ name = "Hackable", count = "hackable", meaning = "A cheater could probably abuse this." },
	{ name = "Hidden code", count = "with hidden code", meaning = "Code that is hard to see or loads from somewhere else, which back doors often do." },
	{ name = "Bug", count = "likely to cause bugs", meaning = "Likely to break your game or lose players' progress." },
	{ name = "Check this", count = "to check", meaning = "Might be a problem. You need to look." },
	{ name = "February 2027", count = "to change by February 2027", meaning = "May break when Roblox changes R15 avatars on February 18, 2027." },
	{ name = "May 2027", count = "to change by May 2027", meaning = "Roblox lists it as unsupported in the new chat system." },
	{ name = "Maybe", count = "only maybe a problem", meaning = "Only a hint. In public projects, the checks behind it were wrong more often than right." },
	{ name = "Your rule", count = "against your own rules", meaning = "A rule, a limit or a description that you wrote for this game says so. Nothing else is wrong with it." },
	{ name = "Tidy up", count = "to tidy up", meaning = "No mistake, but the script would be clearer without it. You asked for these in Settings." },
}
local MANY = 3
local LINES_AROUND, STEP_LINES_AROUND = 15, 8
local ORDER = {}
for index, label in LABELS do
	ORDER[label.name] = index
end

Report.LABELS = LABELS
function Report.meaning(label: string): string
	return LABELS[ORDER[label]].meaning
end

-- `twin` is more than 1 if something of the same kind and name is in the same place, and comes first.
export type Place = { where: string?, line: number?, twin: number?, target: any, finding: any }
-- `meet` is one line where many of the problems in a group come together.
export type Meet = { where: string, line: number, twin: number?, count: number, target: any }
-- What a group shows, one below the other: a place, or many places with one cause. `step` is a line that is the cause,
-- and `note` what all of them say.
export type Entry = { key: string, places: { Place }, isOne: boolean, step: any, note: string? }
export type Group = { key: string, label: string, title: string, why: string, todo: string, places: { Place }, entries: { Entry }, meet: Meet?, order: string? }

-- In a big game, twenty problems can all pass through one function. Fixing it there is far less work.
local function findMeet(places: { Place }): Meet?
	local count: { [string]: Meet } = {}
	local best: Meet? = nil
	for _, place in places do
		local path = place.finding.path
		local step = if path then path[#path] else nil
		-- A line that only explains a problem isn't the place to solve it.
		if step and not step.says then
			local key = `{step.where}|{step.twin}|{step.line}`
			local meet = count[key] or { where = step.where, line = step.line, twin = step.twin, count = 0, target = step.target }
			count[key] = meet
			meet.count += 1
			if meet.count >= MANY and (not best or meet.count > best.count) then
				best = meet
			end
		end
	end
	return best
end

-- The cause of a problem, if others can have the same: a key, the line that is the cause, and words that all share.
local function causeOf(finding): (string?, any, string?)
	for _, step in finding.path or {} do
		if step.says then
			return `{step.where}|{step.twin}|{step.line}|{step.says}`, step, nil
		end
	end
	if finding.rule == "missing-function" then
		return finding.why, nil, nil -- It names the function and its script.
	elseif finding.rule ~= "broken-script" and finding.rule ~= "unused-code" and (finding.note or "") ~= "" then
		return finding.note, nil, finding.note -- Such as a name that is nowhere.
	end
	return nil, nil, nil
end

-- Puts places with the same cause together, where the first of them is.
local function toEntries(places: { Place }): { Entry }
	local count: { [string]: number } = {}
	local causes = {}
	for index, place in places do
		local key = causeOf(place.finding)
		if key then
			causes[index] = key
			count[key] = (count[key] or 0) + 1
		end
	end
	local entries: { Entry }, byCause: { [string]: Entry } = {}, {}
	for index, place in places do
		local cause = causes[index]
		if not cause or count[cause] < MANY then
			table.insert(entries, { key = Report.exactKey(place.finding), places = { place }, isOne = false, step = nil, note = nil })
			continue
		end
		local entry = byCause[cause]
		if not entry then
			local _, step, note = causeOf(place.finding)
			entry = { key = cause, places = {}, isOne = true, step = step, note = note }
			byCause[cause] = entry
			table.insert(entries, entry)
		end
		table.insert(entry.places, place)
	end
	return entries
end

-- What many places with one cause have in common, in words.
function Report.causeText(entry: Entry): string
	return `{#entry.places} places with the same cause` .. (if entry.note then `: {entry.note}` else ". One change may solve them all.")
end

-- A place in words. Two scripts can have the same name in the same place, and then the later ones say which they are.
function Report.placeText(place: any): string
	local text = place.where or "?"
	if place.line then
		text ..= `, line {place.line}`
	end
	return if (place.twin or 1) > 1 then `{text} (number {place.twin} with this name)` else text
end

function Report.meetText(meet: Meet): string
	return `{meet.count} of these meet at {Report.placeText(meet)}. Look there first: one fix there may solve them all.`
end

-- Problems with the same reason and the same advice belong together.
function Report.groupKey(finding): string
	return finding.rule .. finding.why .. finding.todo .. (finding.order or "")
end

-- What a person moved to the start or the end of the list stays recognizable.
local RANKS = { first = -1, last = 1 }
local function rankOf(group: Group): number
	return RANKS[group.order or ""] or 0
end
function Report.orderText(group: Group): string?
	return if group.order then `Your settings put this {group.order}.` else nil
end

-- What the settings of the person hide of what matters most, or nil. `hidden` is from the program.
function Report.hiddenText(hidden: { { what: string, count: number } }): string?
	local parts = {}
	for _, one in hidden do
		table.insert(parts, if one.count > 0 then `{one.count} under "{one.what}"` else `"{one.what}" (nothing there now)`)
	end
	return if #parts > 0 then `Your settings hide {table.concat(parts, ", ")}. Settings can show it again.` else nil
end

-- Several parts of the page need the same groups, and with thousands of problems they take a while.
local lastFindings, lastGroups = setmetatable({}, { __mode = "v" }) :: any, {} :: { Group }

-- Most urgent kinds first, and what is new first in each kind. The same list gives the same groups again.
function Report.group(findings): { Group }
	if lastFindings.list == findings then
		return lastGroups
	end
	local groups: { Group } = {}
	local byKey: { [string]: Group } = {}
	for _, finding in findings do
		local key = Report.groupKey(finding)
		local group = byKey[key]
		if not group then
			group = { key = key, label = finding.label, title = finding.title, why = finding.why, todo = finding.todo, places = {}, entries = {}, meet = nil, order = finding.order }
			byKey[key] = group
			table.insert(groups, group)
		end
		table.insert(group.places, { where = finding.where, line = finding.line, twin = finding.twin, target = finding.target, finding = finding })
	end
	local position = {}
	for index, group in groups do
		position[group] = index
		local new, old = {}, {}
		for _, place in group.places do
			table.insert(if place.finding.new then new else old, place)
		end
		group.entries = toEntries(table.move(old, 1, #old, #new + 1, new))
		group.places = {}
		for _, entry in group.entries do
			table.move(entry.places, 1, #entry.places, #group.places + 1, group.places)
		end
		group.meet = findMeet(group.places)
	end
	table.sort(groups, function(a, b)
		if rankOf(a) ~= rankOf(b) then
			return rankOf(a) < rankOf(b)
		elseif ORDER[a.label] ~= ORDER[b.label] then
			return ORDER[a.label] < ORDER[b.label]
		end
		return position[a] < position[b]
	end)
	lastFindings.list, lastGroups = findings, groups
	return groups
end

-- Names a finding in a way that survives edits elsewhere in the script, so it can be ignored for good.
function Report.key(finding): string
	local key = `{finding.rule}|{finding.where or ""}|{finding.code or (if finding.measured then finding.measured.name else "")}`
	-- Without this, ignoring a problem in one script would also hide it in another one with the same name.
	return if (finding.twin or 1) > 1 then `{key}|#{finding.twin}` else key
end

-- Numbers the problems that have the same key, such as two equal lines in one script, from top to bottom.
function Report.number(findings)
	local order = table.create(#findings)
	for index in findings do
		order[index] = index
	end
	table.sort(order, function(one, other)
		local first, second = findings[one].line or 0, findings[other].line or 0
		return if first ~= second then first < second else one < other
	end)
	local count: { [string]: number } = {}
	for _, index in order do
		local key = Report.key(findings[index])
		count[key] = (count[key] or 0) + 1
		findings[index].number = count[key]
		findings[index].name = `{key}|={count[key]}`
	end
end

-- The same as the key, but for one of several equal ones.
function Report.exactKey(finding): string
	return finding.name or `{Report.key(finding)}|={finding.number or 1}`
end

local CHANGES = { new = "NEW: ", back = "CAME BACK: ", changed = "CHANGED: " }
-- What stands before the place of a problem that wasn't there at the last check, or not like this.
function Report.changeText(finding): string
	return CHANGES[finding.change] or ""
end

-- What happened since the person pressed the button, or nil if nothing did. `solved` is how many problems are gone.
function Report.since(findings, solved: number): string?
	local count = { new = 0, back = 0, changed = 0 }
	for _, finding in findings do
		if finding.change then
			count[finding.change] += 1
		end
	end
	local parts = {}
	for _, part in { { count.new, "new" }, { count.back, "came back" }, { solved, "solved" }, { count.changed, "changed" } } :: { any } do
		if part[1] > 0 then
			table.insert(parts, `{part[1]} {part[2]}`)
		end
	end
	return if #parts > 0 then `Since the last check: {table.concat(parts, ", ")}.` else nil
end

-- Leaves out what can't be judged until a broken script is mended, and notes at that script how much it is. Hidden code
-- stays: a script can be broken on purpose.
function Report.holdBack(findings): { any }
	local broken: { [any]: any } = {}
	for _, finding in findings do
		if finding.rule == "broken-script" and finding.script then
			finding.holds = 0
			broken[finding.script] = broken[finding.script] or finding
		end
	end
	if next(broken) == nil then
		return findings
	end
	local left = {}
	for _, finding in findings do
		local waitsFor = nil
		if finding.rule ~= "broken-script" and finding.label ~= "Hidden code" then
			waitsFor = broken[finding.script]
			for _, step in finding.path or {} do
				waitsFor = waitsFor or broken[step.script]
			end
		end
		if waitsFor then
			waitsFor.holds += 1
		else
			table.insert(left, finding)
		end
	end
	return left
end

function Report.holdsText(count: number): string
	return `{count} more {if count == 1 then "problem has" else "problems have"} to do with this script. {if count == 1 then "It comes" else "They come"} back to the list when it can be read again.`
end

-- Which findings to show. `text` is looked for in everything a person can read about a finding. `labels` and
-- `label` both have to fit, if they are there. `only` is one script.
-- Whether it has a fix for something that is wrong. What could only be written in a simpler way has a new text too, but
-- nobody should change that together with real problems.
function Report.solves(finding: any): boolean
	return finding.fixable == true and finding.label ~= "Tidy up"
end

export type Filter = { text: string, label: string?, labels: { string }?, inside: { Instance }?, only: Instance?, new: boolean, fixable: boolean? }

-- Searches that are always there.
Report.PRESETS = {
	{ name = "Security", text = "", labels = { "Hackable", "Hidden code" }, new = false, fixable = false },
	{ name = "Roblox rules", text = "", labels = { "Fix this", "Check this", "February 2027", "May 2027" }, new = false, fixable = false },
	{ name = "Broken things", text = "", labels = { "Bug" }, new = false, fixable = false },
}

-- "door -shop "wait for"" has three parts. A part with a minus must not be there. Quotes keep words together.
local lastSearch, lastParts = "", {} :: { { text: string, isOut: boolean } }
local function readSearch(text: string): { { text: string, isOut: boolean } }
	if text == lastSearch then
		return lastParts -- The same search is used for every finding.
	end
	local parts, at = {}, 1
	while true do
		local start = string.find(text, "%S", at)
		if not start then
			break
		end
		at = start
		local isOut = string.sub(text, at, at) == "-"
		if isOut then
			at += 1
		end
		local part
		if string.sub(text, at, at) == '"' then
			local close = string.find(text, '"', at + 1, true) or #text + 1
			part = string.sub(text, at + 1, close - 1)
			at = close + 1
		else
			part = string.match(text, "^%S*", at) or ""
			at += #part
		end
		if part ~= "" then
			table.insert(parts, { text = string.lower(part), isOut = isOut })
		end
	end
	lastSearch, lastParts = text, parts
	return parts
end

function Report.matches(finding, filter: Filter): boolean
	if filter.label and finding.label ~= filter.label then
		return false
	end
	if filter.labels and #filter.labels > 0 and not table.find(filter.labels, finding.label) then
		return false
	end
	if (filter.new and not finding.new) or (filter.fixable and not Report.solves(finding)) or (filter.only and finding.target ~= filter.only) then
		return false
	end
	if filter.inside then
		local found = false
		for _, object in filter.inside do
			found = found or (finding.target ~= nil and (finding.target == object or finding.target:IsDescendantOf(object)))
		end
		if not found then
			return false
		end
	end
	local parts = readSearch(filter.text)
	if #parts == 0 then
		return true
	end
	-- Every part has to be somewhere, in any order.
	local all = string.lower(table.concat({ finding.title, finding.why, finding.label, finding.where or "", finding.code or "", finding.note or "" }, "\n"))
	for _, part in parts do
		if (string.find(all, part.text, 1, true) ~= nil) == part.isOut then
			return false
		end
	end
	return true
end

-- What to do first, when there is more than one problem. `place` can be opened, `fixable` means all that have a fix.
export type Advice = { text: string, place: Place?, fixable: boolean? }
function Report.advice(findings): Advice?
	if #findings < 2 then
		return nil
	end
	local function start(finding, why: string): Advice
		local place = { where = finding.where, line = finding.line, twin = finding.twin, target = finding.target, finding = finding }
		return { text = `Start here: {Report.placeText(place)}. {why}`, place = place }
	end
	local fixable = 0
	for _, finding in findings do
		if finding.rule == "broken-script" then
			return start(finding, "Nothing in this script runs until this is fixed.")
		end
		fixable += if Report.solves(finding) then 1 else 0
	end
	local groups = Report.group(findings)
	for _, group in groups do
		if group.label == "Hidden code" then
			return start(group.places[1].finding, "Hidden code can change everything else, so look at it first.")
		end
	end
	if fixable > 1 then
		return { text = `Start here: {fixable} problems can be fixed for you.`, fixable = true }
	end
	for _, group in groups do
		if group.meet then
			local meet = group.meet
			return { text = `Start here: {Report.placeText(meet)}. {meet.count} problems meet there, so one fix may solve them all.`, place = { where = meet.where, line = meet.line, twin = meet.twin, target = meet.target, finding = group.places[1].finding } }
		end
	end
	return start(groups[1].places[1].finding, groups[1].title .. ".")
end

-- How many findings have each label, with the most urgent label first.
function Report.count(findings): { { label: string, count: number } }
	local count, list = {}, {}
	for _, finding in findings do
		count[finding.label] = (count[finding.label] or 0) + 1
	end
	for _, label in LABELS do
		if count[label.name] then
			table.insert(list, { label = label.name, count = count[label.name] })
		end
	end
	return list
end

-- Whether it counts as a problem. What is only maybe wrong or could be tidied up is counted apart.
function Report.isProblem(label: string): boolean
	return label ~= "Maybe" and label ~= "Tidy up"
end

-- How many problems there are.
function Report.problems(findings): number
	local count = 0
	for _, finding in findings do
		count += if Report.isProblem(finding.label) then 1 else 0
	end
	return count
end

-- How many problems there are, in a few words. Many of them can have one cause.
-- `gaps` is what Report.gaps gave.
function Report.headline(findings, gaps: { Gap }?): string
	local problems, maybe, tidy, causes = 0, 0, 0, 0
	for _, group in Report.group(findings) do
		if group.label == "Tidy up" then
			tidy += #group.places
		elseif group.label == "Maybe" then
			maybe += #group.places
		else
			problems += #group.places
			causes += #group.entries
		end
	end
	local text = `{problems} {if problems == 1 then "problem" else "problems"}`
	if problems == 0 then
		text = if gaps and #gaps > 0 then "No problems found in what could be checked" else "No problems found"
	elseif causes < problems then
		text ..= ` from {causes} {if causes == 1 then "cause" else "causes"}`
	end
	if maybe > 0 then
		text ..= `, {maybe} maybe`
	end
	return if tidy > 0 then `{text}, {tidy} to tidy up` else text
end

-- What a person should know about their own settings when they look at the list, or nil.
function Report.ownText(own: any, hidden: { { what: string, count: number } }): string?
	local parts = {}
	if own and #own.problems > 0 then
		table.insert(parts, "What you set for this game has a mistake, so none of it is used. Settings says where.")
	end
	table.insert(parts, Report.hiddenText(hidden))
	if own and #own.notes > 0 then
		table.insert(parts, `Settings has {if #own.notes == 1 then "a note" else `{#own.notes} notes`} about your own rules.`)
	end
	return if #parts > 0 then table.concat(parts, " ") else nil
end

-- The folders that these places are in, the one with the most first, as the settings name them.
function Report.folders(places: { Place }, most: number): { string }
	local count: { [string]: number }, list = {}, {}
	for _, place in places do
		local folder = string.match(place.where or "", "^(.*)%.[^.]*$")
		-- A star has a meaning of its own in the settings.
		if folder and not string.find(folder, "*", 1, true) then
			if not count[folder] then
				table.insert(list, folder)
			end
			count[folder] = (count[folder] or 0) + 1
		end
	end
	table.sort(list, function(one, other)
		return if count[one] ~= count[other] then count[one] > count[other] else one < other
	end)
	return table.move(list, 1, math.min(#list, most), 1, {})
end

-- What couldn't be looked into, for one reason. Not all places have to be in the list.
export type Gap = { title: string, why: string, count: number, places: { any } }
local GAPS = {
	{ why = "text", title = "Code that is made while the game runs", says = "loadstring turns a text into code. Nobody can check that text before it is there." },
	{ why = "asset", title = "Things from Roblox's website", says = "They are loaded while the game runs. What is inside them isn't checked." },
	{ why = "picked", title = "Modules that are picked while the game runs", says = "The modules in your game are checked, but not what these lines do with them." },
	{ why = "missing", title = "Modules that aren't in the game", says = "There is no script at that place. What is done with them isn't checked." },
	{ why = "several", title = "Modules with a name that several scripts have", says = "The checker can't tell which one is meant. What is done with them is only checked in part." },
	{ why = "broken-script", title = "Scripts that are broken", says = "Only simple things are checked in them until they can be read." },
	{ why = "unread-script", title = "Scripts that couldn't be read", says = "Nothing in them was checked." },
}

-- What wasn't checked, in plain words. `given` is from the program, and `findings` is everything that was found.
function Report.gaps(given: { any }, findings): { Gap }
	local byWhy: { [string]: { count: number, places: { any } } } = {}
	for _, gap in given do
		byWhy[gap.why] = gap
	end
	for _, finding in findings do
		if finding.rule == "broken-script" or finding.rule == "unread-script" then
			local gap = byWhy[finding.rule] or { count = 0, places = {} }
			byWhy[finding.rule] = gap
			gap.count += 1
			table.insert(gap.places, finding)
		end
	end
	local gaps: { Gap } = {}
	for _, known in GAPS do
		local gap = byWhy[known.why]
		if gap then
			table.insert(gaps, { title = known.title, why = known.says, count = gap.count, places = gap.places })
		end
	end
	return gaps
end

function Report.gapsText(gaps: { Gap }): string
	local count = 0
	for _, gap in gaps do
		count += gap.count
	end
	return `What wasn't checked ({count})`
end

-- How far the calls in the scripts can be followed, or nil if there is nothing to say.
function Report.callsText(calls: { all: number, open: number }): string?
	return if calls.open > 0 then `For {calls.open} of {calls.all} calls nobody can say before the game runs which function they start, for example because other code hands it over. A problem that goes through one of them can be missed.` else nil
end

-- For somebody who knows more, or wants to look something up.
function Report.technical(group: Group): string
	local finding = group.places[1].finding
	return `Name of this check: {finding.rule}. Certainty: {finding.sure or "unknown"}. Places: {#group.places}, causes: {#group.entries}.`
end

-- How sure the checker is, in words.
local SURE = {
	sure = "The checker is sure about this.",
	likely = "This is likely, but there can be a good reason for it that the checker doesn't see.",
	look = "The checker can't tell if this is a problem in your game. You need to look.",
}
function Report.sureText(finding): string?
	return SURE[finding.sure]
end

local function checked(scripts: number): string
	return `Checked {scripts} {if scripts == 1 then "script" else "scripts"}. `
end
local function notRead(unread: number): string
	return if unread > 0 then ` {unread} {if unread == 1 then "script" else "scripts"} couldn't be read.` else ""
end

-- What was checked. The window shows how many problems of each kind there are on its buttons.
function Report.coverage(findings, scripts: number, unread: number): string
	return if #findings == 0 then Report.summary(findings, scripts, unread) else checked(scripts) .. string.gsub(notRead(unread), "^ ", "")
end

function Report.summary(findings, scripts: number, unread: number): string
	local text = checked(scripts)
	if #findings == 0 then
		text ..= "Nothing found by these checks. That doesn't mean Roblox will agree."
	else
		local parts = {}
		for _, entry in Report.count(findings) do
			table.insert(parts, `{entry.count} {LABELS[ORDER[entry.label]].count}`)
		end
		text ..= table.concat(parts, ", ") .. "."
	end
	return text .. notRead(unread)
end

-- A step is either a place that the problem passes through, or a line that says why it is there. `script` is the number
-- of the script with the problem.
function Report.stepText(step, script: number?): string
	return if step.says then `because of {if step.script == script then `line {step.line}` else Report.placeText(step)}: {step.says}` else "then " .. Report.placeText(step)
end

-- How a number of a playtest was measured, so that the person can check it.
function Report.measuredText(measured: any): string
	return table.concat({
		`How it was measured: {measured.how}`,
		`For how long: {measured.lasted}`,
		`Expected: {measured.expected}`,
		`Seen: {measured.seen}`,
		`Possible reasons: {table.concat(measured.reasons, "; ")}`,
		`To see more: {measured.tool}`,
	}, "\n")
end

local function playtestLength(seconds: number): string
	return if seconds < 120 then `{math.round(seconds)} seconds` else `{math.round(seconds / 60)} minutes`
end

function Report.playtestTitle(playtest: any): string
	return `Your last playtest: {playtestLength(playtest.seconds)}`
end

-- What is different from the playtest before, one line each. Nothing if there was none.
function Report.comparison(playtest: any): { string }
	local comparison, lines = playtest.comparison, {}
	if not comparison then
		return lines
	end
	if comparison.why then
		return { `It can't be compared with the one before. {comparison.why}` }
	end
	for _, part in { { "Solved", comparison.solved }, { "New", comparison.new } } do
		for _, text in part[2] do
			table.insert(lines, `{part[1]}: {text}`)
		end
	end
	for _, text in comparison.changed do
		table.insert(lines, text)
	end
	if #lines == 0 then
		table.insert(lines, "About the same as the one before.")
	end
	return lines
end

local ANSWERS = {
	expected = "It rose, and then stopped.",
	short = "Short peaks.",
	steady = "Steady.",
	suspicious = "It keeps growing.",
	["too little to say"] = "Too little to say how it goes on.",
}
local function amount(value: number, unit: string?): string
	local text = if math.abs(value) >= 100 or value % 1 == 0 then string.format("%.0f", value) else string.format("%.1f", value)
	text = string.gsub(text, "(%d)(%d%d%d)$", "%1,%2")
	return if unit and unit ~= "" then `{text} {unit}` else text
end

-- The numbers of one side of a playtest, one line each.
function Report.seriesText(series: any): string
	local title = string.upper(string.sub(series.title, 1, 1)) .. string.sub(series.title, 2)
	if series.answer == "not measured" then
		return `{title}: not measured. Studio didn't tell it.`
	end
	return `{title}: usually {amount(series.usual, series.unit)}, at most {amount(series.high, series.unit)}. {ANSWERS[series.answer] or ""}`
end

function Report.slowText(slow: any): string
	local what, line = slow.name, if slow.line > 0 then `, line {slow.line}` else ""
	if what == "" and slow.line == 1 then
		-- Studio tells the same about what is outside of all functions and about a function without a name in line 1.
		what = "outside of functions"
		if slow.source and not string.find(string.match(slow.source, "^[^\n]*") :: string, "function%s*[%(<]") then
			line = ""
		else
			what ..= ", or a function without a name"
		end
	elseif what == "" then
		what = "a function without a name"
	end
	return `{math.round(slow.share * 100)}%: {what}, {Paths.original(slow.script)}{line}`
end

function Report.toText(findings, scripts: number, unread: number, gaps: { Gap }?): string
	local lines = { "Chat Rule Checker", Report.summary(findings, scripts, unread), "" }
	for _, group in Report.group(findings) do
		table.insert(lines, `{string.upper(group.label)}: {group.title}`)
		table.insert(lines, group.why)
		if group.order then
			table.insert(lines, Report.orderText(group) :: string)
		end
		table.insert(lines, "What to do: " .. group.todo)
		if group.meet then
			table.insert(lines, Report.meetText(group.meet))
		end
		for _, entry in group.entries do
			if entry.isOne then
				table.insert(lines, "- " .. Report.causeText(entry))
				if entry.step then
					table.insert(lines, "    " .. Report.stepText(entry.step))
					table.insert(lines, "        " .. entry.step.code)
				end
				for _, place in entry.places do
					table.insert(lines, `    - {Report.placeText(place)}: {place.finding.code or ""}`)
				end
				continue
			end
			local place = entry.places[1]
			local finding = place.finding
			table.insert(lines, "- " .. Report.placeText(place))
			local measured = if finding.measured then string.gsub(Report.measuredText(finding.measured), "\n", "\n    ") else ""
			for _, text in { finding.note or "", measured, finding.code or "", if (finding.holds or 0) > 0 then Report.holdsText(finding.holds) else "" } do
				if text ~= "" then
					table.insert(lines, "    " .. text)
				end
			end
			for index, step in finding.path or {} do
				if index > 1 then
					table.insert(lines, "    " .. Report.stepText(step, finding.script))
					table.insert(lines, "        " .. step.code)
				end
			end
		end
		table.insert(lines, "")
	end
	if gaps and #gaps > 0 then
		table.insert(lines, Report.gapsText(gaps))
		for _, gap in gaps do
			table.insert(lines, `- {gap.title}: {gap.count}. {gap.why}`)
		end
		table.insert(lines, "")
	end
	table.insert(lines, "This tool reads your scripts and can miss things. It can't tell you how Roblox will judge your game.")
	return table.concat(lines, "\n")
end

local function excerpt(source: string, line: number, around: number): string
	local lines = string.split(source, "\n")
	local first, last = math.max(1, line - around), math.min(#lines, line + around)
	return `Lines {first} to {last}:\n\`\`\`lua\n{table.concat(lines, "\n", first, last)}\n\`\`\``
end

-- A question about one problem. `sourceOf` gives the text of a script that the problem passes through.
function Report.askAI(source: string, finding, sourceOf: (any) -> string?): string
	local line = finding.line or 1
	-- The AI can only judge a problem that travels if it sees every script on the way.
	local way, reasons = "", ""
	for index, step in finding.path or {} do
		if step.says then
			reasons ..= `\n- line {step.line}, \`{step.code}\`: {step.says}`
		end
		local text = if index > 1 and not step.says then sourceOf(step) else nil
		if text then
			way ..= `\n\nThen it goes to {Report.placeText(step)}:\n{step.code}\n{excerpt(text, step.line, STEP_LINES_AROUND)}`
		end
	end
	return table.concat({
		"I'm making a Roblox game and I'm a beginner. A checker found a possible problem in my code.",
		"",
		`Script: {Report.placeText({ where = finding.where, line = line, twin = finding.twin })}`,
		`Problem: {finding.title}` .. (if finding.note then ` ({finding.note})` else ""),
		finding.why .. (if reasons ~= "" then "\nWhy the checker thinks so:" .. reasons else ""),
		`Suggested fix: {finding.todo}`,
		"",
		excerpt(source, line, LINES_AROUND) .. way,
		"",
		"Explain the cause before changing anything. If this isn't really a problem, tell me why.",
		"If it is, show me the smallest change that fixes it, and tell me how to test it in Studio.",
	}, "\n")
end

return Report
