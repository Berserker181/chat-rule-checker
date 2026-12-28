//! Mistakes that only show with what another script gives: a plain table, a function that gives nothing, a frozen table,
//! an object of a module. Each one stands next to a line that is right.

use sharp_luau::game::{check, Script};

const MAIN: &str = "ServerScriptService.Main";

/// The lines of the main script that fail, if "Tools" is what the module gives.
fn failing(module: &str, main: &str) -> Vec<u32> {
    let main = format!("local Tools = require(script.Parent.Tools)\n{main}");
    let script = |path, source| Script { name: Some("Main"), path: Some(path), source, ..Script::default() };
    let scripts = [script(MAIN, &main), Script { name: Some("Tools"), ..script("ServerScriptService.Tools", module) }];
    let found = check(&scripts, &[]);
    found
        .iter()
        .filter(|one| one.rule.name == "failing-line")
        .inspect(|one| assert_eq!(one.place.script, 0, "only the main script is wrong"))
        .map(|one| one.place.line)
        .collect()
}

#[track_caller]
fn only_second_fails(module: &str, right: &str, wrong: &str) {
    assert_eq!(failing(module, &format!("{right}\n{wrong}")), [3], "{module}\n---\n{right}\n{wrong}");
}

const PLAIN: &str = "return { list = { 1, 2 }, count = 2, name = \"Door\", size = \"12\" }";

#[test]
fn a_plain_table_is_no_number_text_or_function() {
    only_second_fails(PLAIN, "print(-Tools.count)", "print(-Tools.list)");
    only_second_fails(PLAIN, "print(Tools.count < 5)", "print(Tools.list < Tools.list)");
    only_second_fails(PLAIN, "print(\"All: \" .. Tools.name)", "print(\"All: \" .. Tools.list)");
    only_second_fails(PLAIN, "print(#Tools.list)", "print(Tools.list())");
    // The whole module is one too: local Ripple = require(Buttons) and then Ripple(button)
    only_second_fails("return { go = function() print(1) end }", "Tools.go()", "Tools(1)");
}

#[test]
fn a_table_that_can_be_called() {
    let module = "local Tools = setmetatable({}, { __call = function(_, door) return door end })\nreturn Tools";
    assert_eq!(failing(module, "print(Tools(1))"), [0; 0]);
    let module =
        "local Tools = { list = {} }\nsetmetatable(Tools.list, { __unm = function() return 1 end })\nreturn Tools";
    assert_eq!(failing(module, "print(-Tools.list)"), [0; 0]);
    // Somebody else can do that as well.
    let main = "setmetatable(Tools.list, { __unm = function() return 1 end })\nprint(-Tools.list)";
    assert_eq!(failing(PLAIN, main), [0; 0]);
}

#[test]
fn a_text_with_a_minus() {
    only_second_fails(PLAIN, "print(-Tools.size)", "print(-Tools.name)");
}

#[test]
fn a_library_that_wants_a_table() {
    only_second_fails(PLAIN, "table.insert(Tools.list, 1)", "table.insert(Tools.name, 1)");
    only_second_fails(PLAIN, "print(ipairs(Tools.list))", "print(ipairs(Tools.count))");
}

/// The interpreter can't run these, because they print.
const PRINTS: &str = "local Tools = {}
function Tools.quiet(door)
	print(door)
end
function Tools.loud(door)
	print(door)
	return { door = 1 }
end
function Tools.maybe(door)
	if door then
		return { door = 1 }
	end
	print(door)
	return nil
end
return Tools";

#[test]
fn a_function_that_gives_nothing() {
    only_second_fails(PRINTS, "print(Tools.loud(1).door)", "print(Tools.quiet(1).door)");
    only_second_fails(PRINTS, "print(#Tools.loud(1))", "print(#Tools.quiet(1))");
    only_second_fails(PRINTS, "task.defer(Tools.quiet, 1)", "task.defer(Tools.quiet(1))");
    assert_eq!(failing(PRINTS, "local got = Tools.maybe(1)\nif got then\n\tprint(got.door)\nend"), [0; 0]);
}

#[test]
fn a_function_that_another_script_puts_in_its_place() {
    let main = "Tools.quiet = function() return { door = 1 } end\nprint(Tools.quiet(1).door)";
    assert_eq!(failing(PRINTS, main), [0; 0]);
}

#[test]
fn a_table_that_nobody_can_change() {
    let module = "local Tools = {}\nTools.open = { size = 1 }\nTools.shut = table.freeze({ size = 1 })\nreturn Tools";
    only_second_fails(module, "Tools.open.size = 2", "Tools.shut.size = 2");
    only_second_fails(module, "Tools.open.new = 2", "Tools.shut.new = 2");
    only_second_fails(module, "Tools.open.size += 2", "Tools.shut.size += 2");
    only_second_fails("return table.freeze({ size = 1 })", "print(Tools.size)", "Tools.size = 2");
    // Only the table itself is frozen, and not what is in it.
    assert_eq!(failing("return table.freeze({ door = { size = 1 } })", "Tools.door.size = 2"), [0; 0]);
    // A copy can be changed.
    let copy = "local mine = table.clone(Tools.shut)\nmine.size = 2";
    assert_eq!(failing(module, copy), [0; 0]);
    // Another table can stand there by now.
    assert_eq!(failing(module, "Tools.shut = {}\nTools.shut.size = 2"), [0; 0]);
}

const CLASS: &str = "local Tools = {}
local Door = {}
Door.__index = Door
function Door:open(by)
	self.size += by
	return self.size
end
function Tools.make()
	return setmetatable({ size = 6 }, Door)
end
return Tools";

#[test]
fn a_function_that_no_object_has() {
    let main = "local door = Tools.make()\nprint(door:open(2))\n";
    assert_eq!(failing(CLASS, main), [0; 0]);
    assert_eq!(failing(CLASS, &format!("{main}print(door:sharpen(2))")), [4]);
    // It is asked for first.
    assert_eq!(failing(CLASS, &format!("{main}if door.sharpen then\n\tdoor:sharpen(2)\nend")), [0; 0]);
}

#[test]
fn names_that_a_module_puts_together() {
    let module = "local Tools = {}
function Tools.make(names)
	local all = {}
	for _, name in names do
		all[name .. \"Async\"] = function() return name end
	end
	return all
end
return Tools";
    let main = "local door = Tools.make({ \"Fail\" })\nprint(door:FailAsync())";
    assert_eq!(failing(module, main), [0; 0]);
}
