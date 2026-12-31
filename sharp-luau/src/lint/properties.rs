//! `createElement("Frame", { Size = size })`: the table has properties of the class, which is written there as a text.

use super::calls::FIXED;
use super::roblox::{closest, MemberKind};
use super::*;

/// Who makes the object, which decides what else can be in the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Maker {
    /// `React.createElement("Frame", { ... })`
    Element,
    /// `scope:New "Frame" { ... }` of Fusion, and `create "Frame" { ... }` of Vide, which also takes events
    Curried,
}

/// Names that these libraries know themselves.
const OF_LIBRARIES: [&str; 11] =
    ["ref", "key", "children", "event", "events", "change", "attribute", "attributes", "tag", "tags", "style"];

impl Linter<'_> {
    /// Whether this is a function of a library that makes objects.
    pub(super) fn maker(&self, func: &Expr) -> Option<Maker> {
        match &func.ungrouped().kind {
            ExprKind::Local(id) => self.facts.get(*id)?.makes,
            ExprKind::Field(library, name, _) => {
                // Libraries for something else also have a "createElement", with names of their own in the table.
                let library = infer::path(self, library)?.to_ascii_lowercase();
                match (&**name, library.rsplit('.').next()?) {
                    ("createElement", "react" | "roact") => Some(Maker::Element),
                    ("New", "fusion") | ("create", "vide") => Some(Maker::Curried),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Checks the properties of something that is made with a table of them.
    pub(super) fn made_with(&mut self, call: &Call) {
        let (class, table) = match (&call.func.ungrouped().kind, &call.args[..]) {
            (ExprKind::Call(inner), [table]) => {
                let [class] = &inner.args[..] else { return };
                let is_scope = |expr: &Expr| {
                    infer::path(self, expr).is_some_and(|path| path.to_ascii_lowercase().ends_with("scope"))
                };
                let makes = match &inner.method {
                    Some((name, _)) => &**name == "New" && is_scope(&inner.func),
                    None => self.maker(&inner.func) == Some(Maker::Curried),
                };
                if !makes {
                    return;
                }
                (class, table)
            }
            (_, [class, table, ..]) if call.method.is_none() && self.maker(&call.func) == Some(Maker::Element) => {
                (class, table)
            }
            _ => return,
        };
        let (ExprKind::Str(class), ExprKind::Table(items)) = (&class.ungrouped().kind, &table.ungrouped().kind) else {
            return;
        };
        let Some((class, about)) =
            std::str::from_utf8(class).ok().and_then(|class| self.api.types.get_key_value(class))
        else {
            return;
        };
        if !about.creatable {
            return;
        }
        for item in items {
            let TableItem::Named(name, span, value) = item else { continue };
            // A table has nothing under a name that gets nil.
            if matches!(value.ungrouped().kind, ExprKind::Nil) {
                continue;
            }
            match self.api.member(class, name).map(|member| member.kind) {
                // A state of the library can stand for any value.
                Some(MemberKind::Property) => match self.infer(value) {
                    Type::Number | Type::Str | Type::Bool => self.property_value(class, name, value),
                    Type::Object(ty, _) if FIXED.contains(&ty) => self.property_value(class, name, value),
                    _ => {}
                },
                Some(MemberKind::ReadOnly) => {
                    let message = format!("'{name}' of {class} cannot be changed by scripts");
                    self.error("ReadOnlyMember", *span, message);
                }
                Some(_) => {}
                None => {
                    let is_known =
                        OF_LIBRARIES.contains(&&*name.to_ascii_lowercase()) || self.api.hidden.contains_key(&**name);
                    // "local Instance = mock.Instance" in the tests of such a library.
                    let is_mocked = || self.ast.locals.iter().any(|local| &*local.name == "Instance");
                    if !is_known && !is_mocked() {
                        let hint = closest(name, self.api.member_names(class));
                        self.unknown_member(*span, format!("{class} has no member '{name}'"), hint, true);
                    }
                }
            }
        }
    }
}
