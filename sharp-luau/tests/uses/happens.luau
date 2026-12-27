-- A small game that really runs, for tests/uses/happens.rs. NODES and SCRIPTS come before this text.
-- Every line that is watched is `T("number:line", function() ... end)`. In the end each one says what it gave.

local told, stack = {}, {}
local function show(value)
	if type(value) == "table" then return "a table" end
	if type(value) == "function" then return "a function" end
	return tostring(value)
end
function T(at, run)
	local entry = { at = at, inner = {} }
	table.insert(told, entry)
	if #stack > 0 then table.insert(stack[#stack].inner, at) end
	table.insert(stack, entry)
	local results = table.pack(pcall(run))
	table.remove(stack)
	if results[1] then
		entry.gave = "gave " .. show(results[2])
	else
		-- An error that somebody handed on has no line.
		local line = string.match(tostring(results[2]), "^main:(%d+)")
		entry.gave = if line then "failed " .. line else "gave the error " .. show(results[2])
		return "failed"
	end
	return table.unpack(results, 2, results.n)
end

local root, scriptNodes, modules = nil, {}, {}
local node
local methods = {}
local function find(self, name)
	for _, child in self.children do
		if child.name == name then return child.proxy end
	end
	return nil
end
local raw = setmetatable({}, { __mode = "k" })
local function method(name, run)
	methods[name] = function(self, ...)
		return run(raw[self], ...)
	end
end
method("FindFirstChild", find)
method("GetService", function(self, name) return find(self, name) or error("no service " .. name, 3) end)
method("WaitForChild", function(self, name) return find(self, name) or error("it would wait for " .. name, 3) end)
method("GetChildren", function(self)
	local all = {}
	for _, child in self.children do table.insert(all, child.proxy) end
	return all
end)
method("GetAttribute", function(self, name) return self.attributes[name] end)
method("SetAttribute", function(self, name, value) self.attributes[name] = value end)
method("GetAttributes", function(self) return table.clone(self.attributes) end)
method("FireServer", function() return "sent" end)
local meta = {
	__index = function(self, name)
		local me = raw[self]
		if name == "Name" then return me.name end
		if name == "Parent" then return me.parent and me.parent.proxy end
		if methods[name] then return methods[name] end
		if me.values[name] ~= nil then return me.values[name] end
		if name == "LocalPlayer" then return nil end
		return find(me, name) or error(name .. " is not in " .. me.name, 2)
	end,
	-- Nothing stays of it: what another script sets isn't a use of what changed.
	__newindex = function() end,
	__tostring = function(self) return raw[self].name end,
}
local all = {}
function node(names, script, attributes)
	local parent = root
	for at = 1, #names - 1 do
		for _, child in parent.children do
			if child.name == names[at] then parent = child break end
		end
	end
	local me = { name = names[#names], parent = parent, children = {}, values = { Size = 1 }, attributes = attributes }
	me.proxy = setmetatable({}, meta)
	raw[me.proxy] = me
	table.insert(parent.children, me)
	if script then scriptNodes[script] = me; me.script = script end
	table.insert(all, me)
end
root = { name = "game", children = {}, values = {}, attributes = {} }
root.proxy = setmetatable({}, meta)
raw[root.proxy] = root
for _, one in NODES do node(one[1], one[2], one[3] or {}) end

local shared_ = {}
local ENV
-- Another number of parameters than before: whoever hands over another number of values fails.
function COUNT(run, wants, isMethod, module)
	return function(...)
		local count = select("#", ...)
		local first = ...
		if isMethod then
			if count == 0 or first ~= module and getmetatable(first) ~= module then error("not called with a colon", 2) end
			count -= 1
		elseif first == module then
			error("called with a colon", 2)
		end
		if count ~= wants then error("another number of values", 2) end
		return run(...)
	end
end
local function run(number)
	local me = scriptNodes[number]
	local function require(what)
		if type(what) == "string" then
			local now = me
			for at, part in string.split(what, "/") do
				if part == ".." or at == 1 then now = now.parent end
				if part == ".." and at == 1 then now = now.parent end
				if part ~= ".." and part ~= "." then
					local child = find(now, part)
					if not child then error("nothing is at " .. what, 2) end
					now = raw[child]
				end
			end
			what = now.proxy
		end
		if not (raw[what] and raw[what].script) then error("this can't be loaded", 2) end
		return ENV.require(what)
	end
	return SCRIPTS[number](me.proxy, root.proxy, find(root, "Workspace"), require, shared_)
end
ENV = {
	require = function(what)
		local me = raw[what]
		local known = modules[me.script]
		if known == nil then
			known = run(me.script)
			modules[me.script] = known
		end
		return known
	end,
}
for _, number in MAINS do
	if scriptNodes[number] then
		local good, why = pcall(run, number)
		if not good then
			table.insert(told, { at = "main " .. number, inner = {}, gave = "failed " .. string.match(tostring(why), "^main:(%d+)") })
		end
	end
end
for _, entry in told do
	print(entry.at .. "\t" .. entry.gave .. "\t" .. table.concat(entry.inner, " "))
end
