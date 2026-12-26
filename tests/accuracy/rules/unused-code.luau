--@@ found
local old = 1
local function helper() end
--@@ quiet: it is used
local old = 1
local function helper(it) print(it) end
helper(old)
--@@ quiet: named with _
local _old = 1
