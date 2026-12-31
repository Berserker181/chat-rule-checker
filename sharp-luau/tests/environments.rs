//! Scripts that use "getfenv", "setfenv" or "loadstring", where other names can come from somewhere else.

use sharp_luau::lint;

/// The rules and lines of what is found, without what only counts as style.
fn found(source: &str) -> Vec<String> {
    let lines = |at: u32| source[..at as usize].matches('\n').count() + 1;
    let mut found = lint::check(source.as_bytes());
    found.retain(|one| !one.rule.ends_with("Unused") && !one.rule.starts_with("Deprecated"));
    found.iter().map(|one| format!("{} {}", one.rule, lines(one.span.start))).collect()
}

fn same(source: &str, wanted: &[&str]) {
    assert_eq!(found(source), wanted, "{source}");
}

/// The first lines of a script that gets its names from somebody else.
const GIVEN: &str = "return function(Vargs, GetEnv)\nsetfenv(1, GetEnv(nil, { script = script }))\n";

fn given(source: &str, wanted: &[&str]) {
    same(&format!("{GIVEN}{source}\nend"), wanted);
}

#[test]
fn keeping_the_functions_for_later_changes_no_names() {
    for harmless in [
        "local getfenv = getfenv",
        "local setfenv, getfenv = setfenv, getfenv\nprint(getfenv ~= nil)",
        "local place = getfenv().script",
        "local getfenv = getfenv\nlocal place = getfenv(0).script",
        "if getfenv then print(1) end",
        "if getfenv(1) ~= getfenv(2) then print(1) end",
        "print(typeof(loadstring))",
    ] {
        same(&format!("{harmless} missing()"), &[&format!("UnknownGlobal {}", harmless.matches('\n').count() + 1)]);
    }
    for open in [
        "getfenv().missing = print",
        "local names = getfenv() names.missing = print",
        "local getfenv = getfenv getfenv()[...] = print",
        "loadstring(...)()",
        "local setfenv = setfenv setfenv(1, ...)",
        "local get = getfenv or print get().missing = print",
        "require(script.Names)(getfenv())",
        "require(script.Names)(getfenv)",
    ] {
        same(&format!("{open} missing()"), &[]);
    }
}

#[test]
fn a_name_that_only_exists_elsewhere_in_the_script() {
    given(
        "local Players = game:GetService(\"Players\")\nlocal Admin = {}\nfunction Admin.Find(object)\n\
         return Players:GetPlayerByUserId(p)\nend\nfunction Admin.Name(p)\nreturn p.Name\nend\nreturn Admin",
        &["UnknownGlobal 6"],
    );
    given("for _, door in Vargs.Doors do\nprint(door)\nend\ndoor:Destroy()", &["UnknownGlobal 6"]);
    // Nobody knows what the others give it.
    given("Notify(\"on\")", &[]);
    given("return Vargs:Find(service)", &[]);
    // It takes the name from there on purpose.
    given("local wrap = service\nlocal function start(service)\nreturn service, wrap\nend\nreturn start", &[]);
    given("local function start(service)\nreturn service\nend\nreturn start, { service = service }", &[]);
    given("do\nlocal service = service\nprint(service)\nend\nservice.start()", &[]);
    // The script says itself that it gets it.
    let source = "service = nil\nreturn function(names)\nsetfenv(1, names)\nservice.start()\n\
                  return function(service) return service end\nend";
    same(source, &[]);
    given("if door then\nreturn door\nend\nreturn function(door) return door end", &[]);
}

#[test]
fn a_name_for_another_program() {
    // They have functions that Roblox doesn't have, and who knows which.
    given("print(isfile(\"a\"))\nlocal function show(theme) return theme end\nshow(theme)", &[]);
}

#[test]
fn a_built_in_function_with_a_wrong_letter() {
    given("prit(\"ready\")", &["UnknownGlobal 3"]);
    given("return tosting(Vargs)", &["UnknownGlobal 3"]);
    given("Print(\"ready\")", &[]);
    given("return print(prin)", &[]);
    given("return warns[#warns]", &[]);
    given("_print(\"ready\")", &[]);
    given("print2(\"ready\")", &[]);
}

#[test]
fn a_variable_with_a_wrong_letter() {
    given("local service = Vargs.Service\nreturn sevrice.GetPlayers()", &["UnknownGlobal 4"]);
    given("local Functions = Vargs.Functions\nreturn functions.Find()", &["UnknownGlobal 4"]);
    // One and many are different things, and so is what can't be used here.
    given("local Aura = Vargs.Aura\nreturn Auras.new(Aura)", &[]);
    given("do\nlocal service = Vargs.Service\nservice.start()\nend\nreturn sevrice.GetPlayers()", &[]);
}

#[test]
fn the_functions_for_text_lists_and_numbers_stay() {
    given("local name = Vargs.Name\nreturn string.format(\"%s fired %s\", tostring(name))", &["TypeMismatch 4"]);
    given("return string.format(\"%s fired %s\", Vargs.Name)", &["FormatString 3"]);
    given("return math.floor()", &["ArgumentCount 3"]);
    given("return (\"a\"):uper()", &["UnknownMember 3"]);
    // Others may add to them, or give other objects of Roblox.
    given("return string.trim(Vargs.Name), table.merge(Vargs, Vargs)", &[]);
    given("return game:HttpGet(Vargs.Url), Instance.new(\"Prt\"), debug.getinfo(1)", &[]);
}

#[test]
fn whoever_needs_the_environment_has_nothing_better() {
    let told =
        |source: &str| -> Vec<String> { lint::check(source.as_bytes()).into_iter().map(|one| one.message).collect() };
    // "debug.info" does not give it.
    assert_eq!(told("print(getfenv().script)"), [""; 0]);
    assert_eq!(told("print(getfenv().script)\nwait(1)"), ["'wait' is deprecated, use 'task.wait' instead"]);
}
