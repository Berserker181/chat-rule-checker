-- How the problems of a game develop: a short summary of each day. It only makes and reads the summaries, and Settings
-- keeps them on this computer. It uses Report.exactKey, like the list of problems and the one of ignored ones.

local Report = require("./Report")

local History = {}

-- The oldest days make room.
local MOST_DAYS = 40
-- Of what came and went on one day, and of the problems to compare the next check with.
local MOST_NAMED, MOST_LAST = 40, 600
-- Of what the person called wrong.
local MOST_WRONG = 50
-- From when on a difference between two days gets a sentence: this many, and this part of all.
local MANY, PART = 5, 0.25
local MANY_SCRIPTS = 5

-- One problem. `code` is its name as a short code.
export type Named = { code: string, rule: string, where: string, back: boolean? }
-- `kinds` counts the problems by label, and `rules` counts them for each label by rule. `left` says how many were too
-- many to be named. `isOther` means that settings or the checker changed on that day.
export type Day = {
	day: string,
	scripts: number,
	kinds: { [string]: { [string]: number } },
	came: { Named },
	went: { Named },
	left: { came: number, went: number },
	isOther: boolean?,
}
export type Wrong = { title: string, rule: string, label: string, code: string, version: string }
-- `last` is what the newest check found, and `ways` says with which settings.
export type History = { days: { Day }, titles: { [string]: string }, last: { Named }?, ways: string, wrong: { Wrong } }

function History.new(): History
	return { days = {}, titles = {}, last = nil, ways = "", wrong = {} }
end

local function listOf(value: any, read: (any) -> any?): { any }
	local list = {}
	for _, one in if type(value) == "table" then value else {} do
		table.insert(list, read(one)) -- Nothing is inserted for nil.
	end
	return list
end
local function readNamed(value: any): Named?
	if type(value) ~= "table" or type(value.code) ~= "string" or type(value.rule) ~= "string" or type(value.where) ~= "string" then
		return nil
	end
	return { code = value.code, rule = value.rule, where = value.where, back = if value.back == true then true else nil }
end
local function readDay(value: any): Day?
	if type(value) ~= "table" or type(value.day) ~= "string" or not string.find(value.day, "^%d%d%d%d%-%d%d%-%d%d$") then
		return nil
	end
	local kinds = {}
	for label, rules in if type(value.kinds) == "table" then value.kinds else {} do
		kinds[label] = {}
		for rule, count in if type(rules) == "table" then rules else {} do
			kinds[label][rule] = tonumber(count)
		end
	end
	local left = if type(value.left) == "table" then value.left else {}
	return {
		day = value.day, scripts = tonumber(value.scripts) or 0, kinds = kinds, came = listOf(value.came, readNamed), went = listOf(value.went, readNamed),
		left = { came = tonumber(left.came) or 0, went = tonumber(left.went) or 0 }, isOther = if value.isOther == true then true else nil,
	}
end
-- Makes a history of what was saved. What is damaged is left out.
function History.read(value: any): History
	local new = History.new()
	if type(value) ~= "table" then
		return new
	end
	new.days = listOf(value.days, readDay)
	table.sort(new.days, function(one, other)
		return one.day < other.day
	end)
	for rule, title in if type(value.titles) == "table" then value.titles else {} do
		if type(rule) == "string" and type(title) == "string" then
			new.titles[rule] = title
		end
	end
	new.last = if type(value.last) == "table" then listOf(value.last, readNamed) else nil
	new.ways = if type(value.ways) == "string" then value.ways else ""
	new.wrong = listOf(value.wrong, function(one)
		if type(one) ~= "table" then
			return nil
		end
		local function text(name: string): string
			return if type(one[name]) == "string" then one[name] else ""
		end
		return { title = text("title"), rule = text("rule"), label = text("label"), code = text("code"), version = text("version") }
	end)
	return new
end

-- The summary of this day. If the clock was set back, the days still are in the right order.
local function dayOf(history: History, day: string): Day
	local at = 1
	for index, one in history.days do
		if one.day == day then
			return one
		elseif one.day < day then
			at = index + 1
		end
	end
	local new: Day = { day = day, scripts = 0, kinds = {}, came = {}, went = {}, left = { came = 0, went = 0 } }
	table.insert(history.days, at, new)
	if #history.days > MOST_DAYS then
		-- Not the new one, even if it is the oldest.
		table.remove(history.days, if at == 1 then 2 else 1)
	end
	return new
end

local function indexOf(list: { Named }, code: string): number?
	for index, one in list do
		if one.code == code then
			return index
		end
	end
	return nil
end

-- Notes something as come or gone. What came and went on the same day is neither.
local function note(day: Day, came: boolean, one: Named)
	local list, other = if came then day.came else day.went, if came then day.went else day.came
	local index = indexOf(other, one.code)
	if index then
		table.remove(other, index)
	elseif #list < MOST_NAMED then
		table.insert(list, one)
	elseif came then
		day.left.came += 1
	else
		day.left.went += 1
	end
