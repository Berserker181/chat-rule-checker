//! Functions that only call themselves, and web requests without an address.

fn errors(source: &str) -> Vec<(u32, &'static str)> {
    let lines = |at: u32| source[..at as usize].matches('\n').count() as u32 + 1;
    sharp_luau::lint::check_errors(source.as_bytes())
        .iter()
        .map(|found| (lines(found.span.start), found.rule))
        .collect()
}

fn is_right(source: &str) {
    assert_eq!(errors(source), [], "{source}");
}

#[test]
fn a_function_that_starts_by_calling_itself() {
    let wrong = |source: &str| assert_eq!(errors(source), [(3, "InfiniteLoop")], "{source}");
    wrong("local Section = {}\nfunction Section:Destroy()\n\tSection:Destroy()\nend\nreturn Section");
    wrong("local Section = {}\nfunction Section.Clear(all)\n\treturn Section.Clear(all)\nend\nreturn Section");
    wrong("local count = 0\nlocal function step(by)\n\tstep(by + count)\nend\nreturn step");
    // What it asks for first changes nothing.
    wrong("local Reader = {}\nfunction Reader.get(text)\n\treturn Reader.get(text, text:reader():length())\nend\nreturn Reader");
    wrong("print(1)\nfunction refresh()\n\trefresh()\nend\nrefresh()");
}

#[test]
fn a_function_that_can_stop_calling_itself() {
    // The object can have its own Destroy.
    is_right("local Section = {}\nfunction Section:Destroy()\n\tself:Destroy()\nend\nreturn Section");
    is_right("local Section = {}\nfunction Section:Destroy()\n\tSection.Frame:Destroy()\nend\nreturn Section");
    is_right("local function step(by)\n\tif by > 0 then\n\t\tstep(by - 1)\n\tend\nend\nreturn step");
    is_right("local function step(by)\n\tby -= 1\n\tif by > 0 then\n\t\tstep(by)\n\tend\nend\nreturn step");
    // Waiting between the calls takes days to fill the stack.
    is_right("local function step()\n\ttask.wait(1)\n\tstep()\nend\nreturn step");
    is_right("local function step()\n\tstep(task.wait(1))\nend\nreturn step");
    is_right("local function step(event)\n\treturn step(event:Wait())\nend\nreturn step");
    is_right("local function step(event)\n\treturn step(event and event:next())\nend\nreturn step");
    is_right("local function step()\n\ttask.spawn(step)\nend\nreturn step");
    // Another function takes its place later.
    is_right(
        "local Section = {}\nfunction Section.Clear()\n\tSection.Clear()\nend\nSection.Clear = print\nreturn Section",
    );
    is_right("local step\nlocal old = function() end\nstep = old\nreturn step");
}

/// Something before the call, but nothing that could make the next call go another way.
#[test]
fn a_function_that_calls_itself_with_the_same_values() {
    let wrong = |source: &str| assert_eq!(errors(source), [(4, "InfiniteLoop")], "{source}");
    // Only what this very call gives would be kept.
    wrong("local Store = { made = {} }\nfunction Store:Get(path)\n\tif not Store.made[path] then\n\t\tStore.made[path] = Store:Get(path).new()\n\tend\n\treturn Store.made[path]\nend\nreturn Store");
    // "folder" where "child" is meant.
    wrong("local function parse(folder, use)\n\tfor _, child in folder:GetChildren() do\n\t\tif child:IsA(\"Folder\") then\n\t\t\tparse(folder, use)\n\t\telse\n\t\t\tuse(child)\n\t\tend\n\tend\nend\nreturn parse");
    wrong("local Check = {}\nfunction Check.storable(data)\n\tfor key, value in pairs(data) do\n\t\tif type(value) == \"table\" then Check.storable(data) end\n\t\tassert(type(value) ~= \"function\", key)\n\tend\nend\nreturn Check");
    // The object of a class has this very method.
    wrong("local Scene = {}\nScene.__index = Scene\nfunction Scene.getState(self, state)\n\treturn self:getState(state)\nend\nreturn Scene");
    wrong("local Scene = {}\nScene.__index = Scene\nfunction Scene:getState(state)\n\treturn state and self:getState(state)\nend\nreturn Scene");
    // What the call changes is never asked about.
    wrong("local function count(list, at)\n\tlocal size = #list\n\tif size == 0 then return 0 end\n\treturn 1 + count(list, at + 1)\nend\nreturn count");
}

