use std::{ops::Not, str::FromStr};

use proc_macro2::{Ident, Literal, Punct, Spacing, Span, TokenStream};
use quote::{format_ident, quote, ToTokens, TokenStreamExt};
use types::{BitString, OctetString, Optionality};
use utils::types::SequenceOrSetOf;

use crate::{
    common::{INTERNAL_EXTENSION_GROUP_NAME_PREFIX, INTERNAL_NESTED_TYPE_NAME_PREFIX},
    intermediate::{
        constraints::Constraint,
        encoding_rules::per_visible::{
            per_visible_range_constraints, CharsetSubset, PerVisibleAlphabetConstraints,
        },
        information_object::{InformationObjectField, ObjectClassDefn},
        types::{Choice, ChoiceOption, Enumerated, SequenceOrSet, SequenceOrSetMember},
        ASN1Type, ASN1Value, AsnTag, CharacterStringType, IntegerType, TagClass,
        TaggingEnvironment, ToplevelDefinition, ToplevelTypeDefinition,
    },
    prelude::ir::MemberOrOption,
};

use crate::generator::error::{GeneratorError, GeneratorErrorType};

macro_rules! error {
    ($kind:ident, $($arg:tt)*) => {
        GeneratorError {
            details: format!($($arg)*),
            top_level_declaration: None,
            kind: GeneratorErrorType::$kind,
        }
    };
}

use self::types::{CharacterString, Constrainable};

use super::*;

const INNER_TYPE_COMMENT: &str = " Inner type ";

/// Maps built-in ASN.1 type names to their corresponding Rust type TokenStreams.
/// Returns None for custom/complex types that need special handling.
fn builtin_asn1_to_rust_type(asn_type_name: &str) -> Option<TokenStream> {
    match asn_type_name {
        // Numeric types
        "INTEGER" => Some(quote!(rasn::types::Integer)),
        "BOOLEAN" => Some(quote!(bool)),
        "NULL" => Some(quote!(())),
        "REAL" => Some(quote!(f64)),

        // String types
        "UTF8String" => Some(quote!(rasn::types::Utf8String)),
        "IA5String" => Some(quote!(rasn::types::Ia5String)),
        "PrintableString" => Some(quote!(rasn::types::PrintableString)),
        "VisibleString" => Some(quote!(rasn::types::VisibleString)),
        "NumericString" => Some(quote!(rasn::types::NumericString)),
        "BMPString" => Some(quote!(rasn::types::BmpString)),
        "UniversalString" => Some(quote!(rasn::types::UniversalString)),
        "TeletexString" => Some(quote!(rasn::types::TeletexString)),
        "GeneralString" => Some(quote!(rasn::types::GeneralString)),
        "GraphicString" => Some(quote!(rasn::types::GraphicString)),
        "VideotexString" => Some(quote!(rasn::types::VideotexString)),

        // Binary types
        "OCTET STRING" => Some(quote!(rasn::types::OctetString)),
        "BIT STRING" => Some(quote!(rasn::types::BitString)),

        // Time types
        "UTCTime" => Some(quote!(rasn::types::UtcTime)),
        "GeneralizedTime" => Some(quote!(rasn::types::GeneralizedTime)),

        // Object identifiers
        "OBJECT IDENTIFIER" => Some(quote!(rasn::types::ObjectIdentifier)),
        "RELATIVE-OID" => Some(quote!(rasn::types::Oid)),

        // Any/Open type
        "ANY" => Some(quote!(rasn::types::Any)),

        // Complex types - return None, these need special handling
        // (the caller will use field_type_name for custom types)
        "SEQUENCE" | "SET" | "CHOICE" | "ENUMERATED" | "SEQUENCE OF" | "SET OF" => None,

        // Unknown - also return None
        _ => None,
    }
}

impl IntegerType {
    fn to_token_stream(self) -> TokenStream {
        match self {
            IntegerType::Int8 => quote!(i8),
            IntegerType::Uint8 => quote!(u8),
            IntegerType::Int16 => quote!(i16),
            IntegerType::Uint16 => quote!(u16),
            IntegerType::Int32 => quote!(i32),
            IntegerType::Uint32 => quote!(u32),
            IntegerType::Int64 => quote!(i64),
            IntegerType::Uint64 => quote!(u64),
            IntegerType::Unbounded => quote!(Integer),
        }
    }
}

#[derive(Debug)]
pub struct NameType {
    name: Ident,
    typ: TokenStream,
}

#[derive(Debug)]
pub struct FormattedMemberOrOption {
    formatted_type_name: TokenStream,
    annotations: TokenStream,
}

#[derive(Debug, Default)]
pub struct FormattedMembers {
    pub struct_body: TokenStream,
    pub name_types: Vec<NameType>,
    pub nested_anonymous_types: Vec<TokenStream>,
}

#[derive(Debug, Default)]
pub struct FormattedOptions {
    pub enum_body: TokenStream,
    pub nested_anonymous_types: Vec<TokenStream>,
}

#[cfg(test)]
macro_rules! assert_eq_ignore_ws {
    ($left:expr, $right:expr) => {
        assert_eq!(
            $left.replace(|c: char| c.is_whitespace(), ""),
            String::from($right).replace(|c: char| c.is_whitespace(), "")
        )
    };
}

/// Compiler-side representation of field optionality with default values
/// Used during code generation, will be converted to runtime FieldOptionality
#[derive(Debug, Clone)]
pub(super) enum FieldOptionality {
    Required,
    Optional,
    /// Contains the ASN1Value for the default
    Default(Box<ASN1Value>),
}

/// Metadata extracted from an ASN.1 type for inventory registration
/// This structure is used recursively for both top-level types and fields
/// **To add new metadata**: Add a field here, update `extract_type_metadata()`, and update the inventory submission
#[derive(Debug, Clone)]
pub(super) struct TypeMetadataInfo {
    pub name: String,
    /// The ASN.1 identifier as specified in the schema (e.g., "AMF-Identifier")
    /// May differ from the Rust name due to naming conventions
    pub identifier: Option<String>,
    pub asn_type_name: String,
    pub optionality: FieldOptionality,
    pub is_extensible: bool,
    /// Constraints extracted from ASN.1 (uses compiler's Constraint type during code generation)
    pub constraints: Vec<Constraint>,
    /// For constructed types (SEQUENCE, CHOICE, SET), contains metadata for each field
    /// This enables recursive traversal of the type structure
    pub fields: Option<Vec<TypeMetadataInfo>>,
    /// Whether this type contains recursive references to itself
    pub is_recursive: bool,
    /// Whether this field/variant is in the extension list (for SEQUENCE/SET/CHOICE members)
    pub is_extension: bool,
    /// Tag information for this type
    pub tag: Option<AsnTag>,
    /// For ENUMERATED types, the list of variant identifiers and discriminants
    pub enumerated_variants: Option<(Vec<String>, Vec<isize>)>,
}

impl Rasn {
    pub(crate) fn inner_name(&self, name: &str, parent_name: &str) -> Ident {
        // Sanitize parent_name by replacing hyphens and converting to title case
        let sanitized_parent = self.to_rust_title_case(parent_name).to_string();
        format_ident!(
            "{}{}",
            sanitized_parent,
            self.to_rust_title_case(name).to_string()
        )
    }

    pub(crate) fn int_type_token(
        &self,
        opt_min: Option<i128>,
        opt_max: Option<i128>,
        is_extensible: bool,
    ) -> Ident {
        if let (Some(min), Some(max)) = (opt_min, opt_max) {
            let as_str = if is_extensible {
                "Integer"
            } else if min >= 0 {
                match max {
                    r if r <= u8::MAX.into() => "u8",
                    r if r <= u16::MAX.into() => "u16",
                    r if r <= u32::MAX.into() => "u32",
                    r if r <= u64::MAX.into() => "u64",
                    _ => "Integer",
                }
            } else {
                match (min, max) {
                    (mi, ma) if mi >= i8::MIN.into() && ma <= i8::MAX.into() => "i8",
                    (mi, ma) if mi >= i16::MIN.into() && ma <= i16::MAX.into() => "i16",
                    (mi, ma) if mi >= i32::MIN.into() && ma <= i32::MAX.into() => "i32",
                    (mi, ma) if mi >= i64::MIN.into() && ma <= i64::MAX.into() => "i64",
                    _ => "Integer",
                }
            };
            format_ident!("{as_str}")
        } else {
            format_ident!("Integer")
        }
    }

    pub(crate) fn format_comments(&self, comments: &str) -> Result<TokenStream, GeneratorError> {
        if comments.is_empty() {
            Ok(TokenStream::new())
        } else {
            // Generate #[doc = "..."] attributes to preserve spaces in comments
            let comment_lit = Literal::string(comments);
            Ok(quote! {
                #[doc = #comment_lit]
            })
        }
    }

