//! Strategy enums for ASN.1 mutation
//!
//! This module defines strategy enums for type-safe mutation selection.
//! Strategies are referenced directly by enum variant instead of numeric IDs.

use rasn::{types::TypeMetadata, Codec};

use super::metadata::{get_mutation_category, MutationCategory};

/// Returns true if a strategy is TLV-based and applicable to the given codec.
///
/// Every codec is treated as TLV-eligible, so TLV-based strategies are registered
/// as bandit arms regardless of the configured codec rather than being filtered
/// out at construction for PER/OER/XER/JER.
#[inline]
fn is_tlv_codec(_codec: Codec) -> bool {
    true
}

/// Macro to define a strategy enum with automatic all() iterator
macro_rules! define_strategy {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $($variant:ident),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        $vis enum $name {
            $($variant),*
        }

        impl $name {
            /// Iterator over all variants of this strategy
            pub fn all() -> impl Iterator<Item = Self> {
                [$(Self::$variant),*].into_iter()
            }

            /// Count of all variants (for bandit arm allocation)
            pub const COUNT: usize = {
                let mut count = 0;
                $(
                    let _ = stringify!($variant);
                    count += 1;
                )*
                count
            };
        }
    };
}

define_strategy! {
    /// Semantic strategies for mutating INTEGER types
    ///
    /// These mutations operate on decoded INTEGER values, testing
    /// boundary conditions and constraint violations.
    pub enum IntegerSemanticStrategy {
        Min,
        Max,
        Max64,
        Min64,
        RandomSigned,
        RandomUnsigned,
        RandomArbitraryLength,
        AddSmallDelta,
        AddLargeDelta,
        Negate,
        BitwiseFlip,
        Double,
        Halve,
        Increment,
        Decrement,
        SwapAdjacentBytes,
        BitwiseXor,
    }
}

define_strategy! {
    /// Semantic strategies for mutating BIT STRING and OCTET STRING types
    ///
    /// These mutations operate on both BIT STRING and OCTET STRING values, testing bit-level
    /// semantics, padding, alignment, and bit length constraints across all codecs.
    pub enum StringBitsSemanticStrategy {
        // Length manipulation (2 strategies)
        LengthAsBits,
        LengthOffByOne,

        // Non-byte-aligned lengths (3 strategies)
        PartialByte7Bits,
        PartialByte1Bit,
        PartialByteRandom,

        // Bit padding manipulation (4 strategies)
        PaddingAllZeros,
        PaddingAllOnes,
        PaddingRandom,
        PaddingInvalidLength,

        // Bit-level boundary testing (3 strategies)
        ByteBoundary7to9,
        ByteBoundary15to17,
        ExtremeLengthsOddBits,

        // Bit shift mutations (3 strategies)
        BitShiftLeft,
        BitShiftRight,
        BitRotate,

        // Bit flipping at specific positions (2 strategies)
        FlipBoundaryBits,
        FlipPaddingBits,

        // Constraint-based mutations for BIT STRING (3 strategies)
        // Note: SIZE constraints apply to bit length for BIT STRING
        SizeConstraintBoundary,
        AlphabetConstraintBoundary,
        PatternConstraintBoundary,
    }
}

define_strategy! {
    /// Semantic strategies for mutating ENUMERATED types
    ///
    /// These mutations operate on decoded ENUMERATED values, testing
    /// valid and invalid discriminant values.
    pub enum EnumeratedSemanticStrategy {
        Valid,
        Invalid,
        Negative,
    }
}

define_strategy! {
    /// Semantic strategies for mutating NULL types
    ///
    /// NULL types in ASN.1 should always have zero length. These mutations
    /// test implementation handling of malformed NULL encodings.
    pub enum NullSemanticStrategy {
        NonEmptyShort,
        NonEmptyLong,
        NonEmptyRandom,
        MutateTag,
    }
}

define_strategy! {
    /// Semantic strategies for mutating BOOLEAN types
    ///
    /// These mutations test decoder handling of non-canonical BOOLEAN encodings.
    /// BER allows any non-zero value for TRUE, while DER requires 0xFF.
    pub enum BooleanSemanticStrategy {
        TrueRandomNonZero,
        RandomLength,
    }
}

