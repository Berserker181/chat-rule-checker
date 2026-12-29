//! Scripts of the shapes that slow games have, in growing sizes: a script twice as long may take about twice as long,
//! and not four times. By themselves they were never as slow as those games, so this only guards against new trouble.

use std::fmt::Write;
use std::time::Instant;

use sharp_luau::game::{check, Script};

type Shape = (&'static str, fn(usize) -> String);

const SHAPES: [Shape; 5] = [
    ("fields on one long line", |size| {
        let mut code = "local M = {}\nM.list = {".to_owned();
        (0..size).for_each(|at| write!(code, "a{at} = {{ x = {at}, y = 'b' }}, ").expect("text"));
        code + "}\nreturn M\n"
    }),
    ("many variables and many ways", |size| {
        let mut code = "local state = {}\n".to_owned();
        (0..size.min(150)).for_each(|at| writeln!(code, "local v{at} = {{ n = {at} }}").expect("text"));
        for at in 0..size {
            let one = at % size.min(150);
            writeln!(code, "if game.PlaceId == {at} then v{one}.n = {at} state.x{at} = v{one} end").expect("text");
        }
        code
    }),
    ("one variable that changes again and again", |size| {
        let mut code = "local text = ''\n".to_owned();
        (0..size).for_each(|at| writeln!(code, "text = text .. tostring({at})").expect("text"));
        code + "print(text)\n"
    }),
    ("a big table that a function reads often", |size| {
        let mut code = "local config = {".to_owned();
        (0..size).for_each(|at| write!(code, " a{at} = {at},").expect("text"));
        code += " }\nlocal function get() return config.a1 + 1 end\n";
        (0..size).for_each(|_| code += "print(get())\n");
        code
    }),
    ("many tables that others get", |size| {
        let mut code = "local all = {}\n".to_owned();
        for at in 0..size {
            writeln!(code, "do local t = {{ a = {at} }} if game.PlaceId == {at} then all[game.JobId] = t end end")
                .expect("text");
        }
        code
    }),
];

fn seconds(make: fn(usize) -> String, size: usize) -> f64 {
    let source = make(size);
    let start = Instant::now();
    check(&[Script { name: Some("Main"), source: &source, ..Script::default() }], &[]);
    start.elapsed().as_secs_f64()
}

/// Far from what they need.
#[test]
fn none_of_them_takes_long() {
    for (name, make) in SHAPES {
        let time = seconds(make, 2_000);
        assert!(time < 10.0, "{name}: {time:.1} s");
    }
}

#[test]
#[ignore = "this measures, and proves nothing"]
fn growing_sizes() {
    for (name, make) in SHAPES {
        println!("{name}");
        for size in [10, 50, 100, 250, 500, 1_000, 2_000, 5_000] {
            println!("  {size:>5}: {:8.1} ms", seconds(make, size) * 1_000.0);
        }
    }
}
