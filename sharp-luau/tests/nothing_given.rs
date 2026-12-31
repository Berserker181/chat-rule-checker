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