#[test]
fn a_function_that_calls_itself_with_something_new() {
    is_right("local function parse(folder)\n\tfor _, child in folder:GetChildren() do\n\t\tif child:IsA(\"Folder\") then parse(child) end\n\tend\nend\nreturn parse");
    is_right("local function sum(list, at)\n\tif at > #list then return 0 end\n\treturn list[at] + sum(list, at + 1)\nend\nreturn sum");
    is_right("local function sum(list, at)\n\tat += 1\n\tif at > #list then return 0 end\n\treturn sum(list, at)\nend\nreturn sum");
    // It is asked about something that another function can change, or that it changed itself.
    is_right("local tries = 0\nlocal function load(key, get)\n\tif not get(key) then\n\t\treturn load(key, get)\n\tend\nend\nreturn load");
    is_right(
        "local tries = 0\nlocal function load(key)\n\ttries += 1\n\tif tries < 5 then load(key) end\nend\nreturn load",
    );
    is_right("local isMade = false\nlocal function get()\n\tif not isMade then\n\t\tisMade = true\n\t\treturn get()\n\tend\nend\nreturn get");
    // By chance, or with time, it goes another way.
    is_right("local function pick(list, last)\n\tlocal at = math.random(#list)\n\tif at == last then return pick(list, last) end\n\treturn at\nend\nreturn pick");
    is_right("local function hold(till)\n\tif os.clock() < till then return hold(till) end\nend\nreturn hold");
    // The others in the loop change what is asked about.
    is_right("local function open(list, use)\n\tfor _, one in list do\n\t\tif one.isOpen then open(list, use) else use(one) end\n\tend\nend\nreturn open");
    is_right("local function clean(folder)\n\tfor _, child in folder:GetChildren() do\n\t\tchild.Parent = nil\n\t\tif child:IsA(\"Folder\") then clean(folder) end\n\tend\nend\nreturn clean");
    // The first call has no list yet.
    is_right(
        "local function walk(at, list)\n\tif not list then return walk(at, {}) end\n\treturn list\nend\nreturn walk",
    );
    is_right("local function walk(at, list)\n\tif list then return walk(at) end\n\treturn at\nend\nreturn walk");
    is_right("local function walk(...)\n\tlocal first = ...\n\tif first then return walk(select(2, ...)) end\nend\nreturn walk");
    // Another object is asked, or the object can have its own.
    is_right("local Scene = {}\nScene.__index = Scene\nfunction Scene:getState(state)\n\treturn self.states:getState(state)\nend\nreturn Scene");
    is_right("local Scene = {}\nScene.__index = Scene\nfunction Scene.new(get)\n\tlocal self = setmetatable({}, Scene)\n\tself.getState = get\n\treturn self\nend\nfunction Scene:getState(state)\n\treturn self:getState(state)\nend\nreturn Scene");
    is_right("local Scene = {}\nScene.__index = Scene\nfunction Scene.clear(self)\n\tself:clear()\nend\nScene.clear(workspace.Terrain)\nreturn Scene");
    // It is only made here, and called some day.
    is_right("local function again(event)\n\tevent:Connect(function() again(event) end)\nend\nreturn again");
}

#[test]
fn a_web_request_without_an_address() {
    let ask = |table: &str| {
        format!("local HttpService = game:GetService(\"HttpService\")\nlocal url = \"https://example.com\"\nreturn HttpService:RequestAsync({table})")
    };
    assert_eq!(errors(&ask("{ url = url, method = \"PUT\" }")), [(3, "UnknownMember")]);
    assert_eq!(errors(&ask("{ Method = \"GET\" }")), [(3, "UnknownMember")]);
    is_right(&ask("{ Url = url, Method = \"PUT\" }"));
    is_right(&ask("{ [\"Url\"] = url }"));
    is_right(&ask("{ [url] = url }"));
    is_right("local options = {}\noptions.Url = \"https://example.com\"\nreturn game:GetService(\"HttpService\"):RequestAsync(options)");
    // Programs that aren't Roblox have their own words for it.
    is_right("local http = require(\"./http\")\nreturn http:RequestAsync({ url = \"https://example.com\" })");
}

#[test]
fn a_function_with_the_name_of_the_one_that_it_calls() {
    let wrong = |source: &str| assert_eq!(errors(source), [(2, "InfiniteLoop")], "{source}");
    wrong("local function print(...)\n\tprint(\"[Shop]\", ...)\nend\nreturn print");
    wrong("local function warn(id, ...)\n\twarn(string.format(id, ...))\nend\nreturn warn");
    // Not every call comes there.
    is_right("local function show(text, ...)\n\tif text then show(...) end\nend\nreturn show");
    is_right("local function show(text, ...)\n\treturn text and show(...)\nend\nreturn show");
    is_right("local function show(depth)\n\tassert(depth < 5, \"too deep\")\n\tshow(depth + 1)\nend\nreturn show");
    is_right("local old = print\nlocal function print(...)\n\told(\"[Shop]\", ...)\nend\nreturn print");
}
