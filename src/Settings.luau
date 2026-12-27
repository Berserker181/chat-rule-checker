-- What the plugin remembers after Studio is closed. Everything that is read is checked first, because the file can be damaged, and other versions of the plugin write to it too.

local HttpService = game:GetService("HttpService")

local History = require("./History")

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
export type View = { name: string, text: string, labels: { string }, new: boolean, fixable: boolean }
-- What the person set for measuring a game: numbers that shouldn't be passed, and an attribute of the workspace. Each
-- change of that is a mark.
export type Plan = { limits: { [string]: number }, markOn: string }
-- What is set for one game: a profile, rules, limits and so on. Only the checker program knows what can be in it, see
-- sharp-luau/src/own/settings.rs. The limits for playtests are in the plan instead.
export type Game = { [string]: any }
export type Settings = typeof(setmetatable({} :: {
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
