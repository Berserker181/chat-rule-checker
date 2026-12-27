//! Simpler ways to write something in real projects: `cargo run --release --example simpler -- FOLDER... [--show KIND N]`.
//! Makes every change in memory and checks it, and never writes a file.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use sharp_luau::diag::LineMap;
use sharp_luau::parser::parse;
use sharp_luau::simpler::{find, holds, tried, Tried};

fn scripts(folder: &Path, all: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scripts(&path, all);
        } else if path.extension().is_some_and(|end| end == "lua" || end == "luau") {
            all.push(path);
        }
    }
}

#[derive(Default)]
struct Count {
    /// Offered, only told, and what trying them gave.
    offered: usize,
    told: BTreeMap<String, usize>,
    ran: usize,
    wrong: Vec<String>,
    places: Vec<String>,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let show = args
        .iter()
        .position(|arg| arg == "--show")
        .map(|at| (args[at + 1].clone(), args[at + 2].parse::<usize>().unwrap_or(20)));
    let mut files = Vec::new();
    args.iter().take_while(|arg| !arg.starts_with("--")).for_each(|folder| scripts(Path::new(folder), &mut files));
    files.sort();
    let counts: Mutex<BTreeMap<String, Count>> = Mutex::default();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let work = || {
        while let Some(path) = files.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
            let Ok(source) = std::fs::read_to_string(path) else { continue };
            let parsed = parse(source.as_bytes());
            let lines = LineMap::new(source.as_bytes());
            for one in find(&source, &parsed) {
                let place = format!("{}:{}", path.display(), lines.line(one.span.start));
                let edits = one.rewrite.as_ref().ok().map(|edits| edits[0].clone());
                let verdict = edits.as_ref().map(|edit| {
                    let new = format!("{}{}{}", &source[..edit.start], edit.text, &source[edit.end..]);
                    (holds(&source, &new, &one), tried(&parsed, &one))
                });
                let mut counts = counts.lock().expect("nobody panicked");
                let count = counts.entry(format!("{:?}", one.kind)).or_default();
                match (&one.rewrite, verdict) {
                    (Err(why), _) => *count.told.entry(why.split('\'').next().unwrap_or("").into()).or_default() += 1,
                    (_, Some((held, ran))) => {
                        count.offered += 1;
                        count.ran += usize::from(matches!(ran, Tried::Same(_)));
                        if let Err(why) = held {
                            count.wrong.push(format!("{place} {why}"));
                        }
                        if let Tried::Differs(how) = ran {
                            count.wrong.push(format!("{place} {how}"));
                        }
                    }
                    _ => {}
                }
                let edit = edits.map(|edit| format!("\n{}\n  -->\n{}", edit.old, edit.text)).unwrap_or_default();
                count.places.push(format!("{place} {}{edit}", one.message));
            }
        }
    };
    std::thread::scope(|scope| {
        for _ in 0..4 {
            _ = std::thread::Builder::new().stack_size(1 << 28).spawn_scoped(scope, work);
        }
    });
    println!("{} scripts", files.len());
    for (kind, count) in counts.into_inner().expect("nobody panicked") {
        println!(
            "{kind}: {} offered, {} also ran, {} wrong, {:?}",
            count.offered,
            count.ran,
            count.wrong.len(),
            count.told
        );
        count.wrong.iter().take(5).for_each(|one| println!("  WRONG {one}"));
        if let Some((_, most)) = show.as_ref().filter(|(name, _)| *name == kind) {
            let mut places = count.places;
            places.sort();
            let step = (places.len() / most).max(1);
            places.iter().step_by(step).take(*most).for_each(|place| println!("---- {place}"));
        }
    }
}