    pub(crate) fn format_identifier_annotation(
        &self,
        name: &str,
        comments: &str,
        ty: &ASN1Type,
    ) -> TokenStream {
        if comments == INNER_TYPE_COMMENT
            || comments.starts_with(" Anonymous ")
            || name.starts_with(INTERNAL_EXTENSION_GROUP_NAME_PREFIX)
        {
            let identifier = ty.as_str().replace(' ', "_");
            let identifier_lit = Literal::string(&identifier);
            quote!(identifier = #identifier_lit)
        } else {
            let name_lit = Literal::string(name);
            quote!(identifier = #name_lit)
        }
    }

    pub(crate) fn format_range_annotations(
        &self,
        signed: bool,
        constraints: &[Constraint],
    ) -> Result<TokenStream, GeneratorError> {
        if constraints.is_empty() {
            return Ok(TokenStream::new());
        }
        let per_constraints = per_visible_range_constraints(signed, constraints)?;
        let range_prefix = if per_constraints.is_size_constraint() {
            quote!(size)
        } else {
            quote!(value)
        };
        // handle default size constraints
        if per_constraints.is_size_constraint()
            && !per_constraints.is_extensible()
            && per_constraints.min::<i128>() == Some(0)
            && per_constraints.max::<i128>().is_none()
        {
            return Ok(TokenStream::new());
        }
        Ok(
            match (
                per_constraints.min::<i128>(),
                per_constraints.max::<i128>(),
                per_constraints.is_extensible(),
            ) {
                (Some(min), Some(max), true) if min == max => {
                    let range = format!("{min}");
                    quote!(#range_prefix(#range, extensible))
                }
                (Some(min), Some(max), true) => {
                    let range = format!("{min}..={max}");
                    quote!(#range_prefix(#range, extensible))
                }
                (Some(min), Some(max), false) if min == max => {
                    let range = format!("{min}");
                    quote!(#range_prefix(#range))
                }
                (Some(min), Some(max), false) => {
                    let range = format!("{min}..={max}");
                    quote!(#range_prefix(#range))
                }
                (Some(min), None, true) => {
                    let range = format!("{min}..");
                    quote!(#range_prefix(#range, extensible))
                }
                (Some(min), None, false) => {
                    let range = format!("{min}..");
                    quote!(#range_prefix(#range))
                }
                (None, Some(max), true) => {
                    let range = format!("..={max}");
                    quote!(#range_prefix(#range, extensible))
                }
                (None, Some(max), false) => {
                    let range = format!("..={max}");
                    quote!(#range_prefix(#range))
                }
                _ => TokenStream::new(),
            },
        )
    }

    pub(crate) fn format_alphabet_annotations(
        &self,
        string_type: CharacterStringType,
        constraints: &Vec<Constraint>,
    ) -> Result<TokenStream, GeneratorError> {
        if constraints.is_empty() {
            return Ok(TokenStream::new());
        }
        let mut permitted_alphabet = PerVisibleAlphabetConstraints::default_for(string_type);
        for c in constraints {
            if let Some(mut p) = PerVisibleAlphabetConstraints::try_new(c, string_type)? {
                permitted_alphabet += &mut p
            }
        }
        permitted_alphabet.finalize();
        let alphabet_unicode = permitted_alphabet
            .charset_subsets()
            .iter()
            .map(|subset| match subset {
                CharsetSubset::Single(c) => format!("\"{}\"", c.escape_unicode()),
                // ITU-T Rec. X.680 (07/2002) 47.4.1, E.2.2.2. range endpoints are inclusive
                CharsetSubset::Range { from, to } => format!(
                    "\"{}..={}\"",
                    from.map_or(String::from(""), |c| format!("{}", c.escape_unicode())),
                    to.map_or(String::from(""), |c| format!("{}", c.escape_unicode()))
                ),
            })
            .collect::<Vec<_>>()
            .join(", ");
        Ok(if alphabet_unicode.is_empty() {
            TokenStream::new()
        } else {
            let alphabet_ts: TokenStream = alphabet_unicode
                .parse() // turn the text into *tokens*
                .expect("internal error: cannot parse generated unicode list");
            quote!(from(#alphabet_ts))
        })
    }

    pub(crate) fn format_enum_members(
        &self,
        enumerated: &Enumerated,
    ) -> Result<TokenStream, GeneratorError> {
        let first_extension_index = enumerated.extensible;
        let enumerals = enumerated
            .members
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let name = self.to_rust_enum_identifier(&e.name);
                let index = Literal::i128_unsuffixed(e.index);
                let extension_annotation = if i >= first_extension_index.unwrap_or(usize::MAX) {
                    quote!(extension_addition)
                } else {
                    TokenStream::new()
                };
                let identifier_annotation = if name != e.name {
                    let name = &e.name;
                    quote!(identifier = #name)
                } else {
                    TokenStream::new()
                };
                self.join_annotations(
                    vec![extension_annotation, identifier_annotation],
                    false,
                    false,
                )
                .map(|annotations| {
                    quote!(
                        #annotations
                        #name = #index,
                    )
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(quote!(#(#enumerals)*))
    }

    pub(crate) fn format_tag(
        &self,
        tag: Option<&AsnTag>,
        fallback_to_automatic: bool,
    ) -> TokenStream {
        if let Some(tag) = tag {
            let class = match tag.tag_class {
                TagClass::Universal => quote!(universal),
                TagClass::Application => quote!(application),
                TagClass::Private => quote!(private),
                TagClass::ContextSpecific => quote!(context),
            };
            let id = Literal::u64_unsuffixed(tag.id);
            if tag.environment == TaggingEnvironment::Explicit {
                quote!(tag(explicit(#class, #id)))
            } else {
                quote!(tag(#class, #id))
            }
        } else if fallback_to_automatic {
            quote!(automatic_tags)
        } else {
            TokenStream::new()
        }
    }

    pub(crate) fn format_sequence_or_set_members(
        &self,
        sequence_or_set: &SequenceOrSet,
        parent_name: &str,
    ) -> Result<FormattedMembers, GeneratorError> {
        let first_extension_index = sequence_or_set.extensible;

        sequence_or_set.members.iter().enumerate().try_fold(
            FormattedMembers::default(),
            |mut acc, (i, m)| {
                let nested = if Self::needs_unnesting(&m.ty) {
                    Some(
                        self.generate_tld(ToplevelDefinition::Type(ToplevelTypeDefinition {
                            parameterization: None,
                            comments: INNER_TYPE_COMMENT.into(),
                            name: self.inner_name(&m.name, parent_name).to_string(),
                            ty: m.ty.clone(),
                            tag: None,
                            module_header: None,
                        })),
                    )
                    .transpose()
                } else {
                    Ok(None)
                };
                let extension_annotation = if i >= first_extension_index.unwrap_or(usize::MAX)
                    && m.name.starts_with(INTERNAL_EXTENSION_GROUP_NAME_PREFIX)
                {
                    quote!(extension_addition_group)
                } else if i >= first_extension_index.unwrap_or(usize::MAX) {
                    quote!(extension_addition)
                } else {
                    TokenStream::new()
                };
                self.format_sequence_member(m, parent_name, extension_annotation)
                    .and_then(|(declaration, name_type)| {
                        nested.map(|n| (declaration, name_type, n))
                    })
                    .map(|(declaration, name_type, nested)| {
                        acc.struct_body.append_all([declaration, quote!(, )]);
                        acc.name_types.push(name_type);
                        if let Some(n) = nested {
                            acc.nested_anonymous_types.push(n);
                        }
                        acc
                    })
            },
        )
    }

    pub(crate) fn format_sequence_member(
        &self,
        member: &SequenceOrSetMember,
        parent_name: &str,
        extension_annotation: TokenStream,
    ) -> Result<(TokenStream, NameType), GeneratorError> {
        let name = self.to_rust_snake_case(&member.name);
        let default_annotation = member
            .optionality
            .default()
            .map(|_| {
                let default_fn = self.default_method_name(parent_name, &member.name);
                quote!(default = #default_fn)
            })
            .unwrap_or_default();
        let FormattedMemberOrOption {
            mut formatted_type_name,
            annotations,
        } = self.format_member_or_option(
            member,
            parent_name,
            &name,
            extension_annotation,
            Some(default_annotation),
        )?;
        if (member.optionality == Optionality::Optional)
            || member
                .name
                .starts_with(INTERNAL_EXTENSION_GROUP_NAME_PREFIX)
        {
            formatted_type_name = quote!(Option<#formatted_type_name>);
        }
        Ok((
            quote! {
                #annotations
                pub #name: #formatted_type_name
            },
            NameType {
                name,
                typ: formatted_type_name,
            },
        ))
    }

    pub(crate) fn format_choice_options(
        &self,
        choice: &Choice,
        parent_name: &str,
    ) -> Result<FormattedOptions, GeneratorError> {
        let first_extension_index = choice.extensible;
        choice.options.iter().enumerate().try_fold(
            FormattedOptions::default(),
            |mut acc, (i, o)| {
                let nested = if Self::needs_unnesting(&o.ty) {
                    Some(
                        self.generate_tld(ToplevelDefinition::Type(ToplevelTypeDefinition {
                            parameterization: None,
                            comments: INNER_TYPE_COMMENT.into(),
                            name: self.inner_name(&o.name, parent_name).to_string(),
                            ty: o.ty.clone(),
                            tag: None,
                            module_header: None,
                        })),
                    )
                    .transpose()
                } else {
                    Ok(None)
                };
                let extension_annotation = if i >= first_extension_index.unwrap_or(usize::MAX)
                    && o.name.starts_with(INTERNAL_EXTENSION_GROUP_NAME_PREFIX)
                {
                    quote!(extension_addition_group)
                } else if i >= first_extension_index.unwrap_or(usize::MAX) {
                    quote!(extension_addition)
                } else {
                    TokenStream::new()
                };
                let name = self.to_rust_enum_identifier(&o.name);
                self.format_choice_option(name, o, parent_name, extension_annotation)
                    .and_then(|declaration| nested.map(|n| (declaration, n)))
                    .map(|(declaration, nested)| {
                        acc.enum_body.append_all(declaration);
                        if let Some(n) = nested {
                            acc.nested_anonymous_types.push(n);
                        }
                        acc
                    })
            },
        )
    }

    pub(crate) fn format_choice_option(
        &self,
        name: Ident,
        member: &ChoiceOption,
        parent_name: &str,
        extension_annotation: TokenStream,
    ) -> Result<TokenStream, GeneratorError> {
        let FormattedMemberOrOption {
            formatted_type_name,
            annotations,
        } = self.format_member_or_option(member, parent_name, &name, extension_annotation, None)?;
        Ok(quote! {
                #annotations
                #name(#formatted_type_name),
        })
    }

    fn format_member_or_option<M: MemberOrOption>(
        &self,
        member: &M,
        parent_name: &str,
        name: &Ident,
        extension_annotation: TokenStream,
        default_annotation: Option<TokenStream>,
    ) -> Result<FormattedMemberOrOption, GeneratorError> {
        let (mut all_constraints, mut formatted_type_name) = self.constraints_and_type_name(
            member.ty(),
            member.name(),
            parent_name,
            member.is_recursive(),
        )?;
        if Self::needs_unnesting(member.ty()) {
            formatted_type_name = self
                .inner_name(member.name(), parent_name)
                .to_token_stream();
            if member.is_recursive() {
                formatted_type_name = boxed_type(formatted_type_name);
            }
            // All constraints are applied on the delegate type
            all_constraints = Vec::new();
        } else {
            all_constraints.append(&mut member.constraints().to_owned());
        }
        let range_annotations = if let ASN1Type::CharacterString(c_string) = member.ty() {
            // ITU-T X.691 clause 30.1, 30.6: Known-multiplier character strings types
            match c_string.ty {
                // 30.1: Known-multiplier character string types
                CharacterStringType::NumericString
                | CharacterStringType::PrintableString
                | CharacterStringType::VisibleString
                | CharacterStringType::IA5String
                | CharacterStringType::BMPString
                | CharacterStringType::UniversalString => {
                    self.format_range_annotations(false, &all_constraints)?
                }
                // 30.6: Non-known-multiplier character string types
                _ => TokenStream::new(),
            }
        } else {
            self.format_range_annotations(
                matches!(member.ty(), ASN1Type::Integer(_)),
                &all_constraints,
            )?
        };
        let alphabet_annotations = if let ASN1Type::CharacterString(c_string) = member.ty() {
            self.format_alphabet_annotations(c_string.ty, &all_constraints)?
        } else {
            TokenStream::new()
        };
        let mut annotation_items = vec![
            extension_annotation,
            range_annotations,
            alphabet_annotations,
            self.format_tag(member.tag(), false),
        ];
        if let Some(default) = default_annotation {
            annotation_items.push(default);
        }
        if name != member.name()
            || member
                .name()
                .starts_with(INTERNAL_EXTENSION_GROUP_NAME_PREFIX)
        {
            annotation_items.push(self.format_identifier_annotation(
                member.name(),
                "",
                member.ty(),
            ));
        }
        let annotations = self.join_annotations(annotation_items, false, false)?;
        Ok(FormattedMemberOrOption {
            formatted_type_name,
            annotations,
        })
    }

    pub(crate) fn constraints_and_type_name(
        &self,
        ty: &ASN1Type,
        name: &str,
        parent_name: &str,
        is_recursive: bool,
    ) -> Result<(Vec<Constraint>, TokenStream), GeneratorError> {
        Ok(match ty {
            ASN1Type::Null => (vec![], quote!(())),
            ASN1Type::Boolean(b) => (b.constraints.clone(), quote!(bool)),
            ASN1Type::Integer(i) => {
                let per_constraints = per_visible_range_constraints(true, &i.constraints)?;
                (
                    i.constraints.clone(),
                    self.int_type_token(
                        per_constraints.min(),
                        per_constraints.max(),
                        per_constraints.is_extensible(),
                    )
                    .to_token_stream(),
                )
            }
            ASN1Type::Real(_) => (vec![], quote!(f64)),
            ASN1Type::ObjectIdentifier(o) => (o.constraints.clone(), quote!(ObjectIdentifier)),
            ASN1Type::BitString(b) => (b.constraints.clone(), quote!(BitString)),
            ASN1Type::OctetString(o) => (o.constraints.clone(), quote!(OctetString)),
            ASN1Type::GeneralizedTime(o) => (o.constraints.clone(), quote!(GeneralizedTime)),
            ASN1Type::UTCTime(o) => (o.constraints.clone(), quote!(UtcTime)),
            ASN1Type::Time(_) => {
                return Err(GeneratorError {
                    details: "rasn does not support TIME types yet!".into(),
                    top_level_declaration: None,
                    kind: GeneratorErrorType::NotYetInplemented,
                })
            }
            ASN1Type::CharacterString(c) => (c.constraints.clone(), self.string_type(&c.ty)?),
            ASN1Type::Enumerated(_)
            | ASN1Type::Choice(_)
            | ASN1Type::Sequence(_)
            | ASN1Type::Set(_) => {
                let mut tokenized = self.inner_name(name, parent_name).to_token_stream();
                if is_recursive {
                    tokenized = boxed_type(tokenized);
                }
                (vec![], tokenized)
            }
            ASN1Type::SequenceOf(s) => {
                let (_, inner_type) = self.constraints_and_type_name(
                    &s.element_type,
                    name,
                    parent_name,
                    s.is_recursive,
                )?;
                (s.constraints().clone(), quote!(SequenceOf<#inner_type>))
            }
            ASN1Type::SetOf(s) => {
                let (_, inner_type) = self.constraints_and_type_name(
                    &s.element_type,
                    name,
                    parent_name,
                    s.is_recursive,
                )?;
                (s.constraints().clone(), quote!(SetOf<#inner_type>))
            }
            ASN1Type::ElsewhereDeclaredType(e) => {
                let mut tokenized = self.to_rust_qualified_type(e.module.as_deref(), &e.identifier);
                if is_recursive {
                    tokenized = boxed_type(tokenized);
                };
                (e.constraints.clone(), tokenized)
            }
            ASN1Type::ObjectClassField(_) | ASN1Type::EmbeddedPdv | ASN1Type::External => {
                (vec![], quote!(Any))
            }
            ASN1Type::ChoiceSelectionType(_) => unreachable!(),
        })
    }

    pub(crate) fn string_type(
        &self,
        c_type: &CharacterStringType,
    ) -> Result<TokenStream, GeneratorError> {
        match c_type {
            CharacterStringType::NumericString => Ok(quote!(NumericString)),
            CharacterStringType::VisibleString => Ok(quote!(VisibleString)),
            CharacterStringType::IA5String => Ok(quote!(Ia5String)),
            CharacterStringType::TeletexString => Ok(quote!(TeletexString)),
            CharacterStringType::VideotexString => Err(GeneratorError {
                kind: GeneratorErrorType::NotYetInplemented,
                details: "VideotexString is currently unsupported!".into(),
                top_level_declaration: None,
            }),
            CharacterStringType::GraphicString => Ok(quote!(GraphicString)),
            CharacterStringType::GeneralString => Ok(quote!(GeneralString)),
            CharacterStringType::UniversalString => Err(GeneratorError {
                kind: GeneratorErrorType::NotYetInplemented,
                details: "UniversalString is currently unsupported!".into(),
                top_level_declaration: None,
            }),
            CharacterStringType::UTF8String => Ok(quote!(Utf8String)),
            CharacterStringType::BMPString => Ok(quote!(BmpString)),
            CharacterStringType::PrintableString => Ok(quote!(PrintableString)),
        }
    }

    pub(crate) fn join_annotations(
        &self,
        elements: Vec<TokenStream>,
        needs_copy: bool,
        is_type_annotation: bool,
    ) -> Result<TokenStream, GeneratorError> {
        let mut not_empty_exprs = elements.into_iter().filter(|ts| !ts.is_empty());
        let custom_and_required = self.required_annotations(needs_copy)?;
        let annotations = if let Some(mut annotations) = not_empty_exprs.next() {
            for elem in not_empty_exprs {
                annotations.append(Punct::new(',', Spacing::Alone));
                annotations.append_all(elem);
            }
            quote!(#[rasn(#annotations)])
        } else {
            quote!()
        };
        if is_type_annotation {
            Ok(quote!(#(#custom_and_required)* #annotations))
        } else {
            Ok(annotations)
        }
    }

    pub(crate) fn default_method_name(&self, parent_name: &str, field_name: &str) -> String {
        // Ensure parent_name is treated as a Rust identifier by converting to title case first
        // This removes hyphens properly (Q-OffsetRange -> QOffsetRange -> qoffset_range)
        // rather than replacing them with underscores (Q-OffsetRange -> Q_OffsetRange -> q_offset_range)
        let rust_parent = self.to_rust_title_case(parent_name).to_string();
        format!(
            "{}_{}_default",
            self.to_rust_snake_case(&rust_parent),
            self.to_rust_snake_case(field_name)
        )
    }

    pub(crate) fn format_default_methods(
        &self,
        members: &Vec<SequenceOrSetMember>,
        parent_name: &str,
    ) -> Result<TokenStream, GeneratorError> {
        let mut output = TokenStream::new();
        for member in members {
            if let Some(value) = member.optionality.default() {
                let val = self.value_to_tokens(
                    value,
                    Some(&self.to_rust_title_case(&self.type_to_tokens(&member.ty)?.to_string())),
                )?;
                let ty = self.type_to_tokens(&member.ty)?;
                let method_name =
                    TokenStream::from_str(&self.default_method_name(parent_name, &member.name))?;
                output.append_all(quote! {
                    fn #method_name() -> #ty {
                        #val
                    }
                });
            }
        }
        Ok(output)
    }

    pub(crate) fn type_to_tokens(&self, ty: &ASN1Type) -> Result<TokenStream, GeneratorError> {
        match ty {
            ASN1Type::Null => Ok(quote!(())),
            ASN1Type::Boolean(_) => Ok(quote!(bool)),
            ASN1Type::Integer(i) => Ok(i.int_type().to_token_stream()),
            ASN1Type::Real(_) => Ok(quote!(f64)),
            ASN1Type::BitString(_) => Ok(quote!(BitString)),
            ASN1Type::OctetString(_) => Ok(quote!(OctetString)),
            ASN1Type::CharacterString(CharacterString { ty, .. }) => self.string_type(ty),
            ASN1Type::Enumerated(_) => Err(error!(
                NotYetInplemented,
                "Enumerated values are currently unsupported!"
            )),
            ASN1Type::Choice(_) => Err(error!(
                NotYetInplemented,
                "Choice values are currently unsupported!"
            )),
            ASN1Type::Sequence(_) => Err(error!(
                NotYetInplemented,
                "Sequence values are currently unsupported!"
            )),
            ASN1Type::SetOf(so) | ASN1Type::SequenceOf(so) => {
                let inner = self.type_to_tokens(&so.element_type)?;
                Ok(quote!(SequenceOf<#inner>))
            }
            ASN1Type::ObjectIdentifier(_) => Err(error!(
                NotYetInplemented,
                "Object Identifier values are currently unsupported!"
            )),
            ASN1Type::Set(_) => Err(error!(
                NotYetInplemented,
                "Set values are currently unsupported!"
            )),
            ASN1Type::ElsewhereDeclaredType(e) => {
                Ok(self.to_rust_qualified_type(e.module.as_deref(), &e.identifier))
            }
            ASN1Type::ObjectClassField(_) => Err(error!(
                NotYetInplemented,
                "Object class field types are currently unsupported!"
            )),
            ASN1Type::Time(_) => Err(error!(
                NotYetInplemented,
                "Time values are currently unsupported!"
            )),
            ASN1Type::GeneralizedTime(_) => Ok(quote!(GeneralizedTime)),
            ASN1Type::UTCTime(_) => Ok(quote!(UtcTime)),
            ASN1Type::EmbeddedPdv | ASN1Type::External => Ok(quote!(Any)),
            ASN1Type::ChoiceSelectionType(c) => {
                let choice = self.to_rust_title_case(&c.choice_name);
                let option = self.to_rust_enum_identifier(&c.selected_option);
                Ok(quote!(#choice::#option))
            }
        }
    }

    pub(crate) fn value_to_tokens(
        &self,
        value: &ASN1Value,
        type_name: Option<&TokenStream>,
    ) -> Result<TokenStream, GeneratorError> {
        match value {
            ASN1Value::All => Err(error!(
                NotYetInplemented,
                "rasn does not support ALL values."
            )),
            ASN1Value::Null => Ok(quote!(())),
            ASN1Value::Choice {
                type_name: tn,
                variant_name: i,
                inner_value: v,
            } => {
                let rust_ty_name = tn
            .as_ref()
            .map(|t| if t.starts_with(INTERNAL_NESTED_TYPE_NAME_PREFIX) {
                let split: Vec<&str> = t.split('$').collect();
                if split.len() != 3 {
                    Err(GeneratorError {
                        details: format!("Expected three parts in an internal nested choice name, found {split:?}"),
                        ..Default::default()
                    })
                } else {
                    Ok(self.inner_name(split[1], split[2]).to_token_stream())
                }
            } else {
                Ok(self.to_rust_title_case(t))
            }).transpose()?;
                if let Some(ty_n) = rust_ty_name.as_ref().or(type_name) {
                    let option = self.to_rust_enum_identifier(i);
                    let inner = self.value_to_tokens(v, None)?;
                    Ok(quote!(#ty_n::#option(#inner)))
                } else {
                    Err(error!(
                        Unidentified,
                        "A type name is needed to stringify choice value {:?}", value
                    ))
                }
            }
            ASN1Value::OctetString(o) => {
                let bytes = o.iter().map(|byte| Literal::u8_unsuffixed(*byte));
                Ok(quote!(<OctetString as From<&'static [u8]>>::from(&[#(#bytes),*])))
            }
            ASN1Value::SequenceOrSet(_) => Err(error!(
                Unidentified,
                "Unexpectedly encountered unlinked struct-like ASN1 value!"
            )),
            ASN1Value::LinkedStructLikeValue(fields) => {
                if let Some(ty_n) = type_name {
                    let tokenized_fields = fields
                        .iter()
                        .map(|(_, ty, val)| {
                            self.value_to_tokens(val.value(), self.type_to_tokens(ty).ok().as_ref())
                        })
                        .collect::<Result<Vec<TokenStream>, _>>()?;
                    Ok(quote!(#ty_n ::new(#(#tokenized_fields),*)))
                } else {
                    Err(error!(
                        Unidentified,
                        "A type name is needed to stringify sequence value {:?}", value
                    ))
                }
            }
            ASN1Value::Boolean(b) => Ok(b.to_token_stream()),
            ASN1Value::Integer(i) => Ok(Literal::i128_unsuffixed(*i).to_token_stream()),
            ASN1Value::String(s) => Ok(s.to_token_stream()),
            ASN1Value::Real(r) => Ok(r.to_token_stream()),
            ASN1Value::BitStringNamedBits(_) => Err(GeneratorError {
                top_level_declaration: None,
                details: "Named bits should be resolved by this point!".into(),
                kind: crate::prelude::GeneratorErrorType::Unidentified,
            }),
            ASN1Value::BitString(b) => {
                let bits = b.iter().map(|bit| bit.to_token_stream());
                Ok(quote!([#(#bits),*].into_iter().collect()))
            }
            ASN1Value::EnumeratedValue {
                enumerated,
                enumerable,
            } => {
                let enum_name = self.to_rust_title_case(enumerated);
                let enumerable_id = self.to_rust_enum_identifier(enumerable);
                Ok(quote!(#enum_name::#enumerable_id))
            }
            ASN1Value::LinkedElsewhereDefinedValue { identifier: e, .. }
            | ASN1Value::ElsewhereDeclaredValue { identifier: e, .. } => {
                Ok(self.to_rust_const_case(e).to_token_stream())
            }
            ASN1Value::ObjectIdentifier(oid) => self.format_oid(oid),
            ASN1Value::Time(t) => match type_name {
                Some(time_type) => Ok(quote!(#t.parse::<#time_type>().unwrap())),
                None => Ok(quote!(#t.parse::<_>().unwrap())),
            },
            ASN1Value::LinkedArrayLikeValue(seq) => {
                let elems = seq
                    .iter()
                    .map(|v| self.value_to_tokens(v, None))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(quote!(alloc::vec![#(#elems),*]))
            }
            ASN1Value::LinkedNestedValue { supertypes, value } => {
                fn nester(generator: &Rasn, s: TokenStream, mut types: Vec<String>) -> TokenStream {
                    match types.pop() {
                        Some(t) => {
                            let ident = generator.to_rust_title_case(&t);
                            nester(generator, quote!(#ident(#s)), types)
                        }
                        None => s,
                    }
                }
                Ok(nester(
                    self,
                    self.value_to_tokens(value, type_name)?,
                    supertypes.clone(),
                ))
            }
            ASN1Value::LinkedIntValue {
                integer_type,
                value,
            } => match integer_type {
                IntegerType::Unbounded => {
                    // Needs suffixed literal in case it is too large for an i32, which is what
                    // Rust infers by default.
                    let val = Literal::i128_suffixed(*value);
                    Ok(quote!(Integer::from(#val)))
                }
                IntegerType::Int8 => Ok(Literal::i8_suffixed(*value as i8).to_token_stream()),
                IntegerType::Uint8 => Ok(Literal::u8_suffixed(*value as u8).to_token_stream()),
                IntegerType::Int16 => Ok(Literal::i16_suffixed(*value as i16).to_token_stream()),
                IntegerType::Uint16 => Ok(Literal::u16_suffixed(*value as u16).to_token_stream()),
                IntegerType::Int32 => Ok(Literal::i32_suffixed(*value as i32).to_token_stream()),
                IntegerType::Uint32 => Ok(Literal::u32_suffixed(*value as u32).to_token_stream()),
                IntegerType::Int64 => Ok(Literal::i64_suffixed(*value as i64).to_token_stream()),
                IntegerType::Uint64 => Ok(Literal::u64_suffixed(*value as u64).to_token_stream()),
            },
            ASN1Value::LinkedCharStringValue(string_type, value) => {
                let val = value.to_token_stream();
                match string_type {
                    CharacterStringType::NumericString => {
                        Ok(quote!(NumericString::try_from(#val).unwrap()))
                    }
                    CharacterStringType::VisibleString => {
                        Ok(quote!(VisibleString::try_from(#val).unwrap()))
                    }
                    CharacterStringType::IA5String => {
                        Ok(quote!(Ia5String::try_from(#val).unwrap()))
                    }
                    CharacterStringType::UTF8String => Ok(quote!(String::from(#val))),
                    CharacterStringType::BMPString => {
                        Ok(quote!(BmpString::try_from(#val).unwrap()))
                    }
                    CharacterStringType::PrintableString => {
                        Ok(quote!(PrintableString::try_from(#val).unwrap()))
                    }
                    CharacterStringType::GeneralString => {
                        Ok(quote!(GeneralString::try_from(String::from(#val)).unwrap()))
                    }
                    CharacterStringType::GraphicString => {
                        Ok(quote!(GraphicString::try_from(String::from(#val)).unwrap()))
                    }
                    CharacterStringType::VideotexString
                    | CharacterStringType::UniversalString
                    | CharacterStringType::TeletexString => Err(GeneratorError::new(
                        None,
                        &format!("{string_type:?} values are currently unsupported!"),
                        GeneratorErrorType::NotYetInplemented,
                    )),
                }
            }
        }
    }

    pub(crate) fn needs_unnesting(ty: &ASN1Type) -> bool {
        match ty {
            ASN1Type::Enumerated(_)
            | ASN1Type::Choice(_)
            | ASN1Type::Sequence(_)
            | ASN1Type::Set(_) => true,
            ASN1Type::SequenceOf(SequenceOrSetOf {
                element_type,
                element_tag,
                ..
            })
            | ASN1Type::SetOf(SequenceOrSetOf {
                element_type,
                element_tag,
                ..
            }) => {
                Self::needs_unnesting(element_type)
                    || element_type
                        .constraints()
                        .is_some_and(|c| c.is_empty().not())
                    || element_tag.is_some()
            }
            _ => false,
        }
    }

    pub(crate) fn format_oid(
        &self,
        oid: &ObjectIdentifierValue,
    ) -> Result<TokenStream, GeneratorError> {
        let arc_to_u32 = |id| {
            u32::try_from(id)
                .map(|arc| arc.to_token_stream())
                .map_err(|_| GeneratorError {
                    top_level_declaration: None,
                    details: "OID arc out of u32 range".into(),
                    kind: GeneratorErrorType::Unsupported,
                })
        };

        let root = match oid.0.first().as_ref() {
            Some(arc) if arc.name == Some("itu-t".into()) || arc.number == Some(0) => Some(0u8),
            Some(arc) if arc.name == Some("iso".into()) || arc.number == Some(1) => Some(1u8),
            _ => None,
        };
        let resolved_well_known_arcs = oid
            .0
            .clone()
            .into_iter()
            .map(|mut arc| {
                if arc.number.is_none() {
                    arc.number = ObjectIdentifierArc::well_known(arc.name.as_ref(), root);
                }
                arc
            })
            .collect::<Vec<_>>();
        let contains_reference = resolved_well_known_arcs
            .iter()
            .any(|arc| arc.number.is_none());
        if contains_reference {
            let mut concatenated = Vec::new();
            let mut arcs = Vec::new();
            for arc in resolved_well_known_arcs.iter() {
                match (&arc.name, arc.number) {
                    (_, Some(n)) => arcs.push(arc_to_u32(n)?),
                    (Some(n), None) => {
                        if !arcs.is_empty() {
                            concatenated.push(quote!(&[#(#arcs),*]));
                        }
                        arcs = Vec::new();
                        let name = self.to_rust_const_case(n);
                        concatenated.push(quote!(&***#name));
                    }
                    _ => unreachable!(
                        "Lexer only parses OID arcs with at least a name or a numeral!"
                    ),
                }
            }
            if !arcs.is_empty() {
                concatenated.push(quote!(&[#(#arcs),*]));
            }
            Ok(quote!(Oid::new(&[#(#concatenated),*].concat()).unwrap().to_owned()))
        } else {
            let arcs = resolved_well_known_arcs
                .iter()
                .filter_map(|arc| arc.number.map(arc_to_u32))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(quote!(Oid::const_new(&[#(#arcs),*]).to_owned()))
        }
    }

    pub(crate) fn format_new_impl(
        &self,
        name: &TokenStream,
        name_types: Vec<NameType>,
    ) -> TokenStream {
        let args = name_types.iter().map(|nt| {
            let name = &nt.name;
            let ty = &nt.typ;
            quote!(#name: #ty)
        });
        let instance = name_types.iter().map(|nt| &nt.name);
        quote! {
            impl #name {
                pub fn new(#(#args),*) -> Self {
                    Self { #(#instance),* }
                }
            }
        }
    }

    pub(crate) fn format_default_impl(
        &self,
        name: &str,
        members: &[SequenceOrSetMember],
    ) -> TokenStream {
        if !members.iter().all(|m| m.optionality.default().is_some()) {
            // All members must have a DEFAULT.
            return TokenStream::new();
        };

        let name_ident = self.to_rust_title_case(name);
        let field_inits = members.iter().map(|m| {
            let field_name = self.to_rust_snake_case(&m.name);
            let def_method_name =
                Ident::new(&self.default_method_name(name, &m.name), Span::call_site());
            quote!( #field_name: #def_method_name() )
        });

        quote! {
            impl std::default::Default for #name_ident {
                fn default() -> Self {
                    Self { #(#field_inits),* }
                }
            }
        }
    }

    pub(crate) fn format_sequence_or_set_of_item_type(
        &self,
        ty: &ASN1Type,
        first_item: Option<&ASN1Value>,
    ) -> Result<TokenStream, GeneratorError> {
        if ty.is_builtin_type() {
            match ty {
                ASN1Type::Null => Ok(quote!(())),
                ASN1Type::Boolean(_) => Ok(quote!(bool)),
                ASN1Type::Integer(_) => {
                    match first_item {
                        Some(ASN1Value::LinkedIntValue { integer_type, .. }) => {
                            Ok(integer_type.to_token_stream())
                        }
                        _ => Ok(quote!(Integer)), // best effort
                    }
                }
                ASN1Type::BitString(_) => Ok(quote!(BitString)),
                ASN1Type::OctetString(_) => Ok(quote!(OctetString)),
                ASN1Type::GeneralizedTime(_) => Ok(quote!(GeneralizedTime)),
                ASN1Type::UTCTime(_) => Ok(quote!(UtcTime)),
                ASN1Type::ObjectIdentifier(_) => Ok(quote!(ObjectIdentifier)),
                ASN1Type::CharacterString(cs) => match cs.ty {
                    CharacterStringType::NumericString => Ok(quote!(NumericString)),
                    CharacterStringType::VisibleString => Ok(quote!(VisibleString)),
                    CharacterStringType::IA5String => Ok(quote!(IA5String)),
                    CharacterStringType::UTF8String => Ok(quote!(UTF8String)),
                    CharacterStringType::BMPString => Ok(quote!(BMPString)),
                    CharacterStringType::PrintableString => Ok(quote!(PrintableString)),
                    CharacterStringType::GeneralString => Ok(quote!(GeneralString)),
                    CharacterStringType::GraphicString => Ok(quote!(GraphicString)),
                    CharacterStringType::VideotexString
                    | CharacterStringType::UniversalString
                    | CharacterStringType::TeletexString => Err(GeneratorError::new(
                        None,
                        &format!("{:?} values are currently unsupported!", cs.ty),
                        GeneratorErrorType::NotYetInplemented,
                    )),
                },
                _ => Ok(self.to_rust_title_case(&ty.as_str())),
            }
        } else {
            Ok(self.to_rust_title_case(&ty.as_str()))
        }
    }

    /// Resolves the custom syntax declared in an information object class' WITH SYNTAX clause
    pub(crate) fn resolve_standard_syntax(
        &self,
        class: &ObjectClassDefn,
        application: &[InformationObjectField],
    ) -> Result<(ASN1Value, Vec<(usize, ASN1Type)>), GeneratorError> {
        let mut key = None;
        let mut field_index_map = Vec::<(usize, ASN1Type)>::new();

        let key_index = class
            .fields
            .iter()
            .enumerate()
            .find_map(|(i, f)| f.is_unique.then_some(i))
            .ok_or_else(|| GeneratorError {
                details: format!("Could not find key for class {class:?}"),
                kind: GeneratorErrorType::MissingClassKey,
                ..Default::default()
            })?;

        let mut appl_iter = application.iter().enumerate();
        'syntax_matching: for class_field in &class.fields {
            if let Some((index, field)) = appl_iter.next() {
                if class_field.identifier.identifier() == field.identifier() {
                    match field {
                        InformationObjectField::TypeField(f) => {
                            field_index_map.push((index, f.ty.clone()));
                        }
                        InformationObjectField::FixedValueField(f) => {
                            if index == key_index {
                                key = Some(f.value.clone());
                            }
                        }
                        InformationObjectField::ObjectSetField(_) => todo!(),
                    }
                } else if class_field.optionality == Optionality::Required {
                    return Err(GeneratorError {
                        top_level_declaration: None,
                        details: "Syntax mismatch while resolving information object.".to_string(),
                        kind: GeneratorErrorType::SyntaxMismatch,
                    });
                } else {
                    continue 'syntax_matching;
                }
            }
        }
        field_index_map.sort_by(|&(a, _), &(b, _)| a.cmp(&b));
        let types = field_index_map.into_iter().collect();
        match key {
            Some(k) => Ok((k, types)),
            None => Err(GeneratorError {
                top_level_declaration: None,
                details: "Could not find class key!".into(),
                kind: GeneratorErrorType::MissingClassKey,
            }),
        }
    }

    const REQUIRED_DERIVES: [&'static str; 7] = [
        "Debug",
        "AsnType",
        "Metadata",
        "Encode",
        "Decode",
        "PartialEq",
        "Clone",
    ];
    const COPY_DERIVE: &str = "Copy";
    const RUST_KEYWORDS: [&'static str; 53] = [
        "as",
        "break",
        "const",
        "continue",
        "crate",
        "else",
        "enum",
        "extern",
        "false",
        "fn",
        "for",
        "if",
        "impl",
        "in",
        "let",
        "loop",
        "match",
        "mod",
        "move",
        "mut",
        "pub",
        "ref",
        "return",
        "self",
        "Self",
        "static",
        "struct",
        "super",
        "trait",
        "true",
        "type",
        "unsafe",
        "use",
        "where",
        "while",
        "async",
        "await",
        "dyn",
        "abstract",
        "become",
        "box",
        "do",
        "final",
        "macro",
        "override",
        "priv",
        "typeof",
        "unsized",
        "virtual",
        "yield",
        "try",
        "union",
        "macro_rules",
    ];

    pub(crate) fn to_rust_snake_case(&self, input: &str) -> Ident {
        let input = input.replace('-', "_");
        let mut lowercase = String::with_capacity(input.len());
        let mut prev_char: Option<char> = None;

        let peekable = &mut input.chars().peekable();
        while let Some(c) = peekable.next() {
            if c.is_lowercase() || c == '_' || c.is_numeric() {
                lowercase.push(c);
            } else {
                // Before adding an uppercase character (converted to lowercase),
                // insert underscore if:
                // 1. Previous character was lowercase, OR
                // 2. Previous character was numeric, OR
                // 3. Previous character was uppercase AND next character is lowercase
                //    (meaning this uppercase ends a sequence and starts a new word)
                if let Some(prev) = prev_char {
                    if prev.is_lowercase()
                        || prev.is_numeric()
                        || (prev.is_uppercase()
                            && peekable.peek().is_some_and(|next| next.is_lowercase()))
                    {
                        lowercase.push('_');
                    }
                }
                lowercase.push(c.to_ascii_lowercase());
            }
            prev_char = Some(c);
        }
        let name = if Self::RUST_KEYWORDS.contains(&lowercase.as_str()) {
            String::from("r_") + &lowercase
        } else {
            lowercase
        };
        Ident::new(&name, Span::call_site())
    }

    pub(crate) fn to_rust_const_case(&self, input: &str) -> Ident {
        Ident::new(
            &self.to_rust_snake_case(input).to_string().to_uppercase(),
            Span::call_site(),
        )
    }

    pub(crate) fn to_rust_enum_identifier(&self, input: &str) -> Ident {
        let mut formatted = format_ident!("{}", input.replace('-', "_"));
        if Self::RUST_KEYWORDS.contains(&input) {
            formatted = format_ident!("R_{formatted}");
        }
        formatted
    }

    pub(crate) fn to_rust_title_case(&self, input: &str) -> TokenStream {
        let mut input = input.replace('-', "_");
        let input = input.drain(..).fold(String::new(), |mut acc, c| {
            if acc.is_empty() && c.is_lowercase() {
                acc.push(c.to_ascii_uppercase());
            } else if acc.ends_with('_') {
                acc.pop();
                acc.push(c.to_ascii_uppercase());
            } else {
                acc.push(c);
            }
            acc
        });
        let name = if Self::RUST_KEYWORDS.contains(&input.as_str()) {
            String::from("R_") + &input
        } else {
            input
        };
        TokenStream::from_str(&name).unwrap()
    }

    /// Generate a unique Rust title case name, appending a numeric suffix if the name was already generated.
    /// This prevents duplicate type definitions when multiple ASN.1 types map to the same Rust name.
    pub(crate) fn to_rust_title_case_unique(&self, input: &str) -> TokenStream {
        let base_name = self.to_rust_title_case(input).to_string();
        let mut names = self.generated_names.borrow_mut();

        let counter = names.entry(base_name.clone()).or_insert(0);
        *counter += 1;

        let unique_name = if *counter == 1 {
            base_name
        } else {
            format!("{}{}", base_name, counter)
        };

        TokenStream::from_str(&unique_name).unwrap()
    }

    /// Generate a unique constant name, appending a numeric suffix if the name was already generated.
    /// This prevents duplicate constant definitions (like _FIELDS arrays) when the same type appears multiple times.
    pub(crate) fn unique_const_name(&self, base_name: &str) -> proc_macro2::Ident {
        let mut const_names = self.generated_const_names.borrow_mut();

        let counter = const_names.entry(base_name.to_string()).or_insert(0);
        *counter += 1;

        let unique_name = if *counter == 1 {
            base_name.to_string()
        } else {
            format!("{}{}", base_name, counter)
        };

        format_ident!("{}", unique_name)
    }

    /// Generate a `TokenStream` containing a type identifier, optionally qualified by module.
    ///
    /// Module name is converted to snake case, and type name converted to title case.
    ///
    /// If qualified with a module, then path is `super::#module::#ty`, else it is just `#ty`.
    pub(crate) fn to_rust_qualified_type(&self, module: Option<&str>, ty: &str) -> TokenStream {
        let ty = self.to_rust_title_case(ty);
        if let Some(module) = module {
            let module = self.to_rust_snake_case(module).to_token_stream();
            quote!(super::#module::#ty)
        } else {
            ty
        }
    }

    pub(super) fn format_name_and_common_annotations(
        &self,
        tld: &ToplevelTypeDefinition,
    ) -> Result<(TokenStream, Vec<TokenStream>), GeneratorError> {
        let name = self.to_rust_title_case_unique(&tld.name);
        let mut annotations = vec![quote!(delegate), self.format_tag(tld.tag.as_ref(), false)];

        if name.to_string() != tld.name {
            annotations.push(self.format_identifier_annotation(&tld.name, &tld.comments, &tld.ty));
        }

        Ok((name, annotations))
    }

    fn required_annotations(&self, needs_copy: bool) -> Result<Vec<TokenStream>, GeneratorError> {
        let mut required_derives = Vec::new();
        for derive in Self::REQUIRED_DERIVES {
            if !self.derive_is_present(derive)? {
                required_derives.push(derive)
            }
        }
        if needs_copy && !self.derive_is_present(Self::COPY_DERIVE)? {
            required_derives.push(Self::COPY_DERIVE);
        }
        let mut custom_annotations = self
            .config
            .type_annotations
            .iter()
            .map(|s| TokenStream::from_str(s))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| GeneratorError {
                details: e.to_string(),
                ..Default::default()
            })?;
        if !required_derives.is_empty() {
            let derives = required_derives
                .into_iter()
                .map(TokenStream::from_str)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| GeneratorError {
                    details: e.to_string(),
                    ..Default::default()
                })?;
            custom_annotations.push(quote!(#[derive(#(#derives),*)]));
        };
        Ok(custom_annotations)
    }

    fn derive_is_present(&self, annotation: &str) -> Result<bool, GeneratorError> {
        let regex = regex::Regex::from_str(&format!(
            r#"#\[derive\([0-z \t,]*{annotation}[0-z \t,]*\)\]"#
        ))
        .map_err(|e| GeneratorError {
            details: e.to_string(),
            ..Default::default()
        })?;
        Ok(self
            .config
            .type_annotations
            .iter()
            .any(|s| regex.is_match(s)))
    }

    pub(super) fn type_mismatch_error<T>(
        &self,
        tld: ToplevelTypeDefinition,
        expected_type: &str,
    ) -> Result<T, GeneratorError> {
        Err(GeneratorError::new(
            Some(ToplevelDefinition::Type(tld)),
            &format!("Expected {expected_type} top-level declaration"),
            GeneratorErrorType::Asn1TypeMismatch,
        ))
    }

    /// Extracts metadata from an ASN.1 type definition (top-level)
    /// **This is the ONLY place you need to update when adding new metadata fields**
    pub(super) fn extract_type_metadata(&self, tld: &ToplevelTypeDefinition) -> TypeMetadataInfo {
        let name = tld.name.clone();
        // Top-level types are always required (never optional)
        self.extract_metadata_from_type(&name, &tld.ty, FieldOptionality::Required)
    }

    /// Helper to extract metadata from any ASN1Type
    /// Stops recursion at named type references (ElsewhereDeclaredType) to prevent cycles
    fn extract_metadata_from_type(
        &self,
        name: &str,
        ty: &ASN1Type,
        optionality: FieldOptionality,
    ) -> TypeMetadataInfo {
        let asn_type_name = match ty {
            ASN1Type::Null => "NULL".to_string(),
            ASN1Type::Boolean(_) => "BOOLEAN".to_string(),
            ASN1Type::Integer(_) => "INTEGER".to_string(),
            ASN1Type::Real(_) => "REAL".to_string(),
            ASN1Type::BitString(_) => "BIT STRING".to_string(),
            ASN1Type::OctetString(_) => "OCTET STRING".to_string(),
            ASN1Type::CharacterString(cs) => match cs.ty {
                CharacterStringType::NumericString => "NumericString",
                CharacterStringType::VisibleString => "VisibleString",
                CharacterStringType::IA5String => "IA5String",
                CharacterStringType::TeletexString => "TeletexString",
                CharacterStringType::VideotexString => "VideotexString",
                CharacterStringType::GraphicString => "GraphicString",
                CharacterStringType::GeneralString => "GeneralString",
                CharacterStringType::UniversalString => "UniversalString",
                CharacterStringType::UTF8String => "UTF8String",
                CharacterStringType::BMPString => "BMPString",
                CharacterStringType::PrintableString => "PrintableString",
            }
            .to_string(),
            ASN1Type::Enumerated(_) => "ENUMERATED".to_string(),
            ASN1Type::Choice(_) => "CHOICE".to_string(),
            ASN1Type::Sequence(_) => "SEQUENCE".to_string(),
            ASN1Type::Set(_) => "SET".to_string(),
            ASN1Type::SequenceOf(_) => "SEQUENCE OF".to_string(),
            ASN1Type::SetOf(_) => "SET OF".to_string(),
            ASN1Type::ObjectIdentifier(_) => "OBJECT IDENTIFIER".to_string(),
            ASN1Type::Time(_) => "TIME".to_string(),
            ASN1Type::GeneralizedTime(_) => "GeneralizedTime".to_string(),
            ASN1Type::UTCTime(_) => "UTCTime".to_string(),
            ASN1Type::ObjectClassField(_) => "OBJECT CLASS FIELD".to_string(),
            ASN1Type::ChoiceSelectionType(cs) => {
                format!("{}.{}", cs.choice_name, cs.selected_option)
            }
            ASN1Type::EmbeddedPdv => "EMBEDDED PDV".to_string(),
            ASN1Type::External => "EXTERNAL".to_string(),
            ASN1Type::ElsewhereDeclaredType(e) => {
                // This is a reference to another named type - don't recurse to prevent cycles
                // Just record the type name
                return TypeMetadataInfo {
                    name: name.to_string(),
                    identifier: Some(name.to_string()),
                    asn_type_name: e.identifier.clone(),
                    optionality,
                    is_extensible: false,
                    constraints: e.constraints.clone(),
                    fields: None,
                    is_recursive: false,
                    is_extension: false,
                    tag: None,
                    enumerated_variants: None,
                };
            }
        };

        let is_extensible = self.is_type_extensible(ty);

        // Extract constraints directly from the type - COMPREHENSIVE for all types
        let constraints = match ty {
            ASN1Type::Boolean(b) => b.constraints.clone(),
            ASN1Type::Integer(i) => i.constraints.clone(),
            ASN1Type::Real(r) => r.constraints.clone(),
            ASN1Type::BitString(b) => b.constraints.clone(),
            ASN1Type::OctetString(o) => o.constraints.clone(),
            ASN1Type::CharacterString(cs) => cs.constraints.clone(),
            ASN1Type::Enumerated(e) => e.constraints.clone(),
            ASN1Type::Choice(c) => c.constraints.clone(),
            ASN1Type::Sequence(s) | ASN1Type::Set(s) => s.constraints.clone(),
            ASN1Type::SequenceOf(s) | ASN1Type::SetOf(s) => s.constraints.clone(),
            ASN1Type::Time(t) => t.constraints.clone(),
            ASN1Type::GeneralizedTime(g) => g.constraints.clone(),
            ASN1Type::UTCTime(u) => u.constraints.clone(),
            ASN1Type::ObjectIdentifier(o) => o.constraints.clone(),
            ASN1Type::ObjectClassField(ocf) => ocf.constraints.clone(),
            // Types without constraints
            ASN1Type::Null => vec![],
            ASN1Type::ChoiceSelectionType(_) => vec![],
            ASN1Type::EmbeddedPdv => vec![],
            ASN1Type::External => vec![],
            ASN1Type::ElsewhereDeclaredType(_) => unreachable!("Handled above"),
        };

        // Extract field metadata for constructed types
        let fields = match ty {
            ASN1Type::Sequence(seq) => {
                Some(self.extract_sequence_fields(&seq.members, seq.extensible))
            }
            ASN1Type::Set(set) => Some(self.extract_sequence_fields(&set.members, set.extensible)),
            ASN1Type::Choice(choice) => {
                Some(self.extract_choice_fields(&choice.options, choice.extensible))
            }
            // For SEQUENCE OF/SET OF, extract element type metadata
            ASN1Type::SequenceOf(seq_of) | ASN1Type::SetOf(seq_of) => {
                let elem_meta = self.extract_metadata_from_type(
                    "element",
                    &seq_of.element_type,
                    FieldOptionality::Required,
                );
                Some(vec![elem_meta])
            }
            _ => None,
        };

        // Extract recursive flag from types that can be recursive
        let is_recursive = match ty {
            ASN1Type::SequenceOf(seq_of) | ASN1Type::SetOf(seq_of) => seq_of.is_recursive,
            ASN1Type::Choice(choice) => choice.options.iter().any(|opt| opt.is_recursive),
            ASN1Type::Sequence(seq) => seq.members.iter().any(
                |m| matches!(&m.ty, ASN1Type::SequenceOf(s) | ASN1Type::SetOf(s) if s.is_recursive),
            ),
            ASN1Type::Set(set) => set.members.iter().any(
                |m| matches!(&m.ty, ASN1Type::SequenceOf(s) | ASN1Type::SetOf(s) if s.is_recursive),
            ),
            _ => false,
        };

        // Extract enumerated variant information
        let enumerated_variants = match ty {
            ASN1Type::Enumerated(e) => {
                let identifiers: Vec<String> = e.members.iter().map(|m| m.name.clone()).collect();
                let discriminants: Vec<isize> =
                    e.members.iter().map(|m| m.index as isize).collect();
                Some((identifiers, discriminants))
            }
            _ => None,
        };

        TypeMetadataInfo {
            name: name.to_string(),
            identifier: Some(name.to_string()),
            asn_type_name,
            optionality,
            is_extensible,
            constraints,
            fields,
            is_recursive,
            is_extension: false, // Top-level types/nested types are not extensions by default
            tag: None, // Tag will be set by caller if this is a field/variant with explicit tag
            enumerated_variants,
        }
    }

    /// Extract metadata for SEQUENCE/SET fields
    fn extract_sequence_fields(
        &self,
        members: &[SequenceOrSetMember],
        extensible: Option<usize>,
    ) -> Vec<TypeMetadataInfo> {
        let ext_idx = extensible.unwrap_or(usize::MAX);
        members
            .iter()
            .enumerate()
            .map(|(idx, member)| {
                let optionality = match &member.optionality {
                    Optionality::Required => FieldOptionality::Required,
                    Optionality::Optional => FieldOptionality::Optional,
                    Optionality::Default(value) => {
                        FieldOptionality::Default(Box::new(value.clone()))
                    }
                };
                let mut meta =
                    self.extract_metadata_from_type(&member.name, &member.ty, optionality);
                meta.is_extension = idx >= ext_idx;
                meta.tag = member.tag.clone();
                meta
            })
            .collect()
    }

    /// Extract metadata for CHOICE options
    fn extract_choice_fields(
        &self,
        options: &[ChoiceOption],
        extensible: Option<usize>,
    ) -> Vec<TypeMetadataInfo> {
        let ext_idx = extensible.unwrap_or(usize::MAX);
        options
            .iter()
            .enumerate()
            .map(|(idx, option)| {
                // CHOICE options are not "optional" - one must be selected
                let mut meta = self.extract_metadata_from_type(
                    &option.name,
                    &option.ty,
                    FieldOptionality::Required,
                );
                meta.is_extension = idx >= ext_idx;
                meta.tag = option.tag.clone();
                meta
            })
            .collect()
    }

    fn is_type_extensible(&self, ty: &ASN1Type) -> bool {
        match ty {
            ASN1Type::Enumerated(e) => e.extensible.is_some(),
            ASN1Type::Choice(c) => c.extensible.is_some(),
            ASN1Type::Sequence(s) | ASN1Type::Set(s) => s.extensible.is_some(),
            _ => false,
        }
    }

    /// Formats tag value for metadata code generation
    /// Converts compiler AsnTag to runtime Tag literal value
    fn format_tag_value(&self, tag: &AsnTag) -> TokenStream {
        let class = match tag.tag_class {
            TagClass::Universal => quote!(rasn::types::Class::Universal),
            TagClass::Application => quote!(rasn::types::Class::Application),
            TagClass::ContextSpecific => quote!(rasn::types::Class::Context),
            TagClass::Private => quote!(rasn::types::Class::Private),
        };
        let value = tag.id as u32;
        quote! { rasn::types::Tag::new(#class, #value) }
    }

    /// Formats constraints for code generation
    /// Converts compiler Constraint types to runtime Constraint literals
    fn format_constraints(
        &self,
        type_name: &Ident,
        constraints: &[Constraint],
    ) -> Result<(TokenStream, TokenStream), GeneratorError> {
        if constraints.is_empty() {
            // Return empty const array for types with no constraints
            return Ok((quote!(), quote!(&[])));
        }

        // Sanitize type name for use in const identifiers (replace hyphens and special chars)
        let sanitized_name = type_name.to_string().replace(['-', '.'], "_");
        let base_const_name = format!("{}_CONSTRAINTS", sanitized_name.to_uppercase());
        let const_name = self.unique_const_name(&base_const_name);
        let mut constraint_entries = Vec::new();
        let mut additional_consts = Vec::new();

        for (idx, constraint) in constraints.iter().enumerate() {
            let (entry, extra_consts) =
                self.format_single_constraint(type_name, idx, constraint)?;
            if !entry.is_empty() {
                constraint_entries.push(entry);
                additional_consts.extend(extra_consts);
            }
        }

        if constraint_entries.is_empty() {
            return Ok((quote!(), quote!(&[])));
        }

        let const_def = quote! {
            #(#additional_consts)*

            const #const_name: &[rasn::types::Constraint] = &[
                #(#constraint_entries),*
            ];
        };

        // Return the const name (already a reference type &[Constraint], no need for &)
        Ok((const_def, quote!(#const_name)))
    }

    /// Formats a single constraint and returns (constraint_expr, additional_consts)
    fn format_single_constraint(
        &self,
        type_name: &Ident,
        idx: usize,
        constraint: &Constraint,
    ) -> Result<(TokenStream, Vec<TokenStream>), GeneratorError> {
        use crate::intermediate::constraints::*;

        match constraint {
            Constraint::Subtype(element_set) => {
                self.format_subtype_constraint(type_name, idx, element_set)
            }
            Constraint::Table(table) => self.format_table_constraint(type_name, idx, table),
            Constraint::Content(content) => self.format_content_constraint(type_name, idx, content),
            Constraint::Parameter(_) => {
                // Skip parameterized constraints
                Ok((quote!(), vec![]))
            }
        }
    }

    /// Formats a subtype constraint (most common constraint type)
    fn format_subtype_constraint(
        &self,
        type_name: &Ident,
        idx: usize,
        element_set: &crate::intermediate::constraints::ElementSetSpecs,
    ) -> Result<(TokenStream, Vec<TokenStream>), GeneratorError> {
        use crate::intermediate::constraints::*;

        let extensible = element_set.extensible;

        match &element_set.set {
            ElementOrSetOperation::Element(elem) => {
                self.format_subtype_element(type_name, idx, elem, extensible)
            }
            ElementOrSetOperation::SetOperation(set_op) => {
                use crate::intermediate::constraints::SetOperator;

                match &set_op.operator {
                    SetOperator::Intersection => {
                        // For intersection, we need to collect both constraints
                        // Get the base constraint
                        let (base_expr, mut base_consts) =
                            self.format_subtype_element(type_name, idx, &set_op.base, extensible)?;

                        // Get the operant constraint with incremented index to avoid name collisions
                        let (_operant_expr, operant_consts) = match set_op.operant.as_ref() {
                            ElementOrSetOperation::Element(elem) => {
                                self.format_subtype_element(type_name, idx + 1, elem, extensible)?
                            }
                            ElementOrSetOperation::SetOperation(nested_op) => {
                                // Recursively handle nested set operations
                                let (expr, nested_consts) = self.format_subtype_constraint(
                                    type_name,
                                    idx + 1,
                                    &ElementSetSpecs {
                                        set: ElementOrSetOperation::SetOperation(nested_op.clone()),
                                        extensible,
                                    },
                                )?;
                                (expr, nested_consts)
                            }
                        };

                        // Combine the constraints
                        base_consts.extend(operant_consts);

                        // Return both expressions as separate constraints
                        // We'll need to return them in a way that both get added to the constraints array
                        // For now, return the base and let the caller handle multiple constraints
                        Ok((base_expr, base_consts))
                    }
                    _ => {
                        // For union and except, just extract from base for now
                        let (base_expr, consts) =
                            self.format_subtype_element(type_name, idx, &set_op.base, extensible)?;
                        Ok((base_expr, consts))
                    }
                }
            }
        }
    }

    /// Formats a single subtype element
    fn format_subtype_element(
        &self,
        type_name: &Ident,
        idx: usize,
        elem: &crate::intermediate::constraints::SubtypeElements,
        extensible: bool,
    ) -> Result<(TokenStream, Vec<TokenStream>), GeneratorError> {
        use crate::intermediate::constraints::*;

        match elem {
            SubtypeElements::SingleValue {
                value,
                extensible: elem_ext,
            } => {
                if let ASN1Value::Integer(i) = value {
                    let ext = extensible || *elem_ext;
                    Ok((
                        quote! {
                            rasn::types::Constraint::Value(
                                rasn::types::constraints::Extensible::new(
                                    rasn::types::constraints::Value::new(rasn::types::constraints::Bounded::Single(#i))
                                ).set_extensible(#ext)
                            )
                        },
                        vec![],
                    ))
                } else {
                    Ok((quote!(), vec![]))
                }
            }

            SubtypeElements::ValueRange {
                min,
                max,
                extensible: elem_ext,
            } => {
                let bounded = self.format_value_range(min, max)?;
                let ext = extensible || *elem_ext;
                Ok((
                    quote! {
                        rasn::types::Constraint::Value(
                            rasn::types::constraints::Extensible::new(
                                rasn::types::constraints::Value::new(#bounded)
                            ).set_extensible(#ext)
                        )
                    },
                    vec![],
                ))
            }

            SubtypeElements::SizeConstraint(size_elem) => {
                self.format_size_constraint_element(type_name, idx, size_elem, extensible)
            }

            SubtypeElements::PermittedAlphabet(_alphabet_elem) => {
                // TODO: Implement full alphabet extraction
                Ok((quote!(), vec![]))
            }

            SubtypeElements::PatternConstraint(pattern) => {
                let sanitized = type_name.to_string().replace(['-', '.'], "_");
                let const_name = format_ident!("{}_PATTERN_{}", sanitized.to_uppercase(), idx);
                let pattern_str = &pattern.pattern;

                let const_def = quote! {
                    const #const_name: rasn::types::PatternConstraint = rasn::types::PatternConstraint {
                        pattern: #pattern_str
                    };
                };

                Ok((
                    quote! {
                        rasn::types::Constraint::Pattern(&#const_name)
                    },
                    vec![const_def],
                ))
            }

            SubtypeElements::UserDefinedConstraint(user_def) => {
                let sanitized = type_name.to_string().replace(['-', '.'], "_");
                let const_name = format_ident!("{}_USERDEF_{}", sanitized.to_uppercase(), idx);
                let def_str = &user_def.definition;

                let const_def = quote! {
                    const #const_name: rasn::types::UserDefinedConstraint = rasn::types::UserDefinedConstraint {
                        definition: #def_str
                    };
                };

                Ok((
                    quote! {
                        rasn::types::Constraint::UserDefined(&#const_name)
                    },
                    vec![const_def],
                ))
            }

            SubtypeElements::PropertySettings(props) => {
                let sanitized = type_name.to_string().replace(['-', '.'], "_");
                let const_name = format_ident!("{}_PROPS_{}", sanitized.to_uppercase(), idx);
                let settings_str = format!("{:?}", props);

                let const_def = quote! {
                    const #const_name: rasn::types::PropertySettingsConstraint = rasn::types::PropertySettingsConstraint {
                        settings: #settings_str
                    };
                };

                Ok((
                    quote! {
                        rasn::types::Constraint::PropertySettings(&#const_name)
                    },
                    vec![const_def],
                ))
            }

            SubtypeElements::ContainedSubtype { subtype, .. } => {
                let type_name_str = self.extract_type_name_string(subtype);
                let sanitized = type_name.to_string().replace(['-', '.'], "_");
                let const_name = format_ident!("{}_CONTAINS_{}", sanitized.to_uppercase(), idx);

                let const_def = quote! {
                    const #const_name: rasn::types::ContainingConstraint =
                        rasn::types::ContainingConstraint::Containing(#type_name_str);
                };

                Ok((
                    quote! {
                        rasn::types::Constraint::Containing(&#const_name)
                    },
                    vec![const_def],
                ))
            }

            _ => Ok((quote!(), vec![])),
        }
    }

    /// Formats a value range (min..max) as a Bounded<i128>
    fn format_value_range(
        &self,
        min: &Option<ASN1Value>,
        max: &Option<ASN1Value>,
    ) -> Result<TokenStream, GeneratorError> {
        let min_val = min.as_ref().and_then(|v| {
            if let ASN1Value::Integer(i) = v {
                Some(i)
            } else {
                None
            }
        });
        let max_val = max.as_ref().and_then(|v| {
            if let ASN1Value::Integer(i) = v {
                Some(i)
            } else {
                None
            }
        });

        Ok(match (min_val, max_val) {
            (Some(min), Some(max)) if min == max => {
                quote!(rasn::types::constraints::Bounded::Single(#min))
            }
            (Some(min), Some(max)) => {
                quote!(rasn::types::constraints::Bounded::Range { start: Some(#min), end: Some(#max) })
            }
            (Some(min), None) => quote!(rasn::types::constraints::Bounded::start_from(#min)),
            (None, Some(max)) => quote!(rasn::types::constraints::Bounded::up_to(#max)),
            (None, None) => quote!(rasn::types::constraints::Bounded::None),
        })
    }

    /// Formats a size constraint element
    fn format_size_constraint_element(
        &self,
        _type_name: &Ident,
        _idx: usize,
        elem: &crate::intermediate::constraints::ElementOrSetOperation,
        extensible: bool,
    ) -> Result<(TokenStream, Vec<TokenStream>), GeneratorError> {
        use crate::intermediate::constraints::*;

        match elem {
            ElementOrSetOperation::Element(subelem) => match subelem {
                SubtypeElements::SingleValue {
                    value,
                    extensible: elem_ext,
                } => {
                    if let ASN1Value::Integer(i) = value {
                        let size = (*i) as usize;
                        let ext = extensible || *elem_ext;
                        Ok((
                            quote! {
                                rasn::types::Constraint::Size(
                                    rasn::types::constraints::Extensible::new(
                                        rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Single(#size))
                                    ).set_extensible(#ext)
                                )
                            },
                            vec![],
                        ))
                    } else {
                        Ok((quote!(), vec![]))
                    }
                }
                SubtypeElements::ValueRange {
                    min,
                    max,
                    extensible: elem_ext,
                } => {
                    let min_val = min.as_ref().and_then(|v| {
                        if let ASN1Value::Integer(i) = v {
                            Some(*i as usize)
                        } else {
                            None
                        }
                    });
                    let max_val = max.as_ref().and_then(|v| {
                        if let ASN1Value::Integer(i) = v {
                            Some(*i as usize)
                        } else {
                            None
                        }
                    });

                    let bounded = match (min_val, max_val) {
                        (Some(min), Some(max)) if min == max => {
                            quote!(rasn::types::constraints::Bounded::Single(#min))
                        }
                        (Some(min), Some(max)) => {
                            quote!(rasn::types::constraints::Bounded::Range { start: Some(#min), end: Some(#max) })
                        }
                        (Some(min), None) => {
                            quote!(rasn::types::constraints::Bounded::start_from(#min))
                        }
                        (None, Some(max)) => quote!(rasn::types::constraints::Bounded::up_to(#max)),
                        (None, None) => quote!(rasn::types::constraints::Bounded::None),
                    };

                    let ext = extensible || *elem_ext;
                    Ok((
                        quote! {
                            rasn::types::Constraint::Size(
                                rasn::types::constraints::Extensible::new(
                                    rasn::types::constraints::Size::new(#bounded)
                                ).set_extensible(#ext)
                            )
                        },
                        vec![],
                    ))
                }
                _ => Ok((quote!(), vec![])),
            },
            _ => Ok((quote!(), vec![])),
        }
    }

    /// Formats a table constraint
    fn format_table_constraint(
        &self,
        type_name: &Ident,
        idx: usize,
        table: &crate::intermediate::constraints::TableConstraint,
    ) -> Result<(TokenStream, Vec<TokenStream>), GeneratorError> {
        use crate::intermediate::information_object::ObjectSetValue;

        let sanitized = type_name.to_string().replace(['-', '.'], "_");
        let base_const_name = format!("{}_TABLE_{}", sanitized.to_uppercase(), idx);
        let const_name = self.unique_const_name(&base_const_name);

        // Extract object set name
        let object_set_name = match table.object_set.values.first() {
            Some(ObjectSetValue::Reference(name)) => name.clone(),
            _ => format!("{:?}", table.object_set),
        };

        // Format linked fields
        let linked_field_consts: Vec<_> = table
            .linked_fields
            .iter()
            .map(|field| {
                let field_name = &field.field_name;
                let level = field.level;
                quote! {
                    rasn::types::RelationalConstraint {
                        field_name: #field_name,
                        level: #level
                    }
                }
            })
            .collect();

        let base_linked_const_name = format!("{}_LINKED", base_const_name);
        let linked_const_name = self.unique_const_name(&base_linked_const_name);

        let const_defs = vec![
            quote! {
                const #linked_const_name: &[rasn::types::RelationalConstraint] = &[
                    #(#linked_field_consts),*
                ];
            },
            quote! {
                const #const_name: rasn::types::TableConstraint = rasn::types::TableConstraint {
                    object_set_name: #object_set_name,
                    linked_fields: #linked_const_name,
                };
            },
        ];

        Ok((
            quote! {
                rasn::types::Constraint::Table(&#const_name)
            },
            const_defs,
        ))
    }

    /// Formats a content constraint (CONTAINING/ENCODED BY)
    fn format_content_constraint(
        &self,
        _type_name: &Ident,
        _idx: usize,
        content: &crate::intermediate::constraints::ContentConstraint,
    ) -> Result<(TokenStream, Vec<TokenStream>), GeneratorError> {
        use crate::intermediate::constraints::ContentConstraint;

        let sanitized = _type_name.to_string().replace(['-', '.'], "_");
        let base_const_name = format!("{}_CONTENT_{}", sanitized.to_uppercase(), _idx);
        let const_name = self.unique_const_name(&base_const_name);

        let (constraint_expr, _const_def): (TokenStream, Vec<TokenStream>) = match content {
            ContentConstraint::Containing(asn_type) => {
                let type_name_str = self.extract_type_name_string(asn_type);
                (
                    quote! {
                        rasn::types::ContainingConstraint::Containing(#type_name_str)
                    },
                    vec![],
                )
            }
            ContentConstraint::EncodedBy(value) => {
                let value_str = format!("{:?}", value);
                (
                    quote! {
                        rasn::types::ContainingConstraint::EncodedBy(#value_str)
                    },
                    vec![],
                )
            }
            ContentConstraint::ContainingEncodedBy {
                containing,
                encoded_by,
            } => {
                let containing_str = self.extract_type_name_string(containing);
                let encoded_str = format!("{:?}", encoded_by);
                (
                    quote! {
                        rasn::types::ContainingConstraint::ContainingEncodedBy {
                            containing_type: #containing_str,
                            encoded_by: #encoded_str,
                        }
                    },
                    vec![],
                )
            }
        };

        let const_def_full = quote! {
            const #const_name: rasn::types::ContainingConstraint = #constraint_expr;
        };

        Ok((
            quote! {
                rasn::types::Constraint::Containing(&#const_name)
            },
            vec![const_def_full],
        ))
    }

    /// Extracts a type name from an ASN1Type as a string
    fn extract_type_name_string(&self, asn_type: &ASN1Type) -> String {
        match asn_type {
            ASN1Type::ElsewhereDeclaredType(e) => e.identifier.clone(),
            ASN1Type::Integer(_) => "INTEGER".to_string(),
            ASN1Type::Boolean(_) => "BOOLEAN".to_string(),
            ASN1Type::OctetString(_) => "OCTET STRING".to_string(),
            ASN1Type::BitString(_) => "BIT STRING".to_string(),
            ASN1Type::CharacterString(_) => "CHARACTER STRING".to_string(),
            ASN1Type::Sequence(_) => "SEQUENCE".to_string(),
            ASN1Type::Choice(_) => "CHOICE".to_string(),
            _ => format!("{:?}", asn_type),
        }
    }

    /// Converts an ASN1Value to TokenStream generating a DefaultValue
    /// This is recursive for complex values (CHOICE, SEQUENCE, etc.)
    /// Returns (additional_const_defs, value_expression)
    /// Handles all ASN1Value variants comprehensively
    #[allow(clippy::only_used_in_recursion)]
    fn format_default_value_with_defs(
        &self,
        value: &ASN1Value,
        const_prefix: &str,
        counter: &mut usize,
    ) -> (Vec<TokenStream>, TokenStream) {
        match value {
            // Basic types - no additional consts needed
            ASN1Value::All => {
                (
                    vec![],
                    quote! { rasn::types::DefaultValue::Null /* ALL constraint - unexpected in default */ },
                )
            }
            ASN1Value::Null => (vec![], quote! { rasn::types::DefaultValue::Null }),
            ASN1Value::Boolean(b) => (vec![], quote! { rasn::types::DefaultValue::Boolean(#b) }),
            ASN1Value::Integer(i) => (vec![], quote! { rasn::types::DefaultValue::Integer(#i) }),
            ASN1Value::Real(r) => (vec![], quote! { rasn::types::DefaultValue::Real(#r) }),
            ASN1Value::String(s) => (vec![], quote! { rasn::types::DefaultValue::String(#s) }),
            ASN1Value::Time(s) => (vec![], quote! { rasn::types::DefaultValue::String(#s) }),

            // Bit strings
            ASN1Value::BitString(bits) => {
                let bit_values: Vec<_> = bits.to_vec();
                (
                    vec![],
                    quote! { rasn::types::DefaultValue::BitString(&[#(#bit_values),*]) },
                )
            }
            ASN1Value::BitStringNamedBits(_names) => {
                panic!("BitStringNamedBits should be resolved during the linking phase!")
            }

            // Octet strings
            ASN1Value::OctetString(bytes) => (
                vec![],
                quote! { rasn::types::DefaultValue::OctetString(&[#(#bytes),*]) },
            ),

            // Enumerated values
            ASN1Value::EnumeratedValue { enumerable, .. } => (
                vec![],
                quote! { rasn::types::DefaultValue::Enumerated(#enumerable) },
            ),

            // References to values defined elsewhere
            ASN1Value::ElsewhereDeclaredValue { identifier, .. } => (
                vec![],
                quote! { rasn::types::DefaultValue::Reference(#identifier) },
            ),

            // Object identifiers
            ASN1Value::ObjectIdentifier(oid) => {
                let oid_str = format!("{:?}", oid);
                (
                    vec![],
                    quote! { rasn::types::DefaultValue::String(#oid_str) },
                )
            }

            // Complex types - generate nested consts
            ASN1Value::Choice {
                variant_name,
                inner_value,
                ..
            } => {
                *counter += 1;
                let inner_const_name = format_ident!("{}_INNER_{}", const_prefix, counter);
                let (mut nested_defs, inner_expr) =
                    self.format_default_value_with_defs(inner_value, const_prefix, counter);

                let inner_def = quote! {
                    const #inner_const_name: rasn::types::DefaultValue = #inner_expr;
                };
                nested_defs.push(inner_def);

                let expr = quote! {
                    rasn::types::DefaultValue::Choice {
                        variant_name: #variant_name,
                        inner_value: &#inner_const_name,
                    }
                };
                (nested_defs, expr)
            }

            ASN1Value::SequenceOrSet(fields) => {
                let mut all_defs = vec![];
                let mut field_const_names = vec![];

                for (idx, (name, val)) in fields.iter().enumerate() {
                    *counter += 1;
                    let field_const_name =
                        format_ident!("{}_FIELD_{}_{}", const_prefix, idx, counter);
                    let (nested_defs, field_expr) =
                        self.format_default_value_with_defs(val, const_prefix, counter);
                    all_defs.extend(nested_defs);

                    let field_def = quote! {
                        const #field_const_name: rasn::types::DefaultValue = #field_expr;
                    };
                    all_defs.push(field_def);
                    field_const_names.push((name.clone(), field_const_name));
                }

                *counter += 1;
                let array_const_name = format_ident!("{}_FIELDS_ARRAY_{}", const_prefix, counter);
                let field_entries: Vec<_> = field_const_names
                    .iter()
                    .map(|(name, const_name)| match name {
                        Some(n) => quote! { (Some(#n), &#const_name) },
                        None => quote! { (None, &#const_name) },
                    })
                    .collect();

                let array_def = quote! {
                    const #array_const_name: &[(Option<&'static str>, &'static rasn::types::DefaultValue)] = &[
                        #(#field_entries),*
                    ];
                };
                all_defs.push(array_def);

                let expr = quote! { rasn::types::DefaultValue::SequenceOrSet(#array_const_name) };
                (all_defs, expr)
            }

            // Linked/wrapped values (unwrap and recurse)
            ASN1Value::LinkedIntValue { value: i, .. } => {
                (vec![], quote! { rasn::types::DefaultValue::Integer(#i) })
            }
            ASN1Value::LinkedNestedValue { value, .. } => {
                self.format_default_value_with_defs(value, const_prefix, counter)
            }
            ASN1Value::LinkedCharStringValue(_char_type, s) => {
                (vec![], quote! { rasn::types::DefaultValue::String(#s) })
            }
            ASN1Value::LinkedElsewhereDefinedValue { identifier, .. } => (
                vec![],
                quote! { rasn::types::DefaultValue::Reference(#identifier) },
            ),

            ASN1Value::LinkedStructLikeValue(fields) => {
                let mut all_defs = vec![];
                let mut field_const_names = vec![];

                for (idx, (name, _ty, field_val)) in fields.iter().enumerate() {
                    *counter += 1;
                    let field_const_name =
                        format_ident!("{}_STRUCT_FIELD_{}_{}", const_prefix, idx, counter);

                    // field_val is a StructLikeFieldValue - need to extract the ASN1Value
                    // For now, use debug representation as we may not have full ASN1Value extraction
                    let val_str = format!("{:?}", field_val);
                    let field_def = quote! {
                        const #field_const_name: rasn::types::DefaultValue = rasn::types::DefaultValue::String(#val_str);
                    };
                    all_defs.push(field_def);
                    field_const_names.push((Some(name.clone()), field_const_name));
                }

                *counter += 1;
                let array_const_name = format_ident!("{}_STRUCT_ARRAY_{}", const_prefix, counter);
                let field_entries: Vec<_> = field_const_names
                    .iter()
                    .map(|(name, const_name)| match name {
                        Some(n) => quote! { (Some(#n), &#const_name) },
                        None => quote! { (None, &#const_name) },
                    })
                    .collect();

                let array_def = quote! {
                    const #array_const_name: &[(Option<&'static str>, &'static rasn::types::DefaultValue)] = &[
                        #(#field_entries),*
                    ];
                };
                all_defs.push(array_def);

                let expr = quote! { rasn::types::DefaultValue::SequenceOrSet(#array_const_name) };
                (all_defs, expr)
            }

            ASN1Value::LinkedArrayLikeValue(values) => {
                let mut all_defs = vec![];
                let mut value_const_names = vec![];

                for (idx, val) in values.iter().enumerate() {
                    *counter += 1;
                    let value_const_name =
                        format_ident!("{}_ARRAY_ELEM_{}_{}", const_prefix, idx, counter);
                    let (nested_defs, value_expr) =
                        self.format_default_value_with_defs(val, const_prefix, counter);
                    all_defs.extend(nested_defs);

                    let value_def = quote! {
                        const #value_const_name: rasn::types::DefaultValue = #value_expr;
                    };
                    all_defs.push(value_def);
                    value_const_names.push(value_const_name);
                }

                *counter += 1;
                let array_const_name = format_ident!("{}_ARRAY_{}", const_prefix, counter);
                let value_entries: Vec<_> = value_const_names
                    .iter()
                    .map(|const_name| {
                        quote! { (None, &#const_name) }
                    })
                    .collect();

                let array_def = quote! {
                    const #array_const_name: &[(Option<&'static str>, &'static rasn::types::DefaultValue)] = &[
                        #(#value_entries),*
                    ];
                };
                all_defs.push(array_def);

                let expr = quote! { rasn::types::DefaultValue::SequenceOrSet(#array_const_name) };
                (all_defs, expr)
            }
        }
    }

    /// Wrapper for format_default_value_with_defs that provides a simpler interface
    fn _format_default_value(&self, value: &ASN1Value) -> TokenStream {
        let (_, expr) = self.format_default_value_with_defs(value, "DEFAULT", &mut 0);
        expr
    }

    /// Generates inventory registration code for a type with Metadata trait
    /// **When adding new metadata**: Update TypeMetadataInfo struct and extract_type_metadata(), then update the quote! here
    ///
    /// For SEQUENCE/SET types, use `format_inventory_registration_with_field_types` instead
    /// to enable set_field_fn generation.
    pub(super) fn format_inventory_registration(
        &self,
        type_name: &str,
        metadata: &TypeMetadataInfo,
        comments: &str,
    ) -> Result<TokenStream, GeneratorError> {
        self.format_inventory_registration_with_field_types(type_name, metadata, comments, None)
    }

    /// Generates inventory registration code with field types for set_field_fn generation.
    /// Use this for SEQUENCE/SET types to enable field mutation support.
    /// Each NameType contains the Rust type needed for proper downcasting.
    pub(super) fn format_inventory_registration_with_field_types(
        &self,
        type_name: &str,
        metadata: &TypeMetadataInfo,
        comments: &str,
        field_types: Option<&[NameType]>,
    ) -> Result<TokenStream, GeneratorError> {
        if !self.config.generate_metadata_registry {
            return Ok(quote!());
        }

        let name_ident = format_ident!("{}", type_name);

        // Generate constraint arrays and constants
        let (constraint_defs, constraints_value) =
            self.format_constraints(&name_ident, &metadata.constraints)?;

        // Generate field metadata
        // For inner type name construction, we use the base name derived from the ASN.1 name
        // This handles cases where type_name has a numeric suffix due to uniqueness (e.g. CriticalityDiagnostics2)
        // but inner types are generated using the base name (e.g. CriticalityDiagnosticsIEExtensions)
        let naming_root = self.to_rust_title_case(&metadata.name).to_string();
        let (field_defs, fields_value) =
            self.format_field_metadata_arrays(type_name, &naming_root, &metadata.fields)?;

        let asn_type_name = &metadata.asn_type_name;
        let identifier = &metadata.identifier;
        let is_extensible = metadata.is_extensible;
        let is_recursive = metadata.is_recursive;
        let is_extension = metadata.is_extension;

        // Generate identifier value
        let identifier_value = match identifier {
            Some(id) => {
                let id_lit = Literal::string(id);
                quote! { Some(#id_lit) }
            }
            None => quote! { None },
        };

        // Generate tag value
        let tag_value = match &metadata.tag {
            Some(tag) => {
                let tag_tokens = self.format_tag_value(tag);
                quote! { Some(#tag_tokens) }
            }
            None => quote! { None },
        };

        // Generate enumerated variants arrays if this is an ENUMERATED type
        let (enum_defs, enum_identifiers_value, enum_discriminants_value) =
            match &metadata.enumerated_variants {
                Some((_identifiers, discriminants)) => {
                    let sanitized = type_name.replace(['-', '.'], "_");
                    let base_disc_const_name =
                        format!("{}_ENUM_DISCRIMINANTS", sanitized.to_uppercase());
                    let disc_const_name = self.unique_const_name(&base_disc_const_name);

                    // We'll reuse the IDENTIFIERS const that's already generated for the Enumerated trait
                    // So we just need to create the discriminants array
                    let disc_values: Vec<_> = discriminants
                        .iter()
                        .map(|d| {
                            let val = *d;
                            quote! { #val }
                        })
                        .collect();

                    let def = quote! {
                        const #disc_const_name: &[isize] = &[#(#disc_values),*];
                    };

                    // Reference the existing IDENTIFIERS const from the type
                    let ident_ref = format_ident!("{}", type_name);
                    (
                        def,
                        quote! { Some(<#ident_ref as rasn::types::Enumerated>::IDENTIFIERS) },
                        quote! { Some(#disc_const_name) },
                    )
                }
                None => (quote!(), quote! { None }, quote! { None }),
            };

        // Generate optionality with default value const if needed
        let (optionality_defs, optionality_value) = match &metadata.optionality {
            FieldOptionality::Required => {
                (quote!(), quote! { rasn::types::FieldOptionality::Required })
            }
            FieldOptionality::Optional => {
                (quote!(), quote! { rasn::types::FieldOptionality::Optional })
            }
            FieldOptionality::Default(value) => {
                let sanitized = type_name.replace(['-', '.'], "_");
                let default_const_name = format_ident!("{}_DEFAULT", sanitized.to_uppercase());
                let const_prefix = sanitized.to_uppercase();
                let (nested_defs, default_value_tokens) =
                    self.format_default_value_with_defs(value, &const_prefix, &mut 0);
                let def = quote! {
                    #(#nested_defs)*
                    const #default_const_name: rasn::types::DefaultValue = #default_value_tokens;
                };
                let val = quote! { rasn::types::FieldOptionality::Default(&#default_const_name) };
                (def, val)
            }
        };

        // Generate a const for the metadata so rustfmt can format it properly
        // (rustfmt doesn't format inside macro invocations)
        let _metadata_const_name =
            format_ident!("{}_METADATA", name_ident.to_string().to_uppercase());

        // Skip inventory submission for nested/inner types
        // They're accessible through their parent type's fields array
        // Note: "Anonymous" types (like Anonymous SEQUENCE OF members) still get registered
        // Only types marked with " Inner type " are skipped
        let is_nested_type = comments == INNER_TYPE_COMMENT;

        // Generate decode and encode functions for this type
        let decode_fn_name = format_ident!("decode_{}", type_name);
        let encode_fn_name = format_ident!("encode_{}", type_name);

        let decode_encode_fns = quote! {
            fn #decode_fn_name(
                bytes: &[u8],
                codec: rasn::Codec,
            ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
                let value: #name_ident = codec.decode_from_binary(bytes)?;
                Ok(alloc::boxed::Box::new(value))
            }

            fn #encode_fn_name(
                any: &dyn core::any::Any,
                codec: rasn::Codec,
            ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
                let value = any.downcast_ref::<#name_ident>()
                    .ok_or_else(|| {
                        rasn::error::EncodeError::from_kind(
                            rasn::error::EncodeErrorKind::Custom {
                                msg: alloc::format!("Type mismatch: expected {}", stringify!(#name_ident))
                            },
                            codec
                        )
                    })?;
                codec.encode_to_binary(value)
            }
        };

        // Generate field accessor functions for SEQUENCE, SET, and CHOICE types
        let clone_fn_name = format_ident!("clone_{}", type_name);
        let get_field_fn_name = format_ident!("get_field_{}", type_name);
        let _set_field_fn_name = format_ident!("set_field_{}", type_name); // Reserved for future use
        let choice_variant_fn_name = format_ident!("choice_variant_{}", type_name);

        // Generate clone function (works for all types that derive Clone)
        let clone_fn_def = quote! {
            fn #clone_fn_name(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
                let value = any.downcast_ref::<#name_ident>().expect("Type mismatch in clone_fn");
                alloc::boxed::Box::new(value.clone())
            }
        };

        // Generate field accessors based on type
        let is_sequence_or_set = asn_type_name == "SEQUENCE" || asn_type_name == "SET";
        let is_choice = asn_type_name == "CHOICE";

        let set_field_fn_name = format_ident!("set_field_{}", type_name);

        let (field_accessor_fns, get_field_fn_value, set_field_fn_value, choice_variant_fn_value) =
            if is_sequence_or_set {
                // For SEQUENCE/SET, generate field accessors using match on index
                let field_count = metadata.fields.as_ref().map(|f| f.len()).unwrap_or(0);
                // Convert field names to snake_case (Rust naming convention)
                let field_names: Vec<_> = metadata
                    .fields
                    .as_ref()
                    .map(|fields| {
                        fields
                            .iter()
                            .map(|f| self.to_rust_snake_case(&f.name))
                            .collect()
                    })
                    .unwrap_or_default();

                let get_field_arms: Vec<_> = field_names.iter().enumerate().map(|(idx, name)| {
                    quote! { #idx => Some(alloc::boxed::Box::new(value.#name.clone()) as alloc::boxed::Box<dyn core::any::Any>) }
                }).collect();

                // Generate set_field arms if field_types are available
                // Each arm downcasts to the concrete field type and assigns
                let (set_field_fns, set_field_fn_value) = if let Some(types) = field_types {
                    if field_count > 0 && types.len() == field_count {
                        let set_field_arms: Vec<_> = field_names.iter().zip(types.iter()).enumerate().map(|(idx, (name, name_type))| {
                            let field_type = &name_type.typ;
                            quote! {
                                #idx => {
                                    if let Ok(field_val) = field_value.downcast::<#field_type>() {
                                        value.#name = *field_val;
                                        true
                                    } else {
                                        false
                                    }
                                }
                            }
                        }).collect();

                        let set_fn = quote! {
                            fn #set_field_fn_name(
                                any: &mut dyn core::any::Any,
                                index: usize,
                                field_value: alloc::boxed::Box<dyn core::any::Any>,
                            ) -> bool {
                                let Some(value) = any.downcast_mut::<#name_ident>() else {
                                    return false;
                                };
                                match index {
                                    #(#set_field_arms)*
                                    _ => false,
                                }
                            }
                        };
                        (set_fn, quote! { Some(#set_field_fn_name) })
                    } else {
                        (quote! {}, quote! { None })
                    }
                } else {
                    (quote! {}, quote! { None })
                };

                let fns = if field_count > 0 {
                    quote! {
                        fn #get_field_fn_name(any: &dyn core::any::Any, index: usize) -> Option<alloc::boxed::Box<dyn core::any::Any>> {
                            let value = any.downcast_ref::<#name_ident>()?;
                            match index {
                                #(#get_field_arms,)*
                                _ => None,
                            }
                        }
                        #set_field_fns
                    }
                } else {
                    quote! {
                        fn #get_field_fn_name(_any: &dyn core::any::Any, _index: usize) -> Option<alloc::boxed::Box<dyn core::any::Any>> {
                            None
                        }
                    }
                };

                (
                    fns,
                    quote! { Some(#get_field_fn_name) },
                    set_field_fn_value,
                    quote! { None },
                )
            } else if is_choice {
                // For CHOICE, get_field returns the inner value, choice_variant returns the variant index
                // CHOICE variant names must match the enum variant definition (uses to_rust_enum_identifier)
                let variant_names: Vec<_> = metadata
                    .fields
                    .as_ref()
                    .map(|fields| {
                        fields
                            .iter()
                            .map(|f| self.to_rust_enum_identifier(&f.name).to_token_stream())
                            .collect()
                    })
                    .unwrap_or_default();

                let get_variant_arms: Vec<_> = variant_names.iter().enumerate().map(|(_idx, name)| {
                    quote! { #name_ident::#name(inner) => Some(alloc::boxed::Box::new(inner.clone()) as alloc::boxed::Box<dyn core::any::Any>) }
                }).collect();

                let variant_index_arms: Vec<_> = variant_names
                    .iter()
                    .enumerate()
                    .map(|(idx, name)| {
                        quote! { #name_ident::#name(_) => #idx }
                    })
                    .collect();

                let fns = if !variant_names.is_empty() {
                    quote! {
                        fn #get_field_fn_name(any: &dyn core::any::Any, _index: usize) -> Option<alloc::boxed::Box<dyn core::any::Any>> {
                            let value = any.downcast_ref::<#name_ident>()?;
                            match value {
                                #(#get_variant_arms,)*
                            }
                        }

                        fn #choice_variant_fn_name(any: &dyn core::any::Any) -> Option<usize> {
                            let value = any.downcast_ref::<#name_ident>()?;
                            Some(match value {
                                #(#variant_index_arms,)*
                            })
                        }
                    }
                } else {
                    quote! {
                        fn #get_field_fn_name(_any: &dyn core::any::Any, _index: usize) -> Option<alloc::boxed::Box<dyn core::any::Any>> {
                            None
                        }

                        fn #choice_variant_fn_name(_any: &dyn core::any::Any) -> Option<usize> {
                            None
                        }
                    }
                };

                (
                    fns,
                    quote! { Some(#get_field_fn_name) },
                    quote! { None }, // set_field is complex for CHOICE
                    quote! { Some(#choice_variant_fn_name) },
                )
            } else {
                // For primitive types, no field accessors
                (quote! {}, quote! { None }, quote! { None }, quote! { None })
            };

        let inventory_submit = if is_nested_type {
            quote!()
        } else {
            quote! {
                inventory::submit! {
                    rasn::types::TypeMetadata {
                        name: stringify!(#name_ident),
                        identifier: #identifier_value,
                        asn_type_name: #asn_type_name,
                        optionality: #optionality_value,
                        is_extensible: #is_extensible,
                        constraints: #constraints_value,
                        fields: #fields_value,
                        is_recursive: #is_recursive,
                        is_extension: #is_extension,
                        tag: #tag_value,
                        enumerated_identifiers: #enum_identifiers_value,
                        enumerated_discriminants: #enum_discriminants_value,
                        decode_fn: Some(#decode_fn_name),
                        encode_fn: Some(#encode_fn_name),
                        clone_fn: Some(#clone_fn_name),
                        get_field_fn: #get_field_fn_value,
                        set_field_fn: #set_field_fn_value,
                        choice_variant_index_fn: #choice_variant_fn_value,
                    }
                }
            }
        };

        Ok(quote! {
            #constraint_defs
            #optionality_defs
            #field_defs
            #enum_defs
            #decode_encode_fns
            #clone_fn_def
            #field_accessor_fns

            #inventory_submit
        })
    }

    /// Generates static field metadata arrays recursively
    /// Returns (definitions, value) where definitions are the const array declarations
    /// and value is the expression to use for the fields field (Some(&ARRAY) or None)
    fn format_field_metadata_arrays(
        &self,
        type_name: &str,
        inner_naming_root: &str,
        fields: &Option<Vec<TypeMetadataInfo>>,
    ) -> Result<(TokenStream, TokenStream), GeneratorError> {
        let Some(fields) = fields else {
            return Ok((quote!(), quote!(None)));
        };

        if fields.is_empty() {
            return Ok((quote!(), quote!(None)));
        }

        // Sanitize type name for use in const identifiers (replace hyphens and special chars)
        let sanitized_name = type_name.replace(['-', '.'], "_");
        let base_array_name = format!("{}_FIELDS", sanitized_name.to_uppercase());
        let array_name = self.unique_const_name(&base_array_name);

        // Recursively generate metadata for each field
        let mut all_field_defs = quote!();
        let mut field_entries = Vec::new();

        for field_meta in fields.iter() {
            // Use inner_name to construct the nested type name the same way it was generated
            // This ensures we get BWPCyclicPrefix instead of BWP_cyclicPrefix
            // Special case: for SEQUENCE OF / SET OF, the "element" field actually references
            // an Anonymous type (e.g., AnonymousPWSFailureIndicationProtocolIEs, not PWSFailureIndicationProtocolIEsElement)
            //
            // IMPORTANT: We use inner_naming_root (derived from the ASN.1 name or the parent's base name)
            // to construct the inner type name. This ensures that even if the parent struct has a numeric suffix
            // due to collision (e.g. CriticalityDiagnostics2), the inner types are referenced correctly
            // (e.g. CriticalityDiagnosticsIEExtensions, not CriticalityDiagnostics2IEExtensions).
            let field_type_name = if field_meta.name == "element" {
                format!("Anonymous{}", inner_naming_root)
            } else {
                self.inner_name(&field_meta.name, inner_naming_root)
                    .to_string()
            };
            // Sanitize for const identifiers
            let sanitized_field_name = field_type_name.replace(['-', '.'], "_");
            let field_ident = format_ident!("{}", sanitized_field_name.to_uppercase());

            // Generate constraints for this field
            let (field_constraint_defs, field_constraints_value) =
                self.format_constraints(&field_ident, &field_meta.constraints)?;
            all_field_defs.extend(field_constraint_defs);

            // Generate nested field metadata
            // For nested types, the type name and the naming root are the same (the nested type's name)
            let (nested_defs, nested_fields_value) = self.format_field_metadata_arrays(
                &field_type_name,
                &field_type_name,
                &field_meta.fields,
            )?;
            all_field_defs.extend(nested_defs);

            let field_name = &field_meta.name;
            let asn_type_name = &field_meta.asn_type_name;
            let field_identifier = &field_meta.identifier;
            let is_extensible = field_meta.is_extensible;
            let is_recursive = field_meta.is_recursive;
            let is_extension = field_meta.is_extension;

            // Generate identifier value
            let field_identifier_value = match field_identifier {
                Some(id) => {
                    let id_lit = Literal::string(id);
                    quote! { Some(#id_lit) }
                }
                None => quote! { None },
            };

            // Generate tag value
            let field_tag_value = match &field_meta.tag {
                Some(tag) => {
                    let tag_tokens = self.format_tag_value(tag);
                    quote! { Some(#tag_tokens) }
                }
                None => quote! { None },
            };

            // Generate enumerated variants arrays if this field is an ENUMERATED type
            // Note: We only reference the discriminants constant, not redefine it.
            // The constant is already generated when the enum type itself is created.
            // field_type_name already includes any uniqueness suffix (e.g., "EUTRANTraceID2")
            let (field_enum_identifiers_value, field_enum_discriminants_value) =
                match &field_meta.enumerated_variants {
                    Some((_identifiers, _discriminants)) => {
                        let sanitized = field_type_name.replace(['-', '.'], "_");
                        // Don't call unique_const_name here - just reference the constant that was already created
                        // The field_type_name already has any suffix from unique type naming
                        let disc_const_name =
                            format_ident!("{}_ENUM_DISCRIMINANTS", sanitized.to_uppercase());

                        // For nested enumerated fields, use the actual Rust type name
                        // field_type_name is already properly formatted via inner_name()
                        let type_ident = format_ident!("{}", field_type_name);
                        (
                            quote! { Some(<#type_ident as rasn::types::Enumerated>::IDENTIFIERS) },
                            quote! { Some(#disc_const_name) },
                        )
                    }
                    None => (quote! { None }, quote! { None }),
                };

            // Generate optionality with default value const if needed
            let (field_optionality_def, field_optionality_value) = match &field_meta.optionality {
                FieldOptionality::Required => {
                    (quote!(), quote! { rasn::types::FieldOptionality::Required })
                }
                FieldOptionality::Optional => {
                    (quote!(), quote! { rasn::types::FieldOptionality::Optional })
                }
                FieldOptionality::Default(value) => {
                    let sanitized = field_type_name.replace(['-', '.'], "_");
                    let base_default_const_name = format!("{}_DEFAULT", sanitized.to_uppercase());
                    let default_const_name = self.unique_const_name(&base_default_const_name);
                    let const_prefix = sanitized.to_uppercase();
                    let (nested_defs, default_value_tokens) =
                        self.format_default_value_with_defs(value, &const_prefix, &mut 0);
                    let def = quote! {
                        #(#nested_defs)*
                        const #default_const_name: rasn::types::DefaultValue = #default_value_tokens;
                    };
                    let val =
                        quote! { rasn::types::FieldOptionality::Default(&#default_const_name) };
                    (def, val)
                }
            };

            all_field_defs.extend(field_optionality_def);

            // Generate encode_fn and decode_fn for field types
            // This allows recursive field mutation without needing to know the concrete type at compile time

            // Determine the Rust type for this field
            // Logic:
            // 1. Builtin types (INTEGER, UTF8String, etc.) → mapped Rust types
            // 2. "SEQUENCE", "SET", "CHOICE", "ENUMERATED" → inline types, use field_type_name
            // 3. "SEQUENCE OF", "SET OF" → skip for now (complex type resolution)
            // 4. Types with spaces (e.g., "OBJECT CLASS FIELD") → skip (not convertible)
            // 5. Named type references (e.g., "Address", "ARFCN-ValueNR") → convert using to_rust_title_case
            let rust_type_tokens: Option<TokenStream> = if asn_type_name == "INTEGER" {
                // For INTEGER types, check constraints to determine native type
                // This ensures encode/decode functions match the actual struct field type
                let int_type = field_meta.constraints.iter().fold(None, |acc, constraint| {
                    let constraint_type = constraint.integer_constraints();
                    match (acc, constraint_type) {
                        (None, t) => Some(t),
                        (Some(a), b) => Some(a.max_restrictive(b)),
                    }
                });

                if let Some(int_type) = int_type {
                    // For decode/encode functions, use fully qualified path for unbounded Integer
                    if matches!(int_type, IntegerType::Unbounded) {
                        Some(quote!(rasn::types::Integer))
                    } else {
                        Some(int_type.to_token_stream())
                    }
                } else {
                    // No constraints or unbounded → use Integer
                    Some(quote!(rasn::types::Integer))
                }
            } else if let Some(builtin) = builtin_asn1_to_rust_type(asn_type_name) {
                // Built-in type like UTF8String, BOOLEAN, etc.
                Some(builtin)
            } else {
                match asn_type_name.as_str() {
                    "SEQUENCE OF" | "SET OF" => {
                        // For SEQUENCE OF and SET OF, we need to detect if a wrapper type exists.
                        // The Rust code uses either:
                        // 1. Wrapper type (e.g., TAIBasedMDTIEExtensions) when element is anonymous complex
                        // 2. Inline SequenceOf<T>/SetOf<T> when element is a simple named type reference
                        //
                        // Detection: Check element's asn_type_name
                        // - Complex types (SEQUENCE, SET, CHOICE) → anonymous inline element → wrapper exists
                        // - Named type references (Filter, Integer, etc.) → no wrapper → use inline
                        if let Some(fields) = &field_meta.fields {
                            if let Some(element_field) = fields.first() {
                                if element_field.name == "element" {
                                    // Check if element is a complex anonymous type or a named type reference
                                    let element_is_anonymous_complex = matches!(
                                        element_field.asn_type_name.as_str(),
                                        "SEQUENCE" | "SET" | "CHOICE"
                                    );

                                    if element_is_anonymous_complex {
                                        // Element is anonymous complex type (e.g., AnonymousTAIBasedMDTIEExtensions)
                                        // Wrapper type exists, use the wrapper type name for encode/decode
                                        // This matches what get_field_fn returns
                                        let type_ident = format_ident!("{}", field_type_name);
                                        Some(quote!(#type_ident))
                                    } else {
                                        // Element is named type reference (e.g., Filter, Integer)
                                        // → No wrapper, construct inline SequenceOf<T> or SetOf<T>
                                        let element_rust_type = if let Some(builtin) =
                                            builtin_asn1_to_rust_type(&element_field.asn_type_name)
                                        {
                                            builtin
                                        } else {
                                            self.to_rust_title_case(&element_field.asn_type_name)
                                        };

                                        let generic_type = if asn_type_name == "SEQUENCE OF" {
                                            quote!(rasn::types::SequenceOf<#element_rust_type>)
                                        } else {
                                            quote!(rasn::types::SetOf<#element_rust_type>)
                                        };
                                        Some(generic_type)
                                    }
                                } else {
                                    // No "element" field → wrapper type exists
                                    let type_ident = format_ident!("{}", field_type_name);
                                    Some(quote!(#type_ident))
                                }
                            } else {
                                // No fields → wrapper type exists
                                let type_ident = format_ident!("{}", field_type_name);
                                Some(quote!(#type_ident))
                            }
                        } else {
                            // No field metadata → wrapper type exists
                            let type_ident = format_ident!("{}", field_type_name);
                            Some(quote!(#type_ident))
                        }
                    }
                    "SEQUENCE" | "SET" | "CHOICE" | "ENUMERATED" => {
                        // Inline complex type - use the constructed type name
                        let type_ident = format_ident!("{}", field_type_name);
                        Some(quote!(#type_ident))
                    }
                    // Skip types with spaces (like "OBJECT CLASS FIELD") - not convertible to Rust identifiers
                    name if name.contains(' ') => None,
                    _ => {
                        // Named type reference (e.g., "Address", "ARFCN-ValueNR", "Person")
                        // Convert ASN.1 identifier to Rust type name using to_rust_title_case
                        // This handles hyphens, dots, and other ASN.1 naming conventions
                        Some(self.to_rust_title_case(asn_type_name))
                    }
                }
            };

            // Generate encode/decode functions only if we have a valid type
            let (field_decode_fn_value, field_encode_fn_value) = if let Some(rust_type) =
                rust_type_tokens
            {
                // Generate unique function names for this field
                // Use unique_const_name to avoid collisions with same-named fields in different types
                let base_decode_fn = format!(
                    "decode_field_{}_{}",
                    sanitized_name.to_lowercase(),
                    sanitized_field_name.to_lowercase()
                );
                let base_encode_fn = format!(
                    "encode_field_{}_{}",
                    sanitized_name.to_lowercase(),
                    sanitized_field_name.to_lowercase()
                );
                let decode_fn_name = self.unique_const_name(&base_decode_fn);
                let encode_fn_name = self.unique_const_name(&base_encode_fn);

                // Check if field is optional - if so, wrap type in Option<T>
                // Note: DEFAULT fields are NOT optional - they always have a value (the default)
                // Note: Extension group fields are always wrapped in Option<> even though marked Required
                let is_optional = matches!(&field_meta.optionality, FieldOptionality::Optional)
                    || field_name.starts_with(INTERNAL_EXTENSION_GROUP_NAME_PREFIX);

                // Generate decode function for this field
                let decode_fn_def = if is_optional {
                    quote! {
                        fn #decode_fn_name(
                            bytes: &[u8],
                            codec: rasn::Codec,
                        ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
                            let value: #rust_type = codec.decode_from_binary(bytes)?;
                            Ok(alloc::boxed::Box::new(Some(value)))
                        }
                    }
                } else {
                    quote! {
                        fn #decode_fn_name(
                            bytes: &[u8],
                            codec: rasn::Codec,
                        ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
                            let value: #rust_type = codec.decode_from_binary(bytes)?;
                            Ok(alloc::boxed::Box::new(value))
                        }
                    }
                };

                // Generate encode function for this field
                let encode_fn_def = if is_optional {
                    quote! {
                        fn #encode_fn_name(
                            any: &dyn core::any::Any,
                            codec: rasn::Codec,
                        ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
                            let opt_value = any.downcast_ref::<Option<#rust_type>>()
                                .ok_or_else(|| {
                                    rasn::error::EncodeError::from_kind(
                                        rasn::error::EncodeErrorKind::Custom {
                                            msg: alloc::format!("Type mismatch: expected {}", stringify!(Option<#rust_type>))
                                        },
                                        codec
                                    )
                                })?;
                            match opt_value {
                                Some(value) => codec.encode_to_binary(value),
                                None => Ok(alloc::vec::Vec::new())  // Do nothing - return empty bytes
                            }
                        }
                    }
                } else {
                    quote! {
                        fn #encode_fn_name(
                            any: &dyn core::any::Any,
                            codec: rasn::Codec,
                        ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
                            let value = any.downcast_ref::<#rust_type>()
                                .ok_or_else(|| {
                                    rasn::error::EncodeError::from_kind(
                                        rasn::error::EncodeErrorKind::Custom {
                                            msg: alloc::format!("Type mismatch: expected {}", stringify!(#rust_type))
                                        },
                                        codec
                                    )
                                })?;
                            codec.encode_to_binary(value)
                        }
                    }
                };

                all_field_defs.extend(decode_fn_def);
                all_field_defs.extend(encode_fn_def);

                (quote!(Some(#decode_fn_name)), quote!(Some(#encode_fn_name)))
            } else {
                // No type available, use None for encode/decode functions
                (quote!(None), quote!(None))
            };

            field_entries.push(quote! {
                rasn::types::TypeMetadata {
                    name: #field_name,
                    identifier: #field_identifier_value,
                    asn_type_name: #asn_type_name,
                    optionality: #field_optionality_value,
                    is_extensible: #is_extensible,
                    constraints: #field_constraints_value,
                    fields: #nested_fields_value,
                    is_recursive: #is_recursive,
                    is_extension: #is_extension,
                    tag: #field_tag_value,
                    enumerated_identifiers: #field_enum_identifiers_value,
                    enumerated_discriminants: #field_enum_discriminants_value,
                    decode_fn: #field_decode_fn_value,
                    encode_fn: #field_encode_fn_value,
                    clone_fn: None,
                    get_field_fn: None,
                    set_field_fn: None,
                    choice_variant_index_fn: None,
                }
            });
        }

        // Generate the const array definition
        let array_def = quote! {
            const #array_name: &[rasn::types::TypeMetadata] = &[
                #(#field_entries),*
            ];
        };

        all_field_defs.extend(array_def);

        Ok((all_field_defs, quote!(Some(#array_name))))
    }
}

fn boxed_type(tokens: TokenStream) -> TokenStream {
    quote!(Box<#tokens>)
}

impl ASN1Value {
    pub(crate) fn is_const_type(&self) -> bool {
        match self {
            ASN1Value::Null | ASN1Value::Boolean(_) | ASN1Value::EnumeratedValue { .. } => true,
            ASN1Value::Choice { inner_value, .. } => inner_value.is_const_type(),
            ASN1Value::LinkedIntValue { integer_type, .. } => {
                integer_type != &IntegerType::Unbounded
            }
            ASN1Value::LinkedNestedValue { value, .. } => value.is_const_type(),
            ASN1Value::LinkedElsewhereDefinedValue { can_be_const, .. } => *can_be_const,
            _ => false,
        }
    }
}

impl ASN1Type {
    pub(crate) fn is_const_type(&self) -> bool {
        match self {
            ASN1Type::Null | ASN1Type::Enumerated(_) | ASN1Type::Boolean(_) => true,
            ASN1Type::Integer(i) => {
                i.constraints.iter().fold(IntegerType::Unbounded, |acc, c| {
                    acc.max_restrictive(c.integer_constraints())
                }) != IntegerType::Unbounded
            }
            ASN1Type::Choice(c) => c
                .options
                .iter()
                .fold(true, |acc, opt| opt.ty.is_const_type() && acc),
            ASN1Type::Set(s) | ASN1Type::Sequence(s) => s
                .members
                .iter()
                .fold(true, |acc, m| m.ty.is_const_type() && acc),
            ASN1Type::SetOf(s) | ASN1Type::SequenceOf(s) => s.element_type.is_const_type(),
            _ => false,
        }
    }
}

impl OctetString {
    pub(crate) fn fixed_size(&self) -> Option<usize> {
        let constraints = per_visible_range_constraints(true, &self.constraints).ok()?;
        (constraints.is_size_constraint()
            && !constraints.is_extensible()
            && constraints.min::<usize>() == constraints.max())
        .then_some(constraints.min::<usize>())
        .flatten()
    }
}

impl BitString {
    pub(crate) fn fixed_size(&self) -> Option<usize> {
        let constraints = per_visible_range_constraints(true, &self.constraints).ok()?;
        (constraints.is_size_constraint()
            && !constraints.is_extensible()
            && constraints.min::<usize>() == constraints.max())
        .then_some(constraints.min::<usize>())
        .flatten()
    }
}

#[cfg(test)]
mod tests {
    use quote::quote;

    use crate::intermediate::{
        constraints::ElementSetSpecs,
        types::{Boolean, Enumeral, Integer},
        AsnTag,
    };

    use super::*;

    #[test]
    fn checks_derive_presence() {
        let rasn = Rasn::new(
            Config {
                type_annotations: vec![String::from("#[derive(Test  , AsnType, Hello , World)]")],
                ..Default::default()
            },
            TaggingEnvironment::Automatic,
            ExtensibilityEnvironment::Explicit,
        );
        assert!(!rasn.derive_is_present("NotPresent").unwrap());
        assert!(rasn.derive_is_present("AsnType").unwrap());
    }

    #[test]
    fn determines_int_type() {
        let generator = Rasn::default();
        assert_eq!(generator.int_type_token(Some(600), Some(600), false), "u16");
        assert_eq!(generator.int_type_token(Some(0), Some(0), false), "u8");
        assert_eq!(generator.int_type_token(Some(-1), Some(1), false), "i8");
        assert_eq!(
            generator.int_type_token(Some(0), Some(124213412341389457931857915125), false),
            "Integer"
        );
        assert_eq!(
            generator.int_type_token(Some(-67463), Some(23123), false),
            "i32"
        );
        assert_eq!(generator.int_type_token(Some(255), Some(257), false), "u16");
    }

    #[test]
    fn joins_annotations() {
        let generator = Rasn::default();

        assert_eq_ignore_ws!(
            generator
                .join_annotations(
                    vec![
                        quote!(delegate),
                        generator.format_tag(
                            Some(&AsnTag {
                                tag_class: crate::intermediate::TagClass::Application,
                                environment: crate::intermediate::TaggingEnvironment::Explicit,
                                id: 3,
                            }),
                            false,
                        ),
                    ],
                    false,
                    false
                )
                .unwrap()
                .to_string(),
            "#[rasn(delegate, tag(explicit(application, 3)))]"
        )
    }

    #[test]
    fn formats_sequence_members() {
        let generator = Rasn::default();

        assert_eq_ignore_ws!(
            generator
                .format_sequence_or_set_members(
                    &SequenceOrSet {
                        components_of: vec![],
                        extensible: Some(1),
                        constraints: vec![],
                        members: vec![
                            SequenceOrSetMember {
                                is_recursive: false,
                                name: "testMember0".into(),
                                tag: None,
                                ty: ASN1Type::Boolean(Boolean {
                                    constraints: vec![]
                                }),
                                optionality: Optionality::Optional,
                                constraints: vec![]
                            },
                            SequenceOrSetMember {
                                is_recursive: false,
                                name: "testMember1".into(),
                                tag: None,
                                ty: ASN1Type::Integer(Integer {
                                    distinguished_values: None,
                                    constraints: vec![Constraint::Subtype(ElementSetSpecs {
                            extensible: false,
                            set: crate::intermediate::constraints::ElementOrSetOperation::Element(
                                crate::intermediate::constraints::SubtypeElements::SingleValue {
                                    value: ASN1Value::Integer(4),
                                    extensible: true
                                }
                            )
                        })]
                                }),
                                optionality: Optionality::Default(ASN1Value::Integer(4)),
                                constraints: vec![]
                            }
                        ]
                    },
                    "Parent",
                )
                .unwrap()
                .struct_body
                .to_string(),
            r#"
                #[rasn(identifier = "testMember0")]
                pub test_member0: Option<bool>,
                #[rasn(extension_addition, value("4", extensible), default = "parent_test_member1_default", identifier = "testMember1")]
                pub test_member1: Integer,
            "#
        );
    }

    #[test]
    fn formats_enum_members() {
        let generator = Rasn::default();

        assert_eq_ignore_ws!(
            generator
                .format_enum_members(&Enumerated {
                    members: vec![
                        Enumeral {
                            name: "test-option-1".into(),
                            description: Some("optional comment".into()),
                            index: 0
                        },
                        Enumeral {
                            name: "test-option-2".into(),
                            description: Some("another optional comment".into()),
                            index: 2
                        },
                        Enumeral {
                            name: "test-option-3".into(),
                            description: None,
                            index: 5
                        }
                    ],
                    extensible: Some(2),
                    constraints: vec![]
                })
                .unwrap()
                .to_string(),
            r#"
            #[rasn(identifier="test-option-1")]
            test_option_1=0,
            #[rasn(identifier="test-option-2")]
            test_option_2=2,
            #[rasn(extension_addition,identifier="test-option-3")]
            test_option_3=5,
            "#
        )
    }

    #[test]
    fn formats_choice_options() {
        let generator = Rasn::default();

        assert_eq_ignore_ws!(
            generator.format_choice_options(
                &Choice {
                    extensible: Some(1),
                    constraints: vec![],
                    options: vec![
                        ChoiceOption {
is_recursive: false,
                            name: "testMember0".into(),
                            tag: None,
                            ty: ASN1Type::Boolean(Boolean {
                                constraints: vec![]
                            }),
                            constraints: vec![]
                        },
                        ChoiceOption {
is_recursive: false,
                            name: "testMember1".into(),
                            tag: None,
                            ty: ASN1Type::Integer(Integer {
                                distinguished_values: None,
                                constraints: vec![Constraint::Subtype(ElementSetSpecs {
                                    extensible: false,
                                    set: crate::intermediate::constraints::ElementOrSetOperation::Element(
                                        crate::intermediate::constraints::SubtypeElements::SingleValue {
                                            value: ASN1Value::Integer(4),
                                            extensible: true
                                        }
                                    )
                                })]
                            }),
                            constraints: vec![]
                        }
                    ]
                },
                "Parent",
            )
            .unwrap()
            .enum_body
            .to_string(),
            r#"
                testMember0(bool),
                #[rasn(extension_addition, value("4", extensible))]
                testMember1(Integer),
            "#
        );
    }

    #[test]
    fn formats_linked_value() {
        let generator = Rasn::default();

        assert_eq!(
            generator
                .value_to_tokens(
                    &ASN1Value::LinkedNestedValue {
                        supertypes: vec!["Outer".into(), "Inner".into()],
                        value: Box::new(ASN1Value::Boolean(true))
                    },
                    None
                )
                .unwrap()
                .to_string(),
            "Outer (Inner (true))"
        )
    }

    #[test]
    fn formats_identifier_annotation() {
        let generator = Rasn::default();

        assert_eq!(
            generator
                .format_identifier_annotation(
                    "original-name",
                    "",
                    &ASN1Type::Boolean(Boolean::default())
                )
                .to_string(),
            quote!(identifier = "original-name").to_string()
        );
        assert_eq!(
            generator
                .format_identifier_annotation(
                    "ext_group_original-name",
                    "",
                    &ASN1Type::Boolean(Boolean::default())
                )
                .to_string(),
            quote!(identifier = "BOOLEAN").to_string()
        );
        assert_eq!(
            generator
                .format_identifier_annotation(
                    "original-name",
                    " Anonymous ",
                    &ASN1Type::Boolean(Boolean::default())
                )
                .to_string(),
            quote!(identifier = "BOOLEAN").to_string()
        );
        assert_eq!(
            generator
                .format_identifier_annotation(
                    "original-name",
                    INNER_TYPE_COMMENT,
                    &ASN1Type::Boolean(Boolean::default())
                )
                .to_string(),
            quote!(identifier = "BOOLEAN").to_string()
        );
    }

    #[test]
    fn converts_to_snake_case() {
        let generator = Rasn::default();

        assert_eq!(generator.to_rust_snake_case("HelloWorld"), "hello_world");
        assert_eq!(generator.to_rust_snake_case("helloWorld"), "hello_world");
        assert_eq!(generator.to_rust_snake_case("hello-world"), "hello_world");
        assert_eq!(generator.to_rust_snake_case("HELLOWORLD"), "helloworld");
        assert_eq!(generator.to_rust_snake_case("HelloWORLD"), "hello_world");
        assert_eq!(generator.to_rust_snake_case("HELLO-WORLD"), "hello_world");
        assert_eq!(generator.to_rust_snake_case("struct"), "r_struct");
        assert_eq!(generator.to_rust_snake_case("STRUCT"), "r_struct");
    }

    #[test]
    fn detects_fixed_octet_string() {
        assert_eq!(
            OctetString {
                constraints: vec![Constraint::Subtype(ElementSetSpecs {
                    set: constraints::ElementOrSetOperation::Element(
                        constraints::SubtypeElements::SizeConstraint(Box::new(
                            constraints::ElementOrSetOperation::Element(
                                constraints::SubtypeElements::SingleValue {
                                    value: ASN1Value::Integer(4),
                                    extensible: false,
                                },
                            ),
                        )),
                    ),
                    extensible: false,
                })],
            }
            .fixed_size(),
            Some(4)
        );
        assert_eq!(
            OctetString {
                constraints: vec![Constraint::Subtype(ElementSetSpecs {
                    set: constraints::ElementOrSetOperation::Element(
                        constraints::SubtypeElements::SizeConstraint(Box::new(
                            constraints::ElementOrSetOperation::Element(
                                constraints::SubtypeElements::ValueRange {
                                    min: Some(ASN1Value::Integer(1)),
                                    max: Some(ASN1Value::Integer(4)),
                                    extensible: false
                                }
                            ),
                        )),
                    ),
                    extensible: false,
                })],
            }
            .fixed_size(),
            None
        );
        assert_eq!(
            OctetString {
                constraints: vec![]
            }
            .fixed_size(),
            None
        );
    }

    #[test]
    fn formats_empty_oid() {
        assert_eq!(
            quote!(Oid::const_new(&[]).to_owned()).to_string(),
            Rasn::default()
                .format_oid(&ObjectIdentifierValue(vec![]))
                .unwrap()
                .to_string()
        );
    }

    #[test]
    fn formats_numeric_oid() {
        assert_eq!(
            quote!(Oid::const_new(&[42u32, 12u32]).to_owned()).to_string(),
            Rasn::default()
                .format_oid(&ObjectIdentifierValue(vec![
                    ObjectIdentifierArc {
                        name: Some("identifier".into()),
                        number: Some(42)
                    },
                    ObjectIdentifierArc {
                        name: None,
                        number: Some(12)
                    },
                ]))
                .unwrap()
                .to_string()
        );
    }

    #[test]
    fn formats_oid_with_references() {
        assert_eq!(
            quote!(
                Oid::new(&[&[42u32, 12u32], &***REFERENCE, &[42u32]].concat())
                    .unwrap()
                    .to_owned()
            )
            .to_string(),
            Rasn::default()
                .format_oid(&ObjectIdentifierValue(vec![
                    ObjectIdentifierArc {
                        name: Some("identifier".into()),
                        number: Some(42)
                    },
                    ObjectIdentifierArc {
                        name: None,
                        number: Some(12)
                    },
                    ObjectIdentifierArc {
                        name: Some("reference".into()),
                        number: None
                    },
                    ObjectIdentifierArc {
                        name: Some("identifier".into()),
                        number: Some(42)
                    },
                ]))
                .unwrap()
                .to_string()
        );
    }

    #[test]
    fn formats_oid_with_well_known_references() {
        assert_eq!(
            quote!(Oid::const_new(&[1u32, 2u32, 42u32]).to_owned()).to_string(),
            Rasn::default()
                .format_oid(&ObjectIdentifierValue(vec![
                    ObjectIdentifierArc {
                        name: Some("iso".into()),
                        number: None
                    },
                    ObjectIdentifierArc {
                        name: Some("member-body".into()),
                        number: None
                    },
                    ObjectIdentifierArc {
                        name: Some("identifier".into()),
                        number: Some(42)
                    },
                ]))
                .unwrap()
                .to_string()
        );
    }
}
