use super::SResult;
use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::{ToTokens, format_ident, quote};
use syn::{Attribute, Data, DeriveInput, Fields, LitStr};

enum Segment {
    Literal(String),
    Field,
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

    let placeholder_count = segments
        .iter()
        .filter(|s| matches!(s, Segment::Field))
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
            '{' => match chars.peek() {
                Some('{') => {
                    chars.next();
                    literal.push('{');
                }
                Some('}') => {
                    chars.next();
                    if !literal.is_empty() {
                        segments.push(Segment::Literal(std::mem::take(&mut literal)));
                    }
                    segments.push(Segment::Field);
                }
                _ => {
                    return Err(syn::Error::new_spanned(
                        template,
                        "only bare `{}` placeholders are supported in #[format(...)]",
                    ));
                }
            },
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

fn reject_adjacent_fields(segments: &[Segment], template: &LitStr) -> SResult {
    if segments
        .windows(2)
        .any(|w| matches!(w, [Segment::Field, Segment::Field]))
    {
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
            Segment::Field => {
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
