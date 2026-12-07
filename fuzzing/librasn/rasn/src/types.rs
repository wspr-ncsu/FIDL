//! # ASN.1 Data Types
//! The `types` modules is a collection of Rust types and data structures that
//! are defined to represent various ASN.1 data types, and renamed to use
//! ASN.1's terminology.

mod any;
mod identifier;
mod instance;
mod open;
mod prefix;
mod tag;

pub mod constraints;
pub mod fields;
pub mod variants;

pub(crate) mod constructed;
pub(crate) mod date;
pub(crate) mod integer;
pub(crate) mod oid;

pub(crate) mod real;

pub(crate) mod strings;

use crate::macros::constraints;
use alloc::boxed::Box;

pub use {
    self::{
        any::Any,
        constraints::{
            Constraint, Constraints, ContainingConstraint, Extensible, InnerSubtypeConstraint,
            PatternConstraint, PropertySettingsConstraint, RelationalConstraint, TableConstraint,
            UserDefinedConstraint,
        },
        constructed::{Constructed, SequenceOf, SetOf},
        identifier::Identifier,
        instance::InstanceOf,
        integer::{ConstrainedInteger, Integer, IntegerType},
        oid::{ObjectIdentifier, Oid},
        open::Open,
        prefix::{Explicit, Implicit},
        strings::{
            BitStr, BitString, BmpString, FixedBitString, FixedOctetString, GeneralString,
            GraphicString, Ia5String, NumericString, OctetString, PrintableString, TeletexString,
            Utf8String, VisibleString,
        },
        tag::{Class, Tag, TagTree},
    },
    rasn_derive::{AsnType, Metadata},
};

pub use self::real::RealType;

///  The `UniversalString` type.
pub type UniversalString = Implicit<tag::UNIVERSAL_STRING, Utf8String>;
///  The `UTCTime` type.
pub type UtcTime = chrono::DateTime<chrono::Utc>;
///  The `GeneralizedTime` type.
pub type GeneralizedTime = chrono::DateTime<chrono::FixedOffset>;
/// The `Date` type.
pub type Date = chrono::NaiveDate;

/// Trait for compile-time metadata about ASN.1 types.
///
/// This trait is automatically implemented by the `#[derive(AsnType)]` macro
/// and provides compile-time information about ASN.1 type properties such as
/// constraints, tags, and extensibility. This metadata is used internally by
/// the codec implementations and can be accessed via the type system.
pub trait Metadata {
    /// Returns the ASN.1 type name (e.g., "SEQUENCE", "CHOICE", "INTEGER").
    fn asn_type_name() -> &'static str;

    /// Returns `true` if the type has a size constraint.
    fn has_size_constraint() -> bool;

    /// Returns `true` if the type has a value constraint.
    fn has_value_constraint() -> bool;

    /// Returns `true` if the type has a permitted alphabet constraint.
    fn has_permitted_alphabet_constraint() -> bool;

    /// Returns `true` if the type is extensible (can have extension additions).
    fn is_extensible() -> bool;

    /// Returns the ASN.1 tag for this type.
    fn tag() -> crate::types::Tag;

    /// Returns the constraints applied to this type.
    fn constraints() -> crate::types::Constraints;
}

