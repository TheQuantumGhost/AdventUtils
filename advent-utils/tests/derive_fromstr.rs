//! Tests for `#[derive(FromStr)]`, used from outside the crate as puzzle code
//! uses it.

use advent_utils::{FromChar, FromStr, Grid, ParseError, math::Vec2};

/// advent2026 day 5's buttons. The catch-all `[{}]` comes last, because the
/// variants are tried in order.
#[derive(Debug, PartialEq, FromStr)]
enum Button {
    #[format("[*{}]")]
    Mul(usize),
    #[format("[/{}]")]
    Div(usize),
    #[format("[{}->{}]")]
    Replace(usize, usize),
    #[format("[oct]")]
    Octal,
    #[format("[bksp]")]
    Del,
    #[format("[{}]")]
    Append(usize),
}

#[test]
fn enum_variants_of_every_shape() {
    let buttons: Vec<Button> = "[9] [*9] [/2] [1->9] [oct] [bksp]"
        .split_whitespace()
        .map(|b| b.parse().unwrap())
        .collect();

    assert_eq!(
        buttons,
        [
            Button::Append(9),
            Button::Mul(9),
            Button::Div(2),
            Button::Replace(1, 9),
            Button::Octal,
            Button::Del,
        ]
    );
}

#[test]
fn enum_multi_digit_fields() {
    assert_eq!("[33]".parse(), Ok(Button::Append(33)));
    assert_eq!("[12->345]".parse(), Ok(Button::Replace(12, 345)));
}

#[test]
fn enum_with_no_matching_variant() {
    assert_eq!(
        " [foo] ".parse::<Button>(),
        Err(ParseError::NoMatchingVariant("[foo]".to_string()))
    );
    assert!(matches!(
        "9".parse::<Button>(),
        Err(ParseError::NoMatchingVariant(_))
    ));
}

#[derive(Debug, PartialEq, FromStr)]
enum Order {
    #[format("{}")]
    Anything(String),
    #[format("never {}")]
    Never(u32),
}

#[test]
fn enum_variants_are_tried_in_order() {
    // `Anything` comes first and accepts everything, so `Never` can't match.
    assert_eq!(
        "never 1".parse(),
        Ok(Order::Anything("never 1".to_string()))
    );
}

/// advent2026 day 7's locations, with the `from` offset as the first field
/// because it comes first in the text.
#[derive(Debug, PartialEq, FromStr)]
enum Location {
    #[format("at {}")]
    Cartesian(Vec2<isize>),
    #[format("between {} and {}")]
    MidPoint(String, String),
    #[format("{} from {}")]
    From(Vec2<isize>, String),
}

#[derive(Debug, PartialEq, FromStr)]
#[format("{} is {}")]
struct Line {
    name: String,
    location: Location,
}

#[test]
fn enum_nested_in_a_struct() {
    let line = |s: &str| s.parse::<Line>().unwrap();
    let v = |x, y| Vec2::from((x, y));

    assert_eq!(
        line("A is at 10606,13707"),
        Line {
            name: "A".into(),
            location: Location::Cartesian(v(10606, 13707)),
        }
    );
    assert_eq!(
        line("B is +17,-161 from A").location,
        Location::From(v(17, -161), "A".into())
    );
    assert_eq!(
        line("SHOVEL is between F and C").location,
        Location::MidPoint("F".into(), "C".into())
    );
}

#[test]
fn struct_reports_why_it_failed() {
    // A struct has a single format, so it keeps the specific error.
    assert!(matches!(
        "A at 1,2".parse::<Line>(),
        Err(ParseError::LiteralMismatch { .. })
    ));
    // The enum inside it can only say that no variant matched.
    assert_eq!(
        "A is near B".parse::<Line>(),
        Err(ParseError::FieldError(
            ParseError::NoMatchingVariant("near B".to_string()).to_string()
        ))
    );
}

/// advent2026 day 12's rooms: grids as fields of a derived `FromStr`, which
/// works because `Grid<T>` is `FromStr` when `T: FromChar`.
#[derive(Debug, FromStr)]
#[format("Room \"{}\":\n\n{}\n\n{}")]
struct Room {
    name: char,
    recursive: Grid<char>,
    mundane: Grid<Cell>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, FromChar)]
enum Cell {
    #[c = '#']
    Wall,
    #[c = '.']
    Empty,
}

#[test]
fn grids_as_derived_fields() {
    let room: Room = "Room \"A\":\n\nAB\nCD\n\n#.#\n...\n".parse().unwrap();
    assert_eq!(room.name, 'A');
    assert_eq!(room.recursive.to_string(), "AB\nCD");
    assert_eq!(room.mundane.size(), Vec2::from((3, 2)));
    assert_eq!(room.mundane[(1, 0)], Cell::Empty);
    assert_eq!(room.mundane[(2, 0)], Cell::Wall);
}

#[test]
fn a_bad_grid_field_reports_the_cell() {
    let err = "Room \"A\":\n\nAB\nCD\n\n#?#\n..."
        .parse::<Room>()
        .unwrap_err();
    assert_eq!(
        err,
        ParseError::FieldError("error parsing cell (1, 0): Unexpected char, got: ?".to_string())
    );
}
