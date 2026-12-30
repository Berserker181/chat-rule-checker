--!optimize 2
-- Chat Rule Checker. Free and open source (MIT OR Apache-2.0). It only changes a script when you press Apply.

local CleanerModule = (function()
-- Remembers what has to be undone when the plugin stops, and undoes it in the opposite order.

local Cleaner = {}
Cleaner.__index = Cleaner

type Cleaner = typeof(setmetatable({} :: { work: { () -> () } }, Cleaner))

function Cleaner.new(): Cleaner
	return setmetatable({ work = {} }, Cleaner)
end

function Cleaner.add(self: Cleaner, work: () -> ())
	table.insert(self.work, work)
end

function Cleaner.listen(self: Cleaner, signal: any, handler: (...any) -> ())
	local connection = signal:Connect(handler)
	self:add(function()
		connection:Disconnect()
	end)
end

function Cleaner.clean(self: Cleaner)
	-- One failure must not keep the rest from being cleaned up.
	while #self.work > 0 do
		pcall(table.remove(self.work) :: () -> ())
	end
end

return Cleaner
end)()

local PathsModule = (function()
-- Names for things in the game, as people see them in the Explorer.

local Paths = {}

-- Only valid text can be sent. Old scripts sometimes hold other bytes, mostly in comments.
function Paths.clean(text: string): string
	return if utf8.len(text) then text else (string.gsub(text, "[\128-\255]", "?"))
end

-- The checker program puts these names together in the same way (sharp-luau/src/server/snapshot.rs).
-- A blank name would be invisible on screen, so it is spelled out.
function Paths.of(object: Instance): string
	local names, at = {}, object :: Instance?
	while at and at ~= game do
		table.insert(names, 1, if string.find(at.Name, "%S") then Paths.clean(at.Name) else "(blank name)")
		at = at.Parent
	end
	return table.concat(names, ".")
end

-- The same for many objects at once: what is in one folder shares the name of it. It doesn't see a folder that gets
-- another name or place later on, so make a new one for each look.
function Paths.finder(): (Instance) -> string
	local known: { [Instance]: string } = {}
	local function find(object: Instance): string
		local name = if string.find(object.Name, "%S") then Paths.clean(object.Name) else "(blank name)"
		local parent = object.Parent
		if not parent or parent == game then
			return name
		end
		local path = known[parent]
		if not path then
			path = find(parent)
			known[parent] = path
		end
		return `{path}.{name}`
	end
	return find
end

-- While the game runs, a player has copies of what is in the Starter folders. This gives the original's path.
function Paths.original(path: string): string
	for from, to in {
		["^Players%.[^.]+%.PlayerGui%."] = "StarterGui.",
		["^Players%.[^.]+%.Backpack%."] = "StarterPack.",
		["^Players%.[^.]+%.PlayerScripts%."] = "StarterPlayer.StarterPlayerScripts.",
	} do
		local original, count = string.gsub(path, from, to)
		if count > 0 then
			return original
		end
	end
	return path
end

return Paths
end)()

