-- Measures the plugin in the stand-in for Studio, together with the real checker program. The times are only good to
-- compare two versions on one computer: the real Studio runs Luau faster, but has to draw the page.
local function make(count: number, scriptEvery: number, source: string): any
	local studio = newStudio()
	studio.latency = 0
	studio.realTime = true
	studio.new("SpawnLocation", "Spawn", studio.services.Workspace, { Anchored = true })
	local at = studio.services.Workspace
	for index = 1, count do
		if index % 50 == 0 then at = studio.new("Model", "Model" .. index, studio.services.Workspace) end
		if index % scriptEvery == 0 then
			studio.script = studio.new("Script", "Script" .. index, at, { Source = source })
		else
			studio.new("Part", "Part" .. index % 20, at)
		end
	end
	startPlugin(studio)
	studio.button.Click.fire()
	return studio
end
local function measure(work: () -> ()): number
	local best = math.huge
	for _ = 1, 3 do
		local before = os.clock()
		work()
		best = math.min(best, os.clock() - before)
	end
	return best * 1000
end
local GOOD = string.rep("local part = script.Parent\npart.Touched:Connect(function(hit)\n\tprint(hit.Name)\nend)\n", 10)
local BAD = "while true do\n\tscript.Parent.Transparency += 0.1\nend"

print("game | check ms | longest freeze ms | objects on the page")
for _, size in { { 100, 10 }, { 1000, 10 }, { 10000, 10 }, { 50000, 25 } } do
	for name, source in { ["no problems"] = GOOD, ["a problem in each script"] = BAD } do
		local studio = make(size[1], size[2], source)
		studio.longest = 0
		local time = measure(function() studio.press("Check my game", nil, 1000) end)
		assert(studio.sees("Checked "), "the check failed")
		assert(#studio.errors == 0, studio.errors[1])
		print(string.format("%d things, %d scripts, %s | %.1f | %.1f | %d", size[1], size[1] // size[2], name, time, studio.longest * 1000, #studio.widget:GetDescendants()))
	end
end
do
	local studio = make(1000, 1, BAD)
	studio.press("Check my game", nil, 1000)
	local before = gcinfo()
	local colors = function() studio.colors = 0 studio.themeChanged.fire() return studio.colors end
	local first = colors()
	for _ = 1, 20 do studio.press("Check my game", nil, 1000) end
	print(string.format("memory: %d KB after 1 check, %d KB after 21; colours kept: %d, then %d", before, gcinfo(), first, colors()))
end
do
	local studio = make(10000, 10, GOOD)
	studio.press("Check my game", nil, 1000)
	local count = 0
	local time = measure(function()
		count += 1
		studio.type(studio.script, BAD .. string.rep("\n", count))
		studio.wait(100)
		if not studio.sees("Loop that never pauses") then studio.press("Check my game", nil, 1000) end
		assert(studio.sees("Loop that never pauses"))
	end)
	print(string.format("after an edit in 1 of 1,000 scripts, the page is right again after %.1f ms of work", time))
end
-- What measuring a playtest costs: the same 120 seconds with it and without it, ten times in turns. In each second 20
-- objects come and go.
do
	local times, requests, bytes = { {}, {} } :: { any }, { 0, 0 }, { 0, 0 }
	for round = 1, 20 do
		local isMeasured = round % 2 == 0
		local index = if isMeasured then 2 else 1
		local studio = newStudio({ running = true, files = if isMeasured then { ChatRuleChecker_Settings = '{"measure":true}' } else {} })
		studio.new("SpawnLocation", "Spawn", studio.services.Workspace, { Anchored = true })
		for number = 1, 2000 do studio.new("Part", "Part" .. number, studio.services.Workspace) end
		studio.answer = function(_, status, body, asked)
			requests[index] += 1
			bytes[index] += #asked
			return status, body
		end
		startPlugin(studio)
		studio.wait(1)
		local before = os.clock()
		for _ = 1, 120 do
			for number = 1, 20 do studio.new("Part", "New" .. number, studio.services.Workspace):Destroy() end
			for _ = 1, 60 do studio.services.RunService.Heartbeat.fire(1 / 60) end
			studio.wait(1)
		end
		table.insert(times[index], (os.clock() - before) * 1000)
		assert(#studio.errors == 0, studio.errors[1])
		studio.unloading.fire()
	end
	for index, name in { "not measured", "measured" } do
		table.sort(times[index])
		print(string.format("playtest of 120 seconds, %s: %.1f ms of work in the middle (%.1f to %.1f), %d requests with %d KB", name, (times[index][5] + times[index][6]) / 2, times[index][1], times[index][10], requests[index] / 10, bytes[index] / 10240))
	end
end