end

-- Takes over what a check found. `isHidden` says what the person doesn't want to see, and `ways` stands for the settings
-- and the version: with others, what comes and goes says nothing about the game.
function History.add(history: History, day: string, findings: { any }, scripts: number, isHidden: (any) -> boolean, ways: string, codeOf: (string) -> string)
	local today = dayOf(history, day)
	today.scripts, today.kinds = scripts, {}
	local last: { Named }, isThere, broken = {}, {}, {}
	local hidden: { [string]: boolean } = {}
	for _, finding in findings do
		history.titles[finding.rule] = finding.title
		local isOut = isHidden(finding)
		if not isOut then
			local rules = today.kinds[finding.label] or {}
			today.kinds[finding.label] = rules
			rules[finding.rule] = (rules[finding.rule] or 0) + 1
		end
		if finding.label ~= "Tidy up" then
			local where = Report.placeText(finding)
			local code = codeOf(Report.exactKey(finding))
			hidden[code], isThere[code] = isOut, true
			table.insert(last, { code = code, rule = finding.rule, where = where })
			if finding.rule == "broken-script" then
				broken[finding.where] = true
			end
		end
	end
	local before = history.last
	-- Nobody knows what became of a problem in a script that can't be read right now.
	for _, one in before or {} do
		if not isThere[one.code] and broken[string.match(one.where, "^(.*), line %d+$") or one.where] then
			isThere[one.code] = true
			table.insert(last, one)
		end
	end
	if before and history.ways ~= ways then
		today.isOther = true
	elseif before and #before < MOST_LAST and #last < MOST_LAST then
		local wasThere = {}
		for _, one in before do
			wasThere[one.code] = true
			if not isThere[one.code] then
				note(today, false, one)
			end
		end
		for _, one in last do
			if not wasThere[one.code] and not hidden[one.code] then
				local isBack = false
				for _, other in history.days do
					isBack = isBack or (other ~= today and indexOf(other.went, one.code) ~= nil)
				end
				note(today, true, { code = one.code, rule = one.rule, where = one.where, back = if isBack then true else nil })
			end
		end
	end
	history.last, history.ways = table.move(last, 1, math.min(#last, MOST_LAST), 1, {}), ways
end

-- The person says that this problem is none.
function History.addWrong(history: History, finding: any, version: string)
	table.insert(history.wrong, { title = finding.title, rule = finding.rule, label = finding.label, code = finding.code or "", version = version })
	if #history.wrong > MOST_WRONG then
		table.remove(history.wrong, 1)
	end
end

-- What was called wrong, as text for whoever makes the checker.
function History.wrongText(history: History): string
	local lines = {}
	for index, one in history.wrong do
		table.insert(lines, `{index}. {one.label}: {one.title} ({one.rule}, {one.version})`)
		if one.code ~= "" then
			table.insert(lines, "   " .. one.code)
		end
	end
	return table.concat(lines, "\n")
end

function History.count(day: Day): number
	local count = 0
	for label, rules in day.kinds do
		for _, one in if Report.isProblem(label) then rules else {} do
			count += one
		end
	end
	return count
end

local function moreOrFewer(by: number): string
	return `{math.abs(by)} {if by > 0 then "more" else "fewer"}`
end

-- What is behind a large difference to the day before, or nil if there is none.
function History.reason(history: History, index: number): string?
	local day, before = history.days[index], history.days[index - 1]
	if not before then
		return nil
	end
	local by = History.count(day) - History.count(before)
	if math.abs(by) < math.max(MANY, PART * History.count(before)) then
		return nil
	end
	local change: { [string]: number } = {}
	for sign, one in { [1] = day, [-1] = before } :: { [number]: Day } do
		for label, rules in one.kinds do
			for rule, count in if Report.isProblem(label) then rules else {} do
				change[rule] = (change[rule] or 0) + sign * count
			end
		end
	end
	local most: string? = nil
	for rule, count in change do
		local other = if most then change[most] else 0
		if count * by > 0 and (math.abs(count) > math.abs(other) or (count == other and rule < (most :: string))) then
			most = rule
		end
	end
	local parts = { `{moreOrFewer(by)} than on {before.day}.` }
	if most then
		table.insert(parts, `Most of it is "{history.titles[most] or most}": {moreOrFewer(change[most])}.`)
	end
	local scripts = day.scripts - before.scripts
	if math.abs(scripts) >= math.max(MANY_SCRIPTS, PART * before.scripts) then
		table.insert(parts, `The game has {moreOrFewer(scripts)} scripts.`)
	end
	if day.isOther then
		table.insert(parts, "Other settings or a newer checker can be the reason too.")
	end
	return table.concat(parts, " ")
end

return History
