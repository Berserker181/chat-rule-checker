//! Reads a place that Studio saved, with the readers of the rbx-dom project. Only with the feature "place-files".

use std::io::BufReader;
use std::path::Path;

use rbx_dom_weak::types::Variant;
use rbx_dom_weak::{Instance, WeakDom};

use super::rojo::shown;
use super::{Thing, Tree};
use crate::game::STACK;
use crate::json::Json;

/// Things inside each other.
const DEEPEST: usize = 1000;

/// # Errors
/// If the file can't be read, or is damaged.
pub fn read(path: &Path) -> Result<Tree, String> {
    let problem = |why: &dyn std::fmt::Display| format!("cannot read {}: {why}", path.display());
    let file = BufReader::new(std::fs::File::open(path).map_err(|e| problem(&e))?);
    let is_xml = path.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("rbxlx"));
    // The reader for ".rbxl" can panic about a damaged file, and that ends only its own thread.
    let reader = std::thread::Builder::new().stack_size(STACK).spawn(move || {
        if is_xml {
            rbx_xml::from_reader_default(file).map_err(|e| e.to_string())
        } else {
            rbx_binary::from_reader(file).map_err(|e| e.to_string())
        }
    });
    let done = reader.map_err(|e| problem(&e))?.join();
    let dom = done.unwrap_or_else(|_| Err("it is damaged".into())).map_err(|e| problem(&e))?;
    let mut tree = Tree { file: shown(path), ..Tree::default() };
    let things: Vec<_> = dom.root().children().iter().filter_map(|child| dom.get_by_ref(*child)).collect();
    tree.things = things.into_iter().map(|child| thing(&dom, child, &mut tree, 0)).collect();
    Ok(tree)
}

fn thing(dom: &WeakDom, one: &Instance, tree: &mut Tree, depth: usize) -> Thing {
    let property = |name: &str| one.properties.get(&name.into());
    let is_on = |name| if let Some(Variant::Bool(is_on)) = property(name) { Some(*is_on) } else { None };
    let is_script = matches!(&*one.class, "Script" | "LocalScript" | "ModuleScript");
    let source = match property("Source") {
        Some(Variant::String(text)) if is_script => Some(text.replace("\r\n", "\n")),
        _ => None,
    };
    if is_script && source.is_none() {
        tree.note("A script has no text in this file");
    }
    let run = match property("RunContext") {
        Some(Variant::Enum(run)) => ["Legacy", "Server", "Client", "Plugin"].get(run.to_u32() as usize),
        _ => None,
    };
    let tags = match property("Tags") {
        Some(Variant::Tags(tags)) => tags.iter().map(str::to_owned).collect(),
        _ => Vec::new(),
    };
    let attributes = match property("Attributes") {
        Some(Variant::Attributes(all)) => {
            all.iter().filter_map(|(name, value)| Some((name.clone(), plain(value)?))).collect()
        }
        _ => Vec::new(),
    };
    let mut children = Vec::new();
    if depth < DEEPEST {
        for child in one.children() {
            children.extend(dom.get_by_ref(*child).map(|child| thing(dom, child, tree, depth + 1)));
        }
    } else {
        tree.note(format!("More than {DEEPEST} things inside each other"));
    }
    Thing {
        name: one.name.replace('\0', ""),
        class: one.class.to_string(),
        source,
        run: run.map(|run| (*run).into()),
        enabled: is_on("Enabled").or_else(|| is_on("Disabled").map(|is_off| !is_off)).filter(|_| is_script),
        tags,
        attributes,
        file: None,
        is_whole: true,
        children,
        ..Thing::default()
    }
}

fn plain(value: &Variant) -> Option<Json> {
    Some(match value {
        Variant::String(text) => Json::Text(text.clone()),
        Variant::BinaryString(bytes) => Json::Text(std::str::from_utf8(bytes.as_ref()).ok()?.to_owned()),
        Variant::Bool(is_on) => Json::Bool(*is_on),
        Variant::Float32(number) => Json::Number((*number).into()),
        Variant::Float64(number) => Json::Number(*number),
        Variant::Int32(number) => Json::Number((*number).into()),
        _ => return None,
    })
}
