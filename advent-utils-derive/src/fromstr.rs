use super::SResult;
use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::{ToTokens, format_ident, quote};
use syn::{Attribute, Data, DeriveInput, Fields, LitStr, ext::IdentExt};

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
    reject_adjacent_fields(&segments, template)?;
    let resolved = resolve_fields(&segments, fields, template)?;

    // Each field is bound to `__field_{i}`, never to its own name, so that a
    // field called `rest` (or anything else) can't shadow the generated code's
    // own variables. Declaration order, which `construct` needs.
    let vars: Vec<(syn::Ident, &syn::Type)> = fields
        .iter()
        .enumerate()
        .map(|(i, field)| (format_ident!("__field_{i}"), &field.ty))
        .collect();

    let statements = codegen_statements(&segments, &resolved, &vars);

    let idents = vars.iter().map(|(ident, _)| ident);
    let construct = match fields {
        Fields::Named(f) => {
            let names = f.named.iter().map(|field| &field.ident);
            quote! { #path { #(#names: #idents),* } }
        }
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

/// For each placeholder, in template order, the index of the field it fills
/// (its position in `fields`, in declaration order). Checks that every field
/// is filled exactly once.
fn resolve_fields(segments: &[Segment], fields: &Fields, template: &LitStr) -> SResult<Vec<usize>> {
    let error = |message: String| syn::Error::new_spanned(template, message);
    let count = fields.len();
    // Unraw'd, so that `{r#foo}` matches a field `foo`, and `{foo}` a field
    // `r#foo`.
    let names: Vec<Option<String>> = fields
        .iter()
        .map(|field| field.ident.as_ref().map(|i| i.unraw().to_string()))
        .collect();
    let label = |i: usize| match &names[i] {
        Some(name) => format!("`{name}`"),
        None => i.to_string(),
    };
    let only = || match count {
        0 => "there are no fields to fill".to_string(),
        1 => "there is only 1 field".to_string(),
        n => format!("there are only {n} fields"),
    };

    let mut next = 0;
    let mut used = vec![false; count];
    let mut resolved = Vec::new();

    for segment in segments {
        let Segment::Placeholder { field, .. } = segment else {
            continue;
        };
        let i = match field {
            FieldRef::Next => {
                let i = next;
                next += 1;
                if i >= count {
                    return Err(error(format!(
                        "more `{{}}` placeholders than fields: {}",
                        only()
                    )));
                }
                i
            }
            FieldRef::Name(name) => {
                let wanted = name.trim_start_matches("r#");
                match fields {
                    Fields::Named(_) => names
                        .iter()
                        .position(|n| n.as_deref() == Some(wanted))
                        .ok_or_else(|| error(format!("`{{{name}}}`: no field named `{wanted}`")))?,
                    Fields::Unnamed(_) => {
                        return Err(error(format!(
                            "`{{{name}}}`: tuple fields have no names; use `{{0}}`-style indices"
                        )));
                    }
                    Fields::Unit => return Err(error(format!("`{{{name}}}`: {}", only()))),
                }
            }
            &FieldRef::Index(n) => match fields {
                Fields::Unnamed(_) if n < count => n,
                Fields::Unnamed(_) | Fields::Unit => {
                    return Err(error(format!("`{{{n}}}`: {}", only())));
                }
                Fields::Named(_) => {
                    let hint = match names.get(n) {
                        Some(Some(name)) => format!("`{{{name}}}`"),
                        _ => "its name".to_string(),
                    };
                    return Err(error(format!(
                        "`{{{n}}}`: fields are named here; refer to the field by {hint}"
                    )));
                }
            },
        };
        if std::mem::replace(&mut used[i], true) {
            return Err(error(format!("field {} has two placeholders", label(i))));
        }
        resolved.push(i);
    }

    if let Some((i, field)) = fields.iter().enumerate().find(|&(i, _)| !used[i]) {
        return Err(syn::Error::new_spanned(
            field,
            format!("field {} has no placeholder in #[format(...)]", label(i)),
        ));
    }
    Ok(resolved)
}

/// `tokens` as source text without the spaces `ToTokens` puts between every
/// token: `read_grid_str :: < Cell >` becomes `read_grid_str::<Cell>`. Keeps a
/// space only between two words, as in `<T as Trait>::f`.
fn compact(tokens: &impl ToTokens) -> String {
    let spaced = tokens.to_token_stream().to_string();
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let mut out = String::new();
    let mut chars = spaced.chars().peekable();
    while let Some(c) = chars.next() {
        if c == ' ' && !(word(out.chars().last()) && word(chars.peek().copied())) {
            continue;
        }
        out.push(c);
    }
    out
}

fn codegen_statements(
    segments: &[Segment],
    resolved: &[usize],
    vars: &[(syn::Ident, &syn::Type)],
) -> TokenStream2 {
    let mut out = TokenStream2::new();
    let mut resolved = resolved.iter();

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
            Segment::Placeholder { parser, .. } => {
                let field = *resolved
                    .next()
                    .expect("resolve_fields gives one field per placeholder");
                let (ident, ty) = &vars[field];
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
                let parse = match parser {
                    None => quote! {
                        field_str.parse::<#ty>().map_err(|e| {
                            advent_utils::ParseError::FieldError(::std::string::ToString::to_string(&e))
                        })?
                    },
                    Some(path) => {
                        let name = compact(path);
                        quote! {
                            advent_utils::__private::field_result(#path(field_str), field_str, #name)?
                        }
                    }
                };
                out.extend(quote! {
                    let #ident: #ty = {
                        let field_str = #split;
                        let field_str = field_str.trim();
                        #parse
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

    /// Resolves `template` against the fields of `item`.
    fn resolve(item: DeriveInput, template: &str) -> SResult<Vec<usize>> {
        let Data::Struct(data) = item.data else {
            panic!("expected a struct");
        };
        let template = LitStr::new(template, Span::call_site());
        resolve_fields(&tokenize(&template).unwrap(), &data.fields, &template)
    }

    fn resolve_error(item: DeriveInput, template: &str) -> String {
        resolve(item, template).unwrap_err().to_string()
    }

    fn named() -> DeriveInput {
        syn::parse_quote! { struct S { a: u8, b: u8 } }
    }

    fn tuple() -> DeriveInput {
        syn::parse_quote! { struct S(u8, u8); }
    }

    fn unit() -> DeriveInput {
        syn::parse_quote! { struct S; }
    }

    #[test]
    fn placeholders_resolve_to_fields() {
        assert_eq!(resolve(named(), "{} {}").unwrap(), [0, 1]);
        assert_eq!(resolve(named(), "{b} {a}").unwrap(), [1, 0]);
        assert_eq!(resolve(tuple(), "{1} {0}").unwrap(), [1, 0]);
        assert_eq!(resolve(tuple(), "{} {1:p}").unwrap(), [0, 1]);
        // As in `format!`, only bare `{}`s advance the counter.
        assert_eq!(resolve(named(), "{b} {}").unwrap(), [1, 0]);
        assert_eq!(resolve(unit(), "").unwrap(), []);
        assert_eq!(resolve(unit(), "unit").unwrap(), []);
    }

    #[test]
    fn raw_identifiers_match_either_way() {
        let item: DeriveInput = syn::parse_quote! { struct S { r#type: u8, foo: u8 } };
        assert_eq!(resolve(item.clone(), "{r#type} {foo}").unwrap(), [0, 1]);
        assert_eq!(resolve(item, "{r#foo} {r#type}").unwrap(), [1, 0]);
    }

    #[test]
    fn placeholders_that_fill_no_field() {
        assert!(resolve_error(tuple(), "{x} {}").contains("tuple fields have no names"));
        assert!(resolve_error(unit(), "{x}").contains("there are no fields to fill"));
        assert!(resolve_error(named(), "{c} {a}").contains("no field named `c`"));
        assert!(resolve_error(named(), "{0} {1}").contains("refer to the field by `{a}`"));
        assert!(resolve_error(named(), "{5} {1}").contains("refer to the field by its name"));
        assert!(resolve_error(tuple(), "{3} {0}").contains("`{3}`: there are only 2 fields"));
        assert!(resolve_error(unit(), "{0}").contains("there are no fields to fill"));
        assert!(resolve_error(tuple(), "{} {} {}").contains("more `{}` placeholders than fields"));
        assert!(resolve_error(unit(), "{}").contains("more `{}` placeholders than fields"));
    }

    #[test]
    fn fields_filled_twice_or_never() {
        assert!(resolve_error(named(), "{a} {a}").contains("field `a` has two placeholders"));
        assert!(resolve_error(tuple(), "{} {0}").contains("field 0 has two placeholders"));
        assert!(resolve_error(named(), "{b}").contains("field `a` has no placeholder"));
        assert!(resolve_error(tuple(), "{1}").contains("field 0 has no placeholder"));
        assert!(resolve_error(named(), "").contains("field `a` has no placeholder"));
    }

    #[test]
    fn parser_paths_print_compactly() {
        let path = |s: &str| compact(&syn::parse_str::<syn::ExprPath>(s).unwrap());
        assert_eq!(path("read_grid_str::<Cell>"), "read_grid_str::<Cell>");
        assert_eq!(path("a :: b"), "a::b");
        assert_eq!(path("<T as Trait>::f"), "<T as Trait>::f");
        assert_eq!(path("f::<Vec<u8>, 3>"), "f::<Vec<u8>,3>");
    }
}
