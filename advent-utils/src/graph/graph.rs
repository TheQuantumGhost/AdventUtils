use std::{
    collections::{HashMap, HashSet, hash_map::Entry},
    hash::Hash,
    marker::PhantomData,
};

use crate::math::Num;

use super::search;

mod sealed {
    pub trait Sealed {}
}

/// Whether a [`Graph`]'s edges are one-way ([`Directed`]) or two-way
/// ([`Undirected`]). Sealed: only those two types implement it.
pub trait Direction: sealed::Sealed {
    /// `true` if edges are one-way.
    const DIRECTED: bool;
}
// The derives let `Graph`'s own derives apply: `#[derive(Clone)]` on `Graph` needs
// `D: Clone`, even though `D` only appears in a `PhantomData`.
/// Edges go both ways: adding `a - b` also adds `b - a`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Undirected;
impl sealed::Sealed for Undirected {}
impl Direction for Undirected {
    const DIRECTED: bool = false;
}
/// Edges go one way: `a -> b` doesn't imply `b -> a`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Directed;
impl sealed::Sealed for Directed {}
impl Direction for Directed {
    const DIRECTED: bool = true;
}

/// A graph stored as adjacency maps, with nodes of type `N` and edge weights
/// of type `W` (`()` for an unweighted graph).
///
/// Undirected by default; see [`UnGraph`] and [`DiGraph`].
#[derive(Clone, Debug)]
pub struct Graph<N: Copy + Eq + Hash, W = (), D: Direction = Undirected> {
    data: HashMap<N, HashMap<N, W>>,
    _direction: PhantomData<D>,
}

/// An undirected [`Graph`].
pub type UnGraph<N, W = ()> = Graph<N, W, Undirected>;
/// A directed [`Graph`].
pub type DiGraph<N, W = ()> = Graph<N, W, Directed>;

impl<N: Copy + Eq + Hash, W, D: Direction> Default for Graph<N, W, D> {
    fn default() -> Self {
        Self {
            data: HashMap::new(),
            _direction: PhantomData,
        }
    }
}

impl<N: Copy + Eq + Hash, W, D: Direction> Graph<N, W, D> {
    /// An empty graph.
    pub fn new() -> Self {
        Self::default()
    }

    /// In an undirected graph, checks (in debug builds only) that `a -> b` and
    /// `b -> a` are either both stored or both missing. Only looks at this one
    /// edge, so it stays O(1).
    fn debug_assert_in_sync(&self, a: N, b: N) {
        if !D::DIRECTED {
            let has = |from: N, to: N| {
                self.data
                    .get(&from)
                    .is_some_and(|map| map.contains_key(&to))
            };
            debug_assert_eq!(has(a, b), has(b, a), "desynced undirected edge");
        }
    }

    /// Adds `node` with no edges. Returns `false` if it was already there.
    pub fn add_node(&mut self, node: N) -> bool {
        match self.data.entry(node) {
            Entry::Vacant(entry) => {
                entry.insert(HashMap::new());
                true
            }
            Entry::Occupied(_) => false,
        }
    }

    /// Adds the edge `a -> b` (and `b -> a` if undirected) with weight `w`,
    /// adding `a` and `b` if they are missing. Returns the edge's previous
    /// weight, if it already existed.
    pub fn add_edge(&mut self, a: N, b: N, w: W) -> Option<W>
    where
        W: Clone,
    {
        self.debug_assert_in_sync(a, b);

        // Directed graphs still need `b` as a node, even with no edge out of it.
        let b_edges = self.data.entry(b).or_default();
        // A self-loop is stored once: inserting it here too would make the insert
        // below report it as already existing.
        if !D::DIRECTED && a != b {
            b_edges.insert(a, w.clone());
        }

        self.data.entry(a).or_default().insert(b, w)
    }

