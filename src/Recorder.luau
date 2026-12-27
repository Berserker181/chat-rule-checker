-- Measures a playtest: once per second a few numbers that Studio tells, and what happens in the game meanwhile.
-- It only looks, and only if the person turned it on. What Studio doesn't tell is noted as missing, never as 0.

local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
local Stats = game:GetService("Stats") :: any

local Cleaner = require("./Cleaner")
local Paths = require("./Paths")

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

export type Look = { side: string?, number: number?, points: { any }, marks: { any }, missing: { string }, held: { any }, slow: { any } }
export type Recorder = {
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
local function countClasses(cleaner: Cleaner.Cleaner): { get: (name: string) -> number?, moved: () -> { [string]: number }?, look: () -> () }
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
local function watchPerson(cleaner: Cleaner.Cleaner): (() -> (boolean?, boolean))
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
function Recorder.start(cleaner: Cleaner.Cleaner, send: (look: Look) -> (), isPlayed: (() -> boolean?)?, markOn: string): Recorder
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
