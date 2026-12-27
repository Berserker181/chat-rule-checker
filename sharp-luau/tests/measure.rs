//! Numbers about functions, compared with a count by hand.

use sharp_luau::measure::functions;
use sharp_luau::parser::parse;

/// Name, first line, lines, decisions, effort, depth, parameters.
fn count(source: &str) -> Vec<(String, u32, u32, u32, u32, u32, u32)> {
    let parsed = parse(source.as_bytes());
    assert!(parsed.errors.is_empty(), "{:?}", parsed.errors);
    let all = functions(source, &parsed);
    all.into_iter()
        .map(|one| (one.name, one.line, one.lines, one.decisions, one.effort, one.depth, one.params))
        .collect()
}

#[track_caller]
fn one(body: &str, decisions: u32, effort: u32, depth: u32) {
    let found = count(&format!("local function f(a, b)\n{body}\nend"));
    let (name, line, _, d, e, deep, params) = found[1].clone();
    assert_eq!((&*name, line, params), ("f", 1, 2));
    assert_eq!((d, e, deep), (decisions, effort, depth), "{body}");
}

/// decisions: each `if`, `elseif`, loop, `and`, `or` and `if` in a value.
/// effort: 1 for each of them, and 1 more for each one around it; `elseif`, `else` and a row of the same `and` or `or` are 1.
#[test]
fn the_same_as_by_hand() {
    one("return a", 0, 0, 0);
    one("if a then b() end", 1, 1, 1);
    one("if a then b() else b(1) end", 1, 2, 1);
    one("if a then b() elseif b then b(1) else b(2) end", 2, 3, 1);
    one("if a then if b then b() end end", 2, 3, 2);
    one("for i = 1, 3 do for _, x in a do while b do b(x) end end end", 3, 6, 3);
    one("repeat b() until a and b", 2, 2, 1);
    one("return a and b and a", 2, 1, 0);
    one("return a and b or a", 2, 2, 0);
    one("return a and (b or a) and b", 3, 2, 0);
    one("if a and b then return if a then 1 else 2 end", 3, 5, 1);
    one("do if a then b() end end", 1, 1, 1);
}

#[test]
fn a_function_in_a_function_has_numbers_of_its_own() {
    let source = "local T = {}\nfunction T.a(x)\n\tif x then\n\t\tx:Connect(function(y, z)\n\t\t\tif y then z() end\n\t\tend)\n\tend\nend\nfunction T:b(...) end\nif T then T.a() end";
    assert_eq!(
        count(source),
        [
            ("the script itself".to_owned(), 1, 10, 1, 1, 1, 0),
            ("T.a".to_owned(), 2, 7, 1, 1, 1, 1),
            ("a function without a name".to_owned(), 4, 3, 1, 1, 1, 2),
            ("T:b".to_owned(), 9, 1, 0, 0, 0, 0),
        ]
    );
}

#[test]
fn it_says_in_words_what_was_counted_and_where_one_could_split() {
    let source = "local function f(a, b)\n\tprint(a)\n\tfor _, x in a do\n\t\tif x then\n\t\t\tif b then print(x) end\n\t\tend\n\tend\n\tfor _, y in b do\n\t\tif y then print(y) end\n\tend\nend";
    let told = |source: &str| functions(source, &parse(source.as_bytes()))[1].describe();
    assert_eq!(
        told(source),
        "5 decisions, 3 levels deep, 11 lines, 2 parameters. Lines 3 to 7 could be a function of their own"
    );
    // It leaves the function from there, or changes one of its variables.
    assert!(!told(&source.replace("print(x)", "return")).contains("Lines 3"));
    assert!(!told(&source.replace("print(x)", "a = x")).contains("Lines 3"));
    assert_eq!(told("local function f() end"), "0 decisions, 0 levels deep, 1 line, 0 parameters");
}