    /// Removes the edge `a -> b` (and `b -> a` if undirected) and returns its
    /// weight, or `None` if there was no such edge. `a` and `b` stay in the graph.
    pub fn remove_edge(&mut self, a: N, b: N) -> Option<W> {
        self.debug_assert_in_sync(a, b);

        let w = self.data.get_mut(&a)?.remove(&b)?;
        // A self-loop is stored once, so it is already gone.
        if !D::DIRECTED
            && a != b
            && let Some(b_edges) = self.data.get_mut(&b)
        {
            b_edges.remove(&a);
        }
        Some(w)
    }

    /// Removes `node` and every edge to or from it. Returns `false` if it wasn't
    /// in the graph.
    ///
    /// For a directed graph this scans every node's edges for ones pointing at
    /// `node`, so it is O(V + E); undirected graphs only visit `node`'s neighbours.
    pub fn remove_node(&mut self, node: N) -> bool {
        let Some(edges) = self.data.remove(&node) else {
            return false;
        };

        if D::DIRECTED {
            // Any node may have an edge to `node`, and `edges` only lists the
            // edges going out of it.
            for out in self.data.values_mut() {
                out.remove(&node);
            }
        } else {
            for neighbour in edges.into_keys() {
                // `None` for a self-loop: `node`'s own edges were removed above.
                if let Some(neighbour_edges) = self.data.get_mut(&neighbour) {
                    let removed = neighbour_edges.remove(&node);
                    debug_assert!(removed.is_some(), "desynced undirected edge");
                }
            }
        }

        true
    }

    /// Whether `node` is in the graph.
    pub fn contains_node(&self, node: N) -> bool {
        self.data.contains_key(&node)
    }
    /// Whether the edge `a -> b` exists.
    pub fn contains_edge(&self, a: N, b: N) -> bool {
        self.debug_assert_in_sync(a, b);
        self.data.get(&a).is_some_and(|map| map.contains_key(&b))
    }
    /// The weight of the edge `a -> b`, if it exists.
    pub fn edge_weight(&self, a: N, b: N) -> Option<&W> {
        self.data.get(&a).and_then(|edges| edges.get(&b))
    }

    /// Every node, in no particular order.
    pub fn nodes(&self) -> impl Iterator<Item = N> + '_ {
        self.data.keys().copied()
    }
    /// The number of nodes.
    pub fn node_count(&self) -> usize {
        self.data.len()
    }
    /// The number of edges, counting an undirected edge once.
    ///
    /// Undirected self-loops are miscounted: each is stored once, but the
    /// stored total is halved.
    pub fn edge_count(&self) -> usize {
        let tmp = self.data.values().map(|map| map.len()).sum();

        if D::DIRECTED { tmp } else { tmp / 2 }
    }

    /// The nodes `node` has an edge to, in no particular order. Empty if `node`
    /// isn't in the graph.
    pub fn neighbours(&self, node: N) -> impl Iterator<Item = N> {
        self.data
            .get(&node)
            .into_iter()
            .flat_map(|edges| edges.keys())
            .copied()
    }
    /// The edges out of `node`, as `(neighbour, weight)`. Empty if `node` isn't
    /// in the graph.
    pub fn edges_from(&self, node: N) -> impl Iterator<Item = (N, &W)> {
        self.data
            .get(&node)
            .into_iter()
            .flatten()
            .map(|(&n, w)| (n, w))
    }
    /// The number of edges out of `node`, or `None` if it isn't in the graph.
    pub fn degree(&self, node: N) -> Option<usize> {
        self.data.get(&node).map(|edges| edges.len())
    }

    /// The number of edges from `start` to every node reachable from it, ignoring
    /// weights. See [`search::bfs_distances`].
    pub fn distances_from(&self, start: N) -> HashMap<N, usize> {
        search::bfs_distances(start, |node| self.neighbours(*node))
    }
    /// Every node reachable from `start`, including `start`. See
    /// [`search::reachable`].
    pub fn reachable(&self, start: N) -> HashSet<N> {
        search::reachable(start, |node| self.neighbours(*node))
    }

    /// The cheapest total weight from `start` to every node reachable from it.
    /// Weights must not be negative. See [`search::dijkstra`].
    pub fn dijkstra(&self, start: N) -> HashMap<N, W>
    where
        W: Num + Copy + Ord,
    {
        search::dijkstra(start, |node| self.edges_from(*node).map(|(n, &w)| (n, w)))
    }
}

