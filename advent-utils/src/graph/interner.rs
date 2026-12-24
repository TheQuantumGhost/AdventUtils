use std::{borrow::Borrow, collections::HashMap, hash::Hash, ops::Index, rc::Rc};

/// Gives each distinct value a small id, counting from 0 in the order values
/// are first seen, so puzzles labelled by names, positions or search states can
/// use index-based structures such as [`UnionFind`](super::UnionFind) or `Vec`s.
///
/// The default, plain `Interner`, is `Interner<str>`: names are looked up by
/// `&str` or `&String` and come back as `&str`. Unsized types work in general,
/// so an `Interner<[u16]>` interns slices, and so does any sized
/// `Clone + Eq + Hash` type, such as [`Vec2`](crate::math::Vec2).
///
/// Each value is stored once, in an [`Rc`] shared by the lookup table and the
/// list of ids. This makes an interner neither `Send` nor `Sync`.
#[derive(Debug)]
pub struct Interner<T: ?Sized + Eq + Hash = str> {
    ids: HashMap<Rc<T>, usize>,
    names: Vec<Rc<T>>,
}

/// An empty interner. Written by hand, because `#[derive(Default)]` would
/// require `T: Default`, which `str` doesn't meet.
impl<T: ?Sized + Eq + Hash> Default for Interner<T> {
    fn default() -> Self {
        Self {
            ids: HashMap::default(),
            names: Vec::default(),
        }
    }
}

impl<T: ?Sized + Eq + Hash> Clone for Interner<T> {
    fn clone(&self) -> Self {
        Self {
            ids: self.ids.clone(),
            names: self.names.clone(),
        }
    }
}

impl<T: ?Sized + Eq + Hash> Interner<T> {
    /// An interner with no values.
    pub fn new() -> Self {
        Self::default()
    }

    /// The id of `key`, giving it the next unused id if it is new.
    ///
    /// `key` can be anything that borrows as a `T`: on the default
    /// `Interner<str>`, both `"name"` and `&String`. A value that is already
    /// known allocates nothing; a new one is copied once, into its [`Rc`].
    ///
    /// Taking `&K` rather than `&T` lets Rust work out `T` from the interner's
    /// type instead of from the first call. With `&T`, interning `&String`s
    /// into a function's `-> Interner` result would pick `T = String` and fail
    /// to compile.
    pub fn intern<K: Borrow<T> + ?Sized>(&mut self, key: &K) -> usize
    where
        T: ToOwned,
        Rc<T>: From<T::Owned>,
    {
        let key: &T = key.borrow();
        if let Some(&id) = self.ids.get(key) {
            return id;
        }
        self.insert_new(Rc::from(key.to_owned()))
    }

    /// Like [`intern`](Self::intern), but takes an owned value, such as a
    /// `String` built with `format!` or a `Vec` search state.
    ///
    /// When `value` is new, it moves into its [`Rc`] instead of being copied
    /// from a reference first. When it's already known, it's dropped.
    pub fn intern_owned(&mut self, value: T::Owned) -> usize
    where
        T: ToOwned,
        Rc<T>: From<T::Owned>,
    {
        if let Some(id) = self.get(&value) {
            return id;
        }
        self.insert_new(Rc::from(value))
    }

    /// Gives `value`, which must not be known yet, the next unused id.
    fn insert_new(&mut self, value: Rc<T>) -> usize {
        let id = self.names.len();
        self.ids.insert(Rc::clone(&value), id);
        self.names.push(value);
        id
    }

    /// The id of `key`, or `None` if it was never interned. `key` can be
    /// anything that borrows as a `T`, as for [`intern`](Self::intern).
    pub fn get<K: Borrow<T> + ?Sized>(&self, key: &K) -> Option<usize> {
        self.ids.get(key.borrow()).copied()
    }

    /// The value with the given id, or `None` if `id` is not below
    /// [`len`](Self::len).
    pub fn value(&self, id: usize) -> Option<&T> {
        self.names.get(id).map(<Rc<T>>::as_ref)
    }

    /// The value with the given id.
    ///
    /// # Panics
    ///
    /// If `id` was not returned by [`intern`](Self::intern), that is if it is not
    /// below [`len`](Self::len). Use [`value`](Self::value) to get `None`
    /// instead.
    pub fn value_unchecked(&self, id: usize) -> &T {
        self.names[id].as_ref()
    }

