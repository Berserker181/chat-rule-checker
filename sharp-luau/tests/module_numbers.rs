//! How many scripts need a module: compared with counts by hand, and with random games that are counted another way.

use std::collections::BTreeSet;
use std::sync::Arc;

use sharp_luau::game::session::{Item, Session};
use sharp_luau::game::side::Runs;

struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 11) % limit as u64) as usize
    }
}

fn item(number: usize, path: &str, source: &str) -> Item {
    let name = path.rsplit('.').next().unwrap_or(path);
    Item { number, name: name.into(), path: path.into(), source: source.into(), runs: Runs::default() }
}

fn check(session: &mut Session, items: &[Item]) {
    session.check(items.to_vec(), Vec::new(), Arc::default()).expect("nobody stopped it");
}

/// Of each script: its number, how many need it, how many it needs, and how many are in its circle.
fn counts(session: &mut Session) -> (Vec<(usize, usize, usize, usize)>, usize) {
    let links = session.links().expect("a check came before");
    (links.scripts.iter().map(|one| (one.number, one.needed_by, one.needs, one.circle)).collect(), links.not_counted)
}

#[test]
fn the_same_as_by_hand_also_after_an_edit() {
    let shop = "local Prices = require(script.Parent.Prices)\nlocal Shop = {}\nfunction Shop.sell()\n\tlocal Late = require(script.Parent.Late)\n\treturn Late, Prices\nend\nreturn Shop";
    let mut items = vec![
        item(1, "ReplicatedStorage.Shop", shop),
        item(2, "ReplicatedStorage.Prices", "return { Sword = 5 }"),
        item(3, "ReplicatedStorage.Late", "local Shop = require(script.Parent.Shop)\nreturn { shop = Shop }"),
        // Twice the same one counts once.
        item(4, "ServerScriptService.Main", "local RS = game:GetService('ReplicatedStorage')\nlocal Shop = require(RS.Shop)\nlocal Again = require(RS.Shop)\nprint(Shop, Again)"),
        // Nobody can say which ones these are.
        item(5, "ServerScriptService.All", "for _, module in script:GetChildren() do\n\trequire(module)\nend\nrequire(123456)"),
        // Two with one name, and the way says which one is meant.
        item(6, "ServerStorage.Prices", "return {}"),
    ];
    let mut session = Session::default();
    check(&mut session, &items);
    // Late needs Shop at once, but Shop needs Late only later on, so there is no circle.
    let before = vec![(1, 2, 2, 0), (2, 1, 0, 0), (3, 1, 1, 0), (4, 0, 1, 0), (5, 0, 0, 0), (6, 0, 0, 0)];
    assert_eq!(counts(&mut session), (before, 2));

    items[1].source = "local Shop = require(script.Parent.Shop)\nreturn { Sword = Shop }".into();
    check(&mut session, &items);
    let after = vec![(1, 3, 2, 2), (2, 1, 1, 2), (3, 1, 1, 0), (4, 0, 1, 0), (5, 0, 0, 0), (6, 0, 0, 0)];
    assert_eq!(counts(&mut session), (after, 2));

    items.remove(3);
    check(&mut session, &items);
    let gone = vec![(1, 2, 2, 2), (2, 1, 1, 2), (3, 1, 1, 0), (5, 0, 0, 0), (6, 0, 0, 0)];
    assert_eq!(counts(&mut session), (gone, 2));
}

#[test]
fn nothing_is_known_before_the_first_check() {
    assert!(Session::default().links().is_none());
}

/// Which modules each one needs at once, and which only later.
type Ways = Vec<[BTreeSet<usize>; 2]>;

fn source(ways: &[BTreeSet<usize>; 2]) -> String {
    let load = |to: &usize| format!("local M{to} = require(script.Parent.M{to})\n");
    let [now, later]: [String; 2] = std::array::from_fn(|at| ways[at].iter().map(load).collect());
    format!("{now}local Own = {{}}\nfunction Own.go()\n{later}end\nreturn Own")
}

/// Whether there is a way from one to the other, over at least one step.
fn leads(ways: &Ways, from: usize, to: usize) -> bool {
    let (mut seen, mut open) = (BTreeSet::new(), vec![from]);
    while let Some(at) = open.pop() {
        open.extend(ways[at][0].iter().filter(|next| seen.insert(**next)));
    }
    seen.contains(&to)
}

fn by_hand(ways: &Ways) -> Vec<(usize, usize, usize, usize)> {
    let needs = |at: usize| ways[at][0].union(&ways[at][1]).copied().collect::<BTreeSet<_>>();
    let count = |at: usize| {
        let needed_by = (0..ways.len()).filter(|other| needs(*other).contains(&at)).count();
        let circle = (0..ways.len()).filter(|other| leads(ways, at, *other) && leads(ways, *other, at)).count();
        (at + 1, needed_by, needs(at).len(), circle)
    };
    (0..ways.len()).map(count).collect()
}

#[test]
fn random_games_after_random_edits() {
    let mut random = Random(0x2111_0001);
    let mut circles = 0;
    for round in 0..60 {
        let size = 3 + random.below(12);
        let mut ways: Ways = vec![Default::default(); size];
        let mut session = Session::default();
        for edit in 0..12 {
            for _ in 0..if edit == 0 { size } else { 1 } {
                let (from, to) = (random.below(size), random.below(size));
                let way = &mut ways[from][random.below(2)];
                if from != to && !way.remove(&to) {
                    way.insert(to);
                }
            }
            let named = |(at, ways)| item(at + 1, &format!("ReplicatedStorage.M{at}"), &source(ways));
            let items: Vec<Item> = ways.iter().enumerate().map(named).collect();
            check(&mut session, &items);
            let right = by_hand(&ways);
            circles += usize::from(right.iter().any(|one| one.3 > 1));
            assert_eq!(counts(&mut session), (right, 0), "round {round}, edit {edit}: {ways:?}");
        }
    }
    assert!(circles > 100, "only {circles} games with a circle");
}
