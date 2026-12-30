//! What each script gives and requires, as the rules of a person ask about it.

use super::super::facts::{Target, Which};
use super::super::whole::{Ask, Asker, COUNTS};
use super::{gaps, Entry, Index};
use crate::diag::LineMap;
use crate::gives::{Field, Gift, Gifts, Name};
use crate::own::facts::{About, Export, Load, Table};
use crate::possible::{ANY, FUNCTION, NUMBER, TABLE, TEXT};

/// Modules that are only another name for the next one, in a row.
const FEW_NAMES: usize = 5;

/// What is in a table that a module gives, as far as the text says so.
fn given_table(gifts: &Gifts, script: usize, depth: usize) -> Table {
    let field = |(name, field): &(Name, Field)| {
        let Name::Text(name) = name else { return None };
        let kinds = match &field.gift {
            Gift::Some(kinds) => *kinds,
            Gift::Number(_) => NUMBER,
            Gift::Text(_) => TEXT,
            Gift::Table(_) | Gift::New(_) => TABLE,
            Gift::Function(_) | Gift::Gives(_) => FUNCTION,
            Gift::Or(kinds, _) => kinds | TABLE,
            Gift::Module(_) => ANY,
        };
        let inside = match &field.gift {
            Gift::Table(gifts) if depth < DEEPEST_TABLE => Some(given_table(gifts, script, depth + 1)),
            _ => None,
        };
        let line = (field.place.script == script).then_some(field.place.line);
        Some(Export { name: name.to_string(), kinds, params: None, line, inside })
    };
    Table { is_open: gifts.is_open, fields: gifts.fields.iter().filter_map(field).collect() }
}
/// Tables in tables, for a rule about `Stats.Damage.Fire`.
const DEEPEST_TABLE: usize = 5;

impl<'a> Index<'a> {
    /// Nothing if the last check was stopped before all scripts were put together.
    pub(super) fn facts(&self) -> Option<Vec<About>> {
        let game = self.game.as_ref()?;
        let asker = Asker::new(&COUNTS);
        let game = game.ask(&asker);
        let mut all: Vec<About> = self.entries.iter().map(|entry| self.about(entry, game)).collect();
        // What other scripts put into a module is there too.
        for entry in &self.entries {
            for (module, name) in &entry.learned.links.patched {
                let Some(at) = game.leads_to(*module) else { continue };
                let fields = &mut all[at as usize].gives.fields;
                if !fields.iter().any(|field| field.name == *name) {
                    fields.push(Export { name: (*name).into(), kinds: ANY, ..Export::default() });
                }
            }
        }
        Some(all)
    }

    fn about(&self, entry: &Entry<'a>, game: Ask<'_, 'a>) -> About {
        // "return require(script.Real)" gives what the other one gives.
        let mut real = entry;
        for _ in 0..FEW_NAMES {
            let Some(at) = real.learned.links.module.is.and_then(|target| game.leads_to(target)) else { break };
            real = &self.entries[at as usize];
        }
        let module = &real.learned.links.module;
        let mut gives = Table { is_open: true, fields: Vec::new() };
        if let Some(Gift::Table(gifts)) = &real.offer.gift {
            gives = given_table(gifts, entry.item.number, 0);
        }
        gives.is_open &= module.open;
        let mut names: Vec<_> = module.defs.iter().collect();
        names.sort_unstable_by_key(|(name, _)| **name);
        for (name, def) in names {
            let params: Option<Vec<String>> =
                def.params.as_ref().map(|params| params.iter().map(|&param| param.to_owned()).collect());
            let kinds = if params.is_some() { FUNCTION } else { ANY };
            match gives.fields.iter_mut().find(|field| field.name == **name) {
                Some(field) => {
                    field.kinds = if params.is_some() { kinds } else { field.kinds };
                    field.params = params;
                }
                None => gives.fields.push(Export { name: (*name).into(), kinds, params, ..Export::default() }),
            }
        }
        let mut loads = Vec::new();
        let lines = LineMap::new(entry.source.as_bytes());
        for need in entry.needs.iter().filter(|need| !need.is_folder) {
            let name = need.steps.last().map_or("", |step| step.rsplit('.').next().unwrap_or_default());
            for at in &need.at {
                let target = entry.aims.at(*at as usize);
                let is_gone = target.is_some_and(|target| target.which == Which::Nowhere);
                let script =
                    target.or_else(|| Some(Target::by_name(self.entries.iter().find(|one| one.name == name)?.name)));
                let script = script.filter(|_| need.is_certain && !is_gone).and_then(|target| game.leads_to(target));
                let script = script.map(|at| self.entries[at as usize].item.number);
                loads.push(Load { script, is_gone, name: name.into(), line: lines.line(*at), at: *at });
            }
        }
        let is_open = |(_, kind): (u32, gaps::Kind)| matches!(kind, gaps::Kind::Picked | gaps::Kind::Several);
        let picks = entry.gaps.known(&self.places).any(is_open);
        About { number: entry.item.number, gives, loads, picks }
    }
}