/// Runtime representation of ASN.1 default values
/// Used in metadata to store default values with full type information
#[derive(Debug, Clone, PartialEq)]
pub enum DefaultValue {
    /// NULL value
    Null,
    /// Boolean value
    Boolean(bool),
    /// Integer value (supports full ASN.1 integer range)
    Integer(i128),
    /// Real/float value
    Real(f64),
    /// String value (UTF8String, IA5String, etc.)
    String(&'static str),
    /// Bit string as a slice of booleans
    BitString(&'static [bool]),
    /// Octet string as a slice of bytes
    OctetString(&'static [u8]),
    /// Enumerated value (the identifier name)
    Enumerated(&'static str),
    /// Reference to a value defined elsewhere (e.g., a constant)
    /// Contains the identifier name of the referenced value
    Reference(&'static str),
    /// CHOICE value with variant name and inner value
    Choice {
        /// The name of the CHOICE variant
        variant_name: &'static str,
        /// The default value for the inner type of this variant
        inner_value: &'static DefaultValue,
    },
    /// SEQUENCE or SET value with named fields
    SequenceOrSet(&'static [(Option<&'static str>, &'static DefaultValue)]),
}

/// Field optionality in ASN.1
#[derive(Debug, Clone, PartialEq)]
pub enum FieldOptionality {
    /// Field must be present
    Required,
    /// Field can be omitted (OPTIONAL keyword)
    Optional,
    /// Field can be omitted, has a default value (DEFAULT keyword)
    Default(&'static DefaultValue),
}

/// Runtime registry entry for ASN.1 types with metadata
/// Used with the `inventory` crate to collect all types at compile time
#[derive(Debug, Clone)]
pub struct TypeMetadata {
    /// The Rust type name
    pub name: &'static str,
    /// The ASN.1 identifier as specified in the schema (e.g., "AMF-Identifier")
    /// May differ from the Rust name due to naming conventions
    pub identifier: Option<&'static str>,
    /// The ASN.1 type name (e.g., "SEQUENCE", "CHOICE", "INTEGER")
    pub asn_type_name: &'static str,
    /// Field optionality (Required, Optional, or Default with value)
    pub optionality: FieldOptionality,
    /// Whether the type is extensible
    pub is_extensible: bool,
    /// ASN.1 constraints on this type (Value, Size, PermittedAlphabet, Pattern, Table, etc.)
    /// This is the full constraint array preserving all constraint types for inspection.
    /// For encoding purposes, use `Constraints::new(constraints)` to get the processed form.
    pub constraints: &'static [Constraint],
    /// For constructed types (SEQUENCE, CHOICE, SET), contains metadata for each field
    /// This enables recursive traversal of the type structure
    pub fields: Option<&'static [TypeMetadata]>,
    /// Whether this type contains recursive references to itself (useful for depth-limited fuzzing)
    pub is_recursive: bool,
    /// Whether this field/variant is in the extension list (for SEQUENCE/SET/CHOICE members)
    pub is_extension: bool,
    /// Tag information for this type (class and value)
    pub tag: Option<Tag>,
    /// For ENUMERATED types, the list of valid variant identifiers (reuses IDENTIFIERS from Enumerated trait)
    pub enumerated_identifiers: Option<&'static [&'static str]>,
    /// For ENUMERATED types, the list of discriminant values (same order as identifiers)
    pub enumerated_discriminants: Option<&'static [isize]>,
    /// Decode bytes into a type-erased Box<dyn Any>
    /// The concrete type T is captured at compile time in the generated function
    pub decode_fn: Option<
        fn(
            &[u8],
            crate::Codec,
        ) -> Result<alloc::boxed::Box<dyn core::any::Any>, crate::error::DecodeError>,
    >,
    /// Encode a type-erased value back to bytes
    /// The function will downcast &dyn Any to the correct type T internally
    pub encode_fn: Option<
        fn(
            &dyn core::any::Any,
            crate::Codec,
        ) -> Result<alloc::vec::Vec<u8>, crate::error::EncodeError>,
    >,

    // === Field Accessor Functions ===
    // These enable structure-aware mutation by providing type-erased field access.
    // Generated by the compiler for SEQUENCE, SET, and CHOICE types.

    /// Clone a type-erased value.
    /// Returns a new Box<dyn Any> containing a clone of the value.
    /// Works for any type that implements Clone.
    pub clone_fn: Option<fn(&dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any>>,

    /// Get a field value by index from a type-erased value.
    /// For SEQUENCE/SET: returns the field at the given index.
    /// For CHOICE: index 0 returns the inner value of the current variant.
    /// Returns None if the index is out of bounds or the type doesn't match.
    pub get_field_fn: Option<
        fn(&dyn core::any::Any, usize) -> Option<alloc::boxed::Box<dyn core::any::Any>>,
    >,

    /// Set a field value by index on a type-erased value.
    /// For SEQUENCE/SET: sets the field at the given index.
    /// For CHOICE: index 0 sets the inner value (same variant), otherwise creates new variant.
    /// Returns true if successful, false if index out of bounds or type mismatch.
    pub set_field_fn:
        Option<fn(&mut dyn core::any::Any, usize, alloc::boxed::Box<dyn core::any::Any>) -> bool>,

    /// For CHOICE types only: get the index of the currently active variant.
    /// Returns None for non-CHOICE types.
    pub choice_variant_index_fn: Option<fn(&dyn core::any::Any) -> Option<usize>>,
}

impl TypeMetadata {
    /// Returns true if the field is optional or has a default value
    pub fn is_optional(&self) -> bool {
        matches!(
            self.optionality,
            FieldOptionality::Optional | FieldOptionality::Default(_)
        )
    }

    /// Returns the default value if this field has one
    pub fn default_value(&self) -> Option<&'static DefaultValue> {
        match &self.optionality {
            FieldOptionality::Default(val) => Some(val),
            _ => None,
        }
    }

    /// Returns the number of fields for SEQUENCE/SET types, or 1 for CHOICE.
    /// Returns 0 for primitive types.
    pub fn field_count(&self) -> usize {
        self.fields.map_or(0, |f| f.len())
    }

    /// Clone a type-erased value using the generated clone function.
    /// Returns None if clone_fn is not available.
    pub fn clone_value(
        &self,
        value: &dyn core::any::Any,
    ) -> Option<alloc::boxed::Box<dyn core::any::Any>> {
        self.clone_fn.map(|f| f(value))
    }

    /// Get a field value by index from a type-erased value.
    /// Returns None if get_field_fn is not available or index is out of bounds.
    pub fn get_field(
        &self,
        value: &dyn core::any::Any,
        index: usize,
    ) -> Option<alloc::boxed::Box<dyn core::any::Any>> {
        self.get_field_fn.and_then(|f| f(value, index))
    }

    /// Set a field value by index on a type-erased value.
    /// Returns false if set_field_fn is not available or operation failed.
    pub fn set_field(
        &self,
        value: &mut dyn core::any::Any,
        index: usize,
        field_value: alloc::boxed::Box<dyn core::any::Any>,
    ) -> bool {
        self.set_field_fn.map_or(false, |f| f(value, index, field_value))
    }

    /// Get the active variant index for CHOICE types.
    /// Returns None for non-CHOICE types or if the function is not available.
    pub fn get_choice_variant(&self, value: &dyn core::any::Any) -> Option<usize> {
        self.choice_variant_index_fn.and_then(|f| f(value))
    }

    /// Returns true if this type has field accessor functions available.
    pub fn has_field_accessors(&self) -> bool {
        self.get_field_fn.is_some() && self.set_field_fn.is_some()
    }

    /// Returns true if this is a SEQUENCE type.
    pub fn is_sequence(&self) -> bool {
        self.asn_type_name == "SEQUENCE"
    }

    /// Returns true if this is a SET type.
    pub fn is_set(&self) -> bool {
        self.asn_type_name == "SET"
    }

    /// Returns true if this is a CHOICE type.
    pub fn is_choice(&self) -> bool {
        self.asn_type_name == "CHOICE"
    }

    /// Returns true if this is a SEQUENCE OF or SET OF type.
    pub fn is_sequence_of(&self) -> bool {
        self.asn_type_name == "SEQUENCE OF" || self.asn_type_name == "SET OF"
    }

    /// Returns true if this is an ENUMERATED type.
    pub fn is_enumerated(&self) -> bool {
        self.asn_type_name == "ENUMERATED"
    }

    /// Returns true if this is a constructed type (SEQUENCE, SET, CHOICE, SEQUENCE OF, SET OF).
    pub fn is_constructed(&self) -> bool {
        matches!(
            self.asn_type_name,
            "SEQUENCE" | "SET" | "CHOICE" | "SEQUENCE OF" | "SET OF"
        )
    }
}

// Collect TypeMetadata instances for runtime type registry
inventory::collect!(TypeMetadata);

/// A trait representing any type that can represented in ASN.1.
pub trait AsnType {
    /// The associated tag for the type.
    ///
    /// **Note** When implementing CHOICE types, this should be set to
    /// [`Tag::EOC`] and instead set the [`Self::TAG_TREE`] constant to contain
    /// all variants.
    const TAG: Tag;
    /// The root of this type's tree of tag's if it a CHOICE type, otherwise its
    /// `Leaf` that points [`Self::TAG`].
    const TAG_TREE: TagTree = TagTree::Leaf(Self::TAG);

    /// The set of constraints for values of the given type.
    const CONSTRAINTS: Constraints = Constraints::NONE;

    /// Identifier of an ASN.1 type as specified in the original specification
    /// if not identical with the identifier of `Self`
    const IDENTIFIER: Identifier = Identifier::EMPTY;

    /// Whether the type is choice type. PER/OER encoding rules require this knowledge.
    const IS_CHOICE: bool = false;

    /// Whether the type is present with value. `OPTIONAL` fields are common in `SEQUENCE` or `SET`.
    ///
    /// Custom implementation is only used for `OPTIONAL` type.
    fn is_present(&self) -> bool {
        true
    }
}

/// A `CHOICE` value.
pub trait Choice: Sized {
    /// Variants contained in the "root component list".
    const VARIANTS: &'static [TagTree];
    /// Constraint for the choice type, based on the number of root components. Used for PER encoding.
    const VARIANCE_CONSTRAINT: Constraints;
    /// Variants contained in the list of extensions.
    const EXTENDED_VARIANTS: Option<&'static [TagTree]> = None;
    /// Variant identifiers for text-based encoding rules
    const IDENTIFIERS: &'static [&'static str];
}

/// A `CHOICE` value.
pub trait DecodeChoice: Choice + crate::Decode {
    /// Decode the choice value based on the provided `tag`.
    fn from_tag<D: crate::Decoder>(decoder: &mut D, tag: Tag) -> Result<Self, D::Error>;
}

/// A `ENUMERATED` value.
pub trait Enumerated: Sized + 'static + PartialEq + Copy + core::fmt::Debug + AsnType {
    /// Variants contained in the "root component list".
    const VARIANTS: &'static [Self];
    /// Variants contained in the list of extensions.
    const EXTENDED_VARIANTS: Option<&'static [Self]>;

    /// Variants contained in the "root component list" mapped to their respective discriminant.
    const DISCRIMINANTS: &'static [(Self, isize)];
    /// Variants contained in the list of extensions mapped to their respective discriminant, if
    /// present.
    const EXTENDED_DISCRIMINANTS: Option<&'static [(Self, isize)]>;

    /// Identifiers of enum variants
    const IDENTIFIERS: &'static [&'static str];

    /// Returns the number of "root" variants for a given type.
    fn variance() -> usize {
        Self::VARIANTS.len()
    }

    /// Returns the number of "extended" variants for a given type.
    #[must_use]
    fn extended_variance() -> usize {
        Self::EXTENDED_VARIANTS.map_or(0, <[Self]>::len)
    }

    /// Returns the number of "root" and "extended" variants for a given type.
    #[must_use]
    fn complete_variance() -> usize {
        Self::variance() + Self::extended_variance()
    }

    /// Whether `self` is a variant contained in `Self::EXTENDED_VARIANTS`.
    fn is_extended_variant(&self) -> bool {
        Self::EXTENDED_VARIANTS.is_some_and(|array| array.iter().any(|variant| variant == self))
    }

    /// Returns the enumeration for the variant, if it's an extended variant
    /// then it will return it's extended enumeration index.
    fn enumeration_index(&self) -> usize {
        if self.is_extended_variant() {
            Self::EXTENDED_VARIANTS
                .unwrap()
                .iter()
                .position(|lhs| lhs == self)
                .unwrap_or_else(|| self.discriminant() as usize)
        } else {
            Self::VARIANTS
                .iter()
                .position(|lhs| lhs == self)
                .unwrap_or(self.discriminant() as usize)
        }
    }

    /// Returns the discriminant value of `self`.
    fn discriminant(&self) -> isize {
        Self::DISCRIMINANTS
            .iter()
            .chain(
                Self::EXTENDED_DISCRIMINANTS
                    .iter()
                    .flat_map(|array| array.iter()),
            )
            .find_map(|(lhs, value)| (lhs == self).then_some(*value))
            .expect("variant not defined in `Enumerated`")
    }

    /// Returns a variant, if the provided discriminant matches any variant.
    fn from_discriminant(value: isize) -> Option<Self> {
        Self::DISCRIMINANTS
            .iter()
            .chain(
                Self::EXTENDED_DISCRIMINANTS
                    .iter()
                    .flat_map(|array| array.iter()),
            )
            .find_map(|(variant, discriminant)| (value == *discriminant).then_some(*variant))
    }

    /// Returns a variant, if the index matches any "root" variant.
    fn from_enumeration_index(index: usize) -> Option<Self> {
        Self::VARIANTS.get(index).copied()
    }

    /// Returns a variant, if the index matches any "extended" variant.
    #[must_use]
    fn from_extended_enumeration_index(index: usize) -> Option<Self> {
        Self::EXTENDED_VARIANTS.and_then(|array| array.get(index).copied())
    }

    /// Returns the variant identifier
    fn identifier(&self) -> &'static str {
        let index = if self.is_extended_variant() {
            Self::EXTENDED_VARIANTS
                .unwrap()
                .iter()
                .position(|lhs| lhs == self)
                .unwrap()
                + Self::VARIANTS.len()
        } else {
            Self::VARIANTS
                .iter()
                .position(|lhs| lhs == self)
                .expect("Variant not defined in Enumerated::VARIANTS")
        };
        Self::IDENTIFIERS[index]
    }

    /// Returns a variant, if the provided identifier matches any variant.
    #[must_use]
    fn from_identifier(identifier: &str) -> Option<Self> {
        Self::IDENTIFIERS
            .iter()
            .enumerate()
            .find(|id| id.1.eq(&identifier))
            .and_then(|(i, _)| {
                if i < Self::VARIANTS.len() {
                    Self::VARIANTS.get(i).copied()
                } else {
                    Self::EXTENDED_VARIANTS
                        .and_then(|array| array.get(i - Self::VARIANTS.len()).copied())
                }
            })
    }
}

macro_rules! asn_type {
    ($($name:ty: $value:ident),+) => {
        $(
            impl AsnType for $name {
                const TAG: Tag = Tag::$value;
                const IDENTIFIER: Identifier = Identifier::$value;
            }
        )+
    }
}

asn_type! {
    bool: BOOL,
    Integer: INTEGER,
    OctetString: OCTET_STRING,
    ObjectIdentifier: OBJECT_IDENTIFIER,
    Oid: OBJECT_IDENTIFIER,
    Utf8String: UTF8_STRING,
    UtcTime: UTC_TIME,
    GeneralizedTime: GENERALIZED_TIME,
    (): NULL,
    &'_ str: UTF8_STRING

}

macro_rules! asn_integer_type {
    ($($int:ty),+ $(,)?) => {
        $(
            impl AsnType for $int {
                const TAG: Tag = Tag::INTEGER;
                const IDENTIFIER: Identifier = Identifier::INTEGER;
                #[allow(clippy::cast_possible_wrap)]
                const CONSTRAINTS: Constraints = constraints!(value_constraint!((<$int>::MIN as i128), (<$int>::MAX as i128)));
            }
        )+
    }
}

asn_integer_type! {
    i8,
    i16,
    i32,
    i64,
    i128,
    isize,
    u8,
    u16,
    u32,
    u64,
    u128, // TODO upper constraint truncated
    usize,
}
impl AsnType for num_bigint::BigInt {
    const TAG: Tag = Tag::INTEGER;
    const IDENTIFIER: Identifier = Identifier::INTEGER;
}

impl AsnType for str {
    const TAG: Tag = Tag::UTF8_STRING;
    const IDENTIFIER: Identifier = Identifier::UTF8_STRING;
}

impl<T: AsnType> AsnType for &'_ T {
    const TAG: Tag = T::TAG;
    const TAG_TREE: TagTree = T::TAG_TREE;
    const IDENTIFIER: Identifier = T::IDENTIFIER;

    fn is_present(&self) -> bool {
        (*self).is_present()
    }
}

impl<T: AsnType> AsnType for Box<T> {
    const TAG: Tag = T::TAG;
    const TAG_TREE: TagTree = T::TAG_TREE;
    const IDENTIFIER: Identifier = T::IDENTIFIER;
}

impl<T: AsnType> AsnType for alloc::vec::Vec<T> {
    const TAG: Tag = Tag::SEQUENCE;
    const IDENTIFIER: Identifier = Identifier::SEQUENCE_OF;
}

impl<T: AsnType> AsnType for Option<T> {
    const TAG: Tag = T::TAG;
    const TAG_TREE: TagTree = T::TAG_TREE;
    const IDENTIFIER: Identifier = T::IDENTIFIER;

