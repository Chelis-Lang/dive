//! A map that iterates in insertion order, with the rules of a Python `dict`.
//!
//! The Python engine's witness order, variable order and row key order all
//! follow `dict` iteration, so the port keeps the same rules:
//!
//! - a new key goes to the end;
//! - assigning to a key that is present keeps its position;
//! - removing a key keeps the order of the rest;
//! - two maps are equal when they hold the same pairs, in any order.

use std::collections::HashMap;
use std::fmt;
use std::hash::Hash;

/// An insertion-ordered map.
///
/// ```
/// use dive_symbolic::OrderedMap;
///
/// let mut map = OrderedMap::new();
/// map.insert("verdict", 1);
/// map.insert("depth", 2);
/// map.insert("verdict", 3);
/// assert_eq!(map.keys().copied().collect::<Vec<_>>(), ["verdict", "depth"]);
/// assert_eq!(map.get(&"verdict"), Some(&3));
///
/// map.remove(&"verdict");
/// map.insert("verdict", 4);
/// assert_eq!(map.keys().copied().collect::<Vec<_>>(), ["depth", "verdict"]);
/// ```
#[derive(Clone)]
pub struct OrderedMap<K, V> {
    entries: Vec<(K, V)>,
    index: HashMap<K, usize>,
}

impl<K, V> Default for OrderedMap<K, V> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            index: HashMap::new(),
        }
    }
}

impl<K, V> OrderedMap<K, V> {
    /// An empty map.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The number of keys.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the map has no keys.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The pairs in insertion order.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (&K, &V)> + ExactSizeIterator {
        self.entries.iter().map(|(key, value)| (key, value))
    }

    /// The pairs in insertion order, with the values mutable.
    pub fn iter_mut(
        &mut self,
    ) -> impl DoubleEndedIterator<Item = (&K, &mut V)> + ExactSizeIterator {
        self.entries.iter_mut().map(|(key, value)| (&*key, value))
    }

    /// The keys in insertion order.
    pub fn keys(&self) -> impl DoubleEndedIterator<Item = &K> + ExactSizeIterator {
        self.entries.iter().map(|(key, _)| key)
    }

    /// The values in insertion order.
    pub fn values(&self) -> impl DoubleEndedIterator<Item = &V> + ExactSizeIterator {
        self.entries.iter().map(|(_, value)| value)
    }

    /// The pair at `position` of the insertion order.
    #[must_use]
    pub fn get_index(&self, position: usize) -> Option<(&K, &V)> {
        self.entries.get(position).map(|(key, value)| (key, value))
    }
}

impl<K: Clone + Eq + Hash, V> OrderedMap<K, V> {
    /// The value of `key`.
    #[must_use]
    pub fn get(&self, key: &K) -> Option<&V> {
        let position = *self.index.get(key)?;
        self.entries.get(position).map(|(_, value)| value)
    }

    /// The value of `key`, mutable.
    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        let position = *self.index.get(key)?;
        self.entries.get_mut(position).map(|(_, value)| value)
    }

    /// The position of `key` in the insertion order.
    #[must_use]
    pub fn position(&self, key: &K) -> Option<usize> {
        self.index.get(key).copied()
    }

    /// Whether `key` is present.
    #[must_use]
    pub fn contains_key(&self, key: &K) -> bool {
        self.index.contains_key(key)
    }

    /// Sets `key` to `value` and returns the value it replaces. A new key
    /// goes to the end; a present key keeps its position.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        if let Some(slot) = self
            .index
            .get(&key)
            .and_then(|&position| self.entries.get_mut(position))
        {
            return Some(std::mem::replace(&mut slot.1, value));
        }
        self.index.insert(key.clone(), self.entries.len());
        self.entries.push((key, value));
        None
    }

    /// The value of `key`, inserted at the end from `default` when absent:
    /// Python's `setdefault`.
    pub fn get_or_insert_with(&mut self, key: K, default: impl FnOnce() -> V) -> &mut V {
        let position = if let Some(&position) = self.index.get(&key) {
            position
        } else {
            let position = self.entries.len();
            self.index.insert(key.clone(), position);
            self.entries.push((key, default()));
            position
        };
        &mut self.entries[position].1
    }

    /// Removes `key` and returns its value. The other keys keep their order.
    pub fn remove(&mut self, key: &K) -> Option<V> {
        let position = self.index.remove(key)?;
        let (_, value) = self.entries.remove(position);
        for (later, _) in &self.entries[position..] {
            if let Some(slot) = self.index.get_mut(later) {
                *slot -= 1;
            }
        }
        Some(value)
    }
}

impl<K: Clone + Eq + Hash, V> FromIterator<(K, V)> for OrderedMap<K, V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(pairs: I) -> Self {
        let mut map = Self::new();
        map.extend(pairs);
        map
    }
}

impl<K: Clone + Eq + Hash, V> Extend<(K, V)> for OrderedMap<K, V> {
    fn extend<I: IntoIterator<Item = (K, V)>>(&mut self, pairs: I) {
        for (key, value) in pairs {
            self.insert(key, value);
        }
    }
}

impl<K, V> IntoIterator for OrderedMap<K, V> {
    type Item = (K, V);
    type IntoIter = std::vec::IntoIter<(K, V)>;

    fn into_iter(self) -> Self::IntoIter {
        self.entries.into_iter()
    }
}

impl<'a, K, V> IntoIterator for &'a OrderedMap<K, V> {
    type Item = &'a (K, V);
    type IntoIter = std::slice::Iter<'a, (K, V)>;

    fn into_iter(self) -> Self::IntoIter {
        self.entries.iter()
    }
}

/// Equality ignores order, as Python's `dict` equality does.
impl<K: Clone + Eq + Hash, V: PartialEq> PartialEq for OrderedMap<K, V> {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len()
            && self
                .iter()
                .all(|(key, value)| other.get(key) == Some(value))
    }
}

impl<K: Clone + Eq + Hash, V: Eq> Eq for OrderedMap<K, V> {}

impl<K: fmt::Debug, V: fmt::Debug> fmt::Debug for OrderedMap<K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map()
            .entries(self.entries.iter().map(|(key, value)| (key, value)))
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::OrderedMap;

    #[test]
    fn removal_keeps_later_positions_addressable() {
        let mut map: OrderedMap<u32, &str> = [(1, "a"), (2, "b"), (3, "c")].into_iter().collect();
        assert_eq!(map.remove(&1), Some("a"));
        assert_eq!(map.remove(&1), None);
        assert_eq!(map.position(&3), Some(1));
        assert_eq!(map.get(&3), Some(&"c"));
        assert_eq!(map.get_index(0), Some((&2, &"b")));
        *map.get_or_insert_with(3, || "z") = "d";
        *map.get_or_insert_with(4, || "e") = "e";
        assert_eq!(map.values().copied().collect::<Vec<_>>(), ["b", "d", "e"]);
    }

    #[test]
    fn equality_ignores_order() {
        let left: OrderedMap<_, _> = [("a", 1), ("b", 2)].into_iter().collect();
        let right: OrderedMap<_, _> = [("b", 2), ("a", 1)].into_iter().collect();
        let other: OrderedMap<_, _> = [("b", 2), ("a", 3)].into_iter().collect();
        assert_eq!(left, right);
        assert_ne!(left, other);
        assert!(left.contains_key(&"a") && !left.is_empty());
    }
}
