# advent-utils

Helpers for solving [Advent of Code](https://adventofcode.com) puzzles in Rust.

| Module | What's in it |
|---|---|
| `parsing` | `read_*` functions that collect input into a `Vec` or `Grid`, and lazy `parse_lines` / `parse_sep` / `parse_blocks` iterators |
| derives | `#[derive(FromStr)]` from a `#[format("...")]` template, on structs and enums, with `{}`, `{name}`, `{0}` and custom parsers such as `{map:read_grid_str}`; `#[derive(FromChar)]` for grid cells |
| `math` | `Num` traits, `Vector<T, N>` / `Vec2<T>` / `Vec3<T>` (neighbours in 2D and 3D, the 8 orientations, `cross`, `cast` / `try_cast`), integer distances (`manhattan`, `dist_sq`, `chebyshev`), exact `Ratio`, `gcd`, `lcm`, digit helpers |
| `graph` | `Graph` (directed or undirected, optionally weighted), BFS / DFS / Dijkstra / A\* over successor functions, `UnionFind`, `WeightedUnionFind`, `Interner` for names, positions or search states |
| `iter_ext` | `IterExt::counts`, a frequency map |

## Using it

As a git dependency:

```toml
[dependencies]
advent-utils = { git = "https://github.com/TheQuantumGhost/AdventUtils.git" }
```

`advent-utils-derive` comes with it; don't depend on it directly.

## Examples

Parsing lines with a derived `FromStr`. An enum tries each variant's format in
order, so put catch-all formats last:

```rust
use advent_utils::{FromStr, math::Vec2, parsing::parse_lines};

#[derive(FromStr)]
enum Location {
    #[format("at {}")]
    At(Vec2<i64>),
    #[format("between {} and {}")]
    Between(String, String),
    #[format("{} from {}")]
    From(Vec2<i64>, String),
}

#[derive(FromStr)]
#[format("{} is {}")]
struct Line {
    name: String,
    location: Location,
}

let input = "A is at 1,2\nB is between A and C";
let lines: Vec<Line> = parse_lines(input).collect::<Result<_, _>>()?;
```

A shortest path on an open plane, with `Vec2::neighbours4` as the successors:

```rust
use advent_utils::{graph::search::bfs_path, math::Vec2};

let path = bfs_path(
    Vec2::from((0, 0)),
    |p| p.neighbours4().into_iter().filter(|q| !walls.contains(q)),
    |p| *p == goal,
);
```

## Development

```sh
cargo test --workspace
cargo clippy --workspace --all-targets
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
```

Public items must be documented: `missing_docs`, `missing_errors_doc` and
`missing_panics_doc` are on.

## Licence

[MIT No Attribution](LICENSE) (MIT-0): do anything with it, no credit needed.