// Only for undirected graphs: in a directed graph "component" could mean weakly
// or strongly connected, which give different answers.
impl<N: Copy + Eq + Hash, W> Graph<N, W, Undirected> {
    /// The connected components: groups of nodes linked by paths, each node in
    /// exactly one group. A node with no edges is a component on its own.
    ///
    /// The components, and the nodes within them, are in no particular order.
    pub fn components(&self) -> Vec<HashSet<N>> {
        let mut seen = HashSet::new();
        let mut components = Vec::new();

        for node in self.nodes() {
            if seen.contains(&node) {
                continue;
            }

            let component = self.reachable(node);
            seen.extend(component.iter().copied());
            components.push(component);
        }

        components
    }
}

impl<N: Copy + Eq + Hash, D: Direction> Graph<N, (), D> {
    /// Adds the unweighted edge `a -> b` (and `b -> a` if undirected), adding the
    /// nodes if needed. Shorthand for `add_edge(a, b, ())`.
    pub fn connect(&mut self, a: N, b: N) {
        self.add_edge(a, b, ());
    }
}

impl<N: Copy + Eq + Hash, D: Direction> FromIterator<(N, N)> for Graph<N, (), D> {
    fn from_iter<T: IntoIterator<Item = (N, N)>>(iter: T) -> Self {
        let mut out = Self::new();

        for (a, b) in iter {
            out.connect(a, b);
        }

        out
    }
}
impl<N: Copy + Eq + Hash, D: Direction> Extend<(N, N)> for Graph<N, (), D> {
    fn extend<T: IntoIterator<Item = (N, N)>>(&mut self, iter: T) {
        for (a, b) in iter.into_iter() {
            self.connect(a, b);
        }
    }
}

