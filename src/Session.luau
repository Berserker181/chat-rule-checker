-- One checked game: its scripts, its problems, and every change that was made to it. Knows nothing about the window.
-- The only thing in this plugin that changes a script is replaceSource, and it only runs after the person agreed.

local ChangeHistoryService = game:GetService("ChangeHistoryService")
local ScriptEditorService = game:GetService("ScriptEditorService")

local Changes = require("./Changes")
local Fixes = require("./Fixes")
local Objects = require("./Objects")
local Paths = require("./Paths")
local Program = require("./Program")
local Report = require("./Report")
local Scanner = require("./Scanner")
local Tree = require("./Tree")
local Ways = require("./Ways")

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
export type Session = typeof(setmetatable({} :: {
	-- What the last scan found. `update` keeps it the same as the game.
	check: string, -- The program's name for this check. Empty before the first one.
	known: { [number]: Known }, -- Every script that can be read, by its number.
	tree: { [number]: Tree.Entry }, -- These scripts and everything around them.
	watched: { Instance },
	isWatched: Set,
	unreadable: Set,
	things: Scanner.Things,
	-- What the program has. This only changes when it answered, so nothing gets lost when it is away.
	sent: { [number]: { mark: string, text: number? } },
	revision: number, -- How often something was sent.
	wishes: Program.Wishes,
	isOther: boolean, -- What is wished for changed since the last check.
	ways: { Ways.Way }, -- From the last check.
	missing: { any }, -- The names that lead nowhere, as items for the program.
	gaps: { any }, -- What the program couldn't look into, by reason.
	calls: { all: number, open: number }, -- How many calls there are, and how many can lead anywhere.
	own: Program.Own?, -- What the settings of the game did, if there are some.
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

	events: { Program.Item }, -- From the last playtest.
	findings: { any },
	changes: Changes.Changes?, -- How they compare with the ones before. Empty before the first check.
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
local function takeAll(self: Session, found: Scanner.Found, step: () -> ())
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
