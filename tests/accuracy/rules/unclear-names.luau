--@@ found
setfenv(1, script.Names.Value)
--@@ quiet: plain name
local expect = (getfenv() :: any).expect
print(expect)
--@@ quiet: names for another function
return function(run, names)
	setfenv(run, names)
end
--@@ still: handed on
local names = getfenv()
script.Parent.Helper:Fire(names)