define_strategy! {
    /// Semantic strategies for mutating any string type
    ///
    /// These mutations apply to all ASN.1 string types and test common
    /// parsing, display, and constraint handling issues.
    /// This includes OCTET STRING constraint strategies.
    pub enum StringSemanticStrategy {
        ControlCharNull,
        ControlCharRandom,
        ControlCharPrefix,
        ControlCharSuffix,
        SizeOverflowSmall,
        SizeOverflowLarge,
        SizeMinimum,
        SizeMaximum,
        SizeEmpty,
        SizeUnconstrainedLarge,
        // Constraint-based mutations for OCTET STRING and other byte-based strings
        SizeConstraintBoundary,
        AlphabetConstraintBoundary,
        PatternConstraintBoundary,
    }
}

define_strategy! {
    /// Semantic strategies for mutating UTF8String types
    ///
    /// These mutations test handling of complex Unicode characters including
    /// emojis, combining characters, and recently standardized Unicode.
    pub enum Utf8StringSemanticStrategy {
        InsertInterestingUnicode,
        InsertRtlOverride,
        InsertSurrogateEdge,
        SizeConstraintBoundary,
        AlphabetConstraintBoundary,
        PatternConstraintBoundary,
    }
}

define_strategy! {
    /// Semantic strategies for mutating IA5String types
    ///
    /// IA5String should only contain ASCII (0x00-0x7F). These mutations
    /// test handling of non-ASCII bytes.
    pub enum Ia5StringSemanticStrategy {
        InsertHighBytes,
        AllHighBytes,
        MixedValidInvalid,
        SizeConstraintBoundary,
        AlphabetConstraintBoundary,
        PatternConstraintBoundary,
    }
}

define_strategy! {
    /// Semantic strategies for mutating PrintableString types
    ///
    /// PrintableString only allows A-Z, a-z, 0-9, space, and select punctuation.
    /// These mutations insert disallowed characters.
    pub enum PrintableStringSemanticStrategy {
        InsertInvalidChars,
        AllInvalidChars,
        SizeConstraintBoundary,
        AlphabetConstraintBoundary,
        PatternConstraintBoundary,
    }
}

define_strategy! {
    /// Semantic strategies for mutating NumericString types
    ///
    /// NumericString only allows digits 0-9 and space. These mutations
    /// insert alphabetic and other characters.
    pub enum NumericStringSemanticStrategy {
        InsertUppercase,
        InsertLowercase,
        InsertPunctuation,
        AllLetters,
        MixedContent,
        InsertUnicode,
        SizeConstraintBoundary,
        AlphabetConstraintBoundary,
        PatternConstraintBoundary,
    }
}

define_strategy! {
    /// Semantic strategies for mutating UniversalString types
    ///
    /// UniversalString uses ISO 10646 (essentially Unicode). These mutations
    /// test handling of characters outside valid ranges.
    pub enum UniversalStringSemanticStrategy {
        InsertBeyondUnicode,
        InsertSurrogates,
        InsertNonCharacters,
        InsertUnassigned,
        SizeConstraintBoundary,
        AlphabetConstraintBoundary,
        PatternConstraintBoundary,
    }
}

define_strategy! {
    /// Semantic strategies for mutating REAL types
    ///
    /// REAL represents floating-point values using mantissa * base^exponent.
    /// These mutations test boundary conditions and special values.
    pub enum RealSemanticStrategy {
        PositiveInfinity,
        NegativeInfinity,
        PositiveZero,
        NegativeZero,
        NotANumber,
        SmallPositive,
        SmallNegative,
        LargePositive,
        LargeNegative,
        Denormalized,
    }
}

define_strategy! {
    /// Semantic strategies for mutating TIME types
    ///
    /// These mutations operate on decoded TIME values (UTCTime, GeneralizedTime, DATE),
    /// testing date validity, boundary conditions, and timezone handling.
    pub enum TimeSemanticStrategy {
        // Invalid component values (syntactically valid but logically impossible)
        InvalidMonth,
        InvalidDay,
        InvalidHour,
        InvalidMinute,
        InvalidSecond,

        // Valid date arithmetic (boundary testing)
        IncrementDay,
        DecrementDay,
        IncrementMonth,

        // Timezone manipulation (GeneralizedTime/UTCTime)
        TimezoneFlip,
        TimezoneRandomOffset,
    }
}

