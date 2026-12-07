use super::SResult;
use proc_macro::TokenStream;
use syn::{DeriveInput, Ident, Variant};

pub(crate) fn derive_proc_macro_impl(input: &DeriveInput) -> SResult<TokenStream> {
    let DeriveInput {
        ident: name, data, ..
    } = input;

    let tagged_idents = match data {
        syn::Data::Enum(enum_data) => enum_data
            .variants
            .iter()
            .map(parse_variant)
            .collect::<Vec<_>>(),
        _ => {
            return Err(syn::Error::new_spanned(
                name,
                "FromChar can only be derived for enums",
            ));
        }
    };

    let match_arms = tagged_idents
        .iter()
        .map(|(variant, chars)| {
            quote::quote! {
                #(#chars)|* => Ok(Self::#variant),
            }
        })
        .collect::<Vec<_>>();

    let impl_block = quote::quote! {
        impl advent_utils::FromChar for #name {
            type Err = advent_utils::ParseError;
            fn from_char(c: char) -> Result<Self, Self::Err> {
                match c {
                    #(#match_arms)*
                    _ => Err(Self::Err::WrongChar(c)),
                }
            }
        }
    };
    Ok(impl_block.into())
}

fn parse_variant(variant: &Variant) -> (Ident, Vec<char>) {
    let name = variant.ident.clone();

    let chars = variant
        .attrs
        .iter()
        .filter_map(check_attribute)
        .collect::<Vec<_>>();
    (name, chars)
}

fn check_attribute(attribute: &syn::Attribute) -> Option<char> {
    if attribute.style != syn::AttrStyle::Outer {
        return None;
    }
    if let syn::Meta::NameValue(value) = &attribute.meta {
        let is_c_attribute = value.path.segments.first().is_some_and(|s| s.ident == "c");
        if let syn::Expr::Lit(syn::ExprLit {
            lit: syn::Lit::Char(l),
            ..
        }) = &value.value
        {
            return is_c_attribute.then(|| l.value());
        }
    }

    None
}
