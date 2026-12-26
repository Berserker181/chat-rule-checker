-- Compares each list of problems with the ones before: what is new, what came back, what is only written differently
-- now, and what is solved. It goes by Report.exactKey, the same name that ignoring a problem uses.

local Report = require("./Report")

local Changes = {}

-- How many names are remembered, for what comes back later.
local MOST_SEEN = 20000

-- What is known about one problem. `origin` is its name at the last check, if it was there then.
type Record = { finding: any, change: string?, origin: string? }
export type Changes = {
	records: { [string]: Record }, -- What is there now, by name.
	base: { [string]: any }, -- What was there when the person pressed the button.
	seen: { [string]: boolean }, -- Everything that was ever there.
	count: number, -- How many of these.
	solved: { any }, -- What was in `base` and is gone.
}

-- The lines that are different in two texts: from where, and up to where in each. Everything around them is the same.
local function difference(old: string, new: string): (number, number, number)
	local before, after = string.split(old, "\n"), string.split(new, "\n")
	local first, last = 1, 0
	local most = math.min(#before, #after)
	while first <= most and before[first] == after[first] do
		first += 1
	end
	while last <= most - first and before[#before - last] == after[#after - last] do
		last += 1
	end
	return first, #before - last, #after - last
end

-- Something is the same problem in other words if its own line was written again, or if only its script has another name.
local function pair(gone: { Record }, came: { any }, join: (Record, any) -> ())
	local byPlace: { [any]: { [string]: { Record } } } = {}
	local function placeOf(finding: any): any
		return finding.script or finding.target or ""
	end
	local function byLine(one: any, other: any): boolean
		return (one.line or 0) < (other.line or 0)
	end
	table.sort(gone, function(one, other)
		return byLine(one.finding, other.finding)
	end)
	table.sort(came, byLine)
	for _, record in gone do
		local place = placeOf(record.finding)
		byPlace[place] = byPlace[place] or {}
		byPlace[place][record.finding.rule] = byPlace[place][record.finding.rule] or {}
		table.insert(byPlace[place][record.finding.rule], record)
	end
	local lastOld, lastNew, first, oldEnd, newEnd = nil, nil, 0, 0, 0
	local function isSame(old: any, new: any): boolean
		if not old.item or not new.item then
			return old.item == new.item -- Not about a text, and it is the same thing in the game.
		elseif old.item.source == new.item.source then
			return old.line == new.line and old.code == new.code
		end
		-- Mostly many problems of the same two texts.
		if old.item ~= lastOld or new.item ~= lastNew then
			lastOld, lastNew = old.item, new.item
			first, oldEnd, newEnd = difference(old.item.source, new.item.source)
		end
		local before, after = old.line or 0, new.line or 0
		return before >= first and before <= oldEnd and after >= first and after <= newEnd
	end
	for _, finding in came do
		local list = (byPlace[placeOf(finding)] or {})[finding.rule] or {}
		for index, record in list do
			if isSame(record.finding, finding) then
				table.remove(list, index)
				join(record, finding)
				break
			end
		end
	end
end

-- Compares the list with `old`, and sets the `change` of each finding: "new", "back", "changed" or nothing. `isOpen`
-- tells whether nobody can know right now if a problem that
-- is missing is still there. `pressed` means that the person asked for this check, so the marks from before go away. `isOther`
-- means that the settings are other ones, so what comes and goes says nothing about the game.
function Changes.compare(old: Changes?, list: { any }, isOpen: (any) -> boolean, pressed: boolean, isOther: boolean?): Changes
	local before: { [string]: Record } = if old then old.records else {}
	local base: { [string]: any } = if old then old.base else {}
	local seen, count = if old then old.seen else {}, if old then old.count else 0
	if pressed then
		local fresh: { [string]: Record } = {}
		base = {}
		for key, record in before do
			fresh[key], base[key] = { finding = record.finding, origin = key }, record.finding
		end
		before = fresh
	end
	local records: { [string]: Record } = {}
	local came = {}
	for _, finding in list do
		local key = Report.exactKey(finding)
		local known = before[key]
		if not old then
			records[key], base[key] = { finding = finding, origin = key }, finding
		elseif known then
			records[key] = { finding = finding, change = known.change, origin = known.origin }
		else
			table.insert(came, finding)
		end
	end
	local gone = {}
	for key, record in before do
		if records[key] then
			continue
		elseif isOpen(record.finding) then
			records[key] = record
		else
			table.insert(gone, record)
		end
	end
	if isOther then
		for _, record in gone do
			if record.origin then
				base[record.origin] = nil
			end
		end
		for _, finding in came do
			local key = Report.exactKey(finding)
			base[key], records[key] = finding, { finding = finding, origin = key }
		end
		gone, came = {}, {}
	end
	if #came > 0 then
		pair(gone, came, function(record, finding)
			local key = Report.exactKey(finding)
			local isRenamed = finding.item == nil or finding.item.source == record.finding.item.source
			local change: string? = record.change or (if isRenamed then nil else "changed")
			if change == "changed" and record.origin == key then
				change = nil -- As it was at the last check.
			end
			records[key] = { finding = finding, change = change, origin = record.origin }
		end)
		-- What was in a script that nobody could read then isn't new. It was only out of sight.
		local wasBroken: { [any]: boolean } = {}
		for _, finding in base do
			if finding.rule == "broken-script" and finding.script then
				wasBroken[finding.script] = true
			end
		end
		for _, finding in came do
			local key = Report.exactKey(finding)
			if records[key] then
				continue
			elseif not base[key] and not seen[key] and wasBroken[finding.script] then
				base[key] = finding
				records[key] = { finding = finding, origin = key }
			else
				records[key] = { finding = finding, change = if seen[key] then "back" else "new", origin = if base[key] then key else nil }
			end
		end
	end
	if count > MOST_SEEN then
		seen, count = {}, 0
	end
	local isThere: { [string]: boolean } = {}
	for key, record in records do
		record.finding.change = record.change
		record.finding.new = record.change == "new" or record.change == "back"
		if record.origin then
			isThere[record.origin] = true
		end
		if not seen[key] then
			seen[key] = true
			count += 1
		end
	end
	local solved = {}
	for key, finding in base do
		if not isThere[key] then
			table.insert(solved, finding)
		end
	end
	return { records = records, base = base, seen = seen, count = count, solved = solved }
end

return Changes
