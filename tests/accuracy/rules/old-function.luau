--@@ found
wait(1)
--@@ quiet: the new one
task.wait(1)
--@@ quiet: a function of its own
local function wait(seconds)
	task.wait(seconds)
end
wait(1)
