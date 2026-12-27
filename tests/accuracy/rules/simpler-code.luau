--@@ found
local a, b = ...
local same = a == b
if same == true then
	print(a)
end
--@@ quiet: it could be something else than true or false
local a = ...
if a == true then
	print(a)
end
--@@ found
local a, b = ...
if a then
	if b then
		print(a)
	end
end
--@@ quiet: the outer one does something more
local a, b = ...
if a then
	if b then
		print(a)
	end
	print(b)
end
--@@ found
local a, b = ...
print(if a then b else b)
--@@ quiet: the sides differ
local a, b = ...
print(if a then b else a)
--@@ quiet: not a number is neither smaller nor larger
local a, b = ...
print(not (a < b))
