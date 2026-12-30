--@ family: client and server
--@ about: A player who never answers only holds up the thread that asked. Written after a public project that gives up after some time.
--@@ ServerScriptService.WithLimit (Script)
local ask = game:GetService("ReplicatedStorage").Ask
local function withLimit(player, seconds)
	local isDone, answer = false, nil
	task.spawn(function()
		local ok, result = pcall(function()
			return ask:InvokeClient(player) --! invoke-client: fine | only this thread waits, and pcall catches the error
		end)
		if ok and not isDone then
			answer = result
		end
		isDone = true
	end)
	task.delay(seconds, function()
		isDone = true
	end)
	repeat
		task.wait()
	until isDone
	return answer
end
return withLimit
--@@ ServerScriptService.InPromise (Script)
local Promise = require(game.ReplicatedStorage.Packages.Promise)
local ask = game:GetService("ReplicatedStorage").Ask
return function(player)
	return Promise.new(function(resolve)
		resolve(ask:InvokeClient(player)) --! invoke-client: fine | whoever wants the answer can stop waiting for it
	end)
end
--@@ ServerScriptService.OnlyPcall (Script)
local ask = game:GetService("ReplicatedStorage").Ask
return function(player)
	local ok, answer = pcall(function()
		return ask:InvokeClient(player) --! invoke-client: confirmed | pcall waits as long as the player wants
	end)
	return ok and answer
end
