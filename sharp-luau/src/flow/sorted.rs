//! A sorted list that costs next to nothing to copy: every spot of a script has one, and most of what is in it is the
//! same as at the spot before. So it comes in parts, and two lists share each part that is the same.

use std::rc::Rc;

/// So many bits of a number say where in its part it is.
#[derive(Clone, Debug)]
pub(super) struct Sorted<T, const BITS: u32> {
    /// None of them is empty.
    parts: Vec<(u32, Part<T>)>,
}

/// The numbers with what belongs to them.
type Part<T> = Rc<Vec<(u32, T)>>;
type Numbered<T> = (u32, Part<T>);

impl<T, const BITS: u32> Default for Sorted<T, BITS> {
    fn default() -> Self {
        Self { parts: Vec::new() }
    }
}

impl<T: PartialEq, const BITS: u32> PartialEq for Sorted<T, BITS> {
    fn eq(&self, other: &Self) -> bool {
        let is_same =
            |((a, one), (b, other)): (&Numbered<T>, &Numbered<T>)| a == b && (Rc::ptr_eq(one, other) || one == other);
        self.parts.len() == other.parts.len() && self.parts.iter().zip(&other.parts).all(is_same)
    }
}

impl<T: Clone, const BITS: u32> Sorted<T, BITS> {
    fn part(&self, id: u32) -> Result<usize, usize> {
        self.parts.binary_search_by_key(&(id >> BITS), |(number, _)| *number)
    }

    pub(super) fn len(&self) -> usize {
        self.parts.iter().map(|(_, part)| part.len()).sum()
    }

    pub(super) fn get(&self, id: u32) -> Option<&T> {
        let part = &self.parts[self.part(id).ok()?].1;
        part.binary_search_by_key(&id, |(other, _)| *other).ok().map(|at| &part[at].1)
    }

    pub(super) fn put(&mut self, id: u32, value: T) {
        match self.part(id) {
            Ok(at) => {
                let part = Rc::make_mut(&mut self.parts[at].1);
                match part.binary_search_by_key(&id, |(other, _)| *other) {
                    Ok(at) => part[at].1 = value,
                    Err(at) => part.insert(at, (id, value)),
                }
            }
            Err(at) => self.parts.insert(at, (id >> BITS, vec![(id, value)].into())),
        }
    }

    pub(super) fn remove(&mut self, id: u32) -> Option<T> {
        let at = self.part(id).ok()?;
        let place = self.parts[at].1.binary_search_by_key(&id, |(other, _)| *other).ok()?;
        let part = Rc::make_mut(&mut self.parts[at].1);
        let (_, value) = part.remove(place);
        if part.is_empty() {
            self.parts.remove(at);
        }
        Some(value)
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &(u32, T)> {
        self.parts.iter().flat_map(|(_, part)| part.iter())
    }

    /// Changes everything that `is_it` says yes to. The parts without anything like that stay shared.
    pub(super) fn change(&mut self, is_it: impl Fn(&T) -> bool, mut change: impl FnMut(&mut T)) {
        for (_, part) in &mut self.parts {
            if part.iter().any(|(_, value)| is_it(value)) {
                Rc::make_mut(part).iter_mut().filter(|(_, value)| is_it(value)).for_each(|(_, value)| change(value));
            }
        }
    }

    /// Puts two lists together. `both` gets a number that is in one of them or in both, but never what they share,
    /// which simply stays. Nothing stays of what it gives nothing for.
    pub(super) fn join(&self, other: &Self, mut both: impl FnMut(Option<&T>, Option<&T>) -> Option<T>) -> Self {
        let mut parts = Vec::with_capacity(self.parts.len().max(other.parts.len()));
        let (mut ones, mut others) = (self.parts.iter().peekable(), other.parts.iter().peekable());
        loop {
            let number = match (ones.peek(), others.peek()) {
                (Some((a, _)), Some((b, _))) => *a.min(b),
                (Some((number, _)), None) | (None, Some((number, _))) => *number,
                (None, None) => return Self { parts },
            };
            let one = ones.next_if(|(other, _)| *other == number).map(|(_, part)| part);
            let other = others.next_if(|(other, _)| *other == number).map(|(_, part)| part);
            if let (Some(one), Some(other)) = (one, other) {
                if Rc::ptr_eq(one, other) {
                    parts.push((number, one.clone()));
                    continue;
                }
            }
            let mut one = one.map_or(&[][..], |part| &part[..]).iter().peekable();
            let mut other = other.map_or(&[][..], |part| &part[..]).iter().peekable();
            let mut part = Vec::with_capacity(one.len().max(other.len()));
            while let Some(id) = [one.peek(), other.peek()].into_iter().flatten().map(|(id, _)| *id).min() {
                let a = one.next_if(|(other, _)| *other == id).map(|(_, value)| value);
                let b = other.next_if(|(other, _)| *other == id).map(|(_, value)| value);
                part.extend(both(a, b).map(|value| (id, value)));
            }
            if !part.is_empty() {
                parts.push((number, part.into()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Sorted;
    use std::collections::BTreeMap;

    type Small = Sorted<u32, 2>;

    /// The same steps in a simple map, with numbers that come from a fixed row.
    #[test]
    fn it_does_what_a_simple_map_does() {
        let mut seed = 7u32;
        let mut next = |most: u32| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 16) % most
        };
        let mut lists: Vec<(Small, BTreeMap<u32, u32>)> = vec![Default::default(); 4];
        for _ in 0..4_000 {
            let (at, id, value) = (next(4) as usize, next(40), next(9));
            match next(5) {
                0 => assert_eq!(lists[at].0.remove(id), lists[at].1.remove(&id)),
                1 => {
                    let (one, other) = (lists[at].clone(), lists[next(4) as usize].clone());
                    // A value that both have stays, and any other gets lost.
                    let joined = one.0.join(&other.0, |a, b| a.filter(|a| b == Some(*a)).copied());
                    let wanted = one.1.into_iter().filter(|(id, value)| other.1.get(id) == Some(value)).collect();
                    lists[at] = (joined, wanted);
                }
                2 => {
                    lists[at].0.change(|value| *value == 3, |value| *value = 4);
                    lists[at].1.values_mut().filter(|value| **value == 3).for_each(|value| *value = 4);
                }
                _ => {
                    lists[at].0.put(id, value);
                    lists[at].1.insert(id, value);
                }
            }
            let (list, map) = &lists[at];
            assert_eq!(list.get(id), map.get(&id));
            assert_eq!(list.len(), map.len());
            assert!(list.iter().map(|(id, value)| (id, value)).eq(map));
        }
        for (one, map) in &lists {
            for (other, same) in &lists {
                assert_eq!(one == other, map == same);
            }
        }
    }
}
