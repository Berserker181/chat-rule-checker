//! The same game as a folder and as a place that Studio could have saved. Only with the feature "place-files".

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use rbx_dom_weak::types::{Attributes, Enum, Ref, Tags, Variant};
use rbx_dom_weak::{InstanceBuilder, WeakDom};
use sharp_luau::json::Json;
use sharp_luau::project::check::{check, Wishes};
use sharp_luau::project::{read, Thing};

/// Tests run at the same time, so each file gets a number of its own.
static NUMBER: AtomicUsize = AtomicUsize::new(0);

fn build(thing: &Thing) -> InstanceBuilder {
    let mut one = InstanceBuilder::new(&*thing.class).with_name(&*thing.name);
    if let Some(source) = &thing.source {
        one = one.with_property("Source", source.as_str());
    }
    if let Some(run) = &thing.run {
        let run = ["Legacy", "Server", "Client", "Plugin"].iter().position(|one| one == run).expect("a context");
        one = one.with_property("RunContext", Variant::Enum(Enum::from_u32(run as u32)));
    }
    if let Some(is_on) = thing.enabled {
        one = one.with_property("Disabled", !is_on);
    }
    if !thing.tags.is_empty() {
        one = one.with_property("Tags", Variant::Tags(Tags::from(thing.tags.clone())));
    }
    if !thing.attributes.is_empty() {
        let mut all = Attributes::new();
        for (name, value) in &thing.attributes {
            all.insert(
                name.clone(),
                match value {
                    Json::Text(text) => Variant::String(text.clone()),
                    Json::Number(number) => Variant::Float64(*number),
                    Json::Bool(is) => Variant::Bool(*is),
                    _ => panic!("no plain value"),
                },
            );
        }
        one = one.with_property("Attributes", Variant::Attributes(all));
    }
    one.with_children(thing.children.iter().map(build))
}

/// Without what only a folder knows.
fn bare(mut thing: Thing) -> Thing {
    (thing.file, thing.is_whole) = (None, true);
    (thing.folder, thing.unread) = (None, Vec::new());
    thing.children = thing.children.into_iter().map(bare).collect();
    thing
}

/// XML can't have every sign.
fn plain(thing: &mut Thing) {
    if let Some(source) = &mut thing.source {
        source.retain(|sign| !sign.is_control() || matches!(sign, '\n' | '\t'));
    }
    thing.children.iter_mut().for_each(plain);
}

fn saved(things: &[Thing]) -> [(&'static str, Vec<u8>); 2] {
    let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_children(things.iter().map(build)));
    let children: Vec<Ref> = dom.root().children().to_vec();
    let (mut binary, mut xml) = (Cursor::new(Vec::new()), Vec::new());
    rbx_binary::to_writer(&mut binary, &dom, &children).expect("written");
    rbx_xml::to_writer_default(&mut xml, &dom, &children).expect("written");
    [("rbxl", binary.into_inner()), ("rbxlx", xml)]
}

fn same_in_all_ways(project: &Path) -> (usize, [(usize, std::time::Duration); 2]) {
    let mut tree = read(project).expect("a project");
    tree.things.iter_mut().for_each(plain);
    let files = saved(&tree.things);
    let things: Vec<_> = tree.things.iter().cloned().map(bare).collect();
    let words = |tree| {
        let checked = check(tree, &Wishes { hints: true, ..Wishes::default() }).expect("a check");
        checked.findings.into_iter().map(|one| (one.key, one.at.line, one.why)).collect::<Vec<_>>()
    };
    let wanted = words(tree);
    let took = files.map(|(ending, bytes)| {
        let name = project.file_name().and_then(|name| name.to_str()).expect("a name");
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let file = std::env::temp_dir().join(format!("sharp-luau-{}-{number}-{name}.{ending}", std::process::id()));
        std::fs::write(&file, &bytes).expect("written");
        let started = std::time::Instant::now();
        let tree = read(&file).expect("a place");
        let took = started.elapsed();
        std::fs::remove_file(&file).expect("removed");
        assert_eq!(tree.things, things, "{ending}");
        assert_eq!(words(tree), wanted, "{ending}");
        (bytes.len(), took)
    });
    (wanted.len(), took)
}

#[test]
fn a_place_has_the_same_findings_as_its_folder() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/project/game");
    assert_eq!(same_in_all_ways(&folder).0, 3);
}

/// `PROJECTS` has the folders, with ":" between them.
#[test]
fn public_projects_too() {
    let Ok(projects) = std::env::var("PROJECTS") else { return };
    for project in projects.split(':') {
        let (findings, [binary, xml]) = same_in_all_ways(Path::new(project));
        println!("{project}: {findings} findings, .rbxl {binary:?}, .rbxlx {xml:?}");
    }
}

#[test]
fn damaged_places_are_told() {
    let file = std::env::temp_dir().join(format!("sharp-luau-{}-damaged", std::process::id()));
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/project/game");
    for (ending, bytes) in saved(&read(&folder).expect("a project").things) {
        let file = file.with_extension(ending);
        for cut in (0..bytes.len() - 20).step_by(97) {
            let mut damaged = bytes.clone();
            damaged[cut] ^= 0x55;
            for bytes in [&bytes[..cut], &damaged] {
                std::fs::write(&file, bytes).expect("written");
                // It can still be a place, but the program goes on.
                let _ = read(&file);
            }
        }
        std::fs::remove_file(&file).expect("removed");
    }
}
