use std::{
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    hash::Hash,
    iter,
};

use crate::math::Num;

/// The number of steps from `start` to every node reachable from it.
pub fn bfs_distances<N: Copy + Eq + Hash, I: IntoIterator<Item = N>>(
    start: N,
    mut successors: impl FnMut(&N) -> I,
) -> HashMap<N, usize> {
    let mut distances = HashMap::from([(start, 0)]);
    let mut queue = VecDeque::from([(start, 0)]);

    while let Some((node, d)) = queue.pop_front() {
        for next in successors(&node) {
            distances.entry(next).or_insert_with(|| {
                queue.push_back((next, d + 1));
                d + 1
            });
        }
    }

    distances
}

/// The nodes reachable from `start`, grouped by their distance from it: the
/// first layer is `{start}`, the next its successors, and so on.
///
/// Each node is in exactly one layer. Layers are only computed when asked
/// for, so this works on infinite graphs with [`Iterator::take`].
pub fn bfs_layers<N: Copy + Eq + Hash, I: IntoIterator<Item = N>>(
    start: N,
    mut successors: impl FnMut(&N) -> I,
) -> impl Iterator<Item = HashSet<N>> {
    let mut seen = HashSet::from([start]);
    // The last layer handed out, kept so the next one is only built when it's
    // asked for. `None` before the first call.
    let mut current: Option<HashSet<N>> = None;

    iter::from_fn(move || {
        let next = match &current {
            None => HashSet::from([start]),
            Some(layer) => {
                let mut out = HashSet::new();
                for node in layer {
                    for next in successors(node) {
                        if seen.insert(next) {
                            out.insert(next);
                        }
                    }
                }
                out
            }
        };

        if next.is_empty() {
            return None;
        }

        // The caller takes ownership of the layer, so keep a copy to expand next time.
        current = Some(next.clone());
        Some(next)
    })
}

/// A shortest path from `start` to the nearest node satisfying `is_goal`, or
/// `None` if no such node is reachable.
///
/// The path includes both `start` and the goal, so it takes `path.len() - 1`
/// steps. If `start` is itself a goal, the path is `[start]`.
pub fn bfs_path<N: Copy + Eq + Hash, I: IntoIterator<Item = N>>(
    start: N,
    mut successors: impl FnMut(&N) -> I,
    mut is_goal: impl FnMut(&N) -> bool,
) -> Option<Vec<N>> {
    if is_goal(&start) {
        return Some(vec![start]);
    }

    // Every discovered node except `start` maps to the node it was reached from,
    // so it also serves as the visited set.
    let mut parents: HashMap<N, N> = HashMap::new();
    let mut queue = VecDeque::from([start]);

    while let Some(node) = queue.pop_front() {
        for next in successors(&node) {
            if next == start || parents.contains_key(&next) {
                continue;
            }
            parents.insert(next, node);

            // Checking on discovery rather than when dequeued is still shortest,
            // since all of `node`'s successors are one step further than `node`,
            // and it skips expanding the rest of the frontier.
            if is_goal(&next) {
                return Some(rebuild_path(&parents, next));
            }
            queue.push_back(next);
        }
    }

    None
}

/// Every node reachable from `start`, including `start`.
pub fn reachable<N: Copy + Eq + Hash, I: IntoIterator<Item = N>>(
    start: N,
    mut successors: impl FnMut(&N) -> I,
) -> HashSet<N> {
    let mut reached = HashSet::from([start]);
    let mut stack = Vec::from([start]);

    while let Some(node) = stack.pop() {
        for next in successors(&node) {
            if reached.insert(next) {
                stack.push(next);
            }
        }
    }

    reached
}

/// The cost of the cheapest path from `start` to every node reachable from it.
///
/// `successors` gives each neighbour with the cost of the edge to it. Edge
/// costs must not be negative.
pub fn dijkstra<N: Copy + Eq + Hash, I: IntoIterator<Item = (N, C)>, C: Num + Ord + Copy>(
    start: N,
    mut successors: impl FnMut(&N) -> I,
) -> HashMap<N, C> {
    let mut out = HashMap::from([(start, C::zero())]);
    let mut queue = BTreeMap::from([((C::zero(), 0), start)]);
    let mut counter: usize = 0;

    while let Some(((cost, _), node)) = queue.pop_first() {
        // A cheaper entry for `node` was queued after this one and already
        // expanded it: this entry is stale.
        if cost > out[&node] {
            continue;
        }

        for (next, edge_cost) in successors(&node) {
            let queue_cost = cost + edge_cost;

            if let Some(cost) = out.get_mut(&next) {
                if queue_cost < *cost {
                    *cost = queue_cost;

                    counter += 1;
                    queue.insert((queue_cost, counter), next);
                    out.insert(next, queue_cost);
                }

                continue;
            }

            counter += 1;
            queue.insert((queue_cost, counter), next);
            out.insert(next, queue_cost);
        }
    }

    out
}

