//! Simpler ways to write something: which ones are offered, what they become, and when nothing is offered and why.

use sharp_luau::parser::parse;
use sharp_luau::simpler::{find, holds, Kind, Simpler};

fn all(source: &str) -> Vec<Simpler> {
    let parsed = parse(source.as_bytes());
    assert!(parsed.errors.is_empty(), "{source}\n{:?}", parsed.errors);
    find(source, &parsed)
}

fn write(source: &str, one: &Simpler) -> String {
    let mut edits = one.rewrite.clone().unwrap_or_else(|why| panic!("no rewrite, because {why}\n{source}"));
    edits.sort_by_key(|edit| std::cmp::Reverse(edit.start));
    let mut text = source.to_owned();
    for edit in edits {
        assert_eq!(&source[edit.start..edit.end], edit.old);
        text.replace_range(edit.start..edit.end, &edit.text);
    }
    text
}

/// The only suggestion for this script, and what the script is with it.
#[track_caller]
fn becomes(source: &str, kind: Kind, after: &str) {
    let found = all(source);
    assert_eq!(found.iter().map(|one| one.kind).collect::<Vec<_>>(), [kind], "{source}");
    let new = write(source, &found[0]);
    assert_eq!(new, after);
    assert_eq!(holds(source, &new, &found[0]), Ok(()), "{source}\n{new}");
}

#[track_caller]
fn stays(source: &str) {
    let found = all(source);
    assert!(found.is_empty(), "{source}\n{found:?}");
}

/// It is pointed out, but not changed.
#[track_caller]
fn refused(source: &str, kind: Kind, why: &str) {
    let found = all(source);
    assert_eq!(found.iter().map(|one| one.kind).collect::<Vec<_>>(), [kind], "{source}");
    let said = found[0].rewrite.as_ref().expect_err("a reason");
    assert!(said.contains(why), "{said}");
}

const YES: &str = "local a, b = ...\nlocal yes = a == b\n";

#[test]
fn comparing_with_true_is_only_needless_for_true_and_false() {
    let to = |old: &str, new: &str| becomes(&format!("{YES}{old}"), Kind::Truth, &format!("{YES}{new}"));
    to("if yes == true then print(1) end", "if yes then print(1) end");
    to("if true == yes then print(1) end", "if yes then print(1) end");
    to("if yes ~= false then print(1) end", "if yes then print(1) end");
    to("if yes == false then print(1) end", "if not yes then print(1) end");
    to("if yes ~= true then print(1) end", "if not yes then print(1) end");
    to("print((a < b) == false)", "print(not (a < b))");
    to("print(a < b == false)", "print(not (a < b))");
    to("return(yes)==false", "return not (yes)");
    to("print(yes == true, 1)", "print(yes, 1)");
    // It can be 5, and "5 == true" is false.
    stays("local a = ...\nif a == true then print(1) end");
    stays("local a = ...\nif a == false then print(1) end");
    stays("local a = ...\nlocal yes = a and a > 1\nif yes == false then print(1) end");
    stays("local yes: boolean = ...\nif yes == true then print(1) end");
}

#[test]
fn a_comparison_can_be_turned_around_only_if_the_other_one_says_the_same() {
    becomes(
        "local a, b = ...\nif not (a == b) then print(1) end",
        Kind::NotEqual,
        "local a, b = ...\nif a ~= b then print(1) end",
    );
    becomes("local a, b = ...\nprint(not (a ~= b))", Kind::NotEqual, "local a, b = ...\nprint(a == b)");
    becomes(
        "local a, b, c = ...\nprint(c == not (a == b))",
        Kind::NotEqual,
        "local a, b, c = ...\nprint(c == (a ~= b))",
    );
    stays("local a = ...\nif not (a == a) then print(1) end");
    // With "not a number", neither of the two is true.
    stays("local a, b = ...\nif not (a < b) then print(1) end");
    // A list of a different meaning: (not a) == b.
    stays("local a, b = ...\nif not a == b then print(1) end");
}

#[test]
fn doubt_twice_is_no_doubt_where_only_yes_or_no_counts() {
    becomes("local a = ...\nif not not a then print(1) end", Kind::NotNot, "local a = ...\nif a then print(1) end");
    becomes(&format!("{YES}print(not not yes)"), Kind::NotNot, &format!("{YES}print(yes)"));
    stays("local a = ...\nprint(not not a)");
    stays("local a = ...\nlocal x = not not a and 1\nprint(x)");
}

