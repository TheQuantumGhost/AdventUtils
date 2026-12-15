use proc_macro::TokenStream;
use syn::{DeriveInput, parse_macro_input};

mod fromchar;
mod fromstr;

type SResult<T = ()> = Result<T, syn::Error>;

#[proc_macro_derive(FromChar, attributes(c))]
pub fn derive_macro_fromchar(input: TokenStream) -> TokenStream {
    let input: DeriveInput = parse_macro_input!(input);
    fromchar::derive_proc_macro_impl(&input).unwrap_or_else(|err| {
        let name = &input.ident;
        let dummy = quote::quote! {
            impl advent_utils::FromChar for #name {
                type Err = ();
                fn from_char(c: char) -> Result<Self, Self::Err> {
                    unimplemented!()
                }
            }
        };
        to_compile_error(err, dummy).into()
    })
}

/// Derives [`FromStr`](std::str::FromStr) from a `#[format("...")]` template,
/// with `advent_utils::ParseError` as the error type.
///
/// On a struct, put `#[format]` on the struct. On an enum, put one on each
/// variant: they're tried in declaration order and the first that parses wins,
/// so put catch-all templates last.
///
/// # Template syntax
///
/// The text between placeholders must match exactly. Each placeholder takes
/// the input up to the next literal text (or to the end), trims it, and parses
/// it into one field:
///
/// | Placeholder | Fills |
/// |---|---|
/// | `{}` | the next field, counting only bare `{}`s, as in `format!` |
/// | `{name}` | the field `name` (named fields only) |
/// | `{0}` | the field `0` (tuple fields only) |
/// | `{name:path}`, `{0:path}`, `{:path}` | the same, parsed by the function `path` |
/// | `{{`, `}}` | a literal `{` or `}` |
///
/// Without a parser, a field is parsed with its own `FromStr`. A parser is a
/// path to a function taking the trimmed `&str` and returning an `Option<T>`
/// or a `Result<T, E>` with `E: Display`. Type parameters are inferred from
/// the field's type, so `read_grid_str` needs no `::<Cell>`.
///
/// Every field needs exactly one placeholder, and two placeholders need
/// literal text between them to split on; both are checked at compile time.
///
/// A field that fails to parse gives a `ParseError::FieldError` with the
/// field's error message, or, for a parser returning `None`, the parser's
/// path and the input.
///
/// # Examples
///
/// Bare placeholders fill the fields in order:
///
/// ```
/// use advent_utils::FromStr;
///
/// #[derive(Debug, PartialEq, FromStr)]
/// #[format("{} x {}")]
/// struct Size {
///     width: u32,
///     height: u32,
/// }
///
/// assert_eq!("3 x 4".parse(), Ok(Size { width: 3, height: 4 }));
/// ```
///
/// Named and indexed placeholders can come in any order:
///
/// ```
/// use advent_utils::FromStr;
///
/// #[derive(Debug, PartialEq, FromStr)]
/// #[format("{to} <- {from}")]
/// struct Wire {
///     from: String,
///     to: String,
/// }
///
/// #[derive(Debug, PartialEq, FromStr)]
/// #[format("{1}={0}")]
/// struct Pair(u32, char);
///
/// assert_eq!(
///     "b <- a".parse(),
///     Ok(Wire { from: "a".into(), to: "b".into() })
/// );
/// assert_eq!("x=1".parse(), Ok(Pair(1, 'x')));
/// ```
///
/// Custom parsers, returning `Option` or `Result`, and enums:
///
/// ```
/// use advent_utils::{FromChar, FromStr, Grid, ParseError};
///
/// fn hex(s: &str) -> Option<u32> {
///     u32::from_str_radix(s, 16).ok()
/// }
///
/// #[derive(Debug, PartialEq, FromStr)]
/// enum Command {
///     #[format("colour #{:hex}")]
///     Colour(u32),
///     #[format("{{{0}}} times {1:hex}")]
///     Repeat(char, u32),
/// }
///
/// assert_eq!("colour #ff8000".parse(), Ok(Command::Colour(0xff8000)));
/// assert_eq!("{a} times 10".parse(), Ok(Command::Repeat('a', 16)));
///
/// #[derive(Debug, Clone, Copy, PartialEq, FromChar)]
/// enum Cell {
///     #[c = '#']
///     Wall,
///     #[c = '.']
///     Open,
/// }
///
/// // A generic parser: `T = Cell` comes from the field's type.
/// #[derive(Debug, FromStr)]
/// #[format("{name}:\n{map:advent_utils::parsing::read_grid_str}")]
/// struct Map {
///     name: String,
///     map: Grid<Cell>,
/// }
///
/// let map: Map = "cave:\n#.\n.#".parse()?;
/// assert_eq!(map.map[(1, 0)], Cell::Open);
///
/// // In an enum, a parser that fails means that variant doesn't match.
/// assert_eq!(
///     "colour #zz".parse::<Command>(),
///     Err(ParseError::NoMatchingVariant("colour #zz".into()))
/// );
/// # Ok::<(), ParseError>(())
/// ```
#[proc_macro_derive(FromStr, attributes(format))]
pub fn derive_macro_fromstr(input: TokenStream) -> TokenStream {
    let input: DeriveInput = parse_macro_input!(input);
    fromstr::derive_proc_macro_impl(&input).unwrap_or_else(|err| {
        let name = &input.ident;
        let dummy = quote::quote! {
            impl ::std::str::FromStr for #name {
                type Err = advent_utils::ParseError;
                fn from_str(s: &str) -> Result<Self, Self::Err> {
                    unimplemented!()
                }
            }
        };
        to_compile_error(err, dummy).into()
    })
}

fn to_compile_error(
    error: syn::Error,
    dummy: proc_macro2::TokenStream,
) -> proc_macro2::TokenStream {
    let compile_errors = error.to_compile_error();
    quote::quote!(
        #dummy
        #compile_errors
    )
}
