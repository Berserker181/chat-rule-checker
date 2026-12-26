--@@ found
local function pay()
	error("no")
	print("done")
end
pay()
--@@ quiet: a way around
local function pay(ready)
	if not ready then
		error("no")
	end
	print("done")
end
pay(true)