#[test]
fn the_same_function_twice() {
    let to = |old: &str, new: &str| {
        becomes(&format!("local a, b = ...\n{old}"), Kind::Again, &format!("local a, b = ...\n{new}"));
    };
    to("print(tostring(tostring(a)))", "print(tostring(a))");
    to("print(tostring('x' .. tostring(a)))", "print('x' .. tostring(a))");
    to("print(#tostring('x' .. tostring(a)))", "print(#('x' .. tostring(a)))");
    to("print(math.floor(math.floor(a)))", "print(math.floor(a))");
    to("print(tonumber(tonumber(a)))", "print(tonumber(a))");
    stays("local a = ...\nprint(math.floor(math.ceil(a / 2)))");
    stays("local a = ...\nprint(tonumber(tonumber(a), 16))");
    // Somebody else's function.
    stays("function tostring(x) return x end\nlocal a = ...\nprint(tostring(tostring(a)))");
    stays("math.floor = print\nlocal a = ...\nprint(math.floor(math.floor(a)))");
    stays("local tostring = ...\nprint(tostring(tostring(1)))");
}

#[test]
fn the_same_on_both_sides() {
    // One value stays one value, also where a call could give more.
    becomes(
        "local a, b = ...\nreturn if a then tonumber(b) else tonumber(b)",
        Kind::SameSides,
        "local a, b = ...\nreturn (tonumber(b))",
    );
    becomes("local a = ...\nprint(a or a)", Kind::SameSides, "local a = ...\nprint(a)");
    becomes("local a, b = ...\nprint(if a then b else b)", Kind::SameSides, "local a, b = ...\nprint(b)");
    // It can give something else the second time, or do something.
    stays("local a = ...\nprint(a() or a())");
    stays("local a = ...\nprint(a.b or a.b)");
    refused("local a, b = ...\nprint(if a() then b else b)", Kind::SameSides, "calls");
}

#[test]
fn both_branches_the_same() {
    becomes(
        "local a = ...\nif a then\n\tprint(1)\nelse\n\tprint(1)\nend",
        Kind::SameBranches,
        "local a = ...\ndo\n\tprint(1)\nend",
    );
    // The names of variables don't matter.
    let source = "local a = ...\nif a then\n\tlocal x = 1\n\tprint(x)\nelseif a == 1 then\n\tlocal y = 1\n\tprint(y)\nelse\n\tlocal z = 1\n\tprint(z)\nend";
    becomes(source, Kind::SameBranches, "local a = ...\ndo\n\tlocal x = 1\n\tprint(x)\nend");
    stays("local a = ...\nif a then print(1) else print(2) end");
    stays("local a = ...\nif a then print(0) else print(-0) end");
    stays("local a = ...\nif a then print(a) end");
    stays("local a, x, y = ...\nif a then print(x) else print(y) end");
    // Nobody wrote anything into them yet.
    stays("local a = ...\nif a then else end");
    // Without the call of the condition, something would not happen.
    refused("local a = ...\nif a() then print(1) else print(1) end", Kind::SameBranches, "calls");
    refused("local a = ...\nif a.b > 1 then print(1) else print(1) end", Kind::SameBranches, "stop with an error");
    refused("local a = ...\nif a then print(1) else --[[ why ]] print(1) end", Kind::SameBranches, "comment");
}

#[test]
fn an_if_in_an_if() {
    // An "if" in a value goes on as far as it can.
    becomes(
        "local a, b, c = ...\nif a and if b then a else c then if b then print(1) end end",
        Kind::Nested,
        "local a, b, c = ...\nif (a and if b then a else c) and b then print(1) end",
    );
    becomes(
        "local a, b = ...\nif a then\n\tif b then\n\t\tprint(1)\n\n\t\tprint([[\n\t\tx]])\n\tend\nend\nprint(2)",
        Kind::Nested,
        "local a, b = ...\nif a and b then\n\tprint(1)\n\n\tprint([[\n\t\tx]])\nend\nprint(2)",
    );
    becomes(
        "local a, b = ...\nif a or b then if a < b or b then print(1) end end",
        Kind::Nested,
        "local a, b = ...\nif (a or b) and (a < b or b) then print(1) end",
    );
    becomes(
        "local a, b = ...\nif a then\n\tif b then print(1) end\nend",
        Kind::Nested,
        "local a, b = ...\nif a and b then print(1) end",
    );
    becomes(
        "local a, b = ...\nif a then\n\tif b then\n\t\tprint(1);\n\tend;\nend;",
        Kind::Nested,
        "local a, b = ...\nif a and b then\n\tprint(1);\nend;",
    );
    becomes(
        "local a, b = ...\nif a then if b then print(1) -- One.\nend end",
        Kind::Nested,
        "local a, b = ...\nif a and b then print(1) -- One.\n end",
    );
    stays("local a = ...\nif __DEV__ then if a then print(1) end end");
    stays("local a = ...\nlocal DEBUG = a == 1\nif DEBUG then if a then print(1) end end");
    // One line with both would be too long.
    let long =
        |name: &str| format!("local {name} = ...\nif {name} == 1 then\n\tif {name}.other == 2 then print(1) end\nend");
    assert_eq!(all(&long("a_name_that_is_not_long")).len(), 1);
    stays(&long("a_name_that_is_much_longer_than_most_names"));
    stays("local a, b = ...\nif a then if b then print(1) else print(2) end end");
    stays("local a, b = ...\nif a then if b then print(1) end else print(2) end");
    stays("local a, b = ...\nif a then if b then print(1) end print(2) end");
    stays("local a, b = ...\nif a then print(2) if b then print(1) end end");
    stays("local a, b = ...\nif a then print(0) elseif b then if a then print(1) end end");
    stays("local a = ...\nif local x = a() then if x > 1 then print(1) end end");
    refused("local a, b = ...\nif a then\n\t-- Only then.\n\tif b then print(1) end\nend", Kind::Nested, "comment");
}

