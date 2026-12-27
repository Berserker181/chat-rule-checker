-- The part that runs inside a playtest: it notes errors, and players who appear in the wrong place.
-- It only looks. The checker program carries the news to the plugin in the window where the game is made.

local LocalizationService = game:GetService("LocalizationService")
local LogService = game:GetService("LogService")
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
local ScriptContext = game:GetService("ScriptContext")

local Cleaner = require("./Cleaner")
local Objects = require("./Objects")
local Paths = require("./Paths")
local Program = require("./Program")
local Recorder = require("./Recorder")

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
local function openWay(cleaner: Cleaner.Cleaner, tell: (any) -> (), leave: (player: Player, count: number) -> (), hear: (player: Player, looks: any, wish: any) -> ())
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
function Playtest.watch(cleaner: Cleaner.Cleaner, measure: { markOn: string }?): Recorder.Recorder?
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
	local looks: { Recorder.Look } = {}
	local lookNumber = 0
	local function addLook(side: string, look: Recorder.Look)
		lookNumber += 1
		look.side, look.number = side, lookNumber
		table.insert(looks, look)
		if #looks > MOST_LOOKS then
			table.remove(looks, 1)
		end
	end
	local recorder: Recorder.Recorder? = nil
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
	local here = recorder :: Recorder.Recorder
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
