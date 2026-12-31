--@ family: remotes
--@ about: Asking a player's device holds up nothing if it runs in a thread of its own, also through a helper that is called like that. Found in a public project.
--@@ ServerScriptService.Camera (Script)
local service = require(script.Parent.Service)
local remote = script.Parent.Camera
game:GetService("Players").PlayerAdded:Connect(function(player)
	service.threadTask(function()
		remote:InvokeClient(player, "Enable") --! invoke-client: fine | a thread of its own waits for the answer
	end)
	service.respawn(function()
		remote:InvokeClient(player, "Enable") --! invoke-client: confirmed | nothing says so here
	end)
	remote:InvokeClient(player, "Disable") --! invoke-client: confirmed
end)
--@@ ServerScriptService.Service (ModuleScript)
local service = {}
function service.threadTask(run, ...)
	return coroutine.wrap(run)(...)
end
function service.respawn(run)
	run()
end
return service
