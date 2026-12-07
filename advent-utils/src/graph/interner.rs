use std::{collections::HashMap, ops::Index};

/// Gives each distinct name a small id, counting from 0 in the order names are
/// first seen, so string-labelled puzzles can use index-based structures such
/// as [`UnionFind`](super::UnionFind) or `Vec`s.
#[derive(Clone, Debug, Default)]
pub struct Interner {
    ids: HashMap<String, usize>,
    names: Vec<String>,
}

impl Interner {
    /// An interner with no names.
    pub fn new() -> Self {
        Self::default()
    }

    /// The id of `name`, giving it the next unused id if it is new.
    pub fn intern(&mut self, name: &str) -> usize {
        // Look up first, so a name that is already known allocates nothing.
        if let Some(&id) = self.ids.get(name) {
            return id;
        }

        let id = self.names.len();
        self.ids.insert(name.to_owned(), id);
        self.names.push(name.to_owned());
        id
    }

    /// The id of `name`, or `None` if it was never interned.
    pub fn get(&self, name: &str) -> Option<usize> {
        self.ids.get(name).copied()
    }

    /// The name with the given id.
    ///
    /// # Panics
    ///
    /// If `id` was not returned by [`intern`](Self::intern), that is if it is not
    /// below [`len`](Self::len).
    pub fn name(&self, id: usize) -> &str {
        &self.names[id]
    }

    /// The number of distinct names. Ids are `0..len()`.
    pub fn len(&self) -> usize {
        debug_assert_eq!(self.names.len(), self.ids.len());
        self.names.len()
    }

    /// Whether no name has been interned.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Every `(id, name)` pair, in id order.
    pub fn iter(&self) -> impl Iterator<Item = (usize, &str)> {
        self.names.iter().map(String::as_str).enumerate()
    }
}

/// `interner[id]` is [`interner.name(id)`](Interner::name), and panics the same way.
impl Index<usize> for Interner {
    type Output = str;

    fn index(&self, id: usize) -> &str {
        self.name(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_is_empty() {
        let interner = Interner::new();
        assert!(interner.is_empty());
        assert_eq!(interner.len(), 0);
        assert_eq!(interner.get("A"), None);
    }

    #[test]
    fn ids_count_from_zero_in_first_seen_order() {
        let mut interner = Interner::new();
        assert_eq!(interner.intern("B"), 0);
        assert_eq!(interner.intern("A"), 1);
        assert_eq!(interner.intern("SHOVEL"), 2);
        assert_eq!(interner.len(), 3);
    }

    #[test]
    fn repeated_name_keeps_its_id() {
        let mut interner = Interner::new();
        let a = interner.intern("A");
        interner.intern("B");

        assert_eq!(interner.intern("A"), a);
        assert_eq!(interner.len(), 2);
    }

    #[test]
    fn works_with_slices_of_a_line() {
        // Names taken from the input, as in advent2026 day 7.
        let line = String::from("B is +17,-161 from A");
        let (name, rest) = line.split_once(" is ").unwrap();
        let origin = rest.rsplit_once(" from ").unwrap().1;

        let mut interner = Interner::new();
        assert_eq!(interner.intern(name), 0);
        assert_eq!(interner.intern(origin), 1);
        assert_eq!(interner.get("B"), Some(0));
    }

    #[test]
    fn get_and_name_are_inverse() {
        let mut interner = Interner::new();
        for name in ["x", "y", "z"] {
            interner.intern(name);
        }

        for (id, name) in interner.iter() {
            assert_eq!(interner.get(name), Some(id));
            assert_eq!(interner.name(id), name);
            assert_eq!(&interner[id], name);
        }
    }

    #[test]
    fn get_does_not_intern() {
        let mut interner = Interner::new();
        interner.intern("A");

        assert_eq!(interner.get("B"), None);
        assert_eq!(interner.len(), 1);
    }

    #[test]
    fn iter_is_in_id_order() {
        let mut interner = Interner::new();
        for name in ["c", "a", "b", "a"] {
            interner.intern(name);
        }

        assert_eq!(
            interner.iter().collect::<Vec<_>>(),
            [(0, "c"), (1, "a"), (2, "b")]
        );
    }

    #[test]
    fn empty_string_is_a_name_like_any_other() {
        let mut interner = Interner::new();
        assert_eq!(interner.intern(""), 0);
        assert_eq!(interner.get(""), Some(0));
    }

    #[test]
    #[should_panic]
    fn unknown_id_panics() {
        let mut interner = Interner::new();
        interner.intern("A");
        let _ = interner.name(1);
    }
}
