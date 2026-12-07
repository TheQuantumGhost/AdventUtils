#[allow(clippy::module_inception)]
mod graph;
mod interner;
mod union_find;

/// Search algorithms over implicit graphs, given as a successor function.
pub mod search;

pub use graph::{DiGraph, Directed, Direction, Graph, UnGraph, Undirected};
pub use interner::Interner;
pub use union_find::{Inconsistent, UnionFind, WeightedUnionFind};