    fn is_present(&self) -> bool {
        self.is_some()
    }
}

impl<T> AsnType for SetOf<T> {
    const TAG: Tag = Tag::SET;
    const IDENTIFIER: Identifier = Identifier::SET_OF;
}

impl<T: AsnType, const N: usize> AsnType for [T; N] {
    const TAG: Tag = Tag::SEQUENCE;
    const CONSTRAINTS: Constraints = constraints!(size_constraint!(N));
    const IDENTIFIER: Identifier = Identifier::SEQUENCE_OF;
}

impl<T> AsnType for &'_ [T] {
    const TAG: Tag = Tag::SEQUENCE;
    const IDENTIFIER: Identifier = Identifier::SEQUENCE_OF;
}

impl AsnType for Any {
    const TAG: Tag = Tag::EOC;
    const TAG_TREE: TagTree = TagTree::Choice(&[]);
}

#[cfg(feature = "f32")]
impl AsnType for f32 {
    const TAG: Tag = Tag::REAL;
    const IDENTIFIER: Identifier = Identifier::REAL;
}

#[cfg(feature = "f64")]
impl AsnType for f64 {
    const TAG: Tag = Tag::REAL;
    const IDENTIFIER: Identifier = Identifier::REAL;
}

impl<T> AsnType for core::marker::PhantomData<T> {
    const TAG: Tag = Tag::NULL;
    const TAG_TREE: TagTree = TagTree::Leaf(Tag::NULL);
}
