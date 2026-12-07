#[macro_use]
extern crate quote;

mod asn_type;
mod config;
mod decode;
mod encode;
mod r#enum;
mod ext;
mod tag;

use crate::ext::GenericsExt;
use config::Config;
use syn::{DataStruct, DeriveInput};

const CRATE_NAME: &str = "rasn";

pub fn decode_derive_inner(input: DeriveInput) -> syn::Result<proc_macro2::TokenStream> {
    let config = Config::from_attributes(&input)?;
    let name = &input.ident;
    let mut generics = input.generics;
    let crate_root = &config.crate_root;
    generics.add_trait_bounds(crate_root, quote::format_ident!("Decode"));

    match input.data {
        // Unit structs are treated as ASN.1 NULL values.
        syn::Data::Struct(DataStruct {
            fields: syn::Fields::Unit,
            ..
        }) => Ok(quote! {
            impl #crate_root::Decode for #name {
                fn decode_with_tag_and_constraints<D: #crate_root::Decoder>(
                    decoder: &mut D,
                    tag: #crate_root::types::Tag,
                    _: #crate_root::prelude::Constraints,
                ) -> Result<Self, D::Error> {
                    decoder.decode_null(tag).map(|_| #name)
                }
            }
        }),
        syn::Data::Struct(v) => decode::derive_struct_impl(name, generics, v, &config),
        syn::Data::Enum(syn::DataEnum { variants, .. }) => r#enum::Enum {
            name,
            generics: &generics,
            variants: &variants,
            config: &config,
        }
        .impl_decode(),
        _ => Err(syn::Error::new(
            name.span(),
            "Union types are not supported.",
        )),
    }
}

pub fn encode_derive_inner(input: DeriveInput) -> syn::Result<proc_macro2::TokenStream> {
    let config = Config::from_attributes(&input)?;
    let name = &input.ident;
    let mut generics = input.generics;
    let crate_root = &config.crate_root;
    generics.add_trait_bounds(crate_root, quote::format_ident!("Encode"));

    Ok(match input.data {
        // Unit structs are treated as ASN.1 NULL values.
        syn::Data::Struct(DataStruct {
            fields: syn::Fields::Unit,
            ..
        }) => quote! {
            impl #crate_root::Encode for #name {
                fn encode_with_tag_and_constraints<'encoder, E: #crate_root::Encoder<'encoder>>(
                    &self,
                    encoder: &mut E,
                    tag: #crate_root::types::Tag,
                    constraints: #crate_root::prelude::Constraints,
                    identifier: #crate_root::types::Identifier,
                ) -> Result<(), E::Error> {
                    encoder.encode_null(tag, identifier).map(drop)
                }
            }
        },
        syn::Data::Struct(v) => encode::derive_struct_impl(name, generics, v, &config)?,
        syn::Data::Enum(syn::DataEnum { variants, .. }) => r#enum::Enum {
            name,
            generics: &generics,
            variants: &variants,
            config: &config,
        }
        .impl_encode()?,
        _ => {
            return Err(syn::Error::new(
                name.span(),
                "Union types are not supported.",
            ))
        }
    })
}

pub fn asn_type_derive_inner(input: DeriveInput) -> syn::Result<proc_macro2::TokenStream> {
    let config = Config::from_attributes(&input)?;
    let name = &input.ident;
    let mut generics = input.generics;
    let crate_root = &config.crate_root;
    for param in &mut generics.params {
        if let syn::GenericParam::Type(type_param) = param {
            type_param
                .bounds
                .push(syn::parse_quote!(#crate_root::AsnType));
        }
    }

    Ok(match input.data {
        syn::Data::Struct(v) => asn_type::derive_struct_impl(name, generics, v, &config)?,
        syn::Data::Enum(syn::DataEnum { variants, .. }) => r#enum::Enum {
            name,
            generics: &generics,
            variants: &variants,
            config: &config,
        }
        .impl_asntype()?,
        _ => {
            return Err(syn::Error::new(
                name.span(),
                "Union types are not supported.",
            ))
        }
    })
}

pub fn metadata_derive_inner(input: DeriveInput) -> syn::Result<proc_macro2::TokenStream> {
    let config = Config::from_attributes(&input)?;
    let name = &input.ident;
    let generics = input.generics;
    let crate_root = &config.crate_root;

    let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();

    // Extract constraint information
    let is_extensible = config.constraints.extensible;
    let has_size_constraint = config.constraints.size.is_some();
    let has_value_constraint = config.constraints.value.is_some();
    let has_permitted_alphabet_constraint = config.constraints.from.is_some();

    // Generate constraint metadata expressions
    let constraints_array = generate_constraints_array(&config.constraints, crate_root);

    // Get tag information based on data type
    let tag_expr = match &input.data {
        syn::Data::Struct(data_struct) => {
            config.tag_for_struct(&data_struct.fields)
        },
        syn::Data::Enum(_) => {
            // For enums, we need to return a placeholder or the first variant's tag
            // In ASN.1, CHOICE and ENUMERATED don't have a single tag
            quote!(#crate_root::types::Tag::EOC)
        },
        _ => {
            return Err(syn::Error::new(
                name.span(),
                "Union types are not supported.",
            ))
        }
    };

    // Determine ASN.1 type category
    let asn_type_category = if config.choice {
        quote!("CHOICE")
    } else if config.enumerated {
        quote!("ENUMERATED")
    } else if config.set {
        quote!("SET")
    } else {
        match &input.data {
            syn::Data::Struct(data) => match &data.fields {
                syn::Fields::Unit => quote!("NULL"),
                _ => quote!("SEQUENCE"),
            },
            syn::Data::Enum(_) => {
                // If we reach here without choice or enumerated flag, it's an error
                // but we'll provide a fallback
                quote!("CHOICE")
            },
            _ => quote!("UNKNOWN"),
        }
    };

    Ok(quote! {
        #[automatically_derived]
        impl #impl_generics #crate_root::Metadata for #name #ty_generics #where_clause {
            fn asn_type_name() -> &'static str {
                #asn_type_category
            }

            fn has_size_constraint() -> bool {
                #has_size_constraint
            }

            fn has_value_constraint() -> bool {
                #has_value_constraint
            }

            fn has_permitted_alphabet_constraint() -> bool {
                #has_permitted_alphabet_constraint
            }

            fn is_extensible() -> bool {
                #is_extensible
            }

            fn tag() -> #crate_root::types::Tag {
                #tag_expr
            }

            fn constraints() -> #crate_root::types::Constraints {
                #crate_root::types::Constraints::new(&#constraints_array)
            }
        }
    })
}