#[test]
fn three_in_each_other_are_done_one_after_the_other() {
    let mut source =
        "local a, b, c = ...\nif a then\n\tif b then\n\t\tif c then\n\t\t\tprint(1)\n\t\tend\n\tend\nend".to_owned();
    for left in [2, 1] {
        let found = all(&source);
        assert_eq!(found.len(), left);
        let new = write(&source, &found[0]);
        assert_eq!(holds(&source, &new, &found[0]), Ok(()));
        source = new;
    }
    assert_eq!(source, "local a, b, c = ...\nif a and b and c then\n\tprint(1)\nend");
}

#[test]
fn giving_back_an_answer() {
    refused("local a, b = ...\nif not --[[ why ]] (a < b) then return false end\nreturn true", Kind::Answer, "comment");
    let f = |body: &str| format!("local function f(a, b)\n\t{body}\nend\nprint(f(1, 2))");
    let to = |old: &str, new: &str| becomes(&f(old), Kind::Answer, &f(new));
    to("if a == b then return true else return false end", "return a == b");
    to("if a == b then\n\t\treturn true\n\tend\n\treturn false", "return a == b");
    to("if a == b then return false end return true", "return a ~= b");
    to("if not (a < b) then return false end return true", "return (a < b)");
    to("local yes = a == b if yes then return false end return true", "local yes = a == b return not yes");
    // Not simpler, and the last one of a row.
    stays(&f("if a < b then return false end return true"));
    stays(&f("if a then return false end if a == b then return false end return true"));
    to("if a == b or not a then return true end return false", "return a == b or not a");
    // It would give back "a" itself.
    stays(&f("if a then return true end return false"));
    stays(&f("if a == b then return true end return nil"));
    stays(&f("if a == b then return true end return true, 1"));
    stays(&f("if a == b then return true, 1 end return false"));
    refused(&f("if a == b then return true end\n\t-- Not the same.\n\treturn false"), Kind::Answer, "comment");
}

/// Whoever wrote a mistake into a rewrite has to be told.
#[test]
fn a_wrong_rewrite_is_noticed() {
    let wrong = |source: &str, new: &str| {
        let found = all(source);
        assert!(holds(source, new, &found[0]).is_err(), "{source}\n{new}");
    };
    let source = format!("{YES}if yes == false then print(1) end");
    wrong(&source, &source);
    wrong(&source, &source.replace("yes == false", "yes"));
    wrong(&source, &source.replace("yes == false", "a"));
    wrong(&source, &source.replace("yes == false then print(1)", "not yes then print(2)"));
    wrong(&source, &source.replace("yes == false then", "not yes then -- !"));
    wrong(&source, &source.replace("yes == false then", "not yes the"));
    let source = "local a, b, c = ...\nif a or b then if c then print(1) end end";
    wrong(source, "local a, b, c = ...\nif a or b and c then print(1) end");
    wrong(source, "local a, b, c = ...\nif c and (a or b) then print(1) end");
    wrong(source, "local a, b, c = ...\nif (a or b) and c then end");
    let source = "local a, b, c = ...\nprint(c == not (a == b))";
    wrong(source, "local a, b, c = ...\nprint(c == a ~= b)");
    let source = "local a = ...\nif a then print(1) else print(1) end";
    wrong(source, "local a = ...\nprint(1) print(1)");
    wrong(source, "local a = ...\ndo end");
}

#[test]
fn a_type_that_somebody_wrote_is_not_lost() {
    stays(&format!("{YES}if (yes :: any) == true then print(1) end").replace("(yes :: any)", "yes :: any"));
    let to = |old: &str, new: &str| {
        becomes(&format!("local a = ...\n{old}"), Kind::Again, &format!("local a = ...\n{new}"));
    };
    to("print(tostring(tostring(a) :: any))", "print(tostring(a) :: any)");
    to("print(tostring(tostring(a) :: any):len())", "print((tostring(a) :: any):len())");
}

#[test]
fn broken_scripts_have_none() {
    let parsed = parse(b"local a = \nif a == true then");
    assert!(find("local a = \nif a == true then", &parsed).is_empty());
}
