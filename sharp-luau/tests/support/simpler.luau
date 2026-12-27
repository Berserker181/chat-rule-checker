-- What stands in front of the scripts of tests/simpler_hold.rs. Everything that a script does ends in "print".
-- A script can put another function in its place.
local plain = tostring
local function word(value)
	local kind = type(value)
	if kind == "number" then
		-- "Not a number" has a sign that no script can rely on.
		return if value ~= value then "nan" else string.format("%.17g", value)
	elseif kind == "string" then
		-- A table as a text has its address, which is different in every run.
		return "'" .. string.gsub(value, "0x%x+", "ADDRESS") .. "'"
	elseif kind == "table" then
		return rawget(value, "name") or "table"
	end
	return kind == "function" and "function" or plain(value)
end
local function show(...)
	local all = table.pack(...)
	for at = 1, all.n do
		all[at] = word(all[at])
	end
	return all.n .. ": " .. table.concat(all, ", ", 1, all.n)
end
local function see(value)
	print("see", word(value))
	return value
end
local function two(value)
	print("two", word(value))
	return value, "second"
end
local function yes(value)
	print("yes", word(value))
	return if value then true else false
end
local function thing(name, answer)
	local function asked(what)
		return function(a, b)
			print(what, word(a), word(b))
			return answer
		end
	end
	return setmetatable({ name = name }, {
		__eq = asked("eq"),
		__lt = asked("lt"),
		__le = asked("le"),
		__concat = asked("concat"),
		__add = asked("add"),
		__index = asked("index"),
		__len = function(a)
			print("len", word(a))
			return 3
		end,
		__tostring = function(a)
			print("tostring", word(a))
			return "a thing"
		end,
	})
end
local one, other = thing("one", true), thing("other", false)
local values = { 0 / 0, 0, -0, 1, "1", "", "a", true, false, one, other, thing("third", true), { name = "plain" }, math.huge }
-- Each script gets nil too, which a list can't have in it.
local function run(work)
	for turn = 1, 24 do
		local function pick(step)
			return values[(turn * step + step) % (#values + 1) + 1]
		end
		local function go()
			return work(pick(1), pick(4), pick(7))
		end
		print("turn", turn)
		local results = table.pack(pcall(go))
		if results[1] then
			print(show(table.unpack(results, 1, results.n)))
		else
			-- The line of an error can be another one.
			print("error", (string.gsub(plain(results[2]), "^.-:%d+: ", "")))
		end
	end
end
