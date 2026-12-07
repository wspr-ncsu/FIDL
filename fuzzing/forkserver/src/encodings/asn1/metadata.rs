use rasn::types::constraints::Bounded;
use rasn::types::{Constraint, FieldOptionality, Tag, TypeMetadata};

// Re-export the shared inventory lookup function (using identifier-based lookup)
pub use asn1_types::inventory::find_by_identifier as find_type_metadata;

/// Extract integer value range from constraints
/// Returns (min, max)
pub fn get_integer_range(metadata: &TypeMetadata) -> Option<(Option<i128>, Option<i128>)> {
    for constraint in metadata.constraints {
        if let Constraint::Value(v) = constraint {
            return match &*v.constraint {
                Bounded::Range { start, end } => Some((*start, *end)),
                Bounded::Single(val) => Some((Some(*val), Some(*val))),
                Bounded::None => None,
            };
        }
    }
    None
}

/// Extract size constraints (for strings, SEQUENCE OF, etc.)
/// Returns (min, max) in bytes/elements
pub fn get_size_range(metadata: &TypeMetadata) -> Option<(Option<usize>, Option<usize>)> {
    for constraint in metadata.constraints {
        if let Constraint::Size(s) = constraint {
            return match &*s.constraint {
                Bounded::Range { start, end } => Some((*start, *end)),
                Bounded::Single(val) => {
                    let size = *val;
                    Some((Some(size), Some(size)))
                }
                Bounded::None => None,
            };
        }
    }
    None
}

/// Check if field is optional (has Optional or Default optionality)
#[allow(dead_code)]
pub fn is_optional(metadata: &TypeMetadata) -> bool {
    matches!(
        metadata.optionality,
        FieldOptionality::Optional | FieldOptionality::Default(_)
    )
}

/// Check if type is extensible
#[allow(dead_code)]
pub fn is_extensible(metadata: &TypeMetadata) -> bool {
    metadata.is_extensible
}

/// Mutation strategy based on ASN.1 type
/// TODO: We will add categories to this enum that do not map directly to ASN.1 types, so it makes sense to call this a category.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MutationCategory {
    Integer,
    BitString,
    OctetString,
    Utf8String,
    Ia5String,
    PrintableString,
    NumericString,
    UniversalString,
    Time,
    Boolean,
    Null,
    Real,
    Sequence,
    Set,
    Choice,
    Enumerated,
    SequenceOf,
    SetOf,
    Other,
}

/// Determine mutation strategy using Tag matching
pub fn get_mutation_category(metadata: &TypeMetadata) -> MutationCategory {
    // Use tag comparison for most types
    match metadata.tag {
        Some(tag) if tag == Tag::INTEGER => MutationCategory::Integer,
        Some(tag) if tag == Tag::BIT_STRING => MutationCategory::BitString,
        Some(tag) if tag == Tag::OCTET_STRING => MutationCategory::OctetString,
        Some(tag) if tag == Tag::UTF8_STRING => MutationCategory::Utf8String,
        Some(tag) if tag == Tag::IA5_STRING => MutationCategory::Ia5String,
        Some(tag) if tag == Tag::PRINTABLE_STRING => MutationCategory::PrintableString,
        Some(tag) if tag == Tag::NUMERIC_STRING => MutationCategory::NumericString,
        Some(tag) if tag == Tag::UNIVERSAL_STRING => MutationCategory::UniversalString,
        Some(tag) if tag == Tag::UTC_TIME => MutationCategory::Time,
        Some(tag) if tag == Tag::GENERALIZED_TIME => MutationCategory::Time,
        Some(tag) if tag == Tag::DATE => MutationCategory::Time,
        Some(tag) if tag == Tag::BOOL => MutationCategory::Boolean,
        Some(tag) if tag == Tag::NULL => MutationCategory::Null,
        Some(tag) if tag == Tag::REAL => MutationCategory::Real,
        Some(tag) if tag == Tag::SEQUENCE => MutationCategory::Sequence,
        Some(tag) if tag == Tag::SET => MutationCategory::Set,
        Some(tag) if tag == Tag::ENUMERATED => MutationCategory::Enumerated,
        Some(Tag::EOC) => MutationCategory::Choice, // CHOICE uses EOC tag
        _ => {
            // Fallback to string matching for complex types or when tag is None
            match metadata.asn_type_name {
                "INTEGER" => MutationCategory::Integer,
                "BIT STRING" => MutationCategory::BitString,
                "OCTET STRING" => MutationCategory::OctetString,
                "UTF8String" => MutationCategory::Utf8String,
                "IA5String" => MutationCategory::Ia5String,
                "PrintableString" => MutationCategory::PrintableString,
                "NumericString" => MutationCategory::NumericString,
                "UniversalString" => MutationCategory::UniversalString,
                "ENUMERATED" => MutationCategory::Enumerated,
                "BOOLEAN" => MutationCategory::Boolean,
                "NULL" => MutationCategory::Null,
                "REAL" => MutationCategory::Real,
                "SEQUENCE" => MutationCategory::Sequence,
                "SET" => MutationCategory::Set,
                "SEQUENCE OF" => MutationCategory::SequenceOf,
                "SET OF" => MutationCategory::SetOf,
                "CHOICE" => MutationCategory::Choice,
                "UTCTime" | "GeneralizedTime" | "DATE" => MutationCategory::Time,
                _ => MutationCategory::Other,
            }
        }
    }
}
