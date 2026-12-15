use super::SResult;
use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::{ToTokens, format_ident, quote};
use syn::{Attribute, Data, DeriveInput, Fields, LitStr};

/// A piece of a `#[format("...")]` template.
#[derive(Debug, PartialEq)]
enum Segment {
    /// Text that must appear as is.
    Literal(String),
    /// A `{...}` placeholder: which field it fills, and the function that
    /// parses it, if it names one after a `:`.
    Placeholder {
        field: FieldRef,
        parser: Option<syn::ExprPath>,
    },
}

/// The field a placeholder fills.
#[derive(Debug, PartialEq)]
enum FieldRef {
    /// `{}`: the next field, counting only bare `{}` placeholders, as in
    /// `format!`.
    Next,
    /// `{name}`: a named field.
    Name(String),
    /// `{0}`: a tuple field.
    Index(usize),
}

pub(crate) fn derive_proc_macro_impl(input: &DeriveInput) -> SResult<TokenStream> {
    let name = &input.ident;

    let body = match &input.data {
        Data::Struct(data) => {
            let template = find_format_lit(&input.attrs, name)?;
            parse_body(&template, &data.fields, quote! { Self })?
        }
        Data::Enum(data) => {
            if let Some(attr) = input.attrs.iter().find(|a| a.path().is_ident("format")) {
                return Err(syn::Error::new_spanned(
                    attr,
                    "on an enum, put #[format(\"...\")] on each variant instead",
                ));
            }
            if data.variants.is_empty() {
                return Err(syn::Error::new_spanned(
                    name,
                    "FromStr can't be derived for an enum with no variants",
                ));
            }

            // Try each variant in declaration order; the first that parses wins.
            let mut attempts = TokenStream2::new();
            for variant in &data.variants {
                let ident = &variant.ident;
                let template = find_format_lit(&variant.attrs, ident)?;
                let body = parse_body(&template, &variant.fields, quote! { Self::#ident })?;
                attempts.extend(quote! {
                    let attempt = |s: &str| -> ::std::result::Result<Self, advent_utils::ParseError> {
                        #body
                    };
                    if let ::std::result::Result::Ok(value) = attempt(s) {
                        return ::std::result::Result::Ok(value);
                    }
                });
            }

            quote! {
                #attempts
                ::std::result::Result::Err(advent_utils::ParseError::NoMatchingVariant(
                    s.trim().to_string(),
                ))
            }
        }
        Data::Union(_) => {
            return Err(syn::Error::new_spanned(
                name,
                "FromStr can only be derived for structs and enums",
            ));
        }
    };

    let expanded = quote! {
        impl ::std::str::FromStr for #name {
            type Err = advent_utils::ParseError;
            fn from_str(s: &str) -> ::std::result::Result<Self, Self::Err> {
                #body
            }
        }
    };
    Ok(expanded.into())
}

/// The code that parses `s` with `template` into `fields`, building the value
/// with `path` (`Self` for a struct, `Self::Variant` for an enum variant). It
/// evaluates to a `Result<Self, ParseError>`, returning early on errors.
fn parse_body(template: &LitStr, fields: &Fields, path: TokenStream2) -> SResult<TokenStream2> {
    let segments = tokenize(template)?;
    reject_unsupported_placeholders(&segments, template)?;

    let placeholder_count = segments
        .iter()
        .filter(|s| matches!(s, Segment::Placeholder { .. }))
        .count();
    let field_count = fields.len();
    if placeholder_count != field_count {
        return Err(syn::Error::new_spanned(
            template,
            format!(
                "expected {field_count} placeholder(s) for {field_count} field(s), but the template has {placeholder_count}"
            ),
        ));
    }
    reject_adjacent_fields(&segments, template)?;

    // (variable ident, field type) per placeholder, in declaration/template order
    let vars: Vec<(syn::Ident, &syn::Type)> = match fields {
        Fields::Named(f) => f
            .named
            .iter()
            .map(|field| (field.ident.clone().unwrap(), &field.ty))
            .collect(),
        Fields::Unnamed(f) => f
            .unnamed
            .iter()
            .enumerate()
            .map(|(i, field)| (format_ident!("field_{i}"), &field.ty))
            .collect(),
        Fields::Unit => Vec::new(),
    };

    let statements = codegen_statements(&segments, &vars);

    let idents = vars.iter().map(|(ident, _)| ident);
    let construct = match fields {
        Fields::Named(_) => quote! { #path { #(#idents),* } },
        Fields::Unnamed(_) => quote! { #path ( #(#idents),* ) },
        Fields::Unit => path,
    };

    Ok(quote! {
        #[allow(unused_mut)]
        let mut rest: &str = s.trim();
        #statements
        if !rest.is_empty() {
            return ::std::result::Result::Err(
                advent_utils::ParseError::TrailingInput(rest.to_string())
            );
        }
        ::std::result::Result::Ok(#construct)
    })
}

/// The `#[format("...")]` literal among `attrs`; `owner` is what to point at if
/// it is missing.
fn find_format_lit(attrs: &[Attribute], owner: impl ToTokens) -> SResult<LitStr> {
    for attr in attrs {
        if attr.path().is_ident("format") {
            return attr.parse_args::<LitStr>();
        }
    }
    Err(syn::Error::new_spanned(
        owner,
        "missing #[format(\"...\")] attribute required by #[derive(FromStr)]",
    ))
}

fn tokenize(template: &LitStr) -> SResult<Vec<Segment>> {
    let raw = template.value();
    let mut segments = Vec::new();
    let mut literal = String::new();
    let mut chars = raw.chars().peekable();

    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                literal.push('{');
            }
            '{' => {
                // Everything up to the next `}` is the placeholder.
                let mut inside = String::new();
                loop {
                    match chars.next() {
                        Some('}') => break,
                        Some(c) => inside.push(c),
                        None => {
                            return Err(syn::Error::new_spanned(
                                template,
                                "unmatched `{` in #[format(...)]; use `{{` for a literal `{`",
                            ));
                        }
                    }
                }
                if !literal.is_empty() {
                    segments.push(Segment::Literal(std::mem::take(&mut literal)));
                }
                segments.push(parse_placeholder(&inside, template)?);
            }
            '}' => match chars.peek() {
                Some('}') => {
                    chars.next();
                    literal.push('}');
                }
                _ => {
                    return Err(syn::Error::new_spanned(
                        template,
                        "unmatched `}` in #[format(...)]; use `}}` for a literal `}`",
                    ));
                }
            },
            other => literal.push(other),
        }
    }
    if !literal.is_empty() {
        segments.push(Segment::Literal(literal));
    }
    Ok(segments)
}

/// Parses the inside of a `{...}` placeholder: `name`, `0` or nothing, then
/// optionally `:` and a path to a parsing function. Spaces around either part
/// are ignored. Splits on the first `:`, so `{x:a::b}` is field `x` parsed by
/// `a::b`.
fn parse_placeholder(inside: &str, template: &LitStr) -> SResult<Segment> {
    let error = |message: String| syn::Error::new_spanned(template, message);

    let (field, parser) = match inside.split_once(':') {
        Some((field, parser)) => (field.trim(), Some(parser.trim())),
        None => (inside.trim(), None),
    };

    let field = if field.is_empty() {
        FieldRef::Next
    } else if field.chars().all(|c| c.is_ascii_digit()) {
        let index = field
            .parse()
            .map_err(|_| error(format!("`{{{inside}}}`: field index {field} is too large")))?;
        FieldRef::Index(index)
    } else if syn::parse_str::<syn::Ident>(field).is_ok() {
        FieldRef::Name(field.to_string())
    } else {
        return Err(error(format!(
            "`{{{inside}}}`: expected a field name, a field index, or nothing, before any `:`"
        )));
    };

    let parser = match parser {
        None => None,
        Some(path) => Some(syn::parse_str::<syn::ExprPath>(path).map_err(|_| {
            error(format!(
                "`{{{inside}}}`: expected a path to a parsing function after the `:`, found `{path}`"
            ))
        })?),
    };

    Ok(Segment::Placeholder { field, parser })
}

/// Rejects the placeholders that the template can express but the derive
/// can't generate code for yet: anything but a bare `{}`.
fn reject_unsupported_placeholders(segments: &[Segment], template: &LitStr) -> SResult {
    for segment in segments {
        let Segment::Placeholder { field, parser } = segment else {
            continue;
        };
        let what = match (field, parser) {
            (FieldRef::Next, None) => continue,
            (FieldRef::Name(name), _) => format!("named placeholders such as `{{{name}}}`"),
            (FieldRef::Index(index), _) => format!("indexed placeholders such as `{{{index}}}`"),
            (FieldRef::Next, Some(path)) => format!(
                "custom parsers such as `{{:{}}}`",
                path.to_token_stream().to_string().replace(' ', "")
            ),
        };
        return Err(syn::Error::new_spanned(
            template,
            format!("{what} are not supported yet in #[format(...)]"),
        ));
    }
    Ok(())
}

fn reject_adjacent_fields(segments: &[Segment], template: &LitStr) -> SResult {
    if segments.windows(2).any(|w| {
        matches!(
            w,
            [Segment::Placeholder { .. }, Segment::Placeholder { .. }]
        )
    }) {
        return Err(syn::Error::new_spanned(
            template,
            "two placeholders in a row have no literal text to split on",
        ));
    }
    Ok(())
}

fn codegen_statements(segments: &[Segment], vars: &[(syn::Ident, &syn::Type)]) -> TokenStream2 {
    let mut out = TokenStream2::new();
    let mut var_idx = 0;

    for (i, seg) in segments.iter().enumerate() {
        match seg {
            Segment::Literal(lit) => {
                out.extend(quote! {
                    rest = rest.strip_prefix(#lit).ok_or_else(|| advent_utils::ParseError::LiteralMismatch {
                        expected: #lit.to_string(),
                        found: rest.to_string(),
                    })?;
                });
            }
            // `reject_unsupported_placeholders` has left only bare `{}`s.
            Segment::Placeholder { .. } => {
                let (ident, ty) = &vars[var_idx];
                var_idx += 1;
                let next_literal = match segments.get(i + 1) {
                    Some(Segment::Literal(l)) => Some(l.clone()),
                    _ => None,
                };
                let split = match next_literal {
                    Some(lit) => quote! {
                        match rest.find(#lit) {
                            ::std::option::Option::Some(idx) => {
                                let (field_str, new_rest) = rest.split_at(idx);
                                rest = new_rest;
                                field_str
                            }
                            ::std::option::Option::None => {
                                return ::std::result::Result::Err(advent_utils::ParseError::LiteralMismatch {
                                    expected: #lit.to_string(),
                                    found: rest.to_string(),
                                });
                            }
                        }
                    },
                    None => quote! {
                        {
                            let field_str = rest;
                            rest = "";
                            field_str
                        }
                    },
                };
                out.extend(quote! {
                    let #ident: #ty = {
                        let field_str = #split;
                        field_str.trim().parse::<#ty>().map_err(|e| {
                            advent_utils::ParseError::FieldError(::std::string::ToString::to_string(&e))
                        })?
                    };
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use proc_macro2::Span;

    use super::*;

    fn tokens(template: &str) -> Vec<Segment> {
        tokenize(&LitStr::new(template, Span::call_site())).unwrap()
    }

    fn error(template: &str) -> String {
        tokenize(&LitStr::new(template, Span::call_site()))
            .unwrap_err()
            .to_string()
    }

    fn lit(text: &str) -> Segment {
        Segment::Literal(text.to_string())
    }

    fn placeholder(field: FieldRef, parser: Option<&str>) -> Segment {
        Segment::Placeholder {
            field,
            parser: parser.map(|path| syn::parse_str(path).unwrap()),
        }
    }

    fn name(name: &str) -> FieldRef {
        FieldRef::Name(name.to_string())
    }

    #[test]
    fn bare_placeholders_and_literals() {
        assert_eq!(
            tokens("p=({},{})"),
            [
                lit("p=("),
                placeholder(FieldRef::Next, None),
                lit(","),
                placeholder(FieldRef::Next, None),
                lit(")"),
            ]
        );
        assert_eq!(tokens(""), []);
    }

    #[test]
    fn doubled_braces_are_literal() {
        assert_eq!(tokens("{{x}} {{}}"), [lit("{x} {}")]);
        assert_eq!(
            tokens("{{{}}}"),
            [lit("{"), placeholder(FieldRef::Next, None), lit("}")]
        );
    }

    #[test]
    fn named_and_indexed_fields() {
        assert_eq!(
            tokens("{to} <- {from}"),
            [
                placeholder(name("to"), None),
                lit(" <- "),
                placeholder(name("from"), None),
            ]
        );
        assert_eq!(
            tokens("{1}-{0}"),
            [
                placeholder(FieldRef::Index(1), None),
                lit("-"),
                placeholder(FieldRef::Index(0), None),
            ]
        );
        assert_eq!(tokens("{ x }"), [placeholder(name("x"), None)]);
        assert_eq!(tokens("{r#type}"), [placeholder(name("r#type"), None)]);
    }

    #[test]
    fn custom_parsers() {
        assert_eq!(tokens("{x:hex}"), [placeholder(name("x"), Some("hex"))]);
        assert_eq!(
            tokens("{:a::b}"),
            [placeholder(FieldRef::Next, Some("a::b"))]
        );
        assert_eq!(
            tokens("{ 0 : crate::parse }"),
            [placeholder(FieldRef::Index(0), Some("crate::parse"))]
        );
        assert_eq!(
            tokens("{g:read_grid_str::<Cell>}"),
            [placeholder(name("g"), Some("read_grid_str::<Cell>"))]
        );
        assert_eq!(
            tokens("{:Self::parse}"),
            [placeholder(FieldRef::Next, Some("Self::parse"))]
        );
    }

    #[test]
    fn malformed_templates() {
        assert!(error("a{").contains("unmatched `{`"));
        assert!(error("{x").contains("unmatched `{`"));
        assert!(error("a}").contains("unmatched `}`"));
        assert!(error("{a b}").contains("expected a field name"));
        assert!(error("{self}").contains("expected a field name"));
        assert!(error("{-1}").contains("expected a field name"));
        assert!(error("{99999999999999999999999}").contains("too large"));
        assert!(error("{x:}").contains("expected a path to a parsing function"));
        assert!(error("{x:1 + 2}").contains("expected a path to a parsing function"));
        // A path with no `:` before it: the first `:` splits it.
        assert!(error("{a::b}").contains("expected a path to a parsing function"));
    }

    #[test]
    fn only_bare_placeholders_are_supported_so_far() {
        let reject = |template: &str| {
            let template = LitStr::new(template, Span::call_site());
            reject_unsupported_placeholders(&tokenize(&template).unwrap(), &template)
        };
        assert!(reject("{} and {}").is_ok());
        assert!(
            reject("{x}")
                .unwrap_err()
                .to_string()
                .contains("named placeholders")
        );
        assert!(
            reject("{0}")
                .unwrap_err()
                .to_string()
                .contains("indexed placeholders")
        );
        assert!(
            reject("{:a::b}")
                .unwrap_err()
                .to_string()
                .contains("custom parsers such as `{:a::b}`")
        );
    }
}
