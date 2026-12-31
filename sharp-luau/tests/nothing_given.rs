//! What comes out of functions that give nothing back, and calculating with what a missing package gave.

fn errors(source: &str) -> Vec<(u32, String)> {
    let lines = |at: u32| source[..at as usize].matches('\n').count() as u32 + 1;
    sharp_luau::lint::check_errors(source.as_bytes())
        .into_iter()
        .map(|found| (lines(found.span.start), found.message))
        .collect()
}

fn is_right(source: &str) {
    assert_eq!(errors(source), [], "{source}");
}

#[test]
fn the_list_that_table_insert_does_not_give_back() {
    assert_eq!(errors("local list = {}\nlist = table.insert(list, 1)\nprint(#list)")[0].0, 3);
    assert_eq!(errors("local list = {}\nlocal sorted = table.sort(list)\nprint(sorted[1])")[0].0, 3);
    let filter = "local params = OverlapParams.new()\nparams.FilterDescendantsInstances = table.insert({}, workspace)";
    assert_eq!(errors(filter), [(2, "'FilterDescendantsInstances' takes a list, but this is nil".to_owned())]);
    is_right("local list = {}\nlocal function add(value) return table.insert(list, value) end\nreturn add");
    is_right("local list = {}\nlocal ok = pcall(table.insert, list, 1)\nreturn ok, table.insert(list, 1)");
    is_right("local params = OverlapParams.new()\nparams.FilterDescendantsInstances = {}");
    is_right("local list, wanted = {}, ...\nlocal _ = wanted and table.insert(list, 1) or #list\nreturn list");
    // Somebody replaced it.
    is_right("local table = require(script.List)\nlocal list = table.insert({}, 1)\nprint(#list)");
}

#[test]
fn an_address_that_is_put_together_with_a_slash() {
    is_right("local Kit = require(script.Kit)\nreturn (Kit.API.game / \"players\" / \"save\"):POST()");
    is_right("local api = ...\nreturn api / \"players\"");
    is_right("local Path = {}\nPath.__div = function(a, b) return a end\nlocal root = setmetatable({}, Path)\nreturn root / \"players\"");
    assert_eq!(errors("local count = 4\nreturn count / \"players\"").len(), 1);
    assert_eq!(errors("return \"game\" / \"players\"").len(), 2);
    assert_eq!(errors("local text = ...\nreturn \"Score: \" + text").len(), 1);
}

/// The warnings that aren't about style.
fn hints(source: &str) -> Vec<String> {
    let found = sharp_luau::lint::check(source.as_bytes()).into_iter();
    found.filter(|one| ["AlwaysTrue", "UnknownMember"].contains(&one.rule)).map(|one| one.message).collect()
}

#[test]
fn a_question_with_set_instead_of_get() {
    let ready = |cond: &str| hints(&format!("return function(player)\n\tif {cond} then return 1 end\nend"));
    let message = "'SetAttribute' without a value gives nothing back; did you mean 'GetAttribute'?";
    assert_eq!(ready("player:SetAttribute(\"Ready\")"), [message]);
    assert_eq!(ready("player and not player:SetAttribute(\"Ready\")"), [message]);
    assert_eq!(ready("player:GetAttribute(\"Ready\")"), [""; 0]);
    assert_eq!(hints("return function(part)\n\tlocal old = part:SetAttribute(\"Old\")\n\treturn old\nend"), [message]);
    assert_eq!(hints("return function(part)\n\tpart:SetAttribute(\"Old\")\nend"), [""; 0]);
    // Something of the game's own that says whether it worked.
    assert_eq!(ready("player:SetAttribute(\"Ready\", true)"), [""; 0]);
    let own = "local Box = {}\nfunction Box:SetAttribute(name)\n\treturn name\nend\nif Box:SetAttribute(\"A\") then print(1) end";
    assert_eq!(hints(own), [""; 0]);
}

#[test]
fn a_table_that_is_looked_for_in_itself() {
    let message = "This looks for the table inside of itself; is another name meant in the brackets?";
    assert_eq!(hints("local seen = {}\nreturn function(it)\n\treturn it, seen[seen]\nend"), [message]);
    assert_eq!(
        hints("local seen = {}\nreturn function(it)\n\treturn seen[it], seen.seen, it.seen[seen]\nend"),
        [""; 0]
    );
}

#[test]
fn a_function_without_its_brackets() {
    let message = "This is a function, and calculating with it fails";
    assert_eq!(failing("return function(start)\n\treturn os.time - start.at\nend"), [message]);
    assert_eq!(failing("return function(start)\n\treturn time - start\nend"), [message]);
    assert_eq!(failing("return settings.Sound").len(), 1);
    // The game's own "settings", and a pattern that takes a function.
    assert_eq!(failing("settings = { Sound = 1 }\nreturn settings.Sound"), [""; 0]);
    assert_eq!(failing("return function(pattern)\n\treturn pattern / tostring\nend"), [""; 0]);
}

fn failing(source: &str) -> Vec<String> {
    errors(source).into_iter().map(|(_, message)| message).collect()
}

#[test]
fn the_answer_to_another_question() {
    let ask = |line: &str| hints(&format!("local RunService = game:GetService(\"RunService\")\n{line}\nreturn 1"));
    let message = "'IS_SERVER' gets the answer of 'IsStudio'; did you mean 'IsServer'?";
    assert_eq!(ask("local IS_SERVER = RunService:IsStudio()"), [message]);
    assert_eq!(ask("local isClient = not RunService:IsServer()"), [""; 0]);
    assert_eq!(ask("local isStudio = RunService:IsStudio()"), [""; 0]);
    assert_eq!(ask("local server = RunService:IsStudio()"), [""; 0]);
}