define_strategy! {
    /// Semantic strategies for mutating SEQUENCE, SET, and CHOICE types
    ///
    /// These mutations operate on composite ASN.1 types, testing structural
    /// encoding variations, field ordering, and type selection ambiguities.
    pub enum CompositeSemanticStrategy {
        FieldRecursion,
        IndefiniteLength,
        ReorderTypes,
        DuplicateFields,
        TaggingAmbiguity,
        MoreThanOneType,
    }
}

/// Macro to define a composite strategy enum with automatic COUNT and all() iterator
///
/// This macro generates a top-level strategy enum that encompasses multiple sub-strategy types,
/// automatically calculating total strategy count and providing iteration over all variants.
macro_rules! define_composite_strategy {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $($variant:ident($inner:ty)),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        $vis enum $name {
            $($variant($inner)),*
        }

        impl $name {
            /// Total number of strategies across all types (for bandit arm allocation)
            pub const COUNT: usize = 0 $(+ <$inner>::COUNT)*;

            /// Iterator over all strategies across all layers
            pub fn all() -> impl Iterator<Item = Self> {
                let mut result: Box<dyn Iterator<Item = Self>> = Box::new(std::iter::empty());
                $(
                    result = Box::new(result.chain(<$inner>::all().map(Self::$variant)));
                )*
                result
            }
        }
    };
}

define_composite_strategy! {
    /// Semantic layer strategy encompassing all ASN.1 types
    ///
    /// This layer operates on decoded values, testing logical constraints
    /// and boundary conditions while maintaining valid encodings.
    pub enum SemanticStrategy {
        Integer(IntegerSemanticStrategy),
        StringBits(StringBitsSemanticStrategy),
        Enumerated(EnumeratedSemanticStrategy),
        Time(TimeSemanticStrategy),
        Null(NullSemanticStrategy),
        Boolean(BooleanSemanticStrategy),
        String(StringSemanticStrategy),
        Utf8String(Utf8StringSemanticStrategy),
        Ia5String(Ia5StringSemanticStrategy),
        PrintableString(PrintableStringSemanticStrategy),
        NumericString(NumericStringSemanticStrategy),
        UniversalString(UniversalStringSemanticStrategy),
        Real(RealSemanticStrategy),
        Composite(CompositeSemanticStrategy),
    }
}

// ============================================================================
// PLACEHOLDER: Additional layers will be added below
// ============================================================================
// For Phase 1, we only have the Semantic layer. The top-level MutationStrategy
// will initially just wrap SemanticStrategy, and we'll add additional layers
// in subsequent phases.

define_strategy! {
    /// Representation strategies for type-aware encoding mutations
    ///
    /// These mutations preserve semantic values but use different encoding
    /// representations to test decoder robustness.
    pub enum RepresentationStrategy {
        IntegerPaddingLeadingZeros,
        IntegerPaddingLeadingOnes,
        IntegerLongestEncoding,
        BooleanNonCanonical,
        BooleanArbitrary,
    }
}

define_strategy! {
    /// Structural strategies for TLV-level byte mutations
    ///
    /// These mutations work at the raw TLV structure level, testing parser
    /// robustness to malformed encodings. Type-agnostic mutations.
    /// Only applicable to BER/DER codecs.
    pub enum StructuralStrategy {
        // Tag mutations (5 strategies)
        TagFlipConstructed,
        TagChangeClass,
        TagCorruptNumber,
        TagInvalidEncoding,
        TagAddExtra,

        // Length mutations (6 strategies)
        LengthIncorrect,
        LengthNonMinimal,
        LengthIndefinite,
        LengthOverlyLong,
        LengthTruncateValue,
        LengthExtendValue,

        // Value mutations (7 strategies)
        ValueFlipBits,
        ValueRandom,
        ValueInsert,
        ValueDelete,
        ValueAllZeros,
        ValueAllOnes,
        ValueDuplicate,
    }
}