impl<N: Copy + Eq + Hash, W: Clone, D: Direction> FromIterator<(N, N, W)> for Graph<N, W, D> {
    fn from_iter<T: IntoIterator<Item = (N, N, W)>>(iter: T) -> Self {
        let mut out = Self::new();

        for (a, b, w) in iter {
            out.add_edge(a, b, w);
        }

        out
    }
}
impl<N: Copy + Eq + Hash, W: Clone, D: Direction> Extend<(N, N, W)> for Graph<N, W, D> {
    fn extend<T: IntoIterator<Item = (N, N, W)>>(&mut self, iter: T) {
        for (a, b, w) in iter.into_iter() {
            self.add_edge(a, b, w);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn triangle() -> UnGraph<u32> {
        let mut g = UnGraph::new();
        g.connect(1, 2);
        g.connect(2, 3);
        g.connect(3, 1);
        g
    }

    /// The example from advent2026 day 6: a 3×3 grid with 6 in the middle and
    /// 4, 2, 3, 7 in the corners.
    fn day6_example() -> UnGraph<u32> {
        let mut g = UnGraph::new();
        for (node, neighbours) in [
            (7, &[8][..]),
            (6, &[9, 8]),
            (1, &[4, 6]),
            (5, &[7, 6, 2]),
            (9, &[2, 4]),
            (3, &[1]),
            (8, &[3]),
        ] {
            for &n in neighbours {
                g.connect(node, n);
            }
        }
        g
    }

    fn sorted(nodes: impl IntoIterator<Item = u32>) -> Vec<u32> {
        let mut v: Vec<_> = nodes.into_iter().collect();
        v.sort();
        v
    }

    #[test]
    fn new_graph_is_empty() {
        let g = UnGraph::<u32>::new();
        assert_eq!(g.node_count(), 0);
        assert_eq!(g.edge_count(), 0);
        assert_eq!(g.nodes().count(), 0);
    }

    #[test]
    fn add_node_reports_new_nodes() {
        let mut g = UnGraph::<u32>::new();
        assert!(g.add_node(1));
        assert!(!g.add_node(1));
        assert!(g.contains_node(1));
        assert_eq!(g.degree(1), Some(0));
        assert_eq!(g.degree(2), None);
    }

    #[test]
    fn add_edge_adds_missing_nodes() {
        let mut g = UnGraph::new();
        assert_eq!(g.add_edge(1, 2, 7), None);
        assert_eq!(sorted(g.nodes()), [1, 2]);
    }

    #[test]
    fn undirected_edges_go_both_ways() {
        let mut g = UnGraph::new();
        g.add_edge(1, 2, 7);

        assert!(g.contains_edge(1, 2));
        assert!(g.contains_edge(2, 1));
        assert_eq!(g.edge_weight(1, 2), Some(&7));
        assert_eq!(g.edge_weight(2, 1), Some(&7));
        assert_eq!(g.edge_count(), 1);
    }

    #[test]
    fn add_edge_returns_the_previous_weight() {
        let mut g = UnGraph::new();
        assert_eq!(g.add_edge(1, 2, 7), None);
        assert_eq!(g.add_edge(2, 1, 9), Some(7));
        assert_eq!(g.edge_weight(1, 2), Some(&9));
        assert_eq!(g.edge_count(), 1);
    }

    #[test]
    fn self_loop_is_new_the_first_time() {
        let mut g = UnGraph::new();
        assert_eq!(g.add_edge(1, 1, 5), None);
        assert_eq!(g.add_edge(1, 1, 6), Some(5));
        assert!(g.contains_edge(1, 1));
    }

    #[test]
    fn directed_edges_go_one_way() {
        let mut g = DiGraph::new();
        g.add_edge(1, 2, 7);

        assert!(g.contains_edge(1, 2));
        assert!(!g.contains_edge(2, 1));
        assert_eq!(g.edge_weight(2, 1), None);
        // `2` is a node even though no edge leaves it.
        assert!(g.contains_node(2));
        assert_eq!(g.degree(2), Some(0));
        assert_eq!(g.edge_count(), 1);
    }

    #[test]
    fn neighbours_and_edges_from() {
        let mut g = DiGraph::new();
        g.add_edge(1, 2, 10);
        g.add_edge(1, 3, 20);
        g.add_edge(2, 3, 30);

        assert_eq!(sorted(g.neighbours(1)), [2, 3]);
        assert_eq!(sorted(g.neighbours(3)), []);
        assert_eq!(sorted(g.neighbours(42)), []);

        let mut edges: Vec<_> = g.edges_from(1).map(|(n, &w)| (n, w)).collect();
        edges.sort();
        assert_eq!(edges, [(2, 10), (3, 20)]);
        assert_eq!(g.degree(1), Some(2));
    }

    #[test]
    fn day6_example_shape() {
        let g = day6_example();
        assert_eq!(g.node_count(), 9);
        assert_eq!(g.edge_count(), 12);
        assert_eq!(
            sorted(g.nodes().filter(|&n| g.degree(n) == Some(2))),
            [2, 3, 4, 7]
        );
    }

    #[test]
    fn centre_is_two_hops_from_every_corner() {
        let dist = day6_example().distances_from(6);
        for corner in [4, 2, 3, 7] {
            assert_eq!(dist[&corner], 2);
        }
    }

    #[test]
    fn reachable_stays_in_its_component() {
        let mut g = triangle();
        g.connect(10, 11);

        assert_eq!(sorted(g.reachable(1)), [1, 2, 3]);
        assert_eq!(sorted(g.reachable(11)), [10, 11]);
    }

    #[test]
    fn reachable_follows_direction() {
        let mut g = DiGraph::new();
        g.connect(1, 2);
        g.connect(2, 3);

        assert_eq!(sorted(g.reachable(1)), [1, 2, 3]);
        assert_eq!(sorted(g.reachable(3)), [3]);
    }

    /// The components as sorted lists, themselves sorted, to compare regardless
    /// of order.
    fn sorted_components(g: &UnGraph<u32>) -> Vec<Vec<u32>> {
        let mut components: Vec<_> = g.components().into_iter().map(sorted).collect();
        components.sort();
        components
    }

    #[test]
    fn components_split_the_graph() {
        let mut g = triangle();
        g.connect(10, 11);
        g.add_node(20);

        assert_eq!(
            sorted_components(&g),
            [vec![1, 2, 3], vec![10, 11], vec![20]]
        );
    }

    #[test]
    fn components_of_a_connected_graph() {
        assert_eq!(
            sorted_components(&day6_example()),
            [(1..=9).collect::<Vec<_>>()]
        );
    }

    #[test]
    fn components_of_an_empty_graph() {
        assert!(UnGraph::<u32>::new().components().is_empty());
    }

    #[test]
    fn components_follow_removals() {
        // Removing the middle of the path 1 - 2 - 3 splits it in two.
        let mut g: UnGraph<u32> = [(1, 2), (2, 3)].into_iter().collect();
        g.remove_node(2);

        assert_eq!(sorted_components(&g), [vec![1], vec![3]]);
    }

    #[test]
    fn components_ignore_weights() {
        let g: UnGraph<char, u32> = [('a', 'b', 5), ('c', 'd', 1)].into_iter().collect();
        assert_eq!(g.components().len(), 2);
    }

    #[test]
    fn dijkstra_uses_weights() {
        let mut g = UnGraph::new();
        g.add_edge('S', 'A', 10u32);
        g.add_edge('S', 'B', 1);
        g.add_edge('B', 'A', 1);

        assert_eq!(
            g.dijkstra('S'),
            HashMap::from([('S', 0), ('A', 2), ('B', 1)])
        );
    }

    #[test]
    fn clone_is_independent() {
        let g = triangle();
        let mut copy = g.clone();
        copy.connect(3, 4);

        assert!(!g.contains_node(4));
        assert!(copy.contains_edge(4, 3));
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "desynced undirected edge")]
    fn desync_is_caught() {
        let mut g = triangle();
        // Break the invariant directly: drop only one direction of 1 - 2.
        g.data.get_mut(&1).unwrap().remove(&2);
        g.contains_edge(1, 2);
    }

    // `remove_edge` and `remove_node` are still `todo!()`: these fail until
    // they are implemented.

    #[test]
    fn remove_edge_is_symmetric() {
        let mut g = UnGraph::new();
        g.add_edge(1, 2, 7);
        g.add_edge(2, 3, 8);

        assert_eq!(g.remove_edge(2, 1), Some(7));
        assert!(!g.contains_edge(1, 2));
        assert!(!g.contains_edge(2, 1));
        assert_eq!(g.degree(1), Some(0));
        assert_eq!(g.degree(2), Some(1));
        assert_eq!(g.remove_edge(1, 2), None);
        // The nodes stay.
        assert!(g.contains_node(1));
    }

    #[test]
    fn remove_directed_edge_is_one_way() {
        let mut g = DiGraph::new();
        g.add_edge(1, 2, 7);
        g.add_edge(2, 1, 8);

        assert_eq!(g.remove_edge(1, 2), Some(7));
        assert!(!g.contains_edge(1, 2));
        assert_eq!(g.edge_weight(2, 1), Some(&8));
    }

    #[test]
    fn remove_node_cleans_up_neighbours() {
        let mut g = triangle();
        assert!(g.remove_node(1));

        assert!(!g.contains_node(1));
        assert_eq!(g.degree(2), Some(1));
        assert_eq!(g.degree(3), Some(1));
        assert!(!g.contains_edge(2, 1));
        assert_eq!(g.edge_count(), 1);
    }

    #[test]
    fn remove_missing_node_returns_false() {
        let mut g = triangle();
        assert!(!g.remove_node(42));
        assert_eq!(g.node_count(), 3);
    }

    #[test]
    fn remove_directed_node_drops_incoming_edges() {
        let mut g = DiGraph::new();
        g.connect(1, 2);
        g.connect(3, 2);
        g.connect(2, 4);

        assert!(g.remove_node(2));
        assert_eq!(g.degree(1), Some(0));
        assert_eq!(g.degree(3), Some(0));
        assert_eq!(g.edge_count(), 0);
        assert!(g.contains_node(4));
    }
}