/// The cheapest path from `start` to the nearest (by cost) node satisfying
/// `is_goal`, with its total cost, or `None` if no such node is reachable.
///
/// The path includes both `start` and the goal. If `start` is itself a goal, the
/// result is `(zero, [start])`. Edge costs must not be negative.
pub fn dijkstra_path<N: Copy + Eq + Hash, I: IntoIterator<Item = (N, C)>, C: Num + Ord + Copy>(
    start: N,
    mut successors: impl FnMut(&N) -> I,
    mut is_goal: impl FnMut(&N) -> bool,
) -> Option<(C, Vec<N>)> {
    let mut costs = HashMap::from([(start, C::zero())]);
    let mut queue = BTreeMap::from([((C::zero(), 0), start)]);
    let mut counter: usize = 0;
    let mut parents = HashMap::new();

    while let Some(((cost, _), node)) = queue.pop_first() {
        // A cheaper entry for `node` was queued after this one and already
        // expanded it: this entry is stale.
        if cost > costs[&node] {
            continue;
        }

        // Checked when popped, not when discovered: only then is `cost` final.
        if is_goal(&node) {
            return Some((cost, rebuild_path(&parents, node)));
        }

        for (next, edge_cost) in successors(&node) {
            let queue_cost = cost + edge_cost;

            if costs.get(&next).is_none_or(|&known| queue_cost < known) {
                counter += 1;
                queue.insert((queue_cost, counter), next);
                costs.insert(next, queue_cost);
                parents.insert(next, node);
            }
        }
    }

    None
}

/// Follows `parents` back from `end` to the node with no parent, and returns that
/// path in forward order.
fn rebuild_path<N: Copy + Eq + Hash>(parents: &HashMap<N, N>, end: N) -> Vec<N> {
    let mut path = vec![end];
    let mut node = end;
    while let Some(&parent) = parents.get(&node) {
        path.push(parent);
        node = parent;
    }
    path.reverse();
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A successor function over a fixed list of weighted, directed edges.
    fn edges(list: &[(char, char, u32)]) -> impl FnMut(&char) -> Vec<(char, u32)> + '_ {
        |&node| {
            list.iter()
                .filter(|&&(from, _, _)| from == node)
                .map(|&(_, to, cost)| (to, cost))
                .collect()
        }
    }

    #[test]
    fn dijkstra_takes_a_cheaper_later_path() {
        // S->A directly costs 10, but S->B->A costs 2.
        let costs = dijkstra('S', edges(&[('S', 'A', 10), ('S', 'B', 1), ('B', 'A', 1)]));
        assert_eq!(costs, HashMap::from([('S', 0), ('A', 2), ('B', 1)]));
    }

    #[test]
    fn dijkstra_keeps_nodes_with_equal_costs() {
        // A and B are both at cost 5; C is only reachable through A.
        let costs = dijkstra('S', edges(&[('S', 'A', 5), ('S', 'B', 5), ('A', 'C', 1)]));
        assert_eq!(
            costs,
            HashMap::from([('S', 0), ('A', 5), ('B', 5), ('C', 6)])
        );
    }

    #[test]
    fn dijkstra_propagates_an_improvement() {
        // A is first found at 10, then improved to 2 through B; C must be
        // reached from the improved A at 3, not from the first one at 11.
        let costs = dijkstra(
            'S',
            edges(&[('S', 'A', 10), ('S', 'B', 1), ('B', 'A', 1), ('A', 'C', 1)]),
        );
        assert_eq!(
            costs,
            HashMap::from([('S', 0), ('A', 2), ('B', 1), ('C', 3)])
        );
    }

    #[test]
    fn dijkstra_path_waits_for_the_cheapest_route() {
        // G is discovered first at cost 10, but the cheapest route is through B.
        let path = dijkstra_path(
            'S',
            edges(&[('S', 'G', 10), ('S', 'B', 1), ('B', 'G', 1)]),
            |&n| n == 'G',
        );
        assert_eq!(path, Some((2, vec!['S', 'B', 'G'])));
    }

    #[test]
    fn dijkstra_path_follows_an_improvement() {
        // A is improved from 10 to 2, so C's parent chain must go through B.
        let path = dijkstra_path(
            'S',
            edges(&[('S', 'A', 10), ('S', 'B', 1), ('B', 'A', 1), ('A', 'C', 1)]),
            |&n| n == 'C',
        );
        assert_eq!(path, Some((3, vec!['S', 'B', 'A', 'C'])));
    }

    #[test]
    fn dijkstra_path_picks_the_cheapest_goal() {
        // Both X and Y are goals; Y is cheaper.
        let path = dijkstra_path('S', edges(&[('S', 'X', 5), ('S', 'Y', 3)]), |&n| {
            n == 'X' || n == 'Y'
        });
        assert_eq!(path, Some((3, vec!['S', 'Y'])));
    }

    #[test]
    fn dijkstra_path_start_is_goal() {
        let path = dijkstra_path('S', edges(&[('S', 'A', 1)]), |&n| n == 'S');
        assert_eq!(path, Some((0, vec!['S'])));
    }

    #[test]
    fn dijkstra_path_unreachable_goal() {
        let path = dijkstra_path('S', edges(&[('S', 'A', 1), ('B', 'G', 1)]), |&n| n == 'G');
        assert_eq!(path, None);
    }
}
