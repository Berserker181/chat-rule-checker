--@ family: values
--@ about: What stands in a loop over a list that is always empty never runs, and the same mistake after it does.
--@@ ServerScriptService.Queue (Script)
local function send()
	local ticks = {}
	local queue = {}
	for _, one in queue do
		print(1 - ticks[one.rate]) --! failing-line: fine | the list is empty
	end
	for _, one in { 1, 2 } do
		print(1 - ticks[one]) --! failing-line: confirmed | there are two entries here
	end
end
send()
--@@ ServerScriptService.Filled (Script)
local function send(entry)
	local ticks = {}
	local queue = {}
	table.insert(queue, entry)
	for _, one in queue do
		print(1 - ticks[one.rate]) --! failing-line: confirmed | the entry above is in the list
	end
end
send({ rate = 5 })
--@@ ServerScriptService.Places (Script)
local point = Vector3.new(1, 2, 3)
local frame = workspace:WaitForChild("Board").CFrame
print(CFrame.new().PointToObjectSpace(frame, point)) --! failing-line: fine | the frame stands where a colon would put it
print(CFrame.new().PointToObjectSpace(point)) --! failing-line: confirmed | the point stands where the frame has to
--@@ ServerScriptService.Fonts (Script)
local font = Font.fromEnum(Enum.Font.Gotham)
print(font.Family:match("%w+$")) --! failing-line: fine | the family is a text
print(string.match(font.Family, "%w+$")) --! failing-line: fine | the family is a text