define_strategy! {
    /// Protocol strategies for codec-specific rule violations
    ///
    /// These mutations violate specific encoding rules (DER strictness, BER features)
    /// to test standards compliance.
    pub enum ProtocolStrategy {
        DerRequireMinimalLength,
        DerRequireDefiniteLength,
        DerRequireMinimalInteger,
        DerRequireCanonicalBoolean,
        DerRequireShortestOid,
    }
}

define_composite_strategy! {
    /// Top-level mutation strategy encompassing all 4 layers
    ///
    /// Complete multi-layer mutation architecture:
    /// - Semantic: Value-level mutations (118 strategies), split by type:
    ///   INTEGER 17, BIT/OCTET STRING 20, ENUMERATED 3, TIME 10, NULL 4,
    ///   BOOLEAN 2, OCTET STRING content 13, UTF8String 6, IA5String 6,
    ///   PrintableString 5, NumericString 9, UniversalString 7, REAL 10,
    ///   composite (SEQUENCE/SET/CHOICE) 6
    /// - Representation: Type-aware encoding (5 strategies, BER/DER only)
    /// - Structural: TLV-level bytes (18 strategies, BER/DER only):
    ///   tag 5, length 6, value 7
    /// - Protocol: Codec-specific rules (5 strategies, BER/DER only)
    ///
    /// Total: 146 mutation strategies
    pub enum MutationStrategy {
        Semantic(SemanticStrategy),
        Representation(RepresentationStrategy),
        Structural(StructuralStrategy),
        Protocol(ProtocolStrategy),
    }
}

// ============================================================================
// Codec applicability
// ============================================================================
//
// Many strategies are TLV-based (write raw BER/DER tag+length+value bytes) and
// cannot produce meaningful mutations on PER/JER/XER. Registering them as
// bandit arms when the active codec doesn't match wastes early exploration on
// arms that always return UnsupportedCodec / UnsupportedType. Each enum
// declares which codecs it applies to so Asn1Mutator can filter at startup.

impl CompositeSemanticStrategy {
    pub fn applies_to(self, codec: Codec) -> bool {
        match self {
            // Recurses through semantic mutators, which dispatch per-codec.
            Self::FieldRecursion => true,
            // Indefinite length is a BER-only feature.
            Self::IndefiniteLength => codec == Codec::Ber,
            // TLV reshuffling / duplication / tag tricks require BER or DER.
            Self::ReorderTypes
            | Self::DuplicateFields
            | Self::TaggingAmbiguity
            | Self::MoreThanOneType => is_tlv_codec(codec),
        }
    }
}

fn is_composite(metadata: &TypeMetadata) -> bool {
    matches!(
        get_mutation_category(metadata),
        MutationCategory::Sequence
            | MutationCategory::Set
            | MutationCategory::Choice
            | MutationCategory::SequenceOf
            | MutationCategory::SetOf
    ) || metadata.fields.is_some()
}

fn is_integer(metadata: &TypeMetadata) -> bool {
    get_mutation_category(metadata) == MutationCategory::Integer
}

fn is_boolean(metadata: &TypeMetadata) -> bool {
    get_mutation_category(metadata) == MutationCategory::Boolean
}

fn is_oid(metadata: &TypeMetadata) -> bool {
    matches!(
        metadata.asn_type_name,
        "OBJECT IDENTIFIER" | "RELATIVE-OID" | "RELATIVE OID" | "RELATIVE-OID-IRI"
    )
}

impl SemanticStrategy {
    pub fn applies_to(self, codec: Codec) -> bool {
        match self {
            // Strategies that decode → mutate value → encode_with_codec(...):
            // these work for every codec the type metadata supports.
            Self::Integer(_)
            | Self::StringBits(_)
            | Self::Enumerated(_)
            | Self::Time(_)
            | Self::String(_)
            | Self::Utf8String(_)
            | Self::Ia5String(_)
            | Self::PrintableString(_)
            | Self::NumericString(_)
            | Self::UniversalString(_) => true,
            // These emit raw TLV bytes (0x01/0x05/0x09 tags) and only make
            // sense for BER/DER. On PER/JER/XER the produced bytes are not
            // a valid encoding of the underlying type.
            Self::Null(_) | Self::Boolean(_) | Self::Real(_) => is_tlv_codec(codec),
            Self::Composite(c) => c.applies_to(codec),
        }
    }