local ProgramModule = (function()
-- Talks to the checker program (sharp-luau), which runs next to Studio on the same computer.
-- It says what it needs and what it answers in sharp-luau/src/server.rs.

local HttpService = game:GetService("HttpService")

local Paths = PathsModule

local Program = {}

-- Studio refuses the address written as numbers.
local ADDRESS = "http://localhost:34910"
-- The way of talking. The program knows older ones too, but this plugin only knows this one: opening the program is
-- what installs the plugin, so the program is never the older one for long.
local PROTOCOL = 4
-- Studio refuses requests over 1 MB. Quotes and line ends take twice the space once they're packed.
local LARGEST_REQUEST, USUAL_BATCH = 1_000_000, 400_000
-- What is said about a script or a folder, apart from its text.
local USUAL_ENTRY = 300

Program.NOT_RUNNING = "The checker program isn't running. Open ChatRuleChecker, the program you downloaded, then press Check my game again. If Studio asks whether this plugin may use localhost, allow it: that is your own computer."

-- The program doesn't know this check. It was opened again, or other games needed the room.
Program.RESTARTED = "The checker program was restarted. Check your game again."
-- What the program knows isn't what this plugin thinks it knows, for example because a request came too late.
Program.OUT_OF_STEP = "The plugin and the checker program lost track of each other. Check your game again."
local OLD_PROGRAM = "The checker program is older than this plugin. Open the newest ChatRuleChecker, then press Check my game again."

-- How many seconds went by for requests without a good answer. On Windows, each try can take two.
Program.waited = 0

-- What the program is told about a script, or about something around it. See Tree.
type Entry = { id: number, name: string, class: string, text: number?, source: string? }
-- Something the plugin noticed by itself. `object` is its place in the session's list of objects.
type Item = { rule: string, where: string, object: number?, script: number?, line: number?, note: string? }

-- Sends one request. Stops with an error in plain words if there is no good answer.
local function ask(path: string, body: string): any
	local started = os.clock()
	local ok, response = pcall(function()
		return HttpService:RequestAsync({
			Url = ADDRESS .. path,
			Method = "POST",
			Headers = { ["Content-Type"] = "application/json", ["X-Sharp-Luau"] = "1" },
			Body = body,
		})
	end)
	if not ok or not response.Success then
		Program.waited += os.clock() - started
	end
	if not ok then
		local problem = tostring(response)
		error(if string.find(problem, "ConnectFail", 1, true) then Program.NOT_RUNNING else `{Program.NOT_RUNNING} (Studio said: {problem})`, 0)
	end
	local read, answer = pcall(function()
		return HttpService:JSONDecode(response.Body)
	end)
	if not read or type(answer) ~= "table" then
		error("Something else than the checker program answered. Is another program using port 34910?", 0)
	end
	if response.StatusCode == 410 then
		error(Program.RESTARTED, 0)
	elseif response.StatusCode == 409 then
		error(Program.OUT_OF_STEP, 0)
	elseif path == "/start" and response.StatusCode == 400 and not answer.newest then
		-- Programs from before protocol 4 only say that something doesn't fit, not who is old.
		error(OLD_PROGRAM, 0)
	end
	if not response.Success then
		error(tostring(answer.error), 0)
	end
	return answer
end

-- Whether it helps to send everything again.
function Program.isLost(problem: any): boolean
	return problem == Program.RESTARTED or problem == Program.OUT_OF_STEP
end

-- A name that this window makes up for itself. Studio gives none, and a game that isn't published has no number either.
local window = HttpService:GenerateGUID(false)

-- When this process of Studio started, in milliseconds by two clocks. A playtest runs in the same process as the
-- window that started it, so both find the same, and that is the only thing they have in common.
local LOOKS = 5
local function process(): { start: number, clock: number }
	local starts, clocks = {}, {}
	for index = 1, LOOKS do
		-- The three clocks can't be read at the same moment, but the middle one of a few tries is close.
		local clock, elapsed, now = os.clock(), elapsedTime(), DateTime.now().UnixTimestampMillis
		starts[index], clocks[index] = now - elapsed * 1000, (clock - elapsed) * 1000
	end
	table.sort(starts)
	table.sort(clocks)
	return { start = math.round(starts[LOOKS // 2 + 1]), clock = math.round(clocks[LOOKS // 2 + 1]) }
end

function Program.start(): string
	local place = { id = tostring(game.PlaceId), name = Paths.clean(game.Name) }
	return ask("/start", HttpService:JSONEncode({ protocol = PROTOCOL, oldest = PROTOCOL, window = window, process = process(), place = place })).check
end

-- Sends what changed, in as few requests as possible. `revision` is the number of this change.
-- Returns the scripts that are too large to send.
function Program.send(check: string, revision: number, scripts: { Entry }, objects: { Entry }, remove: { number }, progress: ((number) -> ())?): { Entry }
	local refused: { any } = {}
	local function send(name: string, batch: { any })
		local request: any = { check = check, revision = revision, scripts = {} }
		request[name] = batch
		local body = HttpService:JSONEncode(request)
		if #body <= LARGEST_REQUEST then
			ask("/scripts", body)
		elseif #batch == 1 then
			table.insert(refused, batch[1])
		else
			local half = #batch // 2
			send(name, table.move(batch, 1, half, 1, {}))
			send(name, table.move(batch, half + 1, #batch, 1, {}))
		end
	end
	local function sendAll(name: string, all: { any }, told: ((number) -> ())?)
		local batch: { any }, size = {}, 0
		for index, entry in all do
			table.insert(batch, entry)
			size += if type(entry) == "number" then 10 else #(entry.source or "") + USUAL_ENTRY
			if size >= USUAL_BATCH or index == #all then
				send(name, batch)
				batch, size = {}, 0
				if told then
					told(index)
				end
			end
		end
	end
	sendAll("remove", remove)
	sendAll("objects", objects)
	sendAll("scripts", scripts, progress)
	return refused
end

-- What a check can do besides the usual. `interpreter` is how much the program may work out: "off", "fast", "balanced" or
-- "deep". With `ways`, the answer also has the ways to things in the game that the scripts write: see Ways. With `hints`
-- it has what could be tidied up. `settings` is the text with what is set for this game. An older program doesn't know
-- some of these and leaves them out.
type Wishes = { interpreter: string, ways: boolean, hints: boolean, settings: string? }
-- What the settings of the game did. `places` are those of which the rules of the person have to know everything, and
-- `hidden` counts what they hide of the things that matter most.
type Own = { problems: { string }, notes: { string }, places: { string }, hidden: { { what: string, count: number } } }
type Answer = { scripts: number, findings: { any }, ways: { any }?, gaps: { any }?, calls: { all: number, open: number }?, own: Own? }

-- Checks what was sent. `revision` and `count`, the number of scripts, say what the answer has to be about. `complete` are
-- the places of which everything was sent.
function Program.check(check: string, revision: number, count: number, numbers: { string }, items: { Item }, wishes: Wishes, complete: { string }): Answer
	local answer = ask("/check", HttpService:JSONEncode({
		check = check, revision = revision, count = count, numbers = numbers, items = items,
		interpreter = wishes.interpreter, ways = wishes.ways, hints = wishes.hints, gaps = true,
		settings = wishes.settings, complete = if wishes.settings then complete else nil,
	}))
	if answer.check ~= check or answer.revision ~= revision then
		error(Program.OUT_OF_STEP, 0)
	end
	return answer
end

-- What the program says about a text with settings: whether it is `good`, and if not, the `problems`. If it is, `words` say
-- what is set for the game and by whom, `changes` what is different from the `old` settings, and `text` is the same with
-- lines that a person can read.
type Word = { says: string, from: string, rule: number? }
type Opinion = { good: boolean, problems: { string }, words: { Word }, changes: { string }, text: string }
function Program.settings(text: string, old: string?): Opinion
	return ask("/settings", HttpService:JSONEncode({ text = Paths.clean(text), old = old }))
end

-- Settings with a first description of what a module gives and takes, as a text.
function Program.describe(check: string, revision: number, script: number): string
	return ask("/describe", HttpService:JSONEncode({ check = check, revision = revision, script = script })).text
end

-- One of the questions about the whole game that was checked: "/find", "/around", "/uses", "/impact", "/rename" or "/tidy".
-- sharp-luau/src/server/questions.rs says what each one takes and answers.
function Program.question(check: string, revision: number, count: number, path: string, question: { [string]: any }): any
	local body = table.clone(question)
	body.check, body.revision, body.count = check, revision, count
	return ask(path, HttpService:JSONEncode(body))
end

-- Forgets a whole check. The program only has room for a few.
function Program.finish(check: string)
	ask("/finish", HttpService:JSONEncode({ check = check }))
end

-- During a playtest the plugin runs a second time, inside the running game. The program carries its news to the
-- plugin in the window where the game is made.
-- News has a number, so that nothing is told twice when an answer got lost. `left` says how many pieces of each kind
-- were too many so far.
local sender = HttpService:GenerateGUID(false)
-- `looks` are measurements, if the person wants them.
function Program.report(events: { any }, left: { [string]: number }, looks: { any })
	ask("/report", HttpService:JSONEncode({ process = process(), sender = sender, at = os.time(), events = events, left = left, looks = looks }))
end

-- What the playtests of this window told, what they had to leave out, how much more there is that could also be from
-- another window, and what was measured. That is compared with the `limits` of the person and with `past` playtests.
function Program.reports(limits: { [string]: number }, past: { any }): ({ any }, { any }, number, any)
	local answer = ask("/reports", HttpService:JSONEncode({ window = window, process = process(), limits = limits, past = past }))
	return answer.events, answer.left or {}, answer.unclear, answer.playtest
end

-- Tries the fixes of these findings. Returns whether each one solves its problem without causing another, in any script,
-- and what speaks against it, as the end of a sentence.
function Program.tryFixes(check: string, revision: number, findings: { number }): ({ boolean }, { string })
	local answer = ask("/fix", HttpService:JSONEncode({ check = check, revision = revision, findings = findings }))
	return answer.good, answer.why or {}
end

return Program
end)()

local FixesModule = (function()
-- The changes that fix a problem. The checker program says what to change, and this makes the new text itself, so
-- that what is written is exactly what was shown.

local Fixes = {}

-- `start` and `end` are where the old text begins and ends, in bytes, counted from 0.
type Edit = { start: number, ["end"]: number, old: string, text: string, line: number }

-- Returns the fixed text, or nil if the edits don't fit this text.
function Fixes.apply(source: string, edits: { Edit }): string?
	local ordered = table.clone(edits)
	table.sort(ordered, function(a, b)
		return a.start < b.start
	end)
	local parts, done = {}, 0
	for _, edit in ordered do
		if edit.start < done or edit.start > #source or string.sub(source, edit.start + 1, edit["end"]) ~= edit.old or edit["end"] ~= edit.start + #edit.old then
			return nil
		end
		table.insert(parts, string.sub(source, done + 1, edit.start))
		table.insert(parts, edit.text)
		done = edit["end"]
	end
	table.insert(parts, string.sub(source, done + 1))
	return table.concat(parts)
end

local function trim(text: string): string
	return (string.gsub(text, "^%s*(.-)%s*$", "%1"))
end

-- The first lines, and how many more there are.
local function cut(text: string, most: number): string
	local lines = string.split(text, "\n")
	if #lines <= most + 1 then
		return text
	end
	return `{table.concat(lines, "\n", 1, most)}\n... and {#lines - most} more lines`
end

-- The same changes in words. With `most`, long ones are shown up to that line.
function Fixes.preview(edits: { Edit }, most: number?): string
	local parts = {}
	for _, edit in edits do
		local text, old = trim(edit.text), edit.old
		if most then
			text, old = cut(text, most), cut(old, most)
		end
		table.insert(parts, if edit.old == "" then `Line {edit.line}: add this\n{text}` else `Line {edit.line}: change this\n{old}\nto this\n{text}`)
	end
	return table.concat(parts, "\n\n")
end

return Fixes
end)()

local ReportModule = (function()
-- Turns findings into groups, a one-line summary, plain text and a question for an AI.

local Paths = PathsModule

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
	{ name = "Maybe", count = "only maybe a problem", meaning = "Only a hint. In public projects, the checks behind it were wrong too often to be sure." },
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
type Place = { where: string?, line: number?, twin: number?, target: any, finding: any }
-- `meet` is one line where many of the problems in a group come together.
type Meet = { where: string, line: number, twin: number?, count: number, target: any }
-- What a group shows, one below the other: a place, or many places with one cause. `step` is a line that is the cause,
-- and `note` what all of them say.
type Entry = { key: string, places: { Place }, isOne: boolean, step: any, note: string? }
type Group = { key: string, label: string, title: string, why: string, todo: string, places: { Place }, entries: { Entry }, meet: Meet?, order: string? }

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

type Filter = { text: string, label: string?, labels: { string }?, inside: { Instance }?, only: Instance?, new: boolean, fixable: boolean? }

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
type Advice = { text: string, place: Place?, fixable: boolean? }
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
type Gap = { title: string, why: string, count: number, places: { any } }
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
end)()

local ChangesModule = (function()
-- Compares each list of problems with the ones before: what is new, what came back, what is only written differently
-- now, and what is solved. It goes by Report.exactKey, the same name that ignoring a problem uses.

local Report = ReportModule

local Changes = {}

-- How many names are remembered, for what comes back later.
local MOST_SEEN = 20000

-- What is known about one problem. `origin` is its name at the last check, if it was there then.
type Record = { finding: any, change: string?, origin: string? }
type Changes = {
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
end)()

local HistoryModule = (function()
-- How the problems of a game develop: a short summary of each day. It only makes and reads the summaries, and Settings
-- keeps them on this computer. It uses Report.exactKey, like the list of problems and the one of ignored ones.

local Report = ReportModule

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
type Named = { code: string, rule: string, where: string, back: boolean? }
-- `kinds` counts the problems by label, and `rules` counts them for each label by rule. `left` says how many were too
-- many to be named. `isOther` means that settings or the checker changed on that day.
type Day = {
	day: string,
	scripts: number,
	kinds: { [string]: { [string]: number } },
	came: { Named },
	went: { Named },
	left: { came: number, went: number },
	isOther: boolean?,
}
type Wrong = { title: string, rule: string, label: string, code: string, version: string }
-- `last` is what the newest check found, and `ways` says with which settings.
type History = { days: { Day }, titles: { [string]: string }, last: { Named }?, ways: string, wrong: { Wrong } }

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
end)()

local SettingsModule = (function()
-- What the plugin remembers after Studio is closed. Everything that is read is checked first, because the file can be damaged, and other versions of the plugin write to it too.

local HttpService = game:GetService("HttpService")

local History = HistoryModule

local Settings = {}
Settings.__index = Settings

local KEY = "ChatRuleChecker_Settings"
local OFF_KEY, VIEWS_KEY = "ChatRuleChecker_Off", "ChatRuleChecker_Views"
local MOST_VIEWS, LONGEST_TEXT = 20, 200
-- Playtests to compare with, of one game. The oldest one makes room.
local MOST_PLAYTESTS, LONGEST_PLAYTEST = 8, 20000
-- Of the summaries of all days. Usually it is far less.
local LONGEST_HISTORY = 400000
-- Goes up when older versions could no longer read what `export` makes. The first one had nothing about the game itself.
local FORMAT = 2
local OLDEST_FORMAT = 1
local DEFAULTS = {
	watch = true, -- Check again by itself when a script changes.
	models = true, -- Look at models as they are added.
	playtest = true, -- Collect errors and wrong spawns during a playtest.
	textSize = "Normal", -- One of CHOICES.
	tips = true, -- Explain buttons when the mouse rests on them.
	motion = true, -- Let things on the page move.
	filters = false, -- Show all ways to filter.
	evaluate = true, -- Let the checker program work out safe calculations.
	names = false, -- Look for names in scripts that lead nowhere in the game.
	depth = "Balanced", -- How much of that. One of CHOICES.
	measure = false, -- Measure memory, objects and speed during a playtest.
	hints = false, -- Also show what could be tidied up.
	rename = false, -- Offer to write a new name into all scripts.
	history = false, -- Keep a short summary of each day.
}
-- What a setting that isn't yes or no can be.
local CHOICES: { [string]: { string } } = { textSize = { "Normal", "Large", "Extra large" }, depth = { "Fast", "Balanced", "Deep" } }

-- A saved search.
type View = { name: string, text: string, labels: { string }, new: boolean, fixable: boolean }
-- What the person set for measuring a game: numbers that shouldn't be passed, and an attribute of the workspace. Each
-- change of that is a mark.
type Plan = { limits: { [string]: number }, markOn: string }
-- What is set for one game: a profile, rules, limits and so on. Only the checker program knows what can be in it, see
-- sharp-luau/src/own/settings.rs. The limits for playtests are in the plan instead.
type Game = { [string]: any }
type Settings = typeof(setmetatable({} :: {
	plugin: any,
	values: { [string]: any },
	off: { [string]: boolean }, -- Names of the rules that the person turned off, in every game.
	views: { View },
	ignoredKey: string,
	ignored: { [string]: boolean },
	planKey: string,
	plan: Plan,
	gameKey: string,
	game: Game,
	playtestsKey: string,
	playtests: { any }, -- The newest one is at the end.
	historyKey: string,
	history: any, -- See History.
}, Settings))

-- Studio's settings file can be damaged by keys with dots, quotes, line ends or backslashes, and code is full of those. So only a short code made from the text is kept.
function Settings.code(text: string): string
	local first, second = 7, 11
	for index = 1, #text do
		local byte = string.byte(text, index)
		first = (first * 31 + byte) % 4294967296
		second = (second * 131 + byte) % 4294967296
	end
	return string.format("%08x%08x", first, second)
end

-- Quotes and backslashes in values damage the file too, so everything unusual is written as its number.
local function pack(text: string): string
	return (string.gsub(text, "[^%w _-]", function(letter)
		return string.format("%%%02x", string.byte(letter))
	end))
end
local function unpack(text: string): string
	return (string.gsub(text, "%%(%x%x)", function(number)
		return string.char(tonumber(number, 16) :: number)
	end))
end

-- Tables with any names in them, as one text that can't damage the file.
local function packTable(value: any): string
	return pack(HttpService:JSONEncode(value))
end
local function unpackTable(text: any): { [any]: any }?
	local ok, value = pcall(function()
		return HttpService:JSONDecode(unpack(text))
	end)
	return if ok and type(value) == "table" then value else nil
end
local function copy(value: any): any
	if type(value) ~= "table" then
		return value
	end
	local new = {}
	for key, inner in value do
		new[key] = copy(inner)
	end
	return new
end

local function readPlan(value: any): Plan
	local plan: Plan = { limits = {}, markOn = "" }
	if type(value) == "table" then
		for name, limit in if type(value.limits) == "table" then value.limits else {} do
			if type(name) == "string" and type(limit) == "number" and limit > 0 then
				plan.limits[name] = limit
			end
		end
		plan.markOn = if type(value.markOn) == "string" then string.sub(value.markOn, 1, LONGEST_TEXT) else ""
	end
	return plan
end

local function fits(name: string, value: any): boolean
	local choices = CHOICES[name]
	if choices then
		return table.find(choices, value) ~= nil
	end
	return DEFAULTS[name] ~= nil and type(value) == "boolean"
end
local function isRule(name: any): boolean
	return type(name) == "string" and string.find(name, "^[%w-]+$") ~= nil
end
local function isCode(key: any): boolean
	return type(key) == "string" and #key == 16 and not string.find(key, "%X")
end
-- Turns something that was saved or pasted into a saved search, or nil if it isn't one.
local function readView(value: any, read: (string) -> string): View?
	if type(value) ~= "table" or type(value.name) ~= "string" or type(value.text) ~= "string" or type(value.labels) ~= "table" then
		return nil
	end
	local labels = {}
	for _, label in value.labels do
		if type(label) == "string" then
			table.insert(labels, read(label))
		end
	end
	table.sort(labels)
	return { name = string.sub(read(value.name), 1, LONGEST_TEXT), text = string.sub(read(value.text), 1, LONGEST_TEXT), labels = labels, new = value.new == true, fixable = value.fixable == true }
end

-- `place` names the game, so that each game has its own list of ignored problems.
function Settings.new(plugin: any, place: string): Settings
	local self = setmetatable({
		plugin = plugin, values = {}, off = {}, views = {},
		ignoredKey = "ChatRuleChecker_Ignored_" .. place, ignored = {},
		planKey = "ChatRuleChecker_Plan_" .. place, plan = { limits = {}, markOn = "" },
		gameKey = "ChatRuleChecker_Game_" .. place, game = {},
		playtestsKey = "ChatRuleChecker_Playtests_" .. place, playtests = {},
		historyKey = "ChatRuleChecker_History_" .. place, history = History.new(),
	}, Settings)
	self:load()
	return self
end

function Settings.load(self: Settings)
	local function read(key: string): { [any]: any }
		local ok, value = pcall(function()
			return self.plugin:GetSetting(key)
		end)
		return if ok and type(value) == "table" then value else {}
	end
	local values = read(KEY)
	for name, default in DEFAULTS do
		self.values[name] = if fits(name, values[name]) then values[name] else default
	end
	self.off = {}
	for rule, value in read(OFF_KEY) do
		if isRule(rule) and value == true then
			self.off[rule] = true
		end
	end
	-- Studio gives lists back as maps, with numbers written as text.
	local saved, views = read(VIEWS_KEY), {}
	for index = 1, MOST_VIEWS do
		local view = readView(saved[tostring(index)] or saved[index], unpack)
		if view then
			table.insert(views, view)
		end
	end
	self.views = views
	self.ignored = {}
	for key, value in read(self.ignoredKey) do
		if type(key) == "string" and value == true then
			-- Versions before 2026-12-25 kept the text itself.
			self.ignored[if isCode(key) then key else Settings.code(key)] = true
		end
	end
	self.plan = readPlan(unpackTable(read(self.planKey).plan))
	self.game = unpackTable(read(self.gameKey).game) or {}
	self:loadPlaytests()
	self:loadHistory()
end

-- The window that is open can be older than the last playtest.
function Settings.loadPlaytests(self: Settings)
	local ok, saved = pcall(function()
		return self.plugin:GetSetting(self.playtestsKey)
	end)
	self.playtests = {}
	for index = 1, if ok and type(saved) == "table" then MOST_PLAYTESTS else 0 do
		local playtest = unpackTable(saved[tostring(index)] or saved[index])
		if playtest then
			table.insert(self.playtests, playtest)
		end
	end
end

local function write(self: Settings, key: string, value: any)
	-- Remembering is a convenience. If it fails, checking still works.
	pcall(function()
		self.plugin:SetSetting(key, value)
	end)
end

function Settings.get(self: Settings, name: string): any
	return self.values[name]
end

function Settings.set(self: Settings, name: string, value: any)
	assert(fits(name, value), "unknown setting")
	self.values[name] = value
	write(self, KEY, self.values)
end

-- The keys are those of Report. Versions before 2.2.0 didn't tell equal lines in one script apart, so a list from then has
-- the key for all of them.
function Settings.isIgnored(self: Settings, key: string): boolean
	-- Mostly nothing is ignored, and a list can have thousands of problems.
	return next(self.ignored) ~= nil and self.ignored[Settings.code(key)] == true
end

function Settings.ignore(self: Settings, keys: string | { string })
	for _, key in if type(keys) == "table" then keys else { keys } do
		self.ignored[Settings.code(key)] = true
	end
	write(self, self.ignoredKey, self.ignored)
end

-- Takes back what `ignore` did with the same keys.
function Settings.stopIgnoring(self: Settings, keys: { string })
	for _, key in keys do
		self.ignored[Settings.code(key)] = nil
	end
	write(self, self.ignoredKey, self.ignored)
end

function Settings.showIgnored(self: Settings)
	self.ignored = {}
	write(self, self.ignoredKey, self.ignored)
end

function Settings.setPlan(self: Settings, plan: any)
	self.plan = readPlan(plan)
	write(self, self.planKey, { plan = packTable(self.plan) })
end

-- The checker program checks the game's settings each time that it uses them, so a damaged text does no harm.
function Settings.setGame(self: Settings, game: Game)
	self.game = game
	write(self, self.gameKey, if next(game) then { game = packTable(game) } else {})
end

-- What the checker program is told, or nil if nothing is set for this game.
function Settings.gameText(self: Settings): string?
	return if next(self.game) then HttpService:JSONEncode({ chatRuleChecker = FORMAT, game = self.game }) else nil
end

-- A copy of the game's settings with one of the parts in it that are lists, such as "rules", ready to be changed.
function Settings.gameWith(self: Settings, part: string): (Game, { any })
	local game = copy(self.game)
	game[part] = if type(game[part]) == "table" then game[part] else {}
	return game, game[part]
end

-- Everything that an import or a new rule can change, to bring it back with `restore`.
function Settings.keep(self: Settings): any
	return copy({ values = self.values, off = self.off, views = self.views, ignored = self.ignored, plan = self.plan, game = self.game })
end

-- Keeps what the checker program made of a playtest, to compare the next one with it.
function Settings.keepPlaytest(self: Settings, playtest: any)
	if #packTable(playtest) > LONGEST_PLAYTEST then
		return
	end
	table.insert(self.playtests, playtest)
	if #self.playtests > MOST_PLAYTESTS then
		table.remove(self.playtests, 1)
	end
	local list = {}
	for index, one in self.playtests do
		list[tostring(index)] = packTable(one)
	end
	write(self, self.playtestsKey, list)
end

function Settings.forgetPlaytests(self: Settings)
	self.playtests = {}
	write(self, self.playtestsKey, {})
end

-- Another window with this game can have written to it since.
function Settings.loadHistory(self: Settings)
	local ok, saved = pcall(function()
		return self.plugin:GetSetting(self.historyKey)
	end)
	self.history = History.read(if ok and type(saved) == "table" then unpackTable(saved.history) else nil)
end

function Settings.keepHistory(self: Settings)
	local text = packTable(self.history)
	while #text > LONGEST_HISTORY and #self.history.days > 1 do
		table.remove(self.history.days, 1)
		text = packTable(self.history)
	end
	write(self, self.historyKey, { history = text })
end

-- Forgets everything that is kept about how this game develops, playtests too.
function Settings.forgetHistory(self: Settings)
	self.history = History.new()
	write(self, self.historyKey, {})
	self:forgetPlaytests()
end

function Settings.isOff(self: Settings, rule: string): boolean
	return self.off[rule] == true
end

function Settings.turnOff(self: Settings, rule: string, off: boolean)
	assert(isRule(rule), "not the name of a rule")
	self.off[rule] = if off then true else nil
	write(self, OFF_KEY, self.off)
end

local function writeViews(self: Settings)
	local list = {}
	for index, view in self.views do
		local labels = {}
		for place, label in view.labels do
			labels[tostring(place)] = pack(label)
		end
		list[tostring(index)] = { name = pack(view.name), text = pack(view.text), labels = labels, new = view.new, fixable = view.fixable }
	end
	write(self, VIEWS_KEY, list)
end

-- A search with the same name is replaced. The oldest one makes room.
function Settings.saveView(self: Settings, view: View)
	self:removeView(view.name)
	table.insert(self.views, view)
	if #self.views > MOST_VIEWS then
		table.remove(self.views, 1)
	end
	writeViews(self)
end

function Settings.removeView(self: Settings, name: string)
	for index, view in self.views do
		if view.name == name then
			table.remove(self.views, index)
			break
		end
	end
	writeViews(self)
end

-- `kept` is what `keep` gave.
function Settings.restore(self: Settings, kept: any)
	self.values, self.off, self.views, self.ignored = kept.values, kept.off, kept.views, kept.ignored
	write(self, KEY, self.values)
	write(self, OFF_KEY, self.off)
	writeViews(self)
	write(self, self.ignoredKey, self.ignored)
	self:setPlan(kept.plan)
	self:setGame(kept.game)
end

local function names(set: { [string]: boolean }): { string }
	local list = {}
	for name in set do
		table.insert(list, name)
	end
	table.sort(list)
	return list
end

-- Everything as text, to use on another computer or to give to the rest of the team.
function Settings.export(self: Settings): string
	local game = copy(self.game)
	if next(self.plan.limits) then
		game.limits = if type(game.limits) == "table" then game.limits else {}
		game.limits.playtest = self.plan.limits
	end
	return HttpService:JSONEncode({ chatRuleChecker = FORMAT, values = self.values, off = names(self.off), views = self.views, ignored = names(self.ignored), game = if next(game) then game else nil })
end

-- Takes over what `export` made, or what somebody wrote. The checker program has to agree with the text first. What was
-- ignored and saved here stays, but what is set for the game becomes what the text says. Returns false if it isn't such
-- a text.
function Settings.import(self: Settings, text: string): boolean
	local ok, data = pcall(function()
		return HttpService:JSONDecode(text)
	end)
	if not ok or type(data) ~= "table" or type(data.chatRuleChecker) ~= "number" or data.chatRuleChecker < OLDEST_FORMAT or data.chatRuleChecker > FORMAT then
		return false
	end
	local function part(name: string): { [any]: any }
		return if type(data[name]) == "table" then data[name] else {}
	end
	for name in DEFAULTS do
		if fits(name, part("values")[name]) then
			self:set(name, part("values")[name])
		end
	end
	for _, rule in part("off") do
		if isRule(rule) then
			self:turnOff(rule, true)
		end
	end
	for _, value in part("views") do
		local view = readView(value, function(same)
			return same
		end)
		if view then
			self:saveView(view)
		end
	end
	for _, code in part("ignored") do
		if isCode(code) then
			self.ignored[code] = true
		end
	end
	write(self, self.ignoredKey, self.ignored)
	if data.chatRuleChecker > OLDEST_FORMAT then
		local game = part("game")
		local limits = if type(game.limits) == "table" then game.limits else {}
		self:setPlan({ limits = limits.playtest, markOn = self.plan.markOn })
		limits.playtest = nil
		game.limits = if next(limits) then limits else nil
		self:setGame(game)
	end
	return true
end

return Settings
end)()

local ObjectsModule = (function()
-- Problems with things that aren't scripts: spawns, tools, and scripts in places where they never run.
-- Only what is almost certainly wrong is reported, because a long list of doubts helps nobody.

local Workspace = game:GetService("Workspace")

local Objects = {}

-- Things that are noticed by their name.
local ADMIN_TOOLS = { "adonis", "kohl's admin", "kohls admin", "hd admin", "hdadmin" }
local VIRUS_NAMES = { "vaccine", "anti-lag", "anti lag", "antilag", "infected", "infection", "virus", "4d being", "spread", "wildfire" }
-- A character is about 5 studs tall and 2 deep. The space starts a little above the spawn.
local ROOM, ROOM_ABOVE = Vector3.new(2, 4.5, 2), 3
-- Bounding boxes of these are their real shape. A mesh or union can be hollow, like a house around a spawn.
local SOLID = { Part = true, WedgePart = true, CornerWedgePart = true, SpawnLocation = true, Seat = true, VehicleSeat = true, TrussPart = true }
local adminNames: { [string]: boolean } = {}

-- What the checks need to know about the rest of the game. Asked once for a whole check.
type World = { bottom: number, teamColors: { [any]: boolean } }

function Objects.world(): World
	table.clear(adminNames) -- Names that are gone must not stay in memory for ever.
	local teamColors = {}
	for _, team in game:GetService("Teams"):GetChildren() do
		if team:IsA("Team") then
			teamColors[team.TeamColor.Number] = true
		end
	end
	return { bottom = (Workspace :: any).FallenPartsDestroyHeight, teamColors = teamColors }
end

function Objects.isAdminTool(name: string): boolean
	-- Most things in a game share a few names, so each name is only looked at once.
	local known = adminNames[name]
	if known == nil then
		known = false
		local lower = string.lower(name)
		for _, tool in ADMIN_TOOLS do
			known = known or string.find(lower, tool, 1, true) ~= nil
		end
		adminNames[name] = known
	end
	return known
end

function Objects.isSuspiciousName(name: string): boolean
	return not string.find(name, "%S") or table.find(VIRUS_NAMES, string.lower(name)) ~= nil
end

-- Whether players can appear here at all, as far as the spawn itself says.
function Objects.isUsableSpawn(spawn: any, world: World): boolean
	return spawn.Enabled and (spawn.Neutral or world.teamColors[spawn.TeamColor.Number] == true)
end

local function isBlocked(spawn: any): boolean
	local middle = spawn.Position + Vector3.new(0, spawn.Size.Y / 2 + ROOM_ABOVE, 0)
	for _, part in Workspace:GetPartBoundsInBox(CFrame.new(middle), ROOM) do
		if part ~= spawn and part.CanCollide and SOLID[part.ClassName] then
			return true
		end
	end
	return false
end

-- The names of the rules that a spawn breaks.
function Objects.checkSpawn(spawn: any, world: World): { string }
	local rules = {}
	if not spawn.Enabled then
		return rules
	end
	if spawn.Position.Y <= world.bottom then
		table.insert(rules, "spawn-in-void")
	elseif isBlocked(spawn) then
		table.insert(rules, "spawn-blocked")
	end
	if not spawn.Neutral and not world.teamColors[spawn.TeamColor.Number] then
		table.insert(rules, "spawn-without-team")
	end
	-- A part that is attached to nothing is only connected to itself.
	if not spawn.Anchored and #spawn:GetConnectedParts() <= 1 then
		table.insert(rules, "spawn-loose")
	end
	return rules
end

function Objects.isToolWithoutHandle(tool: any): boolean
	return tool.RequiresHandle and tool:FindFirstChild("Handle") == nil
end

-- LocalScripts are often kept in ReplicatedStorage or a model to be copied, so only the one certain place counts.
function Objects.neverRuns(object: any): boolean
	if object.ClassName ~= "LocalScript" or not object.Enabled or object.RunContext ~= Enum.RunContext.Legacy then
		return false
	end
	return object:IsDescendantOf(game:GetService("ServerScriptService"))
end

return Objects
end)()

local TreeModule = (function()
-- What the checker program is told about the game, apart from the text of scripts: every script, everything around
-- them, and the few other things that code works with. Each thing has a number, so that a new name or place for a
-- folder is one small message, and two things with the same name stay two things.

local Paths = PathsModule

local Tree = {}

-- What scripts send messages through, and what points to something else.
local TRACKED = {
	RemoteEvent = true, UnreliableRemoteEvent = true, RemoteFunction = true, BindableEvent = true, BindableFunction = true, ObjectValue = true,
}
-- Only the ones that run. A module has no switch.
local RUNS = { Script = true, LocalScript = true }
-- Session puts this on ServerStorage for a moment, to make a step in Studio's own history. It is not from the game.
Tree.MARK = "ChatRuleCheckerStep"
-- Some tools keep whole saves in an attribute. Nobody needs those to understand a script.
local LONGEST_TEXT, MOST_ATTRIBUTES, MOST_TAGS = 200, 50, 50

type Thing = {
	id: number,
	name: string,
	class: string,
	parent: number?,
	run: string?,
	enabled: boolean?,
	value: number?,
	tags: { string }?,
	attributes: { [string]: any }?,
}
-- `mark` is all of it in one text, so that two looks can be compared quickly. An entry is never changed, only replaced.
type Entry = { target: Instance, thing: Thing, mark: string }

function Tree.isTracked(object: Instance): boolean
	return TRACKED[object.ClassName] == true
end

-- Attributes with plain values. Others, such as colours, don't mean anything to the program.
local function attributesOf(object: Instance): ({ [string]: any }?, string)
	local names = {}
	for name, value in object:GetAttributes() do
		local kind = type(value)
		local isPlain = kind == "boolean" or (kind == "number" and math.abs(value) < math.huge) or (kind == "string" and #value <= LONGEST_TEXT)
		if isPlain and name ~= Tree.MARK then
			table.insert(names, name)
		end
	end
	if #names == 0 then
		return nil, ""
	end
	table.sort(names)
	local all, mark = {}, {}
	for index = 1, math.min(#names, MOST_ATTRIBUTES) do
		local value: any = object:GetAttribute(names[index])
		all[names[index]] = if type(value) == "string" then Paths.clean(value) else value
		mark[index] = `{names[index]}={type(value)}:{value}`
	end
	return all, table.concat(mark, "\0")
end

local function tagsOf(object: Instance): ({ string }?, string)
	local tags = object:GetTags()
	if #tags == 0 then
		return nil, ""
	end
	table.sort(tags)
	local clean = {}
	for index = 1, math.min(#tags, MOST_TAGS) do
		clean[index] = Paths.clean(tags[index])
	end
	return clean, table.concat(clean, "\0")
end

-- Looks at these things, and at everything around them. `old` is what the last look gave, and `numberOf` gives each
-- thing its number. `step` runs before each of the objects and may wait.
-- Returns what is there now, by number, and whether that is different from before.
function Tree.look(objects: { Instance }, old: { [number]: Entry }, numberOf: (Instance) -> number, step: () -> ()): ({ [number]: Entry }, boolean)
	local new: { [number]: Entry } = {}
	local isDifferent = false
	local add: (Instance) -> number
	add = function(object)
		local id = numberOf(object)
		if new[id] then
			return id
		end
		local class = object.ClassName
		local thing: Thing = { id = id, name = Paths.clean(object.Name), class = class }
		local entry: Entry = { target = object, thing = thing, mark = "" }
		new[id] = entry -- Before the others, because two ObjectValues can point to each other.
		local parent = object.Parent
		if parent and parent ~= game then
			thing.parent = add(parent)
		end
		if RUNS[class] then
			local item = object :: any
			thing.enabled = item.Enabled
			-- An old Studio may not have this.
			pcall(function()
				thing.run = item.RunContext.Name
			end)
		elseif class == "ObjectValue" then
			local value = (object :: any).Value
			-- Studio's own things can't be read.
			if value and value:IsDescendantOf(game) and pcall(Paths.of, value) then
				thing.value = add(value)
			end
		end
		local tags, attributes
		thing.tags, tags = tagsOf(object)
		thing.attributes, attributes = attributesOf(object)
		entry.mark = `{thing.name}\0{class}\0{thing.parent}\0{thing.run}\0{thing.enabled}\0{thing.value}\0{tags}\0\0{attributes}`
		if old[id] and old[id].mark == entry.mark then
			new[id] = old[id]
		else
			isDifferent = true
		end
		return id
	end
	for _, object in objects do
		step()
		if object:IsDescendantOf(game) then
			add(object)
		end
	end
	if not isDifferent then
		for id in old do
			if not new[id] then
				return new, true
			end
		end
	end
	return new, isDifferent
end

return Tree
end)()

local ScannerModule = (function()
-- Goes through the game, and collects every script and everything else that is worth a look.

local ScriptEditorService = game:GetService("ScriptEditorService")
local TextChatService = game:GetService("TextChatService")
local Players = game:GetService("Players")

local Objects = ObjectsModule
local Paths = PathsModule
local Program = ProgramModule
local Tree = TreeModule

local Scanner = {}

Scanner.PLACES = {
	"Workspace", "ReplicatedFirst", "ReplicatedStorage", "ServerScriptService", "ServerStorage",
	"StarterGui", "StarterPack", "StarterPlayer", "Chat", "TextChatService", "Lighting", "SoundService", "Teams",
	-- Nobody normally puts scripts in these, which makes them good places to hide one.
	"MaterialService", "JointsService", "LocalizationService", "TestService", "InsertService", "Players",
}
local SCRIPTS = { Script = true, LocalScript = true, ModuleScript = true }
-- A back door can keep its asset number in a value object instead of in the code.
local VALUES = { IntValue = true, NumberValue = true, StringValue = true }

type Read = { target: any, source: string }
type Found = {
	known: { Read },
	watched: { Instance }, -- Everything worth a look, in the order of the game.
	unreadable: { [Instance]: boolean },
}
-- What is wrong with things, apart from the text of scripts.
type Things = {
	items: { any },
	objects: { Instance }, -- What the items are about.
	numbers: { string },
}

function Scanner.isScript(object: Instance): boolean
	return SCRIPTS[object.ClassName] == true
end

local LOOKED_AT = { TextBox = true, Tool = true, SpawnLocation = true }

-- Most things in a game are parts and folders, which are never looked at again.
function Scanner.isWorthALook(object: Instance): boolean
	local class = object.ClassName
	return SCRIPTS[class] == true or LOOKED_AT[class] == true or VALUES[class] == true or Tree.isTracked(object) or Objects.isAdminTool(object.Name)
end

function Scanner.read(target: any): string?
	-- This runs for every script after each change, so it doesn't make a function each time.
	local ok, source = pcall(ScriptEditorService.GetEditorSource, ScriptEditorService, target)
	return if ok and type(source) == "string" then source else nil
end

function Scanner.pathOf(object: Instance): string
	return Paths.of(object)
end

function Scanner.empty(): Found
	return { known = {}, watched = {}, unreadable = {} }
end

-- Goes through some objects. `step` runs before each one, and may wait, or stop everything with an error.
function Scanner.collect(objects: { Instance }, found: Found, step: (Found) -> ())
	for _, object in objects do
		step(found)
		if Scanner.isWorthALook(object) then
			table.insert(found.watched, object)
			if Scanner.isScript(object) then
				local source = Scanner.read(object)
				if source then
					table.insert(found.known, { target = object, source = source })
				else
					found.unreadable[object] = true
				end
			end
		end
	end
end

-- Puts things in the order of the game, as GetDescendants gives them.
function Scanner.inOrder(objects: { Instance }): { Instance }
	local places: { [Instance]: { [Instance]: number } } = {}
	local wayTo: { [Instance]: { number } } = {}
	for _, object in objects do
		local way, at = {}, object
		while at.Parent do
			local parent = at.Parent :: Instance
			if not places[parent] then
				local place = {}
				for index, child in parent:GetChildren() do
					place[child] = index
				end
				places[parent] = place
			end
			table.insert(way, 1, places[parent][at])
			at = parent
		end
		wayTo[object] = way
	end
	local sorted = table.clone(objects)
	table.sort(sorted, function(a, b)
		local first, second = wayTo[a], wayTo[b]
		for index = 1, math.min(#first, #second) do
			if first[index] ~= second[index] then
				return first[index] < second[index]
			end
		end
		return #first < #second
	end)
	return sorted
end

-- Goes through the whole game.
function Scanner.scan(step: (Found) -> ()): Found
	local found = Scanner.empty()
	for _, name in Scanner.PLACES do
		local ok, service = pcall(function()
			return game:GetService(name)
		end)
		if ok then
			Scanner.collect(service:GetDescendants(), found, step)
		end
	end
	return found
end

-- Whether a name fits. A star stands for any number of letters, but not for a dot. The first place where each part fits is
-- always good enough, so this never takes long.
local function fits(pattern: string, name: string): boolean
	local parts = string.split(pattern, "*")
	if #parts == 1 then
		return pattern == name
	end
	local first, last = parts[1], parts[#parts]
	if #name < #first + #last or string.sub(name, 1, #first) ~= first or string.sub(name, #name - #last + 1) ~= last then
		return false
	end
	local at, stop = #first + 1, #name - #last
	for index = 2, #parts - 1 do
		local _, ends = string.find(name, parts[index], at, true)
		if not ends or ends > stop then
			return false
		end
		at = math.max(at, ends + 1)
	end
	return true
end

-- Everything that is at a place as the rules of a person name it, such as "ServerStorage.*.Pets", or in it. "*" is the
-- whole game. Stops when there are more than `most`. Returns whether that is all.
function Scanner.inside(place: string, most: number): ({ Instance }, boolean)
	local found: { Instance } = {}
	local isKnown = false
	local function take(object: Instance)
		table.insert(found, object)
		for _, inner in object:GetDescendants() do
			if #found > most then
				return
			end
			table.insert(found, inner)
		end
	end
	local function look(object: Instance, parts: { string }, at: number)
		-- A name can have dots in it, and then it is as long as several parts.
		local names = string.split(Paths.clean(object.Name), ".")
		for index, name in names do
			local part = parts[at + index - 1]
			if not part then
				break -- This one is in the place, going by its name.
			elseif not fits(part, name) then
				return
			end
		end
		isKnown = true
		if at + #names > #parts then
			take(object)
			return
		end
		for _, child in object:GetChildren() do
			if #found > most then
				return
			end
			look(child, parts, at + #names)
		end
	end
	local parts = string.split(place, ".")
	for _, name in Scanner.PLACES do
		local ok, service = pcall(function()
			return game:GetService(name)
		end)
		if ok then
			look(service, parts, 1)
		end
	end
	local isAll = isKnown and #found <= most
	return if #found > most then table.move(found, 1, most, 1, {}) else found, isAll
end

-- What is wrong with these objects. With a `world`, also what is wrong with the game as a whole. This is quick
-- enough to do again and again, because only things worth a look are in the list.
function Scanner.check(watched: { Instance }, unreadable: { [Instance]: boolean }, world: any?, step: () -> ()): Things
	local things: Things = { items = {}, objects = {}, numbers = {} }
	local function note(rule: string, object: Instance)
		table.insert(things.objects, object)
		table.insert(things.items, { rule = rule, where = Scanner.pathOf(object), object = #things.objects })
	end
	local spawns = 0
	local numbers = {}
	for _, object in watched do
		step()
		local class, name = object.ClassName, object.Name
		if SCRIPTS[class] then
			if unreadable[object] then
				note("unread-script", object)
			end
			if Objects.isSuspiciousName(name) then
				note("odd-name", object)
			end
			if Objects.neverRuns(object) then
				note("wrong-place-script", object)
			end
		elseif VALUES[class] then
			if string.find(tostring((object :: any).Value), "^%d%d%d%d%d%d+$") then
				numbers[Paths.clean(name)] = true
			end
		elseif class == "TextBox" then
			note("text-box", object)
		elseif class == "Tool" then
			if Objects.isToolWithoutHandle(object) then
				note("tool-handle", object)
			end
		elseif class == "SpawnLocation" then
			if world and object:IsDescendantOf(workspace) then
				spawns += if Objects.isUsableSpawn(object, world) then 1 else 0
				for _, rule in Objects.checkSpawn(object, world) do
					note(rule, object)
				end
			end
		end
		if Objects.isAdminTool(name) then
			local parent = object.Parent
			if not (parent and Objects.isAdminTool(Paths.of(parent))) then
				note("admin-tool", object)
			end
		end
	end
	for number in numbers do
		table.insert(things.numbers, number)
	end
	table.sort(things.numbers)
	if world and spawns == 0 and Players.CharacterAutoLoads then
		note("no-spawn", workspace)
	end
	if world and TextChatService.ChatVersion == Enum.ChatVersion.LegacyChatService then
		note("old-chat-system", TextChatService)
	end
	return things
end

-- Whether two looks at the game found the same.
function Scanner.isSame(a: Things, b: Things): boolean
	if #a.items ~= #b.items or table.concat(a.numbers, "\n") ~= table.concat(b.numbers, "\n") then
		return false
	end
	for index, item in a.items do
		local other = b.items[index]
		if item.rule ~= other.rule or item.where ~= other.where or a.objects[index] ~= b.objects[index] then
			return false
		end
	end
	return true
end

return Scanner
end)()

local WaysModule = (function()
-- Looks whether the names that scripts write lead to something in the game: workspace.Door.Handle.
-- The checker program finds the ways in the scripts, and leaves out what may be missing. It doesn't know what is in the
-- game besides scripts, so this looks for the thing itself, in the game as it is right now.

local Paths = PathsModule

local Ways = {}

-- A way in a script. `kinds` has a sign for each name: ":" for one that can only be a child, and "." for one that can
-- also be a property. The first `before` names are about another line, so they are only followed.
type Way = {
	script: number, text: number?, where: string, line: number,
	from: string, names: { string }, kinds: string, before: number,
}

-- What is in here is often copied to another place while the game runs.
local STORES = { "ReplicatedStorage", "ServerStorage", "ReplicatedFirst", "Lighting", "StarterGui", "StarterPack", "StarterPlayer" }
local COPIED = { StarterPlayerScripts = true, StarterCharacterScripts = true }
for _, name in STORES do
	COPIED[name] = true
end
-- With more names than this next to each other, nothing similar is looked for.
local MOST_NEAR = 2000

local function valueOf(object: any, name: string): any
	return object[name]
end

-- Follows a way. Returns where it ends and the name that isn't there, or nothing if it leads somewhere, or to
-- something that only the running game knows.
function Ways.follow(way: Way, from: Instance): (Instance?, string?)
	local at: Instance = if way.from == "game" then game else from
	for index, name in way.names do
		if index == 1 and way.from == "game" then
			local ok, service = pcall(game.GetService, game, name)
			if not ok then
				return nil
			end
			at = service
			continue
		end
		if name == "Parent" then
			local parent = at.Parent
			-- A copy of this script can be somewhere else.
			if not parent or parent == game or COPIED[parent.Name] then
				return nil
			end
			at = parent
			continue
		end
		local child = at:FindFirstChild(name)
		if child then
			at = child
		elseif string.sub(way.kinds, index, index) == "." and pcall(valueOf, at, name) then
			return nil -- A property, a function or an event. What it holds can change.
		elseif index <= way.before then
			return nil -- The other line says it.
		else
			return at, name
		end
	end
	return nil
end

-- How many letters differ.
local function difference(a: string, b: string): number
	local row = {}
	for index = 0, #b do
		row[index] = index
	end
	for i = 1, #a do
		local corner = row[0]
		row[0] = i
		for j = 1, #b do
			local cost = if string.lower(string.sub(a, i, i)) == string.lower(string.sub(b, j, j)) then 0 else 1
			local best = math.min(row[j] + 1, row[j - 1] + 1, corner + cost)
			corner = row[j]
			row[j] = best
		end
	end
	return row[#b]
end

-- The name next to it that was probably meant.
local function near(at: Instance, name: string): string?
	local children = at:GetChildren()
	if #children > MOST_NEAR then
		return nil
	end
	local best, least = nil :: string?, math.min(2, #name // 3) + 1
	for _, child in children do
		local other = child.Name
		if math.abs(#other - #name) < least then
			local letters = difference(name, other)
			if letters < least then
				best, least = other, letters
			end
		end
	end
	return best
end

-- Goes through everything in `from`, and tells the first thing with each name, the ones further out before those inside
-- of them. FindFirstChild can look inside of everything too, but in a large game Studio stands still for that long.
local function addNames(first: { [string]: Instance }, from: Instance, step: () -> ())
	local waiting, at = { from }, 1
	while waiting[at] do
		for _, child in waiting[at]:GetChildren() do
			step()
			local name = child.Name
			first[name] = first[name] or child
			table.insert(waiting, child)
		end
		at += 1
	end
end

-- The items for the checker program: every name that isn't there, once for each script. `targetOf` gives the script
-- with a number, and `lineOf` the text of a line in it.
function Ways.look(ways: { Way }, targetOf: (number) -> Instance?, lineOf: (number, number) -> string, step: () -> ()): { any }
	local items = {}
	local said: { [string]: boolean } = {}
	-- The names of everything that waits somewhere to be copied, and of everything in the workspace. That is a lot in a
	-- large game, so it is only gone through if something is missing, and once for all of them.
	local stored: { [string]: Instance }?, inWorkspace: { [string]: Instance }? = nil, nil
	-- What was probably meant, for each place and name. Many scripts can have the same mistake.
	local meantAt: { [Instance]: { [string]: string | false } } = {}
	for _, way in ways do
		step()
		local target = targetOf(way.script)
		if not target then
			continue
		end
		local at, name = Ways.follow(way, target)
		if not at or not name then
			continue
		end
		local place = Paths.of(at)
		local key = `{way.script} {place}.{name}`
		if said[key] then
			continue
		end
		said[key] = true
		local known = meantAt[at] or {}
		meantAt[at] = known
		if known[name] == nil then
			known[name] = near(at, name) or false
		end
		local meant = known[name]
		local note = `{place} has no "{Paths.clean(name)}".`
		if meant then
			note ..= ` Did you mean "{Paths.clean(meant)}"?`
		else
			if not stored then
				stored = {}
				for _, store in STORES do
					local ok, service = pcall(game.GetService, game, store)
					if ok then
						addNames(stored :: any, service, step)
					end
				end
			end
			if (stored :: any)[name] then
				continue
			end
			if not inWorkspace then
				inWorkspace = {}
				addNames(inWorkspace :: any, workspace, step)
			end
			local other = (inWorkspace :: any)[name]
			if other then
				note ..= ` There is one in {Paths.of(other.Parent or workspace)}.`
			end
		end
		table.insert(items, { rule = "missing-thing", where = way.where, script = way.script, text = way.text, line = way.line, code = lineOf(way.script, way.line), note = note })
	end
	return items
end

-- Whether two looks found the same.
function Ways.isSame(a: { any }, b: { any }): boolean
	if #a ~= #b then
		return false
	end
	for index, item in a do
		local other = b[index]
		if item.script ~= other.script or item.text ~= other.text or item.line ~= other.line or item.note ~= other.note or item.where ~= other.where then
			return false
		end
	end
	return true
end

return Ways
end)()

local SessionModule = (function()
-- One checked game: its scripts, its problems, and every change that was made to it. Knows nothing about the window.
-- The only thing in this plugin that changes a script is replaceSource, and it only runs after the person agreed.

local ChangeHistoryService = game:GetService("ChangeHistoryService")
local ScriptEditorService = game:GetService("ScriptEditorService")

local Changes = ChangesModule
local Fixes = FixesModule
local Objects = ObjectsModule
local Paths = PathsModule
local Program = ProgramModule
local Report = ReportModule
local Scanner = ScannerModule
local Tree = TreeModule
local Ways = WaysModule

local Session = {}
Session.__index = Session

local MOST_UNDO = 50
-- What left the game keeps its number for a while, because Undo in Studio brings the same thing back.
local MOST_GONE = 500
-- Of what the rules of a person want to know about, besides scripts. A big game has far more parts than anybody needs.
local MOST_OBJECTS = 20000

-- `isName` means that the thing itself got another name. Otherwise it is about the text of a script.
type Change = { target: any, before: string, after: string, isName: boolean? }
-- What was changed together. `name` is what Studio's own history calls the step.
type Batch = { name: string, changes: { Change } }
-- One script, as the checker program knows it. It is never changed, only replaced. `text` is the number of this version
-- of its source, and `twin` tells it apart from others with the same path: see twinOf.
type Known = { target: any, source: string, path: string, text: number, twin: number }
type Set = { [Instance]: boolean }
type Session = typeof(setmetatable({} :: {
	-- What the last scan found. `update` keeps it the same as the game.
	check: string, -- The program's name for this check. Empty before the first one.
	known: { [number]: Known }, -- Every script that can be read, by its number.
	tree: { [number]: any }, -- These scripts and everything around them.
	watched: { Instance },
	isWatched: Set,
	unreadable: Set,
	things: any,
	-- What the program has. This only changes when it answered, so nothing gets lost when it is away.
	sent: { [number]: { mark: string, text: number? } },
	revision: number, -- How often something was sent.
	wishes: any,
	isOther: boolean, -- What is wished for changed since the last check.
	ways: { any }, -- From the last check.
	missing: { any }, -- The names that lead nowhere, as items for the program.
	gaps: { any }, -- What the program couldn't look into, by reason.
	calls: { all: number, open: number }, -- How many calls there are, and how many can lead anywhere.
	own: any?, -- What the settings of the game did, if there are some.
	places: { string }, -- Those of which the rules of the person want to know everything.
	complete: { string }, -- The ones of these that were not too much.
	count: number, -- How many scripts the program has.
	isScanning: boolean?,
	isStopped: boolean?, -- Whether the scan that runs should end.
	-- What the list of findings doesn't know yet.
	changed: Set,
	isStale: boolean,

	-- Numbers for things in the game. They stay the same for as long as the window is open.
	idOf: { [Instance]: number },
	lastId: number,
	lastText: number,
	twins: { [string]: { last: number, of: { [number]: number } } },
	gone: { Instance }, -- The last ones that left the game.

	events: { any }, -- From the last playtest.
	findings: { any },
	changes: any?, -- How they compare with the ones before. Empty before the first check.
	scripts: number,
	unread: number,
	done: { Batch }, -- For undo.
	undone: { Batch }, -- For redo.
	steps: { [string]: { batch: string, back: boolean } }, -- What each step in Studio's own history did to which batch.
	lastStep: number,
}, Session))

-- The part of a session that belongs to one scan.
local function newScan(): any
	return {
		check = "", known = {}, tree = {}, watched = {}, isWatched = {}, unreadable = {}, things = { items = {}, objects = {}, numbers = {} },
		sent = {}, revision = 0, count = 0, changed = {}, isStale = false, ways = {}, missing = {}, gaps = {}, calls = { all = 0, open = 0 },
		places = {}, complete = {},
	}
end

function Session.new(): Session
	local self = newScan()
	self.events, self.findings, self.changes, self.scripts, self.unread, self.done, self.undone = {}, {}, nil, 0, 0, {}, {}
	self.steps, self.lastStep = {}, 0
	self.wishes, self.isOther = { interpreter = "balanced", ways = false, hints = false }, false
	self.idOf, self.lastId, self.lastText, self.twins, self.gone = {}, 0, 0, {}, {}
	return setmetatable(self, Session) :: any
end

local function doNothing() end

local function numberOf(self: Session, object: Instance): number
	local id = self.idOf[object]
	if not id then
		self.lastId += 1
		id = self.lastId
		self.idOf[object] = id
	end
	return id
end

-- Things of one kind can have the same name in the same place. The first one gets 1, the next one 2. A number is
-- never used again for another one, so that an ignored problem can't hide the same problem somewhere else.
local function twinOf(self: Session, object: Instance, path: string): number
	local key, id = `{object.ClassName}|{path}`, numberOf(self, object)
	local twins = self.twins[key]
	if not twins then
		twins = { last = 0, of = {} }
		self.twins[key] = twins
	end
	if not twins.of[id] then
		twins.last += 1
		twins.of[id] = twins.last
	end
	return twins.of[id]
end

local function watch(self: Session, object: Instance)
	if not self.isWatched[object] then
		self.isWatched[object] = true
		table.insert(self.watched, object)
		twinOf(self, object, Scanner.pathOf(object))
	end
end

-- Notes that something isn't in the game any more.
local function leave(self: Session, object: Instance)
	table.insert(self.gone, object)
	if #self.gone > MOST_GONE then
		local oldest = table.remove(self.gone, 1) :: Instance
		if not oldest:IsDescendantOf(game) then
			self.idOf[oldest] = nil
		end
	end
end

local function know(self: Session, target: any, source: string, path: string)
	local id = numberOf(self, target)
	local old = self.known[id]
	if not old or old.source ~= source then
		self.lastText += 1
	end
	local text = if old and old.source == source then old.text else self.lastText
	self.known[id] = { target = target, source = source, path = path, text = text, twin = twinOf(self, target, path) }
end

-- Looks at the scripts and what is around them. Returns whether anything is different from the last look.
local function lookAround(self: Session, step: () -> ()): boolean
	local objects = {}
	for _, object in self.watched do
		if Scanner.isScript(object) or Tree.isTracked(object) then
			table.insert(objects, object)
		end
	end
	self.complete = {}
	for _, place in self.places do
		local inside, isAll = Scanner.inside(place, MOST_OBJECTS)
		table.move(inside, 1, #inside, #objects + 1, objects)
		if isAll then
			table.insert(self.complete, place)
		end
	end
	local old = self.tree
	local tree, isDifferent = Tree.look(objects, old, function(object)
		return numberOf(self, object)
	end, step)
	self.tree = tree
	for id, entry in old do
		if not tree[id] then
			leave(self, entry.target)
		end
	end
	return isDifferent
end

-- Takes over everything that a scan found.
local function takeAll(self: Session, found: any, step: () -> ())
	for _, object in found.watched do
		watch(self, object)
	end
	for _, read in found.known do
		know(self, read.target, read.source, Scanner.pathOf(read.target))
	end
	self.unreadable = found.unreadable
	lookAround(self, step)
end

-- Sends the program what it doesn't know yet. A script that is too large to send counts as one that can't be read.
local function sendChanges(self: Session, progress: ((number, number) -> ())?)
	local scripts, objects, gone = {}, {}, {}
	local new: { [number]: { mark: string, text: number? } } = {}
	local count = 0
	for id, entry in self.tree do
		local item, before = self.known[id], self.sent[id]
		count += if item then 1 else 0
		local text = if item then item.text else nil
		if before and before.mark == entry.mark and before.text == text then
			continue
		end
		new[id] = { mark = entry.mark, text = text }
		local message: any = table.clone(entry.thing)
		message.text = text
		if item and not (before and before.text == text) then
			message.source = Paths.clean(item.source)
		end
		table.insert(if item then scripts else objects, message)
	end
	for id in self.sent do
		if not self.tree[id] then
			table.insert(gone, id)
		end
	end
	if next(new) == nil and #gone == 0 then
		return
	end
	table.sort(scripts, function(a, b)
		return a.id < b.id
	end)
	self.revision += 1
	-- If this stops halfway, nobody knows what the program has of these.
	for id in new do
		self.sent[id] = { mark = "" }
	end
	for _, id in gone do
		self.sent[id] = { mark = "" }
	end
	local refused = Program.send(self.check, self.revision, scripts, objects, gone, if progress then function(done)
		progress(done, #scripts)
	end else nil)
	for id, state in new do
		self.sent[id] = state
	end
	for _, id in gone do
		self.sent[id] = nil
	end
	self.count = count
	if #refused > 0 then
		for _, script in refused do
			self.unreadable[self.known[script.id].target] = true
			self.known[script.id], self.sent[script.id] = nil, nil
		end
		sendChanges(self) -- They can still have other scripts inside.
	end
end

-- The names in the scripts that lead nowhere in the game as it is now.
local function lookForNames(self: Session, step: () -> ()): { any }
	return Ways.look(self.ways, function(id)
		local item = self.known[id]
		return if item then item.target else nil
	end, function(id, line)
		local lines = string.split(self.known[id].source, "\n")
		return Paths.clean(string.match(lines[line] or "", "^%s*(.-)%s*$") or "")
	end, step)
end

-- Asks the program to check everything that was sent, and keeps the answer. What is new stays marked until the
-- person starts the next check. `pause` runs between small pieces of work and may wait.
local function recheck(self: Session, pause: () -> (), started: boolean?)
	local function ask(): any
		local items = table.clone(self.things.items)
		table.move(self.events, 1, #self.events, #items + 1, items)
		table.move(self.missing, 1, #self.missing, #items + 1, items)
		return Program.check(self.check, self.revision, self.count, self.things.numbers, items, self.wishes, self.complete)
	end
	local answer = ask()
	if self.isStopped then
		error("Stopped", 0) -- Not with `pause`: that waits for the next frame, each time after an answer.
	end
	-- The rules of a person can be about more than scripts. Only the program knows about what, and it says so.
	local places = if answer.own then answer.own.places else {}
	if table.concat(places, "\n") ~= table.concat(self.places, "\n") then
		self.places = places
		lookAround(self, pause)
		sendChanges(self)
		answer = ask()
	end
	self.ways = answer.ways or {}
	-- Only this side knows what is in the game, and only the program knows the words for a problem. So it is asked a
	-- second time if something is missing now that wasn't before. For that it doesn't have to check anything again.
	local missing = lookForNames(self, pause)
	if not Ways.isSame(missing, self.missing) then
		self.missing = missing
		answer = ask()
	end
	-- The person can go on typing while the program works. What it says about an older text could be at another line
	-- by now, or solved, so it is left out, and the next look asks again.
	local isSame: { [Known]: boolean } = {}
	local function isLate(place: any): boolean
		local item = self.known[place.script]
		if not place.text then
			return false -- It isn't about a text.
		elseif not item or item.text ~= place.text then
			return true
		end
		if isSame[item] == nil then
			isSame[item] = item.target:IsDescendantOf(game) and Scanner.read(item.target) == item.source
			if not isSame[item] then
				self.changed[item.target] = true
			end
		end
		return not isSame[item]
	end
	local findings = {}
	for _, finding in answer.findings do
		local item = self.known[finding.script]
		local isOld = isLate(finding)
		finding.item = item
		finding.target = if item then item.target elseif finding.thing then self.tree[finding.thing] and self.tree[finding.thing].target else self.things.objects[finding.object]
		finding.twin = if item then item.twin elseif finding.target then twinOf(self, finding.target, finding.where) else nil
		for _, step in finding.path or {} do
			isOld = isLate(step) or isOld
			local on = self.known[step.script]
			if on then
				step.target, step.twin = on.target, on.twin
			end
		end
		-- A script with odd bytes was sent with question marks instead, so its fix would damage it.
		finding.fixable = finding.edits ~= nil and item ~= nil and Paths.clean(item.source) == item.source
		if not isOld then
			table.insert(findings, finding)
		end
	end
	Report.number(answer.findings)
	local broken: { [number]: boolean } = {}
	for _, finding in answer.findings do
		if finding.rule == "broken-script" and finding.script then
			broken[finding.script] = true
		end
	end
	-- Half a line of code is often something to tidy up, so these come and go without a word.
	local real = {}
	for _, finding in findings do
		if finding.label ~= "Tidy up" then
			table.insert(real, finding)
		end
	end
	-- Nobody knows what became of a problem in a text that just changed, or in a script that can't be read.
	self.changes = Changes.compare(self.changes, real, function(finding)
		local item = self.known[finding.script]
		if item and (broken[finding.script] or isLate({ script = finding.script, text = item.text })) then
			return true
		end
		for _, step in finding.path or {} do
			if broken[step.script] then
				return true
			end
		end
		return false
	end, started == true, self.isOther)
	self.isStale, self.isOther = false, false
	self.own = answer.own
	if self.own and #self.complete < #self.places then
		table.insert(self.own.notes, `Your rules look at the first {MOST_OBJECTS} things in a place, and one of yours has more, or isn't in the game.`)
	end
	self.gaps, self.calls = answer.gaps or {}, answer.calls or { all = 0, open = 0 }
	for _, gap in self.gaps do
		for _, place in gap.places do
			local item = self.known[place.script]
			if item then
				place.target, place.twin = item.target, item.twin
			end
		end
	end
	self.findings, self.scripts, self.unread = findings, answer.scripts, 0
	for _, item in findings do
		self.unread += if item.rule == "unread-script" then 1 else 0
	end
end

-- Reads and checks the whole game. If it stops halfway, everything stays as it was.
function Session.scan(self: Session, step: (number) -> (), sent: (number, number) -> ())
	-- Ask this first, so that nobody waits for the reading if the program isn't there.
	local check = Program.start()
	local old: any = {}
	self.isScanning, self.isStopped = true, false
	local ok, problem = pcall(function()
		local found = Scanner.scan(function(found)
			step(#found.known)
		end)
		local scan = newScan()
		scan.check = check
		for name, value in scan do
			old[name] = (self :: any)[name];
			(self :: any)[name] = value
		end
		takeAll(self, found, function()
			step(#found.known)
		end)
		sent(0, #found.known)
		sendChanges(self, sent)
		self.things = Scanner.check(self.watched, self.unreadable, Objects.world(), function()
			step(#found.known)
		end)
		recheck(self, function()
			step(#found.known)
		end, true)
	end)
	self.isScanning, self.isStopped = false, false
	if ok then
		check = old.check
		for id, entry in old.tree do
			if not self.tree[id] then
				leave(self, entry.target)
			end
		end
	else
		for name, value in old do
			(self :: any)[name] = value
		end
	end
	-- Now `check` is the one that isn't needed any more.
	if check ~= "" then
		pcall(Program.finish, check)
	end
	if not ok then
		error(problem, 0)
	end
end

-- Ends a scan that waits for the program. The scan itself stops at its next step.
function Session.stop(self: Session)
	self.isStopped = self.isScanning
	if self.isScanning and self.check ~= "" then
		pcall(Program.finish, self.check)
	end
end

-- Whether the script still has the text that this problem was found in.
function Session.isCurrent(self: Session, finding: any): boolean
	local item: Known? = finding.item
	return item == nil or (self.known[finding.script] == item and Scanner.read(item.target) == item.source)
end

function Session.isEmpty(self: Session): boolean
	return self.check == ""
end

-- Settings with a first description of a module that is used as a library, or nil if it wasn't checked.
function Session.describe(self: Session, target: Instance): string?
	local id = self.idOf[target]
	return if id and self.known[id] and self.check ~= "" then Program.describe(self.check, self.revision, id) else nil
end

-- Whether something changed that isn't in the list of findings yet.
function Session.isBehind(self: Session): boolean
	return self.isStale or next(self.changed) ~= nil
end

-- What the program should do from now on. What isn't in `wishes` stays as it is.
function Session.wish(self: Session, wishes: { [string]: any })
	local all: any = self.wishes
	for name, value in wishes do
		local wanted = if value == "" then nil else value -- nil wouldn't be in `wishes`.
		if all[name] ~= wanted then
			all[name] = wanted
			self.isOther = self.changes ~= nil
			self.isStale = self.check ~= ""
		end
	end
end

-- Notes what became of one thing in the game.
local function takeOver(self: Session, target: Instance)
	local id = self.idOf[target] or 0
	local isHere = target:IsDescendantOf(game)
	local source = if isHere and Scanner.isScript(target) then Scanner.read(target) else nil
	if isHere and Scanner.isWorthALook(target) then
		watch(self, target)
	end
	self.unreadable[target] = if isHere and Scanner.isScript(target) and not source then true else nil
	local old = self.known[id]
	if source then
		local path = Scanner.pathOf(target)
		if not old or old.source ~= source or old.path ~= path then
			know(self, target, source, path)
			self.isStale = true
		end
	elseif old then
		self.known[id] = nil
		self.isStale = true
	end
end

-- The program was opened again and knows nothing, so it gets everything once more.
local function startAgain(self: Session)
	self.check = Program.start()
	self.isStale, self.sent, self.revision = true, {}, 0
end

-- Runs something that needs the program, and once more if the program was restarted.
local function withProgram(self: Session, work: () -> ())
	local ok, problem = pcall(work)
	if not ok and Program.isLost(problem) then
		startAgain(self)
		work()
	elseif not ok then
		error(problem, 0)
	end
end

-- Makes the list fit the game again. `changed` is what surely needs a look, but everything that Studio can be
-- quiet about is compared too: names, spawns, and scripts that other tools write to. `step` runs between small
-- pieces of work and may wait.
-- Returns whether the findings changed. If it stops with an error, the next call carries on where this one stopped.
function Session.update(self: Session, changed: { [Instance]: boolean }, step: (() -> ())?): boolean
	if self.check == "" then
		return false
	end
	local pause = step or doNothing
	for target in changed do
		self.changed[target] = true
	end
	-- A folder can get another name during a pause. Like any script that this loop has already passed, what is in it
	-- then follows with the next look.
	local pathOf = Paths.finder()
	for _, item in self.known do
		pause()
		if not item.target:IsDescendantOf(game) or pathOf(item.target) ~= item.path or Scanner.read(item.target) ~= item.source then
			self.changed[item.target] = true
		end
	end
	-- A set has no order, but scripts with the same name are numbered in the order that they are met.
	local new, targets = {}, {}
	for target in self.changed do
		if not self.idOf[target] and target:IsDescendantOf(game) then
			table.insert(new, target)
		end
		table.insert(targets, target)
	end
	for _, target in Scanner.inOrder(new) do
		numberOf(self, target)
	end
	table.sort(targets, function(a, b)
		return (self.idOf[a] or 0) < (self.idOf[b] or 0)
	end)
	for _, target in targets do
		takeOver(self, target)
	end
	table.clear(self.changed)
	local watched = {}
	for _, object in self.watched do
		pause()
		if object:IsDescendantOf(game) then
			table.insert(watched, object)
		else
			self.isWatched[object], self.unreadable[object] = nil, nil
			leave(self, object)
		end
	end
	self.watched = watched
	if lookAround(self, pause) then
		self.isStale = true
	end
	local updated = false
	withProgram(self, function()
		if self.isStale then
			sendChanges(self)
		end
		local things = Scanner.check(self.watched, self.unreadable, Objects.world(), pause)
		if not Scanner.isSame(things, self.things) then
			self.things, self.isStale = things, true
		end
		-- Something can get another name without any change in a script.
		if not self.isStale and not Ways.isSame(lookForNames(self, pause), self.missing) then
			self.isStale = true
		end
		if self.isStale then
			recheck(self, pause)
			updated = true
		end
	end)
	return updated
end

-- Gives everything in an answer that is about a script or a thing its `target`, to open it.
local function findTargets(self: Session, value: any)
	if type(value) ~= "table" then
		return
	end
	for _, inner in value do
		findTargets(self, inner)
	end
	local item, entry = self.known[value.script], self.tree[value.id]
	if item then
		value.target, value.twin = item.target, item.twin
	elseif entry then
		value.target = entry.target
	end
end

-- Asks the program about the game as it is right now: see Program.question. Returns the answer, and whether the list of
-- findings changed on the way.
function Session.ask(self: Session, path: string, question: { [string]: any }, step: (() -> ())?): (any, boolean)
	if self.check == "" then
		error("Check your game first, and try again.", 0)
	end
	local pause = step or doNothing
	local updated = self:update({}, pause)
	local answer
	withProgram(self, function()
		if self.isStale then -- The program was opened again.
			sendChanges(self)
			recheck(self, pause)
			updated = true
		end
		answer = Program.question(self.check, self.revision, self.count, path, question)
	end)
	findTargets(self, answer)
	return answer, updated
end

-- What the program calls something in the game, or nil if it wasn't told about it.
function Session.numberOf(self: Session, object: Instance): number?
	local id = self.idOf[object]
	return if id and self.tree[id] then id else nil
end

-- Adds what happened in a playtest to the list. Each playtest replaces the one before.
function Session.setEvents(self: Session, events: { any }, step: (() -> ())?)
	-- The first script with each path, and how many there are.
	local byPath: { [string]: { id: number, count: number } } = {}
	for id, item in self.known do
		local same = byPath[item.path] or { id = id, count = 0 }
		byPath[item.path] = { id = math.min(id, same.id), count = same.count + 1 }
	end
	self.events = {}
	for _, event in events do
		if type(event) == "table" and type(event.rule) == "string" and type(event.where) == "string" then
			local where, note = Paths.original(event.where), event.note
			local found = byPath[where]
			if found and found.count > 1 then
				-- An error only has the name in it.
				note = `{note or ""}\n{found.count} scripts have this name, so it can also be about another one of them.`
			end
			table.insert(self.events, { rule = event.rule, where = where, line = tonumber(event.line), note = note, measured = event.measured, script = if found then found.id else nil })
		end
	end
	self.isStale = true
	self:update({}, step)
end

-- The script with this path in a playtest, or nil if there is none or more than one.
function Session.find(self: Session, path: string): Instance?
	local where, found = Paths.original(path), nil
	for _, item in self.known do
		if item.path == where then
			if found then
				return nil
			end
			found = item.target
		end
	end
	return found
end

-- Checks only what is inside one model, apart from everything else. Used for models that were just added.
function Session.inspect(root: Instance): { any }
	local found = Scanner.empty()
	local objects = root:GetDescendants()
	table.insert(objects, root)
	Scanner.collect(objects, found, doNothing)
	local one = Session.new()
	takeAll(one, found, doNothing)
	one.check = Program.start()
	local ok, problem = pcall(function()
		sendChanges(one)
		one.things = Scanner.check(one.watched, one.unreadable, nil, doNothing)
		recheck(one, doNothing)
	end)
	pcall(Program.finish, one.check)
	if not ok then
		error(problem, 0)
	end
	return one.findings
end

-- Changes ----------------------------------------------------------------------

-- Studio's history never keeps the text of a script, so its own Undo can't bring that back. But it tells the name of
-- the step that it undoes, and then `follow` moves the text. For a step there has to be a change that Studio does keep:
-- an attribute that is there for a moment. Nothing of it stays in the game.
local MARK_SECONDS = 0.1

local function mark(name: string)
	local place = game:GetService("ServerStorage")
	place:SetAttribute(Tree.MARK, name)
	pcall(task.wait, MARK_SECONDS)
	place:SetAttribute(Tree.MARK, nil)
end

-- Makes a change to the game one step for Studio's own Undo. `work` returns whether it did anything.
-- `step` is the name for a change of script text, which needs a mark.
function Session.record(title: string, work: () -> boolean, step: string?): boolean
	-- This gives nothing during a playtest, or while another recording runs. The change is still fine.
	local asked, recording = pcall(function()
		-- What nobody recorded until now would be undone together with this change.
		if not ChangeHistoryService:IsRecordingInProgress() then
			ChangeHistoryService:SetWaypoint("Before Chat Rule Checker")
		end
		return ChangeHistoryService:TryBeginRecording(step or "ChatRuleChecker", title)
	end)
	local ok, changed = pcall(work)
	if asked and recording then
		pcall(function()
			if ok and changed and step then
				mark(step)
			end
		end)
		pcall(function()
			ChangeHistoryService:FinishRecording(recording, if ok and changed then Enum.FinishRecordingOperation.Commit else Enum.FinishRecordingOperation.Cancel)
		end)
	end
	if not ok then
		error(changed, 0)
	end
	return changed
end

-- A name for the next step. The time is in it, because Studio's history can still have steps from before the plugin was
-- started again.
local function nextStep(self: Session): string
	self.lastStep += 1
	return `ChatRuleChecker {os.time()} {self.lastStep}`
end

-- Replaces a script's text, but only if it is still exactly what we expect.
local function replaceSource(target: any, expected: string, text: string): boolean
	local matched = false
	local ok = pcall(function()
		ScriptEditorService:UpdateSourceAsync(target, function(old)
			matched = old == expected
			return if matched then text else nil
		end)
	end)
	return ok and matched and Scanner.read(target) == text
end

local function remember(self: Session, batch: Batch)
	table.insert(self.done, batch)
	self.steps[batch.name] = { batch = batch.name, back = false }
	if #self.done > MOST_UNDO then
		table.remove(self.done, 1)
	end
	-- After a new change, the old way forward no longer fits.
	table.clear(self.undone)
end

-- Writes one fix. Returns nil if the script isn't the one that was checked any more.
local function fixOne(self: Session, finding: any): Change?
	local item: Known = finding.item
	if self.known[finding.script] ~= item or Scanner.read(item.target) ~= item.source then
		return nil
	end
	local fixed = Fixes.apply(item.source, finding.edits)
	if not fixed or fixed == item.source or not replaceSource(item.target, item.source, fixed) then
		return nil
	end
	return { target = item.target, before = item.source, after = fixed }
end

-- Fixes these problems. Fixes in one script can move or solve each other, so each round fixes at most one problem in
-- each script, and then the game is checked again. `step` runs before each fix and may stop with an error.
-- What was fixed until then stays, and can be undone. Returns how many were fixed, what went wrong, and the first reason
-- why a fix wasn't made, as the end of a sentence.
function Session.fix(self: Session, findings: { any }, step: ((number) -> ())?): (number, any, string?)
	local wanted: { [string]: boolean } = {}
	for _, finding in findings do
		wanted[Report.exactKey(finding)] = true
	end
	local batch: { Change } = {}
	local wasRestarted = false
	local reason: string? = nil
	-- What the person saw before they agreed. For many at once they only saw how many there are.
	local seen = if #findings == 1 then Fixes.preview(findings[1].edits) else nil

	local function writeRound(round: { any }, good: { boolean }, why: { string }, changed: { [Instance]: boolean })
		for index, finding in round do
			if step then
				step(#batch)
			end
			wanted[Report.exactKey(finding)] = nil
			reason = reason or (if good[index] then nil else why[index])
			local change = if good[index] then fixOne(self, finding) else nil
			if change then
				table.insert(batch, change)
				changed[change.target] = true
			end
		end
	end
	local function fixRound(): boolean
		local round, ids, placeOf = {}, {}, {}
		for _, finding in self.findings do
			if finding.fixable and wanted[Report.exactKey(finding)] then
				if seen and Fixes.preview(finding.edits) ~= seen then
					reason = "the script changed, and the fix with it. Look at the new one first."
					continue
				end
				local place = placeOf[finding.script] or #round + 1
				-- Equal ones are fixed from the last to the first, because the ones after a solved one get another number.
				if not round[place] or finding.number > round[place].number then
					placeOf[finding.script], round[place], ids[place] = place, finding, finding.id
				end
			end
		end
		if #round == 0 then
			return false
		end
		local answered, good, why = pcall(Program.tryFixes, self.check, self.revision, ids)
		if not answered then
			if not Program.isLost(good) or wasRestarted then
				error(good, 0)
			end
			wasRestarted = true
			startAgain(self)
			self:update({})
			return true
		end
		local changed = {}
		local ok, problem = pcall(writeRound, round, good, why, changed)
		if next(changed) then
			self:update(changed)
		end
		if not ok then
			error(problem, 0)
		end
		return true
	end

	local ok, problem = true, nil
	local name = nextStep(self)
	Session.record(if #findings == 1 then "Fix a problem" else "Fix problems", function()
		ok, problem = pcall(function()
			while fixRound() do
			end
		end)
		return #batch > 0
	end, name)
	if #batch > 0 then
		remember(self, { name = name, changes = batch })
	end
	return #batch, if ok then nil else problem, reason
end

-- What is there now of what was changed.
local function readNow(change: Change): string?
	return if change.isName then change.target.Name else Scanner.read(change.target)
end
local function replace(change: Change, expected: string, text: string): boolean
	if not change.isName then
		return replaceSource(change.target, expected, text)
	elseif change.target.Name ~= expected then
		return false
	end
	return (pcall(function()
		change.target.Name = text
	end))
end

-- Writes a new name into all scripts that have the old one. `edits` is what the program answered to "/rename", and
-- `thing` is what gets the name itself, if it is something in the game. Either all of it is done or nothing.
-- Returns how many scripts were changed, or nil and the reason. Then come problems of the check afterwards.
function Session.rename(self: Session, edits: { any }, thing: Instance?, to: string): (number?, any)
	local changes: { Change } = {}
	for _, one in edits do
		local item = self.known[one.script]
		local after = if item and item.text == one.text and Scanner.read(item.target) == item.source and Paths.clean(item.source) == item.source then Fixes.apply(item.source, one.edits) else nil
		if not after then
			return nil, `{one.where} changed since. Look at the new name again.`
		end
		table.insert(changes, { target = item.target, before = item.source, after = after })
	end
	if thing then
		if not thing:IsDescendantOf(game) then
			return nil, "It isn't in the game any more."
		end
		table.insert(changes, { target = thing, before = thing.Name, after = to, isName = true })
	end
	local name = nextStep(self)
	local refused: Change? = nil
	Session.record("Rename", function()
		for index, change in changes do
			if not replace(change, change.before, change.after) then
				refused = change
				for back = index - 1, 1, -1 do
					replace(changes[back], changes[back].after, changes[back].before)
				end
				return false
			end
		end
		return true
	end, name)
	if refused then
		return nil, `{Paths.of(refused.target)} can't be changed. Somebody else may be editing it.`
	end
	remember(self, { name = name, changes = changes })
	local targets = {}
	for _, change in changes do
		targets[change.target] = true
	end
	local ok, problem = pcall(self.update, self, targets)
	return #edits, if ok then nil else problem
end

-- Moves one batch of changes back (or forward again). Scripts that were edited since keep their edits, and can be
-- tried again later. `step` is the name of the new step in Studio's history, if there should be one.
-- Returns how many changes were moved, how many there were, and what went wrong afterwards.
local function move(self: Session, back: boolean, name: string?, step: string?): (number, number, any)
	local from, to = self.done, self.undone
	if not back then
		from, to = to, from
	end
	local index = #from
	while name and index > 0 and from[index].name ~= name do
		index -= 1
	end
	local batch = from[index]
	if not batch then
		return 0, 0, nil
	end
	local changes = batch.changes
	local moved: { Change }, left: { Change } = {}, {}
	local isEdited = false
	local function write(): boolean
		-- One script can be in a batch more than once, so undo has to go backwards.
		for at = if back then #changes else 1, if back then 1 else #changes, if back then -1 else 1 do
			local change = changes[at]
			local expected, text = change.after, change.before
			if not back then
				expected, text = change.before, change.after
			end
			-- The person may have been faster, with Undo in the script itself.
			local now = readNow(change)
			local isMoved = now == text or replace(change, expected, text)
			isEdited = isEdited or (not isMoved and now ~= expected)
			local list = if isMoved then moved else left
			table.insert(list, if back then 1 else #list + 1, change)
		end
		return #moved > 0
	end
	if step then
		Session.record(if back then "Undo a fix" else "Redo a fix", write, step)
		self.steps[step] = { batch = batch.name, back = back }
	else
		write()
	end
	table.remove(from, index)
	if #left > 0 then
		-- What the person edited may never fit again, so it must not stand in the way of older changes.
		table.insert(from, if isEdited then 1 else index, { name = batch.name, changes = left })
	end
	if #moved == 0 then
		return 0, #changes, nil
	end
	table.insert(to, { name = batch.name, changes = moved })
	local targets = {}
	for _, change in moved do
		targets[change.target] = true
	end
	local ok, problem = pcall(self.update, self, targets)
	return #moved, #changes, if ok then nil else problem
end

function Session.undo(self: Session): (number, number, any)
	return move(self, true, nil, nextStep(self))
end

function Session.redo(self: Session): (number, number, any)
	return move(self, false, nil, nextStep(self))
end

-- Whether a step in Studio's history is about script text that this plugin changed.
function Session.isStep(self: Session, name: string): boolean
	return self.steps[name] ~= nil
end

-- Studio undid (or did again) the step with this name, so the text of the scripts has to follow.
-- Returns whether that means back, and then the same as `undo`.
function Session.follow(self: Session, name: string, undone: boolean): (boolean, number, number, any)
	local step = self.steps[name]
	-- To undo an undo is to do it again.
	local back = step.back ~= undone
	return back, move(self, back, step.batch)
end

-- Takes something out of the game, in a way that Studio's own Undo brings back.
function Session.remove(object: Instance): boolean
	return Session.record("Remove a model", function()
		-- Not Destroy, which can't be undone.
		return (pcall(function()
			(object :: any).Parent = nil
		end))
	end)
end

return Session
end)()

local WatcherModule = (function()
-- Notices changes while the person works: edited scripts, things that come and go, and models that were just added.
-- Studio has no event for a changed name or a moved spawn. Session.update looks for those.

local ScriptEditorService = game:GetService("ScriptEditorService")

local Cleaner = CleanerModule
local Scanner = ScannerModule

local Watcher = {}

-- Long enough to finish a word, short enough to feel immediate.
local PAUSE = 1.5

-- Returns whether changes are still coming in, for example because the person is typing.
-- `onChange` gets everything worth a look that changed, and the outermost new things that have scripts in them.
function Watcher.start(cleaner: any, onChange: ({ [Instance]: boolean }, { Instance }) -> ()): () -> boolean
	local changed: { [Instance]: boolean } = {}
	local added: { [Instance]: boolean } = {}
	local due, waiting, stopped = 0, false, false

	local function flush()
		local all, new = changed, added
		changed, added = {}, {}
		local roots, seen = {}, {}
		for object in all do
			if new[object] and Scanner.isScript(object) and object:IsDescendantOf(game) then
				local root = object
				while root.Parent and new[root.Parent] do
					root = root.Parent
				end
				if not seen[root] then
					seen[root] = true
					table.insert(roots, root)
				end
			end
		end
		if next(all) then
			onChange(all, roots)
		end
	end
	-- Waits for the end of a row of changes. One timer is enough, however many things are added at once.
	local function soon()
		due = os.clock() + PAUSE
		if waiting then
			return
		end
		waiting = true
		task.spawn(function()
			while os.clock() < due do
				task.wait(due - os.clock())
			end
			waiting = false
			if not stopped then
				flush()
			end
		end)
	end

	for _, name in Scanner.PLACES do
		local ok, service = pcall(function()
			return game:GetService(name)
		end)
		if ok then
			cleaner:listen(service.DescendantAdded, function(object)
				added[object] = true
				if Scanner.isWorthALook(object) then
					changed[object] = true
				end
				soon()
			end)
			cleaner:listen(service.DescendantRemoving, function(object)
				added[object] = nil
				if Scanner.isWorthALook(object) then
					changed[object] = true
					soon()
				end
			end)
		end
	end
	cleaner:listen(ScriptEditorService.TextDocumentDidChange, function(document)
		local target = if document:IsCommandBar() then nil else document:GetScript()
		if target then
			changed[target] = true
			soon()
		end
	end)
	cleaner:add(function()
		stopped = true
	end)
	return function()
		return waiting
	end
end

return Watcher
end)()

local RecorderModule = (function()
-- Measures a playtest: once per second a few numbers that Studio tells, and what happens in the game meanwhile.
-- It only looks, and only if the person turned it on. What Studio doesn't tell is noted as missing, never as 0.

local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
local Stats = game:GetService("Stats") :: any

local Cleaner = CleanerModule
local Paths = PathsModule

local Recorder = {}

local LOOK_EVERY = 1
-- Looks go away in groups. What isn't sent yet when the playtest ends is lost, so not too many.
local LOOKS_TOGETHER = 3
local CLASSES_EVERY = 5
local MOST_CLASSES = 60
-- A game that makes more objects than this in a second would feel it if each one was counted.
local MOST_CHANGES = 5000
local PROFILE_SECONDS, PROFILE_RATE = 5, 1000
local PATIENCE = 10
local MOST_PARTS, MOST_FUNCTIONS, LONGEST_TEXT = 200, 10, 200

-- The names are those of sharp-luau/src/playtest/report.rs.
type Reader = { name: string, property: string, times: number? }
local READERS: { Reader } = {
	{ name = "instances", property = "InstanceCount" },
	{ name = "physics", property = "PhysicsStepTime", times = 1000 },
	{ name = "physics.moving", property = "MovingPrimitivesCount" },
	{ name = "physics.contacts", property = "ContactsCount" },
	{ name = "net.send", property = "DataSendKbps" },
	{ name = "net.receive", property = "DataReceiveKbps" },
}
-- Only the server knows this one, and only a player's side draws.
local SERVER_READERS: { Reader } = { { name = "heartbeat", property = "HeartbeatTime", times = 1000 } }
local PLAYER_READERS: { Reader } = {
	{ name = "draw.calls", property = "SceneDrawcallCount" },
	{ name = "draw.triangles", property = "SceneTriangleCount" },
}
local TAGS = { ["memory.scripts"] = "LuaHeap", ["memory.instances"] = "Instances", ["memory.signals"] = "Signals" }
local EFFECTS = {
	ParticleEmitter = true, Beam = true, Trail = true, Fire = true, Smoke = true, Sparkles = true, Explosion = true, Highlight = true,
	PointLight = true, SpotLight = true, SurfaceLight = true,
}
-- Where a game keeps its things. Studio's own parts of the tree aren't the game's.
local PLACES = { "Workspace", "Players", "Lighting", "ReplicatedFirst", "ReplicatedStorage", "ServerScriptService", "ServerStorage", "SoundService", "StarterGui", "StarterPack", "StarterPlayer", "Teams" }

type Look = { side: string?, number: number?, points: { any }, marks: { any }, missing: { string }, held: { any }, slow: { any } }
type Recorder = {
	mark: (kind: string) -> (),
	snapshot: () -> string?, -- Why it didn't work, if it didn't.
	profile: () -> string?,
}

local function isNumber(value: any): boolean
	return type(value) == "number" and value == value and math.abs(value) < 1e15
end

local function newLook(): Look
	return { points = {}, marks = {}, missing = {}, held = {}, slow = {} }
end

-- Seconds on the clock of this computer, which all copies of the plugin share.
local function now(): number
	return DateTime.now().UnixTimestampMillis / 1000
end

local function service(name: string): any
	local found, result = pcall(function()
		return game:GetService(name :: any)
	end)
	return if found then result else nil
end

-- What a player's copy sent, with nothing in it but what a copy of the plugin sends. A player of the game could send
-- anything. Only the plugin's own button makes a mark there.
function Recorder.clean(look: any): Look
	local clean = newLook()
	if type(look) ~= "table" then
		return clean
	end
	local function each(name: string, most: number, take: (any) -> ())
		local list = look[name]
		if type(list) == "table" then
			for index = 1, math.min(#list, most) do
				take(list[index])
			end
		end
	end
	local function text(value: any): string?
		return if type(value) == "string" and utf8.len(value) then string.sub(value, 1, LONGEST_TEXT) else nil
	end
	each("points", 2 * LOOKS_TOGETHER, function(point)
		if type(point) ~= "table" or not isNumber(point.t) or type(point.v) ~= "table" then
			return
		end
		local values, count = {}, 0
		for name, value in point.v do
			count += 1
			if count <= 2 * MOST_CLASSES and type(name) == "string" and string.find(name, "^[%w.]+$") and #name < 80 and isNumber(value) then
				values[name] = value
			end
		end
		table.insert(clean.points, { t = point.t, v = values, away = point.away == true, busy = point.busy == true })
	end)
	each("marks", 10, function(mark)
		if type(mark) == "table" and isNumber(mark.t) and mark.kind == "mark" then
			table.insert(clean.marks, { t = mark.t, kind = "mark", players = #Players:GetPlayers() })
		end
	end)
	each("missing", MOST_CLASSES, function(name)
		if text(name) then
			table.insert(clean.missing, text(name) :: string)
		end
	end)
	each("held", 1, function(snapshot)
		if type(snapshot) ~= "table" or not isNumber(snapshot.t) or type(snapshot.parts) ~= "table" then
			return
		end
		local parts = {}
		for index = 1, math.min(#snapshot.parts, MOST_PARTS) do
			local part = snapshot.parts[index]
			if type(part) == "table" and text(part.script) and text(part.class) and isNumber(part.count) then
				table.insert(parts, { script = text(part.script), class = text(part.class), count = part.count })
			end
		end
		table.insert(clean.held, { t = snapshot.t, parts = parts })
	end)
	return clean
end

-- How many objects of each class are in the game. Counts, and never holds an object.
local function countClasses(cleaner: any): { get: (name: string) -> number?, moved: () -> { [string]: number }?, look: () -> () }
	local counts: { [string]: number }? = {}
	local moved: { [string]: boolean }, kinds = {}, 0
	local changes = 0
	local mine = Cleaner.new()
	cleaner:add(function()
		mine:clean()
	end)
	local function change(object: Instance, by: number)
		if not counts then
			return
		end
		changes += 1
		if changes > MOST_CHANGES then
			counts = nil
			mine:clean()
			return
		end
		local class = object.ClassName
		counts[class] = (counts[class] or 0) + by
		if not moved[class] and kinds < MOST_CLASSES then
			moved[class] = true
			kinds += 1
		end
	end
	for _, name in PLACES do
		local place = service(name)
		if place and counts then
			for _, object in place:GetDescendants() do
				counts[object.ClassName] = (counts[object.ClassName] or 0) + 1
			end
			mine:listen(place.DescendantAdded, function(object)
				change(object, 1)
			end)
			mine:listen(place.DescendantRemoving, function(object)
				change(object, -1)
			end)
		end
	end
	local self = {}
	function self.get(class: string): number?
		return if counts then counts[class] or 0 else nil
	end
	-- The classes with another number than at the start, now or before.
	function self.moved(): { [string]: number }?
		if not counts then
			return nil
		end
		local result = {}
		for class in moved do
			result[class] = counts[class]
		end
		return result
	end
	function self.look()
		changes = 0
	end
	return self
end

-- Whether somebody plays, and whether they look at the window at all.
local function watchPerson(cleaner: any): (() -> (boolean?, boolean))
	local input = service("UserInputService")
	if not input then
		return function()
			return nil, false
		end
	end
	local held, wasBusy, isAway = 0, false, false
	cleaner:listen(input.InputBegan, function()
		held += 1
		wasBusy = true
	end)
	cleaner:listen(input.InputEnded, function()
		held = math.max(0, held - 1)
	end)
	cleaner:listen(input.WindowFocused, function()
		isAway = false
	end)
	cleaner:listen(input.WindowFocusReleased, function()
		-- Keys that are let go of now are never heard.
		isAway, held = true, 0
	end)
	return function()
		local isBusy = wasBusy or held > 0
		wasBusy = false
		return isBusy, isAway
	end
end

-- `send` gets a group of looks every few seconds. `isPlayed` says on the server whether somebody plays, or nil if nobody
-- can know. A change of the attribute `markOn` of the workspace is a mark, if it has a name.
function Recorder.start(cleaner: any, send: (look: Look) -> (), isPlayed: (() -> boolean?)?, markOn: string): Recorder
	local isServer = RunService:IsServer()
	local look, looks = newLook(), 0
	local classes = countClasses(cleaner)
	local person = if isServer then nil else watchPerson(cleaner)
	local missing: { [string]: boolean } = {}
	local running = true
	local frames, longest, seconds = 0, 0, 0

	cleaner:listen(RunService.Heartbeat, function(passed)
		frames += 1
		seconds += passed
		longest = math.max(longest, passed)
	end)

	local function flush()
		if #look.points + #look.marks + #look.held + #look.slow > 0 then
			local full = look
			look = newLook()
			send(full)
		end
	end
	local function readAll(): { [string]: number }
		local values: { [string]: number } = {}
		local function note(name: string, get: () -> any, times: number?)
			local ok, value = pcall(get)
			if ok and isNumber(value) then
				values[name] = value * (times or 1)
			elseif not missing[name] then
				missing[name] = true
				table.insert(look.missing, name)
			end
		end
		for _, readers in { READERS, if isServer then SERVER_READERS else PLAYER_READERS } do
			for _, reader in readers do
				note(reader.name, function()
					return Stats[reader.property]
				end, reader.times)
			end
		end
		note("memory", function()
			return Stats:GetTotalMemoryUsageMb()
		end)
		for name, tag in TAGS do
			note(name, function()
				-- 0 means that Studio doesn't know it (yet): each of them always needs some. In tests with several players
				-- the server's side told 0 all the time.
				local size = Stats:GetMemoryUsageMbForTag((Enum.DeveloperMemoryTag :: any)[tag])
				return if size ~= 0 then size else nil
			end)
		end
		note("effects", function()
			local count = 0
			for class in EFFECTS do
				count += classes.get(class) :: number
			end
			return count
		end)
		if not isServer and frames > 0 then
			values.frame, values["frame.worst"] = seconds / frames * 1000, longest * 1000
		end
		frames, longest, seconds = 0, 0, 0
		return values
	end
	local function measure()
		local point: any = { t = now(), v = readAll() }
		if person then
			point.busy, point.away = person()
		elseif isPlayed then
			point.busy = isPlayed()
		end
		looks += 1
		if looks % CLASSES_EVERY == 0 then
			for class, count in classes.moved() or {} do
				point.v["class." .. class] = count
			end
		end
		classes.look()
		table.insert(look.points, point)
		if #look.points >= LOOKS_TOGETHER then
			flush()
		end
	end
	task.spawn(function()
		while running do
			task.wait(LOOK_EVERY)
			if running then
				-- Measuring must never be what goes wrong in a playtest.
				pcall(measure)
			end
		end
	end)
	cleaner:add(function()
		running = false
		pcall(flush)
	end)

	local self = {}
	function self.mark(kind: string)
		table.insert(look.marks, { t = now(), kind = kind, players = #Players:GetPlayers() })
	end
	if isServer and markOn ~= "" then
		pcall(function()
			cleaner:listen(workspace:GetAttributeChangedSignal(markOn), function()
				self.mark("mark")
			end)
		end)
	end

	-- Which objects are still in the memory, although they aren't in the game any more, and which script holds them.
	-- The game stands still for a moment, so this only happens when the person asks.
	function self.snapshot(): string?
		local result, isDone = nil, false
		task.spawn(function()
			local ok, tree = pcall(function()
				return (service("SceneAnalysisService") :: any):GetUnparentedInstancesAsync()
			end)
			result, isDone = if ok then tree else nil, true
		end)
		local started = os.clock()
		while not isDone and os.clock() - started < PATIENCE do
			task.wait(0.1)
		end
		if type(result) ~= "table" or type((result :: any).Children) ~= "table" then
			return "Studio didn't tell what is still in the memory."
		end
		local parts = {}
		for _, host in (result :: any).Children do
			for _, class in if type(host) == "table" and type(host.Children) == "table" then host.Children else {} do
				if #parts < MOST_PARTS and type(class) == "table" and isNumber(class.Size) then
					table.insert(parts, { script = string.sub(Paths.original(tostring(host.Name)), 1, LONGEST_TEXT), class = string.sub(tostring(class.Name), 1, LONGEST_TEXT), count = class.Size })
				end
			end
		end
		table.insert(look.held, { t = now(), parts = parts })
		flush()
		return nil
	end

	-- Which functions of the server take the time, for a few seconds. It is always switched off again.
	local isProfiling = false
	function self.profile(): string?
		if isProfiling then
			return "It is measuring already."
		end
		local profiler = service("ScriptProfilerService")
		if not profiler then
			return "This Studio can't measure scripts."
		end
		isProfiling = true
		local mine = Cleaner.new()
		cleaner:add(function()
			mine:clean()
		end)
		local data: string? = nil
		local ok = pcall(function()
			mine:listen(profiler.OnNewData, function(player, text)
				if player == nil then
					data = text
				end
			end)
			local isOn = false
			local function stop()
				if isOn then
					isOn = false
					profiler:ServerStop()
				end
			end
			mine:add(stop)
			profiler:ServerStart(PROFILE_RATE)
			isOn = true
			task.wait(PROFILE_SECONDS)
			-- In this order the real Studio told it, during the second call.
			stop()
			profiler:ServerRequestData()
			local started = os.clock()
			while running and not data and os.clock() - started < PATIENCE do
				task.wait(0.1)
			end
		end)
		mine:clean()
		isProfiling = false
		local read, slow = pcall(function()
			return Recorder.slowest(profiler:DeserializeJSON(data))
		end)
		if not ok or not read or #slow == 0 then
			return "Studio didn't tell which scripts were busy."
		end
		look.slow = slow
		flush()
		return nil
	end
	return self
end

-- The functions that took the most time, without those of plugins and of Roblox. The form of the data isn't promised by
-- Roblox, so anything else than expected gives an empty list.
function Recorder.slowest(data: any): { any }
	local slow, all = {}, 0
	local function list(name: string): { any }
		return if type(data) == "table" and type(data[name]) == "table" then data[name] else {}
	end
	-- The time of a function has that of the functions it calls in it, so adding those up would count much of it twice.
	for _, node in list("Nodes") do
		if type(node) == "table" and isNumber(node.Duration) then
			all += node.Duration
		end
	end
	for _, func in list("Functions") do
		if type(func) ~= "table" or not isNumber(func.TotalDuration) then
			continue
		end
		local source = if type(func.Source) == "string" then func.Source else ""
		local place = string.match(source, "^([%a]+)%.")
		-- Plugins are "user_Name.rbxmx.Script" or "cloud_1234.Script", and Roblox's own code isn't in a service of the game.
		if place and (table.find(PLACES, place) or place == "Workspace") then
			table.insert(slow, { script = string.sub(source, 1, LONGEST_TEXT), name = string.sub(tostring(func.Name or ""), 1, LONGEST_TEXT), line = tonumber(func.Line) or 0, time = func.TotalDuration })
		end
	end
	table.sort(slow, function(one, other)
		return one.time > other.time
	end)
	for index = #slow, 1, -1 do
		if index > MOST_FUNCTIONS or all <= 0 then
			table.remove(slow, index)
		else
			-- A function that calls itself can be counted more than once.
			slow[index].share = math.min(1, slow[index].time / all)
			slow[index].time = nil
		end
	end
	return slow
end

return Recorder
end)()

local PlaytestModule = (function()
-- The part that runs inside a playtest: it notes errors, and players who appear in the wrong place.
-- It only looks. The checker program carries the news to the plugin in the window where the game is made.

local LocalizationService = game:GetService("LocalizationService")
local LogService = game:GetService("LogService")
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
local ScriptContext = game:GetService("ScriptContext")

local Cleaner = CleanerModule
local Objects = ObjectsModule
local Paths = PathsModule
local Program = ProgramModule
local Recorder = RecorderModule

local Playtest = {}

local MOST_EVENTS = 100
-- What is left out is counted, but not without an end. The panel then says "more than".
Playtest.MOST_LEFT = 10000
-- Groups of measurements that wait for the checker program: a few minutes. Older ones make room, and leave a gap.
local MOST_LOOKS = 100
-- After this long without a word from a player's copy, nobody knows whether somebody plays.
local PLAYER_SILENCE = 10
local SEND_EVERY = 0.5
-- Roblox places a character on a spawn within a moment. After that, how far is still "at" it?
local SETTLE, NEAR, NEAR_HEIGHT = 0.5, 12, 30
local EARLY = 5
local LONGEST_NOTE = 300
local ROOM = 10
local REMOTE = "ChatRuleCheckerPlaytest"

-- Turns an error into something to show. Returns nil for errors that aren't from a script in the game.
function Playtest.readError(message: string, trace: string, source: Instance?): any?
	-- "ServerScriptService.Shop:12: attempt to index nil", where the first part can be a module.
	local where, line, note = string.match(message, "^(.-):(%d+): (.*)$")
	if not where then
		where, line = string.match(trace, "^%s*([^\n]-), line (%d+)")
		note = message
	end
	if source and not where then
		where = Paths.of(source)
	end
	local service = string.match(where or "", "^([^.]+)%.")
	if not service or not (pcall(function()
		assert(game:FindFirstChild(service))
	end)) then
		return nil
	end
	return { rule = "test-error", where = where, line = tonumber(line), note = string.sub(note, 1, LONGEST_NOTE) }
end

-- The game's scripts start before the plugins, so their first errors have no listener yet. The output still has them:
-- the error, then "Stack Begin", a line for each place, and "Stack End". Studio keeps the newest 512 lines.
local function readOutput(tell: (string, string) -> ())
	local lines = LogService:GetLogHistory()
	for index, line in lines do
		if line.messageType == Enum.MessageType.MessageError then
			local trace = {}
			if lines[index + 1] and lines[index + 1].message == "Stack Begin" then
				for next = index + 2, #lines do
					local where, number = string.match(lines[next].message, "^Script '(.*)', Line (%d+)")
					if not where then
						break
					end
					table.insert(trace, `{where}, line {number}`)
				end
			end
			tell(line.message, table.concat(trace, "\n"))
		end
	end
end

-- The nearest spawn this player can use, and how far away it is on the ground and in height.
local function nearestSpawn(player: Player, position: Vector3): (any, number, number)
	local best, distance, height = nil, math.huge, 0
	for _, spawn: any in workspace:GetDescendants() do
		if spawn.ClassName == "SpawnLocation" and spawn.Enabled and (spawn.Neutral or (not player.Neutral and spawn.TeamColor == player.TeamColor)) then
			local away = position - spawn.Position
			-- From the edge of the spawn, because some spawns are as large as a room.
			local ground = math.max(0, Vector3.new(away.X, 0, away.Z).Magnitude - math.max(spawn.Size.X, spawn.Size.Z) / 2)
			if ground < distance then
				best, distance, height = spawn, ground, math.abs(away.Y)
			end
		end
	end
	return best, distance, height
end

local function watchCharacter(player: Player, character: Model, tell: (any) -> ())
	local root = character:WaitForChild("HumanoidRootPart", 10) :: any
	local humanoid = character:FindFirstChildOfClass("Humanoid")
	if not root or not humanoid then
		return
	end
	local where = "Workspace"
	task.wait(SETTLE)
	if root.Parent then
		local spawn, distance, height = nearestSpawn(player, root.Position)
		if spawn then
			where = Paths.of(spawn)
			if distance > NEAR or height > NEAR_HEIGHT then
				tell({ rule = "test-far-spawn", where = where, note = `{math.round(math.max(distance, height))} studs away from the nearest spawn` })
			end
		end
	end
	local bottom = Objects.world().bottom
	local started = os.clock()
	while os.clock() - started < EARLY do
		-- The body can be gone from the game, which is what happens far below the map.
		if not root:IsDescendantOf(workspace) or root.Position.Y < bottom or humanoid.Health <= 0 then
			-- Somebody who leaves or gets a new body on purpose didn't fall.
			if player.Parent and player.Character == character then
				tell({ rule = "test-fell", where = where, note = `After {math.floor((os.clock() - started + SETTLE) * 10) / 10} seconds` })
			end
			return
		end
		task.wait(0.2)
	end
end

-- Which of these events are from the playtest that started at this time. Older ones can be left over when nobody
-- fetched them. Studio says a little late that a playtest started, so there is room before it.
function Playtest.since(events: { any }, started: number): { any }
	local new = {}
	for _, event in events do
		if type(event) == "table" and (tonumber(event.at) or started) >= started - ROOM then
			table.insert(new, event)
		end
	end
	return new
end

-- How to say how much was left out, or nil if nothing was.
function Playtest.leftText(left: { any }, started: number): string?
	local count = 0
	for _, part in Playtest.since(left, started) do
		count += tonumber(part.count) or 0
	end
	if count == 0 then
		return nil
	end
	local isMany = count >= Playtest.MOST_LEFT
	local number = string.gsub(tostring(if isMany then Playtest.MOST_LEFT else count), "(%d)(%d%d%d)$", "%1,%2")
	return `{if isMany then "More than " else ""}{number} more {if count == 1 then "was" else "were"} left out.`
end

-- Only the server of a playtest can send requests, so the players' copies of the plugin tell their news to the
-- server's copy. The way there is only in the playtest, never in the game itself.
local function openWay(cleaner: any, tell: (any) -> (), leave: (player: Player, count: number) -> (), hear: (player: Player, looks: any, wish: any) -> ())
	local remote = Instance.new("RemoteEvent")
	remote.Name = REMOTE
	cleaner:listen(remote.OnServerEvent, function(player, events, left, looks, wish)
		hear(player, looks, wish)
		if type(left) == "number" and left > 0 and left <= Playtest.MOST_LEFT then
			leave(player, math.floor(left))
		end
		if type(events) ~= "table" then
			return
		end
		for index = 1, math.min(#events, MOST_EVENTS) do
			local event = events[index]
			if type(event) == "table" and event.rule == "test-error" and type(event.where) == "string" and type(event.note) == "string" then
				tell({ rule = "test-error", where = string.sub(event.where, 1, LONGEST_NOTE), line = tonumber(event.line), note = string.sub(event.note, 1, LONGEST_NOTE) })
			end
		end
	end)
	-- Not in a place where a game's scripts look for their own things.
	remote.Parent = LocalizationService
	cleaner:add(function()
		remote:Destroy()
	end)
end

-- `measure` is nil if the person didn't ask for measurements. Returns what the person can do with them.
function Playtest.watch(cleaner: any, measure: { markOn: string }?): any?
	local waiting: { any } = {}
	local seen: { [string]: boolean } = {}
	local count, running = 0, true
	-- What was too much, by the name of its rule. Each kind of news is only counted once, like the news itself.
	local left: { [string]: number } = {}
	local leftByPlayer: { [Player]: number } = {}
	local leftHere, leftSent = 0, 0
	local function leave(rule: string, more: number)
		left[rule] = math.min((left[rule] or 0) + more, Playtest.MOST_LEFT)
		leftHere = math.min(leftHere + more, Playtest.MOST_LEFT)
	end
	local function tell(event: any)
		local key = `{event.rule}|{event.where}|{event.line}|{event.note}`
		if event.rule ~= "test-error" then
			-- Once for each spawn is enough.
			key = `{event.rule}|{event.where}`
		end
		if seen[key] or leftHere >= Playtest.MOST_LEFT then
			return
		end
		seen[key] = true
		if count >= MOST_EVENTS then
			leave(event.rule, 1)
			return
		end
		count += 1
		event.at, event.number = os.time(), count
		table.insert(waiting, event)
	end

	local function tellError(message: string, trace: string, source: Instance?)
		local event = Playtest.readError(message, trace, source)
		if event then
			tell(event)
		end
	end
	-- First listen, then look back, so that nothing is missed in between. An error that is in both is told once.
	cleaner:listen(ScriptContext.Error, tellError)
	pcall(readOutput, tellError)
	-- The game's own copy of the players is on the server. Looking at them twice would tell everything twice.
	local isServer = RunService:IsServer()
	local looks: { any } = {}
	local lookNumber = 0
	local function addLook(side: string, look: any)
		lookNumber += 1
		look.side, look.number = side, lookNumber
		table.insert(looks, look)
		if #looks > MOST_LOOKS then
			table.remove(looks, 1)
		end
	end
	local recorder: any? = nil
	local wish: string? = nil
	-- Players only get a number, because their names are nobody's business.
	local sides: { [Player]: string } = {}
	local sideCount, lastHeard = 0, -math.huge
	if isServer then
		openWay(cleaner, tell, function(player, total)
			-- Each copy says how many it left out altogether.
			local known = leftByPlayer[player] or 0
			if total > known then
				leftByPlayer[player] = total
				leave("test-error", total - known)
			end
		end, function(player, sent, wished)
			if not recorder then
				return
			end
			if type(sent) == "table" then
				if not sides[player] then
					sideCount += 1
					sides[player] = `player {sideCount}`
				end
				for index = 1, math.min(#sent, MOST_LOOKS) do
					addLook(sides[player], Recorder.clean(sent[index]))
				end
				lastHeard = os.clock()
			end
			if wished == "snapshot" then
				recorder.snapshot()
			elseif wished == "profile" then
				recorder.profile()
			end
		end)
		local function watchPlayer(player: any)
			cleaner:listen(player.CharacterAdded, function(character)
				if recorder then
					recorder.mark("character")
				end
				watchCharacter(player, character, tell)
			end)
			if player.Character then
				task.spawn(watchCharacter, player, player.Character, tell)
			end
		end
		cleaner:listen(Players.PlayerAdded, function(player)
			if recorder then
				recorder.mark("join")
			end
			watchPlayer(player)
		end)
		if measure then
			cleaner:listen(Players.PlayerRemoving, function(player)
				sides[player], leftByPlayer[player] = nil, nil
				if recorder then
					recorder.mark("leave")
				end
			end)
		end
		for _, player in Players:GetPlayers() do
			watchPlayer(player)
		end
	end
	task.spawn(function()
		while running do
			task.wait(SEND_EVERY)
			if #waiting > 0 or #looks > 0 or leftHere > leftSent or wish then
				local events, leaving = waiting, leftHere
				local measured, wished = looks, wish
				waiting, looks, wish = {}, {}, nil
				local isTold = pcall(function()
					if isServer then
						Program.report(events, left, measured)
					else
						LocalizationService:WaitForChild(REMOTE, 10):FireServer(events, leaving, measured, wished)
					end
				end)
				if isTold then
					leftSent = leaving
				end
				-- Without the program there is nobody to tell yet, and a playtest is no time to complain about it.
				if not isTold then
					table.move(waiting, 1, #waiting, #events + 1, events)
					waiting = events
					table.move(looks, 1, #looks, #measured + 1, measured)
					while #measured > MOST_LOOKS do
						table.remove(measured, 1)
					end
					looks, wish = measured, wish or wished
				end
			end
		end
	end)
	cleaner:add(function()
		running = false
	end)
	if not measure then
		return nil
	end
	local function isPlayed(): boolean?
		if #Players:GetPlayers() == 0 then
			return false
		end
		-- The player's copy knows better.
		return if os.clock() - lastHeard < PLAYER_SILENCE then nil else true
	end
	recorder = Recorder.start(cleaner, function(look)
		addLook("server", look)
	end, if isServer then isPlayed else nil, measure.markOn)
	if isServer then
		return recorder
	end
	-- What the server's copy has to do too, or can do better.
	local here = recorder :: any
	return {
		mark = here.mark,
		snapshot = function()
			wish = "snapshot"
			return here.snapshot()
		end,
		profile = function()
			wish = "profile"
			return nil
		end,
	}
end

return Playtest
end)()

local LookModule = (function()
-- Colours, text sizes and movement of the window. Every colour starts from Studio's own theme, so the window fits
-- in with a light, dark or any future theme. Text is made lighter or darker where it would be hard to read.

local GuiService = game:GetService("GuiService")
local TweenService = game:GetService("TweenService")

local Look = {}

-- What people with normal sight need to read small text (WCAG 2, level AA).
local READABLE = 4.5
-- Text sizes, and how much bigger each choice in the settings makes them.
local SIZES = { small = 14, text = 16, title = 18, head = 22 }
Look.TEXT_SIZES = { "Normal", "Large", "Extra large" }
local SCALES = { ["Normal"] = 1, ["Large"] = 1.2, ["Extra large"] = 1.45 }

local BLACK, WHITE = Color3.new(0, 0, 0), Color3.new(1, 1, 1)
local LABELS = {
	["Fix this"] = Color3.fromRGB(214, 60, 52),
	["Hackable"] = Color3.fromRGB(190, 60, 165),
	["Hidden code"] = Color3.fromRGB(130, 90, 215),
	["Bug"] = Color3.fromRGB(205, 95, 25),
	["Check this"] = Color3.fromRGB(170, 115, 0),
	["February 2027"] = Color3.fromRGB(20, 140, 150),
	["May 2027"] = Color3.fromRGB(50, 120, 215),
	["Maybe"] = Color3.fromRGB(120, 110, 95),
	["Your rule"] = Color3.fromRGB(40, 135, 95),
	["Tidy up"] = Color3.fromRGB(105, 115, 130),
}
local KINDS = {
	info = Color3.fromRGB(50, 120, 215),
	success = Color3.fromRGB(30, 145, 75),
	warning = Color3.fromRGB(190, 125, 0),
	error = Color3.fromRGB(214, 60, 52),
}

-- How light a colour looks, from 0 to 1.
local function lightness(color: Color3): number
	local function part(value: number): number
		return if value <= 0.03928 then value / 12.92 else ((value + 0.055) / 1.055) ^ 2.4
	end
	return 0.2126 * part(color.R) + 0.7152 * part(color.G) + 0.0722 * part(color.B)
end

-- How well one colour can be read on another: 1 is not at all, 21 is black on white.
function Look.contrast(one: Color3, other: Color3): number
	local first, second = lightness(one), lightness(other)
	return (math.max(first, second) + 0.05) / (math.min(first, second) + 0.05)
end

-- The same colour, only as much lighter or darker as it takes to be readable on all these backgrounds.
function Look.readable(color: Color3, backgrounds: { Color3 }): Color3
	local function worst(candidate: Color3): number
		local least = math.huge
		for _, background in backgrounds do
			least = math.min(least, Look.contrast(candidate, background))
		end
		return least
	end
	local goal = if worst(WHITE) > worst(BLACK) then WHITE else BLACK
	for step = 0, 20 do
		local candidate = color:Lerp(goal, step / 20)
		if worst(candidate) >= READABLE then
			return candidate
		end
	end
	return goal
end

-- All colours of the window, by what they are for.
function Look.colors(theme: any): { [string]: Color3 }
	local function studio(name: string): Color3
		return theme:GetColor((Enum.StudioStyleGuideColor :: any)[name])
	end
	local window, text = studio("MainBackground"), studio("MainText")
	local colors = {
		window = window,
		-- Mixed from two of Studio's colours, because Studio has no colour that always differs a little from the background.
		card = window:Lerp(text, 0.05),
		cardHover = window:Lerp(text, 0.09),
		code = window:Lerp(text, 0.12),
		line = window:Lerp(text, 0.2),
		input = studio("InputFieldBackground"),
		inputLine = window:Lerp(text, 0.45),
		tip = window:Lerp(text, 0.16),
		scrim = BLACK,
	}
	local surfaces = { window, colors.card, colors.cardHover, colors.code }
	colors.text = Look.readable(text, { window, colors.card, colors.cardHover, colors.code, colors.input, colors.tip })
	colors.dim = Look.readable(studio("DimmedText"), { window, colors.card, colors.cardHover, colors.code, colors.input })
	colors.link = Look.readable(studio("LinkText"), surfaces)
	-- `towards` is where the background goes with the mouse on it.
	local function button(name: string, back: Color3, front: Color3, towards: Color3)
		colors[name], colors[name .. "Hover"], colors[name .. "Pressed"] = back, back:Lerp(towards, 0.1), back:Lerp(towards, 0.2)
		colors[name .. "Text"] = Look.readable(front, { back, colors[name .. "Hover"], colors[name .. "Pressed"] })
	end
	-- Away from the text, so that it only gets easier to read.
	local main = studio("DialogMainButton")
	local mainText = Look.readable(studio("DialogMainButtonText"), { main })
	button("main", main, mainText, if lightness(mainText) > lightness(main) then BLACK else WHITE)
	button("button", window:Lerp(text, 0.14), text, text)
	-- A coloured text on a hint of the same colour.
	local function tinted(name: string, color: Color3)
		local back = colors.card:Lerp(color, 0.16)
		colors[name .. "Back"], colors[name .. "Line"] = back, back:Lerp(color, 0.6)
		colors[name .. "Text"] = Look.readable(color, { back, colors.card, colors.cardHover })
	end
	for _, list in { LABELS, KINDS } do
		for name, color in list do
			tinted(name, color)
			-- The other text on the same background.
			colors[name .. "Body"] = Look.readable(text, { colors[name .. "Back"] })
		end
	end
	return colors
end

-- `cleaner` stops listening to Studio when the plugin stops.
function Look.new(cleaner: any)
	local self = {}
	local colors = Look.colors(settings().Studio.Theme)
	local painted: { [any]: { [string]: string } } = {}
	local sized: { [any]: string } = {}
	local limited: { [any]: boolean } = {}
	local scale, moves = 1, true

	-- Gives something a colour, and keeps it right when the theme changes.
	function self.paint(object: any, property: string, name: string)
		local mine = painted[object] or {}
		painted[object] = mine
		if mine[property] ~= name then
			mine[property] = name
			object[property] = assert(colors[name], name)
		end
	end
	cleaner:listen(settings().Studio.ThemeChanged, function()
		colors = Look.colors(settings().Studio.Theme)
		for object, mine in painted do
			for property, name in mine do
				object[property] = colors[name]
			end
		end
	end)

	local function sizeOf(name: string): number
		return math.round(SIZES[name] * scale)
	end
	function self.size(object: any, name: string)
		sized[object] = name
		object.TextSize = sizeOf(name)
	end
	-- How much bigger than normal the text is.
	function self.scale(): number
		return scale
	end
	-- One of Look.TEXT_SIZES.
	function self.setTextSize(choice: string)
		scale = SCALES[choice] or 1
		for object, name in sized do
			object.TextSize = sizeOf(name)
		end
	end

	-- Holds a UISizeConstraint until its button is removed. Not in a table with weak keys: Studio may drop an object from
	-- one while it is still on the screen.
	function self.limit(most: any, size: Vector2)
		limited[most] = true
		most.MaxSize = size
	end
	function self.setLimit(size: Vector2)
		for most in limited do
			most.MaxSize = size
		end
	end

	-- Destroys something, and forgets it and what is inside, so that its memory is freed.
	function self.remove(object: Instance)
		painted[object], sized[object] = nil, nil
		for _, inner in object:GetDescendants() do
			painted[inner], sized[inner], limited[inner] = nil, nil, nil
		end
		object:Destroy()
	end
	function self.clear(parent: Instance)
		for _, child in parent:GetChildren() do
			if child:IsA("GuiObject") then
				self.remove(child)
			end
		end
	end

	function self.setMotion(on: boolean)
		moves = on
	end
	-- Moves something there, or puts it there at once for people who don't want movement. `again` goes on forever.
	function self.move(object: any, seconds: number, goal: { [string]: any }, again: boolean?): any?
		if not moves or GuiService.ReducedMotionEnabled then
			if not again then
				for property, value in goal do
					object[property] = value
				end
			end
			return nil
		end
		local info = TweenInfo.new(seconds, if again then Enum.EasingStyle.Linear else Enum.EasingStyle.Quad, Enum.EasingDirection.Out, if again then -1 else 0)
		local tween = TweenService:Create(object, info, goal)
		tween:Play()
		return tween
	end

	return self
end

return Look
end)()

local ControlsModule = (function()
-- The building blocks of the window: texts, buttons, switches, tips and questions. They know nothing about problems.

local Controls = {}

local ROUND = 6
local TALL = 1e5
local SECONDS_TO_TIP, TIP_WIDTH = 0.5, 260
-- Characters that every font has.
local BADGES = { info = "i", success = "✓", warning = "!", error = "!" }

-- What a message can offer to do.
type Offer = { text: string, onClick: () -> () }

-- `look` is from Look.new. `layer` lies over the whole window, for tips and questions.
function Controls.new(look: any, layer: any)
	local self = {}

	-- Arranging --------------------------------------------------------------------

	function self.list(parent: Instance, gap: number, sideways: boolean?): any
		local layout = Instance.new("UIListLayout") :: any
		layout.SortOrder = Enum.SortOrder.LayoutOrder
		layout.Padding = UDim.new(0, gap)
		if sideways then
			layout.FillDirection = Enum.FillDirection.Horizontal
			layout.ItemLineAlignment = Enum.ItemLineAlignment.Center
			layout.Wraps = true
		end
		layout.Parent = parent
		return layout
	end
	function self.pad(parent: Instance, height: number, width: number?): any
		local padding = Instance.new("UIPadding")
		padding.PaddingTop = UDim.new(0, height)
		padding.PaddingBottom = UDim.new(0, height)
		padding.PaddingLeft = UDim.new(0, width or height)
		padding.PaddingRight = UDim.new(0, width or height)
		padding.Parent = parent
		return padding
	end
	function self.round(parent: Instance, size: number?)
		local corner = Instance.new("UICorner")
		corner.CornerRadius = UDim.new(0, size or ROUND)
		corner.Parent = parent
	end
	function self.outline(parent: Instance, color: string): any
		local stroke = Instance.new("UIStroke")
		stroke.ApplyStrokeMode = Enum.ApplyStrokeMode.Border
		look.paint(stroke, "Color", color)
		stroke.Parent = parent
		return stroke
	end
	-- As wide as its parent and as high as what is inside. `sideways` puts things next to each other, and goes on below.
	function self.area(parent: Instance, order: number, gap: number, sideways: boolean?): any
		local area = Instance.new("Frame")
		area.BackgroundTransparency = 1
		area.BorderSizePixel = 0
		area.Size = UDim2.fromScale(1, 0)
		area.AutomaticSize = Enum.AutomaticSize.Y
		area.LayoutOrder = order
		area.Parent = parent
		self.list(area, gap, sideways)
		return area
	end
	function self.card(parent: Instance, order: number, gap: number, color: string?): any
		local card = self.area(parent, order, gap)
		card.BackgroundTransparency = 0
		look.paint(card, "BackgroundColor3", if color then color .. "Back" else "card")
		self.round(card)
		self.pad(card, 12)
		if color then
			self.outline(card, color .. "Line")
		end
		return card
	end
	-- Something that scrolls: the frame, and the area inside that things go in. `centred` puts it in the middle
	-- when there is room.
	function self.scroller(parent: Instance, gap: number, centred: boolean?): (any, any)
		local frame = Instance.new("ScrollingFrame") :: any
		frame.Size = UDim2.fromScale(1, 1)
		frame.BackgroundTransparency = 1
		frame.BorderSizePixel = 0
		frame.ScrollBarThickness = 8
		frame.CanvasSize = UDim2.new()
		frame.ScrollingDirection = Enum.ScrollingDirection.Y
		look.paint(frame, "ScrollBarImageColor3", "inputLine")
		frame.Parent = parent
		-- Studio makes a text no higher than the nearest parent with a fixed height, and cuts off the rest. In
		-- a low window that would be the scrolling frame, so there is a very high one in between.
		local tall = Instance.new("Frame")
		tall.Name = if centred then "TallCentred" else "Tall"
		tall.BackgroundTransparency = 1
		tall.BorderSizePixel = 0
		tall.Size = UDim2.new(1, 0, 0, TALL)
		tall.Parent = frame
		local inside = self.area(tall, 1, gap)
		local function fit()
			local height = inside.AbsoluteSize.Y
			frame.CanvasSize = UDim2.fromOffset(0, height)
			if centred then
				inside.Position = UDim2.fromOffset(0, math.max(0, (frame.AbsoluteSize.Y - height) // 2))
				inside:FindFirstChildOfClass("UIListLayout").HorizontalAlignment = Enum.HorizontalAlignment.Center
			end
		end
		fit()
		inside:GetPropertyChangedSignal("AbsoluteSize"):Connect(fit)
		frame:GetPropertyChangedSignal("AbsoluteSize"):Connect(fit)
		-- What the tip is about moves away from the mouse, and Studio doesn't say so.
		frame:GetPropertyChangedSignal("CanvasPosition"):Connect(function()
			self.hideTip()
		end)
		return frame, inside
	end
	-- Studio sometimes leaves out the background of rounded cards that were built just now, until they move. So the page
	-- moves by one pixel, and back as soon as the cards were drawn once. `inside` is anything on the page.
	local redrawn: { [any]: number } = {}
	function self.redraw(inside: any)
		local tall = inside
		while tall and tall.Name ~= "Tall" do
			tall = tall.Parent
		end
		if not tall then
			return
		end
		local count = (redrawn[tall] or 0) + 1
		redrawn[tall] = count
		tall.Position = UDim2.fromOffset(0, 1)
		task.delay(0.05, function()
			if redrawn[tall] == count then -- Otherwise there are newer cards.
				tall.Position = UDim2.fromOffset(0, 0)
			end
		end)
	end
	-- Scrolls until something that just appeared can be seen, but never past its top.
	function self.reveal(object: any)
		-- Studio needs a moment to work out where it is.
		task.delay(0.1, function()
			local frame = object.Parent
			while frame and frame.ClassName ~= "ScrollingFrame" do
				frame = frame.Parent
			end
			if not frame then
				return
			end
			local top = object.AbsolutePosition.Y - frame.AbsolutePosition.Y
			local below = top + object.AbsoluteSize.Y + 12 - frame.AbsoluteSize.Y
			local by = math.min(below, top - 12)
			if by > 0 then
				look.move(frame, 0.2, { CanvasPosition = Vector2.new(0, frame.CanvasPosition.Y + by) })
			end
		end)
	end
	function self.divider(parent: Instance, order: number)
		local line = Instance.new("Frame")
		line.BorderSizePixel = 0
		line.Size = UDim2.new(1, 0, 0, 1)
		line.LayoutOrder = order
		line.Parent = parent
		look.paint(line, "BackgroundColor3", "line")
	end

	-- Text ---------------------------------------------------------------------------

	local function newText(className: string, text: string, size: string, parent: Instance, order: number, font: Enum.Font?): any
		local label = Instance.new(className) :: any
		label.BackgroundTransparency = 1
		label.BorderSizePixel = 0
		label.Size = UDim2.fromScale(1, 0)
		label.AutomaticSize = Enum.AutomaticSize.Y
		label.Font = font or Enum.Font.SourceSans
		label.TextWrapped = true
		label.TextXAlignment = Enum.TextXAlignment.Left
		label.TextYAlignment = Enum.TextYAlignment.Top
		label.LayoutOrder = order
		label.Text = text
		look.size(label, size)
		look.paint(label, "TextColor3", "text")
		label.Parent = parent
		return label
	end
	-- Only as wide as the text, to stand next to other things.
	local function shrink(label: any): any
		label.Size = UDim2.new()
		label.AutomaticSize = Enum.AutomaticSize.XY
		label.TextWrapped = false
		return label
	end
	function self.text(text: string, parent: Instance, order: number, color: string?): any
		local label = newText("TextLabel", text, "text", parent, order)
		look.paint(label, "TextColor3", color or "text")
		return label
	end
	-- `short` makes it only as wide as the text.
	function self.small(text: string, parent: Instance, order: number, short: boolean?): any
		local label = newText("TextLabel", text, "small", parent, order)
		look.paint(label, "TextColor3", "dim")
		return if short then shrink(label) else label
	end
	function self.title(text: string, parent: Instance, order: number, size: string?): any
		return newText("TextLabel", text, size or "title", parent, order, Enum.Font.SourceSansBold)
	end
	-- A small word on a coloured background, such as the label of a problem.
	function self.pill(text: string, color: string, parent: Instance, order: number): any
		local pill = shrink(newText("TextLabel", text, "small", parent, order, Enum.Font.SourceSansBold))
		pill.BackgroundTransparency = 0
		look.paint(pill, "BackgroundColor3", color .. "Back")
		look.paint(pill, "TextColor3", color .. "Text")
		self.pad(pill, 2, 7)
		self.round(pill, 4)
		return pill
	end
	function self.code(text: string, parent: Instance, order: number): any
		local label = newText("TextLabel", text, "small", parent, order, Enum.Font.Code)
		label.BackgroundTransparency = 0
		look.paint(label, "BackgroundColor3", "code")
		self.pad(label, 5, 8)
		self.round(label, 4)
		return label
	end

	-- Tips -----------------------------------------------------------------------------

	local tipsOn = true
	local tipFor: any = nil
	local tip = newText("TextLabel", "", "small", layer, 1)
	tip.Visible = false
	tip.BackgroundTransparency = 0
	tip.AutomaticSize = Enum.AutomaticSize.XY
	tip.Size = UDim2.new()
	tip.ZIndex = 3
	look.paint(tip, "BackgroundColor3", "tip")
	self.pad(tip, 5, 8)
	self.round(tip, 4)
	self.outline(tip, "line")
	local widest = Instance.new("UISizeConstraint")
	widest.MaxSize = Vector2.new(TIP_WIDTH, math.huge)
	widest.Parent = tip
	-- Under what it is about, or above it when there is no room, and never over the edge.
	local function placeTip()
		if not tipFor then
			return
		end
		local at, room, size = tipFor.AbsolutePosition - layer.AbsolutePosition, layer.AbsoluteSize, tip.AbsoluteSize
		local below = at.Y + tipFor.AbsoluteSize.Y + 4
		local y = if below + size.Y <= room.Y then below else math.max(0, at.Y - size.Y - 4)
		tip.Position = UDim2.fromOffset(math.max(4, math.min(at.X, room.X - size.X - 4)), y)
	end
	tip:GetPropertyChangedSignal("AbsoluteSize"):Connect(placeTip)
	function self.hideTip()
		tipFor = nil
		tip.Visible = false
	end
	function self.setTips(on: boolean)
		tipsOn = on
		self.hideTip()
	end
	-- Shows a tip when the mouse rests on `object`.
	function self.tip(object: any, text: string): any
		object.MouseEnter:Connect(function()
			if not tipsOn then
				return
			end
			tipFor = object
			task.delay(SECONDS_TO_TIP, function()
				if tipFor == object then
					widest.MaxSize = Vector2.new(math.min(TIP_WIDTH, math.max(80, layer.AbsoluteSize.X - 8)), math.huge)
					tip.Text = text
					placeTip()
					tip.Visible = true
				end
			end)
		end)
		local function leave()
			if tipFor == object then
				self.hideTip()
			end
		end
		object.MouseLeave:Connect(leave)
		-- What is pressed often goes away, and then the mouse never leaves it.
		object.Activated:Connect(leave)
		return object
	end

	-- Buttons ----------------------------------------------------------------------------

	-- A long text on a button goes on below when the window is narrow. Most buttons are short and don't need it.
	local LONG = 14
	local function mostWidth(): Vector2
		return Vector2.new(math.max(80, layer.AbsoluteSize.X - 64), math.huge)
	end
	local function keepInside(button: any)
		button.TextWrapped = true
		local most = Instance.new("UISizeConstraint")
		look.limit(most, mostWidth())
		most.Parent = button
	end
	layer:GetPropertyChangedSignal("AbsoluteSize"):Connect(function()
		look.setLimit(mostWidth())
	end)

	-- Shows what the mouse does. `name` is the colour without the mouse, or nil if there is none.
	local function followMouse(button: any, name: string?, hover: string, pressed: string)
		local function set(color: string?)
			button.BackgroundTransparency = if color then 0 else 1
			look.paint(button, "BackgroundColor3", color or hover)
		end
		set(name)
		button.AutoButtonColor = false
		button.MouseEnter:Connect(function()
			set(hover)
		end)
		button.MouseLeave:Connect(function()
			set(name)
		end)
		button.MouseButton1Down:Connect(function()
			set(pressed)
		end)
		button.MouseButton1Up:Connect(function()
			set(hover)
		end)
	end
	self.followMouse = followMouse
	-- `kind` is "main" for the one most important thing to do, or "button".
	function self.button(text: string, kind: string, parent: Instance, order: number, onClick: () -> (), tipText: string?): any
		local button = shrink(newText("TextButton", text, "text", parent, order, if kind == "main" then Enum.Font.SourceSansBold else nil))
		button.TextXAlignment = Enum.TextXAlignment.Center
		look.paint(button, "TextColor3", kind .. "Text")
		followMouse(button, kind, kind .. "Hover", kind .. "Pressed")
		if #text > LONG then
			keepInside(button)
		end
		self.pad(button, 5, 12)
		self.round(button)
		button.Activated:Connect(onClick)
		if tipText then
			self.tip(button, tipText)
		end
		return button
	end
	-- A button for things that matter less. It looks like a link.
	function self.quiet(text: string, parent: Instance, order: number, onClick: () -> (), tipText: string?): any
		local button = shrink(newText("TextButton", text, "text", parent, order))
		look.paint(button, "TextColor3", "link")
		button.AutoButtonColor = false
		button.MouseEnter:Connect(function()
			look.paint(button, "TextColor3", "text")
		end)
		button.MouseLeave:Connect(function()
			look.paint(button, "TextColor3", "link")
		end)
		self.pad(button, 5, 0)
		button.Activated:Connect(onClick)
		if tipText then
			self.tip(button, tipText)
		end
		return button
	end
	-- The name of a page, with a line under the one that is open.
	function self.tab(text: string, parent: Instance, order: number, on: boolean, onClick: () -> ()): any
		local tab = shrink(newText("TextButton", text, "text", parent, order, if on then Enum.Font.SourceSansBold else nil))
		look.paint(tab, "TextColor3", if on then "text" else "dim")
		tab.AutoButtonColor = false
		self.pad(tab, 5, 0)
		tab.Activated:Connect(onClick)
		if on then
			local line = Instance.new("Frame")
			line.BorderSizePixel = 0
			line.AnchorPoint = Vector2.new(0, 1)
			line.Position = UDim2.new(0, 0, 1, 5)
			line.Size = UDim2.new(1, 0, 0, 2)
			line.Parent = tab
			look.paint(line, "BackgroundColor3", "link")
		else
			tab.MouseEnter:Connect(function()
				look.paint(tab, "TextColor3", "text")
			end)
			tab.MouseLeave:Connect(function()
				look.paint(tab, "TextColor3", "dim")
			end)
		end
		return tab
	end
	-- A link that can be longer than one line.
	function self.link(text: string, parent: Instance, order: number, onClick: () -> (), tipText: string?): any
		local link = newText("TextButton", text, "text", parent, order)
		look.paint(link, "TextColor3", "link")
		link.AutoButtonColor = false
		link.Activated:Connect(onClick)
		if tipText then
			self.tip(link, tipText)
		end
		return link
	end
	-- One of several choices. `color` is the name of a label, which gives the chip that colour when it's on.
	function self.chip(text: string, parent: Instance, order: number, on: boolean, color: string?, onClick: () -> (), tipText: string?): any
		local chip = shrink(newText("TextButton", text, "small", parent, order, if on then Enum.Font.SourceSansBold else nil))
		if on and color then
			look.paint(chip, "TextColor3", color .. "Text")
			followMouse(chip, color .. "Back", color .. "Back", color .. "Back")
			self.outline(chip, color .. "Text")
		else
			local kind = if on then "main" else "button"
			look.paint(chip, "TextColor3", kind .. "Text")
			followMouse(chip, kind, kind .. "Hover", kind .. "Pressed")
		end
		self.pad(chip, 4, 9)
		self.round(chip, 12)
		chip.Activated:Connect(onClick)
		if tipText then
			self.tip(chip, tipText)
		end
		return chip
	end

	-- A line with a switch. "On" and "Off" are written out, so that nobody has to tell colours apart.
	function self.switch(text: string, parent: Instance, order: number, isOn: () -> boolean, onChange: (on: boolean) -> ()): () -> ()
		local row = Instance.new("TextButton") :: any
		row.Text = ""
		row.BorderSizePixel = 0
		row.Size = UDim2.fromScale(1, 0)
		row.AutomaticSize = Enum.AutomaticSize.Y
		row.LayoutOrder = order
		row.Parent = parent
		row.BackgroundTransparency = 1
		row.AutoButtonColor = false
		self.pad(row, 6, 0)
		local label = newText("TextLabel", text, "text", row, 1)
		label.Size = UDim2.new(1, -84, 0, 0)
		local state = shrink(newText("TextLabel", "", "small", row, 2))
		state.AnchorPoint = Vector2.new(1, 0.5)
		state.Position = UDim2.new(1, -44, 0.5, 0)
		look.paint(state, "TextColor3", "dim")
		local track = Instance.new("Frame")
		track.AnchorPoint = Vector2.new(1, 0.5)
		track.Position = UDim2.fromScale(1, 0.5)
		track.Size = UDim2.fromOffset(36, 20)
		track.BorderSizePixel = 0
		track.Parent = row
		self.round(track, 10)
		local edge = self.outline(track, "inputLine")
		local knob = Instance.new("Frame")
		knob.AnchorPoint = Vector2.new(0, 0.5)
		knob.Size = UDim2.fromOffset(12, 12)
		knob.BorderSizePixel = 0
		knob.Parent = track
		self.round(knob, 6)
		local function show(moving: boolean?)
			local on = isOn()
			state.Text = if on then "On" else "Off"
			look.paint(track, "BackgroundColor3", if on then "main" else "window")
			look.paint(edge, "Color", if on then "main" else "inputLine")
			look.paint(knob, "BackgroundColor3", if on then "mainText" else "inputLine")
			local goal = { Position = UDim2.new(0, if on then 20 else 4, 0.5, 0) }
			if moving then
				look.move(knob, 0.12, goal)
			else
				knob.Position = goal.Position
			end
		end
		row.MouseEnter:Connect(function()
			look.paint(edge, "Color", "link")
		end)
		row.MouseLeave:Connect(function()
			look.paint(edge, "Color", if isOn() then "main" else "inputLine")
		end)
		row.Activated:Connect(function()
			onChange(not isOn())
			show(true)
		end)
		show()
		return function()
			show()
		end
	end

	-- Places to type and to copy from -------------------------------------------------------

	function self.input(parent: Instance, order: number, hint: string, code: boolean?): any
		local box = newText("TextBox", "", if code then "small" else "text", parent, order, if code then Enum.Font.Code else nil)
		box.PlaceholderText = hint
		box.ClearTextOnFocus = false
		box.BackgroundTransparency = 0
		look.paint(box, "BackgroundColor3", "input")
		look.paint(box, "PlaceholderColor3", "dim")
		self.pad(box, 6, 9)
		self.round(box)
		local edge = self.outline(box, "inputLine")
		box.Focused:Connect(function()
			look.paint(edge, "Color", "link")
		end)
		box.FocusLost:Connect(function()
			look.paint(edge, "Color", "inputLine")
		end)
		return box
	end
	-- Text to look at or to copy. Hidden until it has something.
	function self.box(parent: Instance, order: number): any
		local box = self.input(parent, order, "", true)
		box.TextEditable = false
		box.MultiLine = true
		box.Visible = false
		return box
	end
	-- Plugins can't write to the clipboard, so this shows the text already selected.
	function self.selectAll(box: any, text: string)
		box.Text = text
		box.Visible = true
		box:CaptureFocus()
		box.SelectionStart = 1
		box.CursorPosition = #text + 1
	end

	-- Messages and questions ------------------------------------------------------------------

	-- A message of a kind that Look has colours for, with an × to close it.
	function self.message(kind: string, text: string, parent: Instance, order: number, offer: Offer?, onClose: () -> ()): any
		local card = self.card(parent, order, 4, kind)
		local top = Instance.new("Frame")
		top.BackgroundTransparency = 1
		top.Size = UDim2.fromScale(1, 0)
		top.AutomaticSize = Enum.AutomaticSize.Y
		top.LayoutOrder = 1
		top.Parent = card
		local badge = newText("TextLabel", BADGES[kind], "small", top, 1, Enum.Font.SourceSansBold)
		badge.AutomaticSize = Enum.AutomaticSize.None
		badge.Size = UDim2.fromOffset(20, 20)
		badge.TextWrapped = false
		badge.TextXAlignment = Enum.TextXAlignment.Center
		badge.TextYAlignment = Enum.TextYAlignment.Center
		look.paint(badge, "TextColor3", kind .. "Text")
		self.round(badge, 10)
		self.outline(badge, kind .. "Text")
		local label = newText("TextLabel", text, "text", top, 2)
		label.Position = UDim2.fromOffset(28, 0)
		label.Size = UDim2.new(1, -56, 0, 0)
		look.paint(label, "TextColor3", kind .. "Body")
		local close = newText("TextButton", "×", "title", top, 3, Enum.Font.SourceSansBold)
		close.AutomaticSize = Enum.AutomaticSize.None
		close.AnchorPoint = Vector2.new(1, 0)
		close.Position = UDim2.fromScale(1, 0)
		close.Size = UDim2.fromOffset(24, 24)
		close.TextWrapped = false
		close.TextXAlignment = Enum.TextXAlignment.Center
		close.TextYAlignment = Enum.TextYAlignment.Center
		look.paint(close, "TextColor3", kind .. "Body")
		close.Activated:Connect(onClose)
		self.tip(close, "Close this message")
		if offer then
			local row = self.area(card, 2, 0, true)
			self.pad(row, 0, 28)
			self.outline(self.button(offer.text, "button", row, 1, function()
				onClose()
				offer.onClick()
			end), kind .. "Line")
		end
		return card
	end

	local question: any = nil
	function self.closeQuestion()
		if question then
			look.remove(question)
			question = nil
		end
	end
	-- Asks before something that is hard to take back. Nothing happens without a yes.
	function self.ask(title: string, text: string, yes: string, onYes: () -> ())
		self.closeQuestion()
		self.hideTip()
		local scrim = Instance.new("TextButton") :: any
		scrim.Text = ""
		scrim.AutoButtonColor = false
		scrim.BorderSizePixel = 0
		scrim.Size = UDim2.fromScale(1, 1)
		scrim.BackgroundTransparency = 1
		scrim.ZIndex = 2
		look.paint(scrim, "BackgroundColor3", "scrim")
		scrim.Parent = layer
		question = scrim
		scrim.Activated:Connect(self.closeQuestion)
		-- In a very small window the question can be longer than the window. Then it scrolls.
		local room, inside = self.scroller(scrim, 0, true)
		room.Active = false
		self.pad(inside, 8)
		-- A button itself, so that a click between the texts doesn't close the question.
		local card = Instance.new("TextButton") :: any
		card.Text = ""
		card.AutoButtonColor = false
		card.BorderSizePixel = 0
		card.Size = UDim2.fromScale(1, 0)
		card.AutomaticSize = Enum.AutomaticSize.Y
		look.paint(card, "BackgroundColor3", "window")
		card.Parent = inside
		local most = Instance.new("UISizeConstraint")
		most.MaxSize = Vector2.new(380, math.huge)
		most.Parent = card
		self.list(card, 10)
		self.pad(card, 16)
		self.round(card, 8)
		self.outline(card, "line")
		self.title(title, card, 1)
		self.text(text, card, 2)
		local row = self.area(card, 3, 8, true)
		self.button(yes, "main", row, 1, function()
			self.closeQuestion()
			onYes()
		end)
		self.button("Cancel", "button", row, 2, self.closeQuestion)
		look.move(scrim, 0.12, { BackgroundTransparency = 0.45 })
	end

	return self
end

return Controls
end)()

local ProblemsPageModule = (function()
-- The page with the problems: what to do first, search and filters, and a card for each kind of problem.

local Fixes = FixesModule
local Report = ReportModule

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
	local filter: any = { text = "", label = nil, labels = nil, inside = nil, only = nil, new = false, fixable = false }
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
	local function addPlace(place: any, parent: Instance, order: number, refresh: () -> ())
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
	local function addCause(entry: any, isOnly: boolean, parent: Instance, order: number, refresh: () -> ())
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

	local function addGroup(group: any, order: number)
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
	local places: { any } = {}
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
end)()

local ProjectPageModule = (function()
-- The page to look around the game: search for something, see where it is used and what a change would do. Everything it
-- says comes from the checker program, one question for each step.

local History = HistoryModule
local Report = ReportModule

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
end)()

local SettingsPageModule = (function()
-- The page with the settings, in groups of things that belong together.

local Look = LookModule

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
end)()

local HelpPageModule = (function()
-- The page that explains the labels, the search and the shortcuts, and helps when something doesn't work.

local Report = ReportModule

local HelpPage = {}

local TROUBLE = {
	{ "It says the checker program isn't running", "Open ChatRuleChecker.exe on your computer and leave it open while you use Studio. Then check again." },
	{ "A script couldn't be read", "It is locked, or too large to send. Everything else was checked." },
	{ "A problem isn't really a problem", "Press Ignore under it. If it's the whole check that doesn't fit your game, press Turn this check off." },
	{ "You want to know what a change breaks", "Open the page Project and search for the script or the function. It shows where it is used, and tries the change on a copy." },
	{ "A fix did something wrong", "Press Undo last fix on the page with the problems. What you typed yourself after the fix is never overwritten." },
}
local SEARCHES = {
	{ "door loop", "has both words, in any order" },
	{ '"wait for"', "has these words together" },
	{ "-shop", "doesn't have this word" },
}
local KEYS = "Check my game, Search problems, Next problem, Previous problem, Undo last fix and Redo fix can each have a key. Choose them in File > Customize Shortcuts, and search for the name there."

-- `actions` is Window.Actions, and `say` shows a message at the top of the window.
function HelpPage.new(page: any, _look: any, controls: any, actions: any, say: (text: string, kind: string?) -> ())
	local self = {}
	local function section(name: string, order: number): any
		local card = controls.card(page, order, 6)
		controls.title(name, card, 0)
		return card
	end

	local labels = section("What the labels mean", 1)
	for index, label in Report.LABELS do
		controls.pill(label.name, label.name, labels, index * 2 - 1)
		controls.text(label.meaning, labels, index * 2)
	end

	local trouble = section("When something goes wrong", 2)
	for index, entry in TROUBLE do
		controls.title(entry[1], trouble, index * 2 - 1, "text")
		controls.text(entry[2], trouble, index * 2)
	end
	local detailsBox
	controls.button("Copy details for help", "button", trouble, 20, function()
		controls.selectAll(detailsBox, actions.details())
		say("Press Ctrl+C (Cmd+C on Mac), then paste it where you ask for help. It has no code and no names from your game.")
	end)
	detailsBox = controls.box(trouble, 21)

	local searches = section("Searching", 3)
	for index, entry in SEARCHES do
		controls.code(entry[1], searches, index * 2 - 1)
		controls.text(entry[2], searches, index * 2)
	end

	controls.text(KEYS, section("Keys", 4), 1)
	controls.text("It reads your scripts and can miss things. It can't tell you how Roblox will judge your game.", section("What it can't do", 5), 1)

	-- It explains the plugin, not this game.
	function self.show() end
	return self
end

return HelpPage
end)()

local WindowModule = (function()
-- The window: the bar at the top with the pages and the main button, messages, progress, and one page at a time.
-- It shows what it is given, and tells the plugin what was clicked.

local TextService = game:GetService("TextService")

local Controls = ControlsModule
local Report = ReportModule
local HelpPage = HelpPageModule
local Look = LookModule
local ProblemsPage = ProblemsPageModule
local ProjectPage = ProjectPageModule
local SettingsPage = SettingsPageModule

local Window = {}

-- From this width on, the main button stands next to the pages. Lines of text don't get longer than PAGE_WIDTH.
-- Under TIGHT the names of the pages come closer together, to stay on one line.
local WIDE, PAGE_WIDTH, TIGHT = 520, 680, 320
local EDGE = 12

-- What the window asks the plugin to do.
type Actions = {
	check: () -> (),
	cancel: () -> (),
	undo: () -> (),
	redo: () -> (),
	open: (place: any) -> boolean, -- Whether it could be opened.
	fix: (findings: { any }) -> (),
	askAI: (place: any) -> string?,
	ignore: (findings: { any }) -> (),
	showIgnored: () -> (),
	select: (places: { any }) -> (),
	turnOff: (rule: string, title: string, off: boolean) -> (),
	report: (findings: { any }) -> string,
	details: () -> string,
	saveView: (view: any) -> (),
	removeView: (name: string) -> (),
	exportSettings: () -> string,
	previewSettings: (text: string) -> any, -- What the checker program says about them, or nil if it couldn't be asked.
	importSettings: (text: string) -> (),
	gameSettings: () -> any, -- The same about what is set for this game. nil if nothing is.
	getProfile: () -> string?,
	setProfile: (name: string?) -> (),
	hideHere: (rule: string, title: string, place: string?) -> (),
	showHere: (number: number) -> (), -- Takes away one of the choices for this game.
	clearGame: () -> (),
	describeLibrary: () -> (),
	getSetting: (name: string) -> any,
	setSetting: (name: string, value: any) -> (),
	selectionOnly: (on: boolean) -> (),
	getPlan: () -> any,
	setPlan: (plan: any) -> (),
	forgetPlaytests: () -> (),
	ask: (path: string, question: any) -> any, -- What the checker program answers, or nil if it couldn't. See Program.question.
	atCursor: () -> any, -- What the cursor in the script is on, for such a question.
	selectedPlace: () -> any, -- The same about what is selected in the Explorer, with its names.
	readSource: (target: any) -> string?,
	rename: (plan: any, thing: any, to: string) -> boolean, -- Whether it was done.
	callWrong: (finding: any) -> (),
	getHistory: () -> any, -- See History.
	forgetHistory: () -> (),
}
-- `off` has the checks that are turned off, `views` the saved searches, and `note` a few words about this update.
type View = {
	shown: { any },
	ignored: number,
	scripts: number,
	unread: number,
	undo: number,
	redo: number,
	off: { { rule: string, title: string } },
	views: { any },
	note: string?,
	own: any, -- What the settings of the game did, if there are some.
	hidden: { { what: string, count: number } }, -- What the person hides of what matters most.
	revision: number, -- Goes up when the game changes.
	tellsNew: boolean?, -- Whether the note names the problems that weren't there before.
}

-- Studio loads a font when it's first used, and doesn't measure a text again when the font arrives, so
-- the first results could be cut off.
function Window.loadFonts()
	for _, font in { Enum.Font.SourceSans, Enum.Font.SourceSansBold, Enum.Font.Code } do
		pcall(function()
			local params = Instance.new("GetTextBoundsParams")
			params.Text, params.Font, params.Size, params.Width = "a", Font.fromEnum(font), 14, 100
			TextService:GetTextBoundsAsync(params)
		end)
	end
end

function Window.new(widget: any, cleaner: any, given: Actions)
	local self = {}
	widget.ZIndexBehavior = Enum.ZIndexBehavior.Sibling
	local look = Look.new(cleaner)

	local root = Instance.new("Frame")
	root.Size = UDim2.fromScale(1, 1)
	root.BorderSizePixel = 0
	root.LayoutOrder = 1
	look.paint(root, "BackgroundColor3", "window")
	root.Parent = widget
	local layer = Instance.new("Frame")
	layer.Size = UDim2.fromScale(1, 1)
	layer.BackgroundTransparency = 1
	layer.LayoutOrder = 2
	layer.ZIndex = 2
	layer.Parent = widget
	local controls = Controls.new(look, layer)
	controls.list(root, 0)

	-- The bar at the top, which stays when the page scrolls ------------------------------

	local bar = controls.area(root, 1, 8)
	bar.AutomaticSize = Enum.AutomaticSize.Y
	local barPadding = controls.pad(bar, 8, EDGE)
	local tabs = controls.area(bar, 1, 18, true)
	local tabGap = tabs:FindFirstChildOfClass("UIListLayout")
	local busy = false
	local current = "Problems"
	local checkButton = controls.button("Check my game", "main", bar, 2, function()
		if busy then
			given.cancel()
		else
			given.check()
		end
	end)
	controls.divider(root, 2)

	local work = controls.area(root, 3, 6)
	local workPadding = controls.pad(work, 8, EDGE)
	work.Visible = false
	local workText = controls.small("", work, 1)
	local track = Instance.new("Frame")
	track.Size = UDim2.new(1, 0, 0, 4)
	track.BorderSizePixel = 0
	track.ClipsDescendants = true
	track.LayoutOrder = 2
	track.Parent = work
	look.paint(track, "BackgroundColor3", "line")
	local progress = Instance.new("Frame")
	progress.BorderSizePixel = 0
	progress.Parent = track
	look.paint(progress, "BackgroundColor3", "link")

	-- As high as the message, but never more than half of the window. Then it scrolls.
	local messageRoom, messageArea = controls.scroller(root, 0)
	messageRoom.Name = "Messages"
	messageRoom.LayoutOrder = 4
	messageRoom.Visible = false
	local function fitMessage()
		messageRoom.Size = UDim2.new(1, 0, 0, math.min(messageArea.AbsoluteSize.Y, math.max(80, root.AbsoluteSize.Y // 2)))
	end
	messageArea:GetPropertyChangedSignal("AbsoluteSize"):Connect(fitMessage)
	local messagePadding = controls.pad(messageArea, 8, EDGE)

	-- Messages ---------------------------------------------------------------------------

	local message: any, messageKind: string? = nil, nil
	function self.hush()
		if message then
			look.remove(message)
			message = nil
			messageRoom.Visible = false
		end
	end
	-- `kind` is info, success, warning or error. It stays until the next one, so that
	-- nobody has to be quick to read it. `offer` is something to do about it.
	function self.say(text: string, kind: string?, offer: any?)
		self.hush()
		controls.hideTip()
		messageKind = kind
		message = controls.message(kind or "info", text, messageArea, 1, offer, self.hush)
		messageRoom.Visible = true
	end

	-- Pages ------------------------------------------------------------------------------

	local body = Instance.new("Frame")
	body.BackgroundTransparency = 1
	body.Size = UDim2.fromScale(1, 0)
	body.LayoutOrder = 5
	body.Parent = root
	local fill = Instance.new("UIFlexItem")
	fill.FlexMode = Enum.UIFlexMode.Fill
	fill.Parent = body

	local function applyLooks()
		look.setMotion(given.getSetting("motion"))
		look.setTextSize(given.getSetting("textSize"))
		controls.setTips(given.getSetting("tips"))
	end
	applyLooks()
	self.applySettings = applyLooks
	local view: View? = nil
	local pages: { [string]: any } = {}
	local placeSides, renderTabs, refreshHidden
	local isTight = false
	local actions: any = table.clone(given :: any)
	function actions.setSetting(name: string, value: any)
		given.setSetting(name, value)
		applyLooks()
		if name == "textSize" then
			placeSides()
			refreshHidden()
		end
	end
	-- What was ignored isn't kept anywhere else.
	function actions.showIgnored()
		local count = if view then view.ignored else 0
		controls.ask("Show ignored problems again?", `Everything that you ignored in this game comes back to the list: {count}.`, "Show them", given.showIgnored)
	end

	function actions.goTo(name: string)
		self.go(name)
	end

	local makers = { Problems = ProblemsPage, Project = ProjectPage, Settings = SettingsPage, Help = HelpPage }
	local paddings: { any } = {}
	function placeSides()
		local width = root.AbsoluteSize.X
		local side = math.max(EDGE, math.floor((width - PAGE_WIDTH) / 2))
		for _, padding in paddings do
			padding.PaddingLeft, padding.PaddingRight = UDim.new(0, side), UDim.new(0, side)
		end
		for _, padding in { barPadding, workPadding, messagePadding } do
			padding.PaddingLeft, padding.PaddingRight = UDim.new(0, side), UDim.new(0, side)
		end
		fitMessage()
		local wasTight = isTight
		isTight = width < TIGHT * look.scale()
		tabGap.Padding = UDim.new(0, if isTight then 10 else 18)
		if wasTight ~= isTight then
			renderTabs()
		end
		-- Next to each other when there is room, and below each other when there isn't.
		local isWide = width >= WIDE * look.scale()
		local list = bar:FindFirstChildOfClass("UIListLayout")
		list.FillDirection = if isWide then Enum.FillDirection.Horizontal else Enum.FillDirection.Vertical
		tabs.Size = if isWide then UDim2.new(0.6, 0, 0, 0) else UDim2.fromScale(1, 0)
		checkButton.Size = if isWide then UDim2.new(0.4, -8, 0, 0) else UDim2.fromScale(1, 0)
		checkButton.AutomaticSize = Enum.AutomaticSize.Y
	end
	-- Settings and help are only built when somebody looks at them.
	local function open(name: string): any
		local page = pages[name]
		if not page then
			local frame, inside = controls.scroller(body, 12)
			table.insert(paddings, controls.pad(inside, EDGE))
			page = { frame = frame, content = makers[name].new(inside, look, controls, actions, self.say) }
			pages[name] = page
			placeSides()
			if view then
				page.content.show(view)
			end
		end
		return page
	end

	function renderTabs()
		look.clear(tabs)
		for order, name in { "Problems", "Project", "Settings", "Help" } do
			local isOn = name == current
			local problems = if name == "Problems" and view then Report.problems(view.shown) else 0
			local count = if problems > 0 and not isTight then ` ({problems})` else ""
			local tab = controls.tab(name .. count, tabs, order, isOn, function()
				-- Good news is old news on another page. An error isn't.
				if messageKind == "success" then
					self.hush()
				end
				self.go(name)
			end)
			look.size(tab, if isTight then "small" else "text")
		end
	end
	-- Opens "Problems", "Project", "Settings" or "Help".
	function self.go(name: string)
		controls.hideTip()
		current = name
		local page = open(name)
		for other, one in pages do
			one.frame.Visible = other == name
		end
		if page.isStale and view then
			page.content.show(view)
		end
		page.isStale = false
		renderTabs()
	end
	-- Studio doesn't always measure texts on a hidden page, and doesn't always draw the cards that were built there.
	-- So a page that changed while it was hidden is built again when it's shown.
	function refreshHidden()
		for name, page in pages do
			page.isStale = page.isStale or name ~= current
		end
	end
	-- Shows the list from its top, for example after a new check.
	function self.goToTop()
		pages.Problems.frame.CanvasPosition = Vector2.zero -- Before the page is built again.
		self.go("Problems")
	end
	self.go("Problems")
	root:GetPropertyChangedSignal("AbsoluteSize"):Connect(placeSides)

	-- What the plugin can do with the window ------------------------------------------------

	local waiting: any = nil
	-- `part` is how much is done, from 0 to 1, or nil if nobody can know. `text` says what is going on.
	function self.setBusy(on: boolean, part: number?, text: string?)
		if on and not busy then
			self.hush()
		end
		busy = on
		checkButton.Text = if on then "Cancel" else "Check my game"
		work.Visible = on
		workText.Text = text or ""
		if waiting and (not on or part) then
			waiting:Cancel()
			waiting = nil
		end
		if not on then
			progress.Size = UDim2.fromScale(0, 1)
		elseif part then
			progress.Position = UDim2.new()
			look.move(progress, 0.2, { Size = UDim2.fromScale(math.clamp(part, 0, 1), 1) })
		elseif not waiting then
			progress.Size, progress.Position = UDim2.fromScale(0.3, 1), UDim2.fromScale(-0.3, 0)
			waiting = look.move(progress, 1.2, { Position = UDim2.fromScale(1, 0) }, true)
			if not waiting then
				progress.Position = UDim2.new()
			end
		end
	end

	function self.show(new: View)
		view = new
		for _, page in pages do
			page.content.show(new)
		end
		refreshHidden()
		renderTabs()
	end

	local problems = pages.Problems.content
	self.setOpenScript = problems.setOpenScript
	self.setInside = problems.setInside
	self.showPlaytest = problems.showPlaytest
	self.showMeasuring = problems.showMeasuring
	self.step = problems.step
	function self.search()
		self.go("Problems")
		if not problems.search() then
			self.say("There is nothing to search yet. Check your game first.")
		end
	end
	-- Returns a function that takes the message away again.
	function self.alert(title: string, text: string, buttons: { any }): () -> ()
		self.go("Problems")
		return problems.alert(title, text, buttons)
	end

	return self
end

return Window
end)()

-- Starts everything, and connects the window with the checked game.

local ChangeHistoryService = game:GetService("ChangeHistoryService")
local HttpService = game:GetService("HttpService")
local RunService = game:GetService("RunService")
local ScriptEditorService = game:GetService("ScriptEditorService")
local Selection = game:GetService("Selection")

local Cleaner = CleanerModule
local History = HistoryModule
local Paths = PathsModule
local Playtest = PlaytestModule
local Program = ProgramModule
local Report = ReportModule
local Scanner = ScannerModule
local Session = SessionModule
local Settings = SettingsModule
local Watcher = WatcherModule
local Window = WindowModule

-- build.mjs puts the version from sharp-luau/Cargo.toml here.
local VERSION = "2.4.0-dev"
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