    /// The number of distinct values. Ids are `0..len()`.
    pub fn len(&self) -> usize {
        debug_assert_eq!(self.names.len(), self.ids.len());
        self.names.len()
    }

    /// Whether no value has been interned.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Every `(id, value)` pair, in id order.
    pub fn iter(&self) -> impl Iterator<Item = (usize, &T)> {
        self.names.iter().map(<Rc<T>>::as_ref).enumerate()
    }
}

/// `interner[id]` is [`interner.value_unchecked(id)`](Interner::value_unchecked),
/// and panics the same way.
impl<T: ?Sized + Eq + Hash> Index<usize> for Interner<T> {
    type Output = T;

    fn index(&self, id: usize) -> &T {
        self.value_unchecked(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{Vec2, Vector};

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
    fn get_and_value_are_inverse() {
        let mut interner = Interner::new();
        for name in ["x", "y", "z"] {
            interner.intern(name);
        }

        for (id, name) in interner.iter() {
            assert_eq!(interner.get(name), Some(id));
            assert_eq!(interner.value_unchecked(id), name);
            assert_eq!(interner.value(id), Some(name));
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
        let _ = interner.value_unchecked(1);
    }

    #[test]
    fn value_of_an_unknown_id_is_none() {
        let mut interner = Interner::new();
        interner.intern("A");
        assert_eq!(interner.value(0), Some("A"));
        assert_eq!(interner.value(1), None);
    }

    #[test]
    fn str_and_string_share_an_id() {
        let mut interner = Interner::new();
        let a = interner.intern(&String::from("A"));

        assert_eq!(interner.intern("A"), a);
        assert_eq!(interner.get("A"), Some(a));
        assert_eq!(interner.get(&String::from("A")), Some(a));
        assert_eq!(interner.len(), 1);
    }

    /// Day 7's `intern_names`: only `&String`s are interned, and the return
    /// type is what makes the interner an `Interner<str>`.
    fn intern_all(names: &[String]) -> Interner {
        let mut interner = Interner::new();
        for name in names {
            interner.intern(name);
        }
        interner
    }

    #[test]
    fn return_type_decides_the_value_type() {
        let interner = intern_all(&["b".into(), "a".into(), "b".into()]);
        assert_eq!(interner.iter().collect::<Vec<_>>(), [(0, "b"), (1, "a")]);
    }

    #[test]
    fn intern_owned_matches_intern() {
        let mut interner = Interner::new();
        let a = interner.intern("A");

        // A known value keeps its id; a new one gets the next.
        assert_eq!(interner.intern_owned(String::from("A")), a);
        let b = interner.intern_owned(format!("{}{}", "B", 1));
        assert_eq!(b, 1);
        assert_eq!(interner.intern("B1"), b);
        assert_eq!(&interner[b], "B1");
        assert_eq!(interner.len(), 2);
    }

    #[test]
    fn interns_vectors() {
        let mut interner: Interner<Vec2<i32>> = Interner::new();
        let p = interner.intern(&Vector([1, 2]));
        let q = interner.intern_owned(Vector([3, -4]));

        assert_eq!(interner.intern(&Vector([1, 2])), p);
        assert_eq!(interner.intern_owned(Vector([3, -4])), q);
        assert_eq!(interner.value(p), Some(&Vector([1, 2])));
        assert_eq!(interner[q], Vector([3, -4]));
        assert_eq!(interner.len(), 2);
    }

    #[test]
    fn interns_slices() {
        let mut interner: Interner<[u16]> = Interner::new();
        let a = interner.intern(&vec![1, 2]);
        let b = interner.intern_owned(vec![3]);

        assert_eq!(interner.get(&[1, 2]), Some(a));
        assert_eq!(interner.get(&[3][..]), Some(b));
        assert_eq!(interner.get(&[2, 1]), None);
        assert_eq!(interner.value_unchecked(a), [1, 2]);
    }

    #[test]
    fn each_value_is_stored_once() {
        let mut interner = Interner::new();
        for name in ["x", "y", "x", "z"] {
            interner.intern(name);
        }
        interner.intern_owned(String::from("w"));

        // One `Rc` in the list and one in the table, pointing to the same value.
        for value in &interner.names {
            assert_eq!(Rc::strong_count(value), 2);
            let (key, _) = interner.ids.get_key_value(&**value).unwrap();
            assert!(Rc::ptr_eq(key, value));
        }
    }
}