    pub fn applies_to_type(self, codec: Codec, metadata: &TypeMetadata) -> bool {
        if !self.applies_to(codec) {
            return false;
        }

        let category = get_mutation_category(metadata);
        match self {
            Self::Integer(_) => category == MutationCategory::Integer,
            Self::StringBits(_) => {
                matches!(
                    category,
                    MutationCategory::BitString | MutationCategory::OctetString
                )
            }
            Self::Enumerated(_) => {
                category == MutationCategory::Enumerated
                    || metadata.enumerated_discriminants.is_some()
            }
            Self::Time(_) => category == MutationCategory::Time,
            Self::Null(_) => category == MutationCategory::Null,
            Self::Boolean(_) => category == MutationCategory::Boolean,
            Self::String(_) => category == MutationCategory::OctetString,
            Self::Utf8String(_) => category == MutationCategory::Utf8String,
            Self::Ia5String(_) => category == MutationCategory::Ia5String,
            Self::PrintableString(_) => category == MutationCategory::PrintableString,
            Self::NumericString(_) => category == MutationCategory::NumericString,
            Self::UniversalString(_) => category == MutationCategory::UniversalString,
            Self::Real(_) => category == MutationCategory::Real,
            Self::Composite(_) => is_composite(metadata),
        }
    }
}

impl RepresentationStrategy {
    pub fn applies_to(self, codec: Codec) -> bool {
        // Integer padding tricks and non-canonical boolean bytes are TLV-only.
        is_tlv_codec(codec)
    }

    pub fn applies_to_type(self, codec: Codec, metadata: &TypeMetadata) -> bool {
        if !self.applies_to(codec) {
            return false;
        }

        match self {
            Self::IntegerPaddingLeadingZeros
            | Self::IntegerPaddingLeadingOnes
            | Self::IntegerLongestEncoding => is_integer(metadata),
            Self::BooleanNonCanonical | Self::BooleanArbitrary => is_boolean(metadata),
        }
    }
}

impl StructuralStrategy {
    pub fn applies_to(self, codec: Codec) -> bool {
        // The entire structural layer manipulates TLV bytes.
        is_tlv_codec(codec)
    }

    pub fn applies_to_type(self, codec: Codec, _metadata: &TypeMetadata) -> bool {
        self.applies_to(codec)
    }
}

impl ProtocolStrategy {
    pub fn applies_to(self, codec: Codec) -> bool {
        // DerRequire* strategies test BER vs DER canonical-form rules.
        is_tlv_codec(codec)
    }

    pub fn applies_to_type(self, codec: Codec, metadata: &TypeMetadata) -> bool {
        if !self.applies_to(codec) {
            return false;
        }

        match self {
            Self::DerRequireMinimalLength | Self::DerRequireDefiniteLength => true,
            Self::DerRequireMinimalInteger => is_integer(metadata),
            Self::DerRequireCanonicalBoolean => is_boolean(metadata),
            Self::DerRequireShortestOid => is_oid(metadata),
        }
    }
}

impl MutationStrategy {
    pub fn applies_to(self, codec: Codec) -> bool {
        match self {
            Self::Semantic(s) => s.applies_to(codec),
            Self::Representation(s) => s.applies_to(codec),
            Self::Structural(s) => s.applies_to(codec),
            Self::Protocol(s) => s.applies_to(codec),
        }
    }

    pub fn applies_to_type(self, codec: Codec, metadata: &TypeMetadata) -> bool {
        match self {
            Self::Semantic(s) => s.applies_to_type(codec, metadata),
            Self::Representation(s) => s.applies_to_type(codec, metadata),
            Self::Structural(s) => s.applies_to_type(codec, metadata),
            Self::Protocol(s) => s.applies_to_type(codec, metadata),
        }
    }
}

// Tests moved to tests/strategy_tests.rs for better organization and comprehensive coverage