fn generate_constraints_array(
    constraints: &config::Constraints,
    crate_root: &syn::Path,
) -> proc_macro2::TokenStream {
    let mut constraint_exprs = Vec::new();

    if let Some(size) = &constraints.size {
        constraint_exprs.push(generate_size_constraint(size, crate_root));
    }

    if let Some(value) = &constraints.value {
        constraint_exprs.push(generate_value_constraint(value, crate_root));
    }

    if let Some(from) = &constraints.from {
        constraint_exprs.push(generate_from_constraint(from, crate_root));
    }

    if constraints.extensible {
        constraint_exprs.push(quote!(#crate_root::types::Constraint::Extensible));
    }

    if constraint_exprs.is_empty() {
        quote!([])
    } else {
        quote!([#(#constraint_exprs),*])
    }
}

fn generate_size_constraint(
    constraint: &config::Constraint<config::Value>,
    crate_root: &syn::Path,
) -> proc_macro2::TokenStream {
    let extensible = constraint.extensible.is_some();

    let bounded = match &constraint.constraint {
        config::Value::Single(val) => {
            quote!(#crate_root::types::constraints::Bounded::single_value(#val as usize))
        }
        config::Value::Range(min, max) => {
            match (min, max) {
                (Some(min), Some(max)) => {
                    quote!(#crate_root::types::constraints::Bounded::const_new(#min as usize, #max as usize))
                }
                (Some(min), None) => {
                    quote!(#crate_root::types::constraints::Bounded::start_from(#min as usize))
                }
                (None, Some(max)) => {
                    quote!(#crate_root::types::constraints::Bounded::up_to(#max as usize))
                }
                (None, None) => {
                    quote!(#crate_root::types::constraints::Bounded::const_new(usize::MIN, usize::MAX))
                }
            }
        }
    };

    quote!(
        #crate_root::types::Constraint::Size(
            #crate_root::types::constraints::Extensible::new(
                #crate_root::types::constraints::Size::new(#bounded)
            ).set_extensible(#extensible)
        )
    )
}

fn generate_value_constraint(
    constraint: &config::Constraint<config::Value>,
    crate_root: &syn::Path,
) -> proc_macro2::TokenStream {
    let extensible = constraint.extensible.is_some();

    let bounded = match &constraint.constraint {
        config::Value::Single(val) => {
            quote!(#crate_root::types::constraints::Bounded::single_value(#val as i128))
        }
        config::Value::Range(min, max) => {
            match (min, max) {
                (Some(min), Some(max)) => {
                    quote!(#crate_root::types::constraints::Bounded::const_new(#min as i128, #max as i128))
                }
                (Some(min), None) => {
                    quote!(#crate_root::types::constraints::Bounded::start_from(#min as i128))
                }
                (None, Some(max)) => {
                    quote!(#crate_root::types::constraints::Bounded::up_to(#max as i128))
                }
                (None, None) => {
                    quote!(#crate_root::types::constraints::Bounded::const_new(i128::MIN, i128::MAX))
                }
            }
        }
    };

    quote!(
        #crate_root::types::Constraint::Value(
            #crate_root::types::constraints::Extensible::new(
                #crate_root::types::constraints::Value::new(#bounded)
            ).set_extensible(#extensible)
        )
    )
}

fn generate_from_constraint(
    constraint: &config::Constraint<config::StringValue>,
    crate_root: &syn::Path,
) -> proc_macro2::TokenStream {
    let extensible = constraint.extensible.is_some();
    let config::StringValue(chars) = &constraint.constraint;

    quote!(
        #crate_root::types::Constraint::PermittedAlphabet(
            #crate_root::types::constraints::Extensible::new(
                #crate_root::types::constraints::PermittedAlphabet::new(&[#(#chars),*])
            ).set_extensible(#extensible)
        )
    )
}