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

/// A field called `rest`, the name of the generated code's input cursor.
#[derive(Debug, PartialEq, FromStr)]
#[format("{}/{}")]
struct Shadowing {
    rest: u32,
    s: String,
}

#[test]
fn fields_can_share_names_with_generated_variables() {
    assert_eq!(
        "1/two".parse(),
        Ok(Shadowing {
            rest: 1,
            s: "two".to_string()
        })
    );
}

/// A move written destination first, while the struct lists `from` first.
#[derive(Debug, PartialEq, FromStr)]
#[format("{to} <- {from}")]
struct Move {
    from: Vec2<isize>,
    to: Vec2<isize>,
}

#[test]
fn named_placeholders_out_of_order() {
    assert_eq!(
        "3,4 <- 1,2".parse(),
        Ok(Move {
            from: Vec2::from((1, 2)),
            to: Vec2::from((3, 4)),
        })
    );
}

/// Bare `{}`s count only themselves, as in `format!`: here `{}` is the first,
/// so it fills the first field, `name`.
#[derive(Debug, PartialEq, FromStr)]
#[format("#{id}: {}")]
struct Tagged {
    name: String,
    id: u32,
}

#[test]
fn bare_and_named_placeholders_mixed() {
    assert_eq!(
        "#7: seven".parse(),
        Ok(Tagged {
            name: "seven".to_string(),
            id: 7,
        })
    );
}

#[derive(Debug, PartialEq, FromStr)]
#[format("{1} then {0}")]
struct Swapped(u8, char);

#[test]
fn indexed_placeholders_on_a_tuple_struct() {
    assert_eq!("x then 5".parse(), Ok(Swapped(5, 'x')));
}

fn hex(s: &str) -> Option<u32> {
    u32::from_str_radix(s, 16).ok()
}

fn signed_hex(s: &str) -> Result<i64, std::num::ParseIntError> {
    match s.strip_prefix('-') {
        Some(digits) => i64::from_str_radix(digits, 16).map(|n| -n),
        None => i64::from_str_radix(s, 16),
    }
}

/// Custom parsers, one returning `Option` and one `Result`, mixed with a
/// field parsed with `FromStr`.
#[derive(Debug, PartialEq, FromStr)]
#[format("{colour:hex} at {:signed_hex}, {count}")]
struct Paint {
    offset: i64,
    colour: u32,
    count: usize,
}

#[test]
fn custom_parsers_returning_option_and_result() {
    assert_eq!(
        " ff8000 at -1a, 3 ".parse(),
        Ok(Paint {
            colour: 0xff8000,
            offset: -0x1a,
            count: 3,
        })
    );
}

#[test]
fn custom_parsers_report_why_they_failed() {
    // `Option`: the parser's name and the input, trimmed.
    assert_eq!(
        "zz at 1, 3".parse::<Paint>(),
        Err(ParseError::FieldError(
            "hex returned None for \"zz\"".to_string()
        ))
    );
    // `Result`: the error's own message, as for a `FromStr` field.
    assert_eq!(
        "ff at 1g, 3".parse::<Paint>(),
        Err(ParseError::FieldError(
            "1g".parse::<i64>().unwrap_err().to_string()
        ))
    );
}

/// A generic parser with no turbofish: the field's type decides `T`.
#[derive(Debug, FromStr)]
#[format("{name}:\n{map:advent_utils::parsing::read_grid_str}")]
struct Map {
    name: String,
    map: Grid<Cell>,
}

#[test]
fn generic_custom_parsers_infer_from_the_field() {
    let map: Map = "cave:\n#.\n.#".parse().unwrap();
    assert_eq!(map.name, "cave");
    assert_eq!(map.map[(1, 0)], Cell::Empty);
    assert_eq!(map.map[(1, 1)], Cell::Wall);
}

/// Custom parsers and indices in enum variants, including a path through
/// `Self`.
#[derive(Debug, PartialEq, FromStr)]
enum Instruction {
    #[format("set {1} = {0:hex}")]
    Set(u32, char),
    #[format("jump {:Self::offset}")]
    Jump(isize),
}

impl Instruction {
    fn offset(s: &str) -> Option<isize> {
        s.strip_prefix('+').unwrap_or(s).parse().ok()
    }
}

#[test]
fn custom_parsers_in_enum_variants() {
    assert_eq!("set a = ff".parse(), Ok(Instruction::Set(255, 'a')));
    assert_eq!("jump +3".parse(), Ok(Instruction::Jump(3)));
    assert_eq!("jump -3".parse(), Ok(Instruction::Jump(-3)));
    assert!(matches!(
        "jump x".parse::<Instruction>(),
        Err(ParseError::NoMatchingVariant(_))
    ));
}
