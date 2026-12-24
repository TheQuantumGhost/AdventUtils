use std::{
    cmp::Reverse,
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

/// The cheapest path from `start` to the nearest (by cost) node satisfying
/// `is_goal`, with its total cost, or `None` if no such node is reachable.
///
/// Like [`dijkstra_path`], but guided by `heuristic`, an estimate of the cost
/// left from a node to the nearest goal, so that it looks at fewer nodes. With
/// a heuristic of zero it explores exactly as Dijkstra does.
///
/// The path includes both `start` and the goal. If `start` is itself a goal, the
/// result is `(zero, [start])`. Edge costs must not be negative.
///
/// # The heuristic
///
/// - It must be *admissible*: never more than the true cheapest cost from the
///   node to a goal. Otherwise the result may not be the cheapest. Distances
///   that ignore walls, such as [`manhattan`](crate::math::Vector::manhattan)
///   on a grid, usually are.
/// - If it is also *consistent*, `h(a) <= cost(a, b) + h(b)` for every edge,
///   each node is expanded at most once. That's faster, but not required:
///   a node whose cost improves later is expanded again.
/// - It is called once each time a node is queued with a better cost, not for
///   every edge looked at.
/// - States that can't reach a goal are best left out of `successors`
///   entirely, rather than given a huge heuristic.
///
/// When two nodes have the same estimated total, the one with the higher cost
/// so far, so the closer one to a goal, is expanded first. On open grids,
/// where many nodes tie, this keeps the search to a single path.
///
/// # Nodes that aren't `Copy`
///
/// Give each state an id with an [`Interner`](super::Interner) and search on
/// the ids. If `successors` interns new states while `heuristic` reads them,
/// keep the interner in a `RefCell`, and have `successors` collect into a `Vec`
/// so that its mutable borrow ends before `heuristic` is called.
pub fn astar_path<N, I, C>(
    start: N,
    mut successors: impl FnMut(&N) -> I,
    mut heuristic: impl FnMut(&N) -> C,
    mut is_goal: impl FnMut(&N) -> bool,
) -> Option<(C, Vec<N>)>
where
    N: Copy + Eq + Hash,
    I: IntoIterator<Item = (N, C)>,
    C: Num + Ord + Copy,
{
    // The cheapest known cost from `start`, `g`, of each node seen so far.
    let mut costs: HashMap<N, C> = HashMap::from([(start, C::zero())]);
    // Keyed by `(g + h, Reverse(g), counter)`: the lowest estimated total
    // first, then on a tie the highest `g`, then the order of insertion. The
    // counter keeps keys unique, so `N` needs no `Ord`.
    let mut queue: BTreeMap<(C, Reverse<C>, usize), N> =
        BTreeMap::from([((heuristic(&start), Reverse(C::zero()), 0), start)]);
    let mut counter: usize = 0;
    let mut parents = HashMap::new();

    // There is deliberately no closed set. With an admissible heuristic that
    // isn't consistent, a node can be expanded before its cheapest path is
    // known; when that path turns up, the node is queued and expanded again.
    // Skipping already expanded nodes would return a more expensive path.
    while let Some(((_, Reverse(g), _), node)) = queue.pop_first() {
        // A cheaper entry for `node` was queued after this one: this entry is
        // stale.
        if g > costs[&node] {
            continue;
        }

        // Checked when popped, not when discovered: only then is `g` final.
        if is_goal(&node) {
            return Some((g, rebuild_path(&parents, node)));
        }

        for (next, edge_cost) in successors(&node) {
            let g_next = g + edge_cost;
            if costs.get(&next).is_none_or(|&known| g_next < known) {
                let f = g_next + heuristic(&next);
                counter += 1;
                queue.insert((f, Reverse(g_next), counter), next);
                costs.insert(next, g_next);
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
    use std::cell::RefCell;

    use super::*;
    use crate::{
        Grid,
        graph::Interner,
        math::{Vec2, Vector},
    };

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

    #[test]
    fn astar_with_zero_heuristic_matches_dijkstra() {
        // The graphs of the `dijkstra_path` tests above, plus one where the
        // direct edge is the cheapest.
        // Weighted, directed edges, and the goals.
        type Case = (&'static [(char, char, u32)], &'static [char]);
        let cases: [Case; 6] = [
            (&[('S', 'G', 10), ('S', 'B', 1), ('B', 'G', 1)], &['G']),
            (
                &[('S', 'A', 10), ('S', 'B', 1), ('B', 'A', 1), ('A', 'C', 1)],
                &['C'],
            ),
            (&[('S', 'X', 5), ('S', 'Y', 3)], &['X', 'Y']),
            (&[('S', 'A', 1)], &['S']),
            (&[('S', 'A', 1), ('B', 'G', 1)], &['G']),
            (
                &[('S', 'G', 2), ('S', 'A', 1), ('A', 'B', 1), ('B', 'G', 1)],
                &['G'],
            ),
        ];
        for (graph, goals) in cases {
            let is_goal = |n: &char| goals.contains(n);
            assert_eq!(
                astar_path('S', edges(graph), |_| 0, is_goal),
                dijkstra_path('S', edges(graph), is_goal),
                "{graph:?}"
            );
        }
    }

    #[test]
    fn astar_reexpands_a_node_with_an_inconsistent_heuristic() {
        // h(A) = 4 is admissible (A is 4 from G) but not consistent: A->B costs
        // 1 and h(B) = 0. B is first expanded at cost 3, straight from S, then
        // improved to 2 through A, and must be expanded again. A closed set
        // would give 6.
        let h = |&n: &char| if n == 'A' { 4 } else { 0 };
        let path = astar_path(
            'S',
            edges(&[('S', 'A', 1), ('S', 'B', 3), ('A', 'B', 1), ('B', 'G', 3)]),
            h,
            |&n| n == 'G',
        );
        assert_eq!(path, Some((5, vec!['S', 'A', 'B', 'G'])));
    }

    #[test]
    fn astar_start_is_goal() {
        let path = astar_path('S', edges(&[('S', 'A', 1)]), |_| 7, |&n| n == 'S');
        assert_eq!(path, Some((0, vec!['S'])));
    }

    #[test]
    fn astar_unreachable_goal() {
        let path = astar_path(
            'S',
            edges(&[('S', 'A', 1), ('B', 'G', 1)]),
            |_| 0,
            |&n| n == 'G',
        );
        assert_eq!(path, None);
    }

    #[test]
    fn astar_on_a_maze_matches_bfs() {
        let maze: Grid<char> = "\
            S..#....\n\
            .#.#.##.\n\
            .#...#..\n\
            .####.#.\n\
            ......#G\n"
            .parse()
            .unwrap();
        let find = |c| maze.indexed_iter().find(|&(_, &x)| x == c).unwrap().0;
        let (start, goal) = (find('S'), find('G'));
        let open = |pos: &Vec2<usize>| {
            Vec2::<isize>::directions4()
                .into_iter()
                .filter_map(|d| maze.offset(*pos, d))
                .filter(|&p| maze[p] != '#')
                .collect::<Vec<_>>()
        };

        let (cost, path) = astar_path(
            start,
            |p| open(p).into_iter().map(|q| (q, 1u32)),
            |p| u32::try_from(p.manhattan(goal)).unwrap(),
            |&p| p == goal,
        )
        .unwrap();
        let shortest = bfs_path(start, open, |&p| p == goal).unwrap();

        assert_eq!(cost as usize, shortest.len() - 1);
        assert_eq!(path.len(), shortest.len());
        assert_eq!((path[0], path[path.len() - 1]), (start, goal));
        // Each step moves to an open neighbour.
        assert!(path.windows(2).all(|w| open(&w[0]).contains(&w[1])));
    }

    #[test]
    fn astar_tie_break_follows_a_single_path() {
        // On an open 10×10 grid with the exact Manhattan heuristic, every cell
        // of the rectangle has the same estimated total, 18. Preferring the
        // highest cost so far expands exactly the 18 cells of one path before
        // the goal; without it, the search spreads over the rectangle.
        let goal = Vector([9i32, 9]);
        let mut expanded = 0;
        let (cost, path) = astar_path(
            Vector([0i32, 0]),
            |p| {
                expanded += 1;
                p.neighbours4()
                    .into_iter()
                    .filter(|q| q.0.iter().all(|c| (0..10).contains(c)))
                    .map(|q| (q, 1u32))
            },
            |p| u32::try_from(p.manhattan(goal)).unwrap(),
            |&p| p == goal,
        )
        .unwrap();

        assert_eq!(cost, 18);
        assert_eq!(path.len(), 19);
        assert_eq!(expanded, 18);
    }

    #[test]
    fn astar_on_interned_states() {
        // States that aren't `Copy`, searched by id, as the docs describe. Each
        // step adds 1 to one counter, so the cheapest cost is the total gap.
        let start: Vec<u16> = vec![0, 0, 0];
        let goal: Vec<u16> = vec![2, 3, 1];
        let states: RefCell<Interner<[u16]>> = RefCell::new(Interner::new());
        let start_id = states.borrow_mut().intern(&start);
        let goal_id = states.borrow_mut().intern(&goal);

        let successors = |&id: &usize| {
            let state = states.borrow().value_unchecked(id).to_vec();
            let mut states = states.borrow_mut();
            (0..state.len())
                .filter(|&i| state[i] < goal[i])
                .map(|i| {
                    let mut next = state.clone();
                    next[i] += 1;
                    (states.intern_owned(next), 1u32)
                })
                .collect::<Vec<_>>()
        };
        let heuristic = |&id: &usize| {
            let states = states.borrow();
            let state = states.value_unchecked(id);
            state
                .iter()
                .zip(&goal)
                .map(|(&a, &b)| u32::from(b - a))
                .sum()
        };

        let (cost, path) =
            astar_path(start_id, successors, heuristic, |&id| id == goal_id).unwrap();

        assert_eq!(cost, 6);
        let states = states.borrow();
        assert_eq!(states.value_unchecked(path[0]), start);
        assert_eq!(states.value_unchecked(*path.last().unwrap()), goal);
        // Every step raises exactly one counter by one.
        assert!(path.windows(2).all(|w| {
            let (a, b) = (states.value_unchecked(w[0]), states.value_unchecked(w[1]));
            a.iter().zip(b).map(|(&x, &y)| y - x).sum::<u16>() == 1
        }));
    }
}
