//! Strategy enums for Protobuf mutation
//!
//! Protobuf mutations are organised into the same four layers as ASN.1, so
//! that both IDLs report against one taxonomy:
//!
//! - **Semantic** (60): mutations defined over the *decoded* message. Scalar,
//!   repeated, map, float, `string`/`bytes` content, schema-aware (enum range,
//!   oneof, required, nested message) and well-known-type rules all belong
//!   here, because each is expressed in terms of a field's declared type
//!   rather than its bytes. Several are applied at the wire level for reach —
//!   a Rust `String` cannot hold a lone surrogate, and `Value::I32` cannot
//!   hold an over-wide varint — but the mutation is still schema-directed.
//! - **Representation** (7): wire-level rewrites that preserve the decoded
//!   value and change only its byte form (padded varints, tags and length
//!   prefixes, reordered or duplicated records, packed/unpacked toggles).
//! - **Structural** (17): byte-level corruption of the tag-length-value
//!   framing (wire-type flips, field-number rewrites, length corruption,
//!   truncation, record deletion) plus the degenerate `map<K, V>` entries
//!   that exist only on the wire.
//! - **Protocol** (7): explicit wire-format spec violations (reserved wire
//!   types, varints past 64 bits, field number zero, group markers, invalid
//!   UTF-8 in strings, broken zig-zag, non-canonical tags).
//!
//! Every strategy names a family and draws its target, position, magnitude
//! and value from the RNG. No strategy emits a fixed rewrite.

// ---------------------------------------------------------------------------
// Semantic layer (decoded-value mutations)
// ---------------------------------------------------------------------------

/// Strategies for mutating scalar fields (int32, string, bool, etc.)
///
/// `Clear`, `Zero`, `Boundary`, `Random` are the four original strategies.
/// `BitFlip`, `Increment`, `Decrement`, `Negate` are delta-style mutations
/// that exercise off-by-one and sign-flip bugs on already-valid values.
///
/// `AddSmallDelta` .. `WalkToMin` are ports of the arithmetic arms in the
/// ASN.1 `IntegerSemanticStrategy` layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum ScalarStrategy {
    Clear = 0,
    Zero = 1,
    Boundary = 2,
    Random = 3,
    BitFlip = 4,
    Increment = 5,
    Decrement = 6,
    Negate = 7,
    /// Stuff a value wider than the field's declared type into a narrow
    /// varint field (e.g. a 64-bit value into an `int32` field). Protobuf
    /// parsers are expected to truncate, but implementations disagree on
    /// whether to reject, sign-extend, or silently wrap.
    OutOfRange = 8,
    AddSmallDelta = 9,
    AddLargeDelta = 10,
    Double = 11,
    Halve = 12,
    SwapAdjacentBytes = 13,
    BitwiseXor = 14,
    WalkToMax = 15,
    WalkToMin = 16,
}

impl ScalarStrategy {
    pub const COUNT: usize = 17;

    pub fn from_id(id: usize) -> Option<Self> {
        match id {
            0 => Some(Self::Clear),
            1 => Some(Self::Zero),
            2 => Some(Self::Boundary),
            3 => Some(Self::Random),
            4 => Some(Self::BitFlip),
            5 => Some(Self::Increment),
            6 => Some(Self::Decrement),
            7 => Some(Self::Negate),
            8 => Some(Self::OutOfRange),
            9 => Some(Self::AddSmallDelta),
            10 => Some(Self::AddLargeDelta),
            11 => Some(Self::Double),
            12 => Some(Self::Halve),
            13 => Some(Self::SwapAdjacentBytes),
            14 => Some(Self::BitwiseXor),
            15 => Some(Self::WalkToMax),
            16 => Some(Self::WalkToMin),
            _ => None,
        }
    }

    pub fn all() -> impl Iterator<Item = Self> {
        [
            Self::Clear,
            Self::Zero,
            Self::Boundary,
            Self::Random,
            Self::BitFlip,
            Self::Increment,
            Self::Decrement,
            Self::Negate,
            Self::OutOfRange,
            Self::AddSmallDelta,
            Self::AddLargeDelta,
            Self::Double,
            Self::Halve,
            Self::SwapAdjacentBytes,
            Self::BitwiseXor,
            Self::WalkToMax,
            Self::WalkToMin,
        ]
        .into_iter()
    }
}

/// IEEE-754 classes for `float` / `double` fields.
///
/// Port of the ASN.1 `RealSemanticStrategy` layer. Each arm randomises every
/// bit its class leaves free.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum FloatStrategy {
    Infinity = 0,
    SignedZero = 1,
    QuietNan = 2,
    SignalingNan = 3,
    Denormal = 4,
    ExtremeNormal = 5,
}

impl FloatStrategy {
    pub const COUNT: usize = 6;

    pub fn from_id(id: usize) -> Option<Self> {
        match id {
            0 => Some(Self::Infinity),
            1 => Some(Self::SignedZero),
            2 => Some(Self::QuietNan),
            3 => Some(Self::SignalingNan),
            4 => Some(Self::Denormal),
            5 => Some(Self::ExtremeNormal),
            _ => None,
        }
    }

    pub fn all() -> impl Iterator<Item = Self> {
        [
            Self::Infinity,
            Self::SignedZero,
            Self::QuietNan,
            Self::SignalingNan,
            Self::Denormal,
            Self::ExtremeNormal,
        ]
        .into_iter()
    }
}

/// Content mutations for `string` and `bytes` fields.
///
/// Port of the ASN.1 string layers. Applied at the wire level because several
/// arms must produce byte sequences a Rust `String` cannot hold (lone
/// surrogates, code points past U+10FFFF, overlong forms) — exactly where
/// proto3's UTF-8 requirement is enforced inconsistently.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum StringStrategy {
    ControlCharNull = 0,
    ControlCharRandom = 1,
    ControlCharPrefix = 2,
    ControlCharSuffix = 3,
    InsertInterestingUnicode = 4,
    InsertRtlOverride = 5,
    InsertSurrogate = 6,
    InsertNoncharacter = 7,
    InsertBeyondUnicode = 8,
    InsertHighBytes = 9,
    OverlongUtf8 = 10,
    SizeLarge = 11,
    LengthPrefixBoundary = 12,
}

impl StringStrategy {
    pub const COUNT: usize = 13;

    pub fn from_id(id: usize) -> Option<Self> {
        match id {
            0 => Some(Self::ControlCharNull),
            1 => Some(Self::ControlCharRandom),
            2 => Some(Self::ControlCharPrefix),
            3 => Some(Self::ControlCharSuffix),
            4 => Some(Self::InsertInterestingUnicode),
            5 => Some(Self::InsertRtlOverride),
            6 => Some(Self::InsertSurrogate),
            7 => Some(Self::InsertNoncharacter),
            8 => Some(Self::InsertBeyondUnicode),
            9 => Some(Self::InsertHighBytes),
            10 => Some(Self::OverlongUtf8),
            11 => Some(Self::SizeLarge),
            12 => Some(Self::LengthPrefixBoundary),
            _ => None,
        }
    }

    pub fn all() -> impl Iterator<Item = Self> {
        [
            Self::ControlCharNull,
            Self::ControlCharRandom,
            Self::ControlCharPrefix,
            Self::ControlCharSuffix,
            Self::InsertInterestingUnicode,
            Self::InsertRtlOverride,
            Self::InsertSurrogate,
            Self::InsertNoncharacter,
            Self::InsertBeyondUnicode,
            Self::InsertHighBytes,
            Self::OverlongUtf8,
            Self::SizeLarge,
            Self::LengthPrefixBoundary,
        ]
        .into_iter()
    }

    pub fn breaks_utf8(self) -> bool {
        matches!(
            self,
            Self::InsertSurrogate
                | Self::InsertBeyondUnicode
                | Self::InsertHighBytes
                | Self::OverlongUtf8
        )
    }
}

/// Semantic mutations for well-known types that carry validation rules.
///
/// Port of the ASN.1 `TimeSemanticStrategy` layer: `Timestamp`, `Duration`,
/// `FieldMask` and `Any` carry range and syntax rules above the encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum WellKnownStrategy {
    TimestampSecondsOutOfRange = 0,
    TimestampNanosOutOfRange = 1,
    TimestampBoundaryWalk = 2,
    DurationSignMismatch = 3,
    DurationOutOfRange = 4,
    FieldMaskInvalidPath = 5,
    AnyInvalidTypeUrl = 6,
}

impl WellKnownStrategy {
    pub const COUNT: usize = 7;

    pub fn from_id(id: usize) -> Option<Self> {
        match id {
            0 => Some(Self::TimestampSecondsOutOfRange),
            1 => Some(Self::TimestampNanosOutOfRange),
            2 => Some(Self::TimestampBoundaryWalk),
            3 => Some(Self::DurationSignMismatch),
            4 => Some(Self::DurationOutOfRange),
            5 => Some(Self::FieldMaskInvalidPath),
            6 => Some(Self::AnyInvalidTypeUrl),
            _ => None,
        }
    }

    pub fn all() -> impl Iterator<Item = Self> {
        [
            Self::TimestampSecondsOutOfRange,
            Self::TimestampNanosOutOfRange,
            Self::TimestampBoundaryWalk,
            Self::DurationSignMismatch,
            Self::DurationOutOfRange,
            Self::FieldMaskInvalidPath,
            Self::AnyInvalidTypeUrl,
        ]
        .into_iter()
    }

    pub fn target_type(self) -> &'static str {
        match self {
            Self::TimestampSecondsOutOfRange
            | Self::TimestampNanosOutOfRange
            | Self::TimestampBoundaryWalk => "google.protobuf.Timestamp",
            Self::DurationSignMismatch | Self::DurationOutOfRange => "google.protobuf.Duration",
            Self::FieldMaskInvalidPath => "google.protobuf.FieldMask",
            Self::AnyInvalidTypeUrl => "google.protobuf.Any",
        }
    }
}

/// Schema-aware strategies that inspect the `MessageDescriptor` to produce
/// mutations the other layers cannot express.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum SchemaStrategy {
    /// Set an enum field to a number outside the declared range (max+k).
    EnumOutOfRange = 0,
    /// Switch the active variant of a `oneof` field group.
    OneofSwitch = 1,
    /// Recurse into a nested message field and apply a structural mutation inside.
    NestedMessageMutate = 2,
    /// Clear a proto2 `required` field (deliberate spec violation).
    RequiredFieldViolation = 3,
    /// Rewrite a record's tag to reuse another schema field's (number, wire_type).
    FieldTypeConfusion = 4,
    NestedSemanticMutate = 5,
    InjectUnknownField = 6,
}

impl SchemaStrategy {
    pub const COUNT: usize = 7;

    pub fn from_id(id: usize) -> Option<Self> {
        match id {
            0 => Some(Self::EnumOutOfRange),
            1 => Some(Self::OneofSwitch),
            2 => Some(Self::NestedMessageMutate),
            3 => Some(Self::RequiredFieldViolation),
            4 => Some(Self::FieldTypeConfusion),
            5 => Some(Self::NestedSemanticMutate),
            6 => Some(Self::InjectUnknownField),
            _ => None,
        }
    }

    pub fn all() -> impl Iterator<Item = Self> {
        [
            Self::EnumOutOfRange,
            Self::OneofSwitch,
            Self::NestedMessageMutate,
            Self::RequiredFieldViolation,
            Self::FieldTypeConfusion,
            Self::NestedSemanticMutate,
            Self::InjectUnknownField,
        ]
        .into_iter()
    }
}

/// Strategies for mutating repeated fields (arrays)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum RepeatedStrategy {
    Clear = 0,
    AddOne = 1,
    RemoveOne = 2,
    MutateElement = 3,
    AddMany = 4,
}

impl RepeatedStrategy {
    pub const COUNT: usize = 5;

    pub fn from_id(id: usize) -> Option<Self> {
        match id {
            0 => Some(Self::Clear),
            1 => Some(Self::AddOne),
            2 => Some(Self::RemoveOne),
            3 => Some(Self::MutateElement),
            4 => Some(Self::AddMany),
            _ => None,
        }
    }

    pub fn all() -> impl Iterator<Item = Self> {
        [
            Self::Clear,
            Self::AddOne,
            Self::RemoveOne,
            Self::MutateElement,
            Self::AddMany,
        ]
        .into_iter()
    }
}

/// Strategies for mutating map fields
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum MapStrategy {
    Clear = 0,
    AddOne = 1,
    RemoveOne = 2,
    MutateValue = 3,
    AddMany = 4,
}

impl MapStrategy {
    pub const COUNT: usize = 5;

    pub fn from_id(id: usize) -> Option<Self> {
        match id {
            0 => Some(Self::Clear),
            1 => Some(Self::AddOne),
            2 => Some(Self::RemoveOne),
            3 => Some(Self::MutateValue),
            4 => Some(Self::AddMany),
            _ => None,
        }
    }

    pub fn all() -> impl Iterator<Item = Self> {
        [
            Self::Clear,
            Self::AddOne,
            Self::RemoveOne,
            Self::MutateValue,
            Self::AddMany,
        ]
        .into_iter()
    }
}

/// Semantic-layer strategy encompassing every Protobuf construct.
///
/// Counterpart to the ASN.1 `SemanticStrategy`: one variant per family of
/// constructs, each carrying that family's sub-enum. A strategy belongs here
/// when it is defined over the *decoded* message — it names a field by its
/// declared type and changes what that field means. Whether the rewrite is
/// carried out through `prost-reflect` or directly on the bytes is an
/// implementation detail; `String`, `Float` and the `OutOfRange` scalar arm
/// go to the wire only because `DynamicMessage` cannot hold the values they
/// need to produce.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SemanticStrategy {
    Scalar(ScalarStrategy),
    Repeated(RepeatedStrategy),
    Map(MapStrategy),
    Float(FloatStrategy),
    Schema(SchemaStrategy),
    String(StringStrategy),
    WellKnown(WellKnownStrategy),
}

impl SemanticStrategy {
    /// Total number of semantic strategies across all construct families.
    pub const COUNT: usize = ScalarStrategy::COUNT
        + RepeatedStrategy::COUNT
        + MapStrategy::COUNT
        + FloatStrategy::COUNT
        + SchemaStrategy::COUNT
        + StringStrategy::COUNT
        + WellKnownStrategy::COUNT;

    pub const SCALAR_BASE: usize = 0;
    pub const REPEATED_BASE: usize = Self::SCALAR_BASE + ScalarStrategy::COUNT;
    pub const MAP_BASE: usize = Self::REPEATED_BASE + RepeatedStrategy::COUNT;
    pub const FLOAT_BASE: usize = Self::MAP_BASE + MapStrategy::COUNT;
    pub const SCHEMA_BASE: usize = Self::FLOAT_BASE + FloatStrategy::COUNT;
    pub const STRING_BASE: usize = Self::SCHEMA_BASE + SchemaStrategy::COUNT;
    pub const WELL_KNOWN_BASE: usize = Self::STRING_BASE + StringStrategy::COUNT;

    /// Convert a semantic-layer ID to a specific strategy.
    pub fn from_id(id: usize) -> Option<Self> {
        if id < Self::REPEATED_BASE {
            ScalarStrategy::from_id(id - Self::SCALAR_BASE).map(Self::Scalar)
        } else if id < Self::MAP_BASE {
            RepeatedStrategy::from_id(id - Self::REPEATED_BASE).map(Self::Repeated)
        } else if id < Self::FLOAT_BASE {
            MapStrategy::from_id(id - Self::MAP_BASE).map(Self::Map)
        } else if id < Self::SCHEMA_BASE {
            FloatStrategy::from_id(id - Self::FLOAT_BASE).map(Self::Float)
        } else if id < Self::STRING_BASE {
            SchemaStrategy::from_id(id - Self::SCHEMA_BASE).map(Self::Schema)
        } else if id < Self::WELL_KNOWN_BASE {
            StringStrategy::from_id(id - Self::STRING_BASE).map(Self::String)
        } else if id < Self::COUNT {
            WellKnownStrategy::from_id(id - Self::WELL_KNOWN_BASE).map(Self::WellKnown)
        } else {
            None
        }
    }

    /// Convert this strategy to its semantic-layer ID.
    pub fn to_id(self) -> usize {
        match self {
            Self::Scalar(s) => Self::SCALAR_BASE + s as usize,
            Self::Repeated(s) => Self::REPEATED_BASE + s as usize,
            Self::Map(s) => Self::MAP_BASE + s as usize,
            Self::Float(s) => Self::FLOAT_BASE + s as usize,
            Self::Schema(s) => Self::SCHEMA_BASE + s as usize,
            Self::String(s) => Self::STRING_BASE + s as usize,
            Self::WellKnown(s) => Self::WELL_KNOWN_BASE + s as usize,
        }
    }

    /// Iterator over every semantic strategy, in ID order.
    pub fn all() -> impl Iterator<Item = Self> {
        ScalarStrategy::all()
            .map(Self::Scalar)
            .chain(RepeatedStrategy::all().map(Self::Repeated))
            .chain(MapStrategy::all().map(Self::Map))
            .chain(FloatStrategy::all().map(Self::Float))
            .chain(SchemaStrategy::all().map(Self::Schema))
            .chain(StringStrategy::all().map(Self::String))
            .chain(WellKnownStrategy::all().map(Self::WellKnown))
    }
}

// ---------------------------------------------------------------------------
// Representation layer (non-canonical but value-preserving encodings)
// ---------------------------------------------------------------------------

/// Wire-level mutations that (ideally) preserve the decoded value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum RepresentationStrategy {
    /// Pad a varint payload with redundant continuation bytes.
    PadVarint = 0,
    /// Duplicate a record (exercises merge semantics).
    DuplicateRecord = 1,
    /// Reorder records within the message.
    ReorderRecords = 2,
    /// Pad the tag varint with redundant continuation bytes.
    PadTag = 3,
    /// Pad the LEN length-prefix varint with redundant continuation bytes.
    PadLengthPrefix = 4,
    /// Convert between packed and unpacked repeated encoding.
    TogglePacking = 5,
    /// Concatenate the full message to itself (tests merge semantics).
    ConcatMessage = 6,
}

impl RepresentationStrategy {
    pub const COUNT: usize = 7;

    pub fn from_id(id: usize) -> Option<Self> {
        match id {
            0 => Some(Self::PadVarint),
            1 => Some(Self::DuplicateRecord),
            2 => Some(Self::ReorderRecords),
            3 => Some(Self::PadTag),
            4 => Some(Self::PadLengthPrefix),
            5 => Some(Self::TogglePacking),
            6 => Some(Self::ConcatMessage),
            _ => None,
        }
    }

    pub fn all() -> impl Iterator<Item = Self> {
        [
            Self::PadVarint,
            Self::DuplicateRecord,
            Self::ReorderRecords,
            Self::PadTag,
            Self::PadLengthPrefix,
            Self::TogglePacking,
            Self::ConcatMessage,
        ]
        .into_iter()
    }
}

// ---------------------------------------------------------------------------
// Structural layer (byte-level wire corruptions)
// ---------------------------------------------------------------------------

/// Structural (byte-level) wire corruptions. These typically produce
/// malformed but parseable-looking records.
///
/// The `Map*` arms corrupt the framing *inside* a `map<K, V>` entry, which is
/// itself a sub-message of `key` = field 1 and `value` = field 2. They belong
/// to this layer rather than the semantic `MapStrategy` because they attack
/// the entry's record structure; `prost-reflect` cannot express an entry with
/// a duplicated key or a missing value at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum StructuralStrategy {
    /// Change a record's wire type while keeping the payload bytes.
    FlipWireType = 0,
    /// Change a record's field number.
    MutateFieldNumber = 1,
    /// Corrupt the declared length of a LEN record.
    CorruptLength = 2,
    /// Truncate the tail of the whole message.
    Truncate = 3,
    /// Insert random garbage bytes at a random position.
    InsertGarbage = 4,
    /// Delete a record entirely.
    DeleteRecord = 5,
    /// Flip random bits inside a record payload.
    FlipPayloadBits = 6,
    /// Swap two specific records' positions.
    SwapRecords = 7,
    /// Replace the message with an empty byte string (all fields absent).
    EmptyMessage = 8,
    /// Recurse into a LEN record and mutate its bytes as a sub-message.
    RecurseIntoLen = 9,
    PayloadAllZeros = 10,
    PayloadAllOnes = 11,
    DuplicatePayload = 12,

    // Map-entry framing corruptions (4 strategies)
    /// Emit a second entry for the same map key with a different value.
    MapDuplicateKey = 13,
    /// Drop the `key` record from a map entry.
    MapMissingKey = 14,
    /// Drop the `value` record from a map entry.
    MapMissingValue = 15,
    /// Add a third, undeclared record to a map entry.
    MapExtraField = 16,
}

impl StructuralStrategy {
    pub const COUNT: usize = 17;

    pub fn from_id(id: usize) -> Option<Self> {
        match id {
            0 => Some(Self::FlipWireType),
            1 => Some(Self::MutateFieldNumber),
            2 => Some(Self::CorruptLength),
            3 => Some(Self::Truncate),
            4 => Some(Self::InsertGarbage),
            5 => Some(Self::DeleteRecord),
            6 => Some(Self::FlipPayloadBits),
            7 => Some(Self::SwapRecords),
            8 => Some(Self::EmptyMessage),
            9 => Some(Self::RecurseIntoLen),
            10 => Some(Self::PayloadAllZeros),
            11 => Some(Self::PayloadAllOnes),
            12 => Some(Self::DuplicatePayload),
            13 => Some(Self::MapDuplicateKey),
            14 => Some(Self::MapMissingKey),
            15 => Some(Self::MapMissingValue),
            16 => Some(Self::MapExtraField),
            _ => None,
        }
    }

    pub fn all() -> impl Iterator<Item = Self> {
        [
            Self::FlipWireType,
            Self::MutateFieldNumber,
            Self::CorruptLength,
            Self::Truncate,
            Self::InsertGarbage,
            Self::DeleteRecord,
            Self::FlipPayloadBits,
            Self::SwapRecords,
            Self::EmptyMessage,
            Self::RecurseIntoLen,
            Self::PayloadAllZeros,
            Self::PayloadAllOnes,
            Self::DuplicatePayload,
            Self::MapDuplicateKey,
            Self::MapMissingKey,
            Self::MapMissingValue,
            Self::MapExtraField,
        ]
        .into_iter()
    }

    /// True for the arms that rewrite the innards of a `map<K, V>` entry.
    pub fn is_map_entry(self) -> bool {
        matches!(
            self,
            Self::MapDuplicateKey
                | Self::MapMissingKey
                | Self::MapMissingValue
                | Self::MapExtraField
        )
    }
}

// ---------------------------------------------------------------------------
// Protocol layer (explicit wire-format rule violations)
// ---------------------------------------------------------------------------

/// Protocol-level mutations that deliberately violate explicit wire-format
/// rules to surface implementations that are more lenient than the spec.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum ProtocolStrategy {
    /// Emit a varint with >10 bytes or >64 significant bits.
    OverlongVarint = 0,
    /// Emit a record with wire-type 6 or 7 (reserved).
    ReservedWireType = 1,
    /// Emit a record with field number 0 (reserved).
    FieldNumberZero = 2,
    /// Inject an SGROUP tag without a matching EGROUP.
    InjectGroup = 3,
    /// Inject invalid UTF-8 bytes into a LEN payload (breaks `string` in proto3).
    CorruptUtf8 = 4,
    /// Flip the sign bit of a varint payload (breaks zig-zag on sint fields).
    BreakZigzag = 5,
    /// Emit a tag encoded with non-canonical (overlong) varint width.
    NonCanonicalTag = 6,
}

impl ProtocolStrategy {
    pub const COUNT: usize = 7;

    pub fn from_id(id: usize) -> Option<Self> {
        match id {
            0 => Some(Self::OverlongVarint),
            1 => Some(Self::ReservedWireType),
            2 => Some(Self::FieldNumberZero),
            3 => Some(Self::InjectGroup),
            4 => Some(Self::CorruptUtf8),
            5 => Some(Self::BreakZigzag),
            6 => Some(Self::NonCanonicalTag),
            _ => None,
        }
    }

    pub fn all() -> impl Iterator<Item = Self> {
        [
            Self::OverlongVarint,
            Self::ReservedWireType,
            Self::FieldNumberZero,
            Self::InjectGroup,
            Self::CorruptUtf8,
            Self::BreakZigzag,
            Self::NonCanonicalTag,
        ]
        .into_iter()
    }
}

// ---------------------------------------------------------------------------
// Top-level strategy
// ---------------------------------------------------------------------------

/// Top-level Protobuf strategy: one variant per mutation layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtobufStrategy {
    Semantic(SemanticStrategy),
    Representation(RepresentationStrategy),
    Structural(StructuralStrategy),
    Protocol(ProtocolStrategy),
}

impl ProtobufStrategy {
    /// Total number of Protobuf strategies across all layers.
    pub const COUNT: usize = SemanticStrategy::COUNT
        + RepresentationStrategy::COUNT
        + StructuralStrategy::COUNT
        + ProtocolStrategy::COUNT;

    pub const SEMANTIC_BASE: usize = 0;
    pub const REPRESENTATION_BASE: usize = Self::SEMANTIC_BASE + SemanticStrategy::COUNT;
    pub const STRUCTURAL_BASE: usize = Self::REPRESENTATION_BASE + RepresentationStrategy::COUNT;
    pub const PROTOCOL_BASE: usize = Self::STRUCTURAL_BASE + StructuralStrategy::COUNT;

    /// Convert a global strategy ID to a specific strategy.
    pub fn from_id(id: usize) -> Option<Self> {
        if id < Self::REPRESENTATION_BASE {
            SemanticStrategy::from_id(id - Self::SEMANTIC_BASE).map(Self::Semantic)
        } else if id < Self::STRUCTURAL_BASE {
            RepresentationStrategy::from_id(id - Self::REPRESENTATION_BASE)
                .map(Self::Representation)
        } else if id < Self::PROTOCOL_BASE {
            StructuralStrategy::from_id(id - Self::STRUCTURAL_BASE).map(Self::Structural)
        } else if id < Self::COUNT {
            ProtocolStrategy::from_id(id - Self::PROTOCOL_BASE).map(Self::Protocol)
        } else {
            None
        }
    }

    /// Convert this strategy to a global strategy ID.
    pub fn to_id(self) -> usize {
        match self {
            Self::Semantic(s) => Self::SEMANTIC_BASE + s.to_id(),
            Self::Representation(r) => Self::REPRESENTATION_BASE + r as usize,
            Self::Structural(s) => Self::STRUCTURAL_BASE + s as usize,
            Self::Protocol(p) => Self::PROTOCOL_BASE + p as usize,
        }
    }

    /// Iterator over all Protobuf strategies across all layers, in ID order.
    pub fn all() -> impl Iterator<Item = Self> {
        SemanticStrategy::all()
            .map(Self::Semantic)
            .chain(RepresentationStrategy::all().map(Self::Representation))
            .chain(StructuralStrategy::all().map(Self::Structural))
            .chain(ProtocolStrategy::all().map(Self::Protocol))
    }
}

// ---------------------------------------------------------------------------
// Schema applicability
// ---------------------------------------------------------------------------
//
// Mirrors `Asn1Mutator`, which filters `MutationStrategy::all()` through
// `applies_to_type(codec, metadata)` at construction so the bandit is never
// handed arms that can only return `InvalidValue`.

use prost_reflect::{Kind, MessageDescriptor};

fn value_fields(
    desc: &MessageDescriptor,
) -> impl Iterator<Item = prost_reflect::FieldDescriptor> + use<'_> {
    desc.fields().filter(|f| !f.is_map())
}

fn has_scalar_field(desc: &MessageDescriptor) -> bool {
    value_fields(desc).any(|f| !f.is_list() && !matches!(f.kind(), Kind::Message(_)))
}

fn has_numeric_field(desc: &MessageDescriptor) -> bool {
    value_fields(desc).any(|f| {
        !f.is_list()
            && matches!(
                f.kind(),
                Kind::Int32
                    | Kind::Int64
                    | Kind::Uint32
                    | Kind::Uint64
                    | Kind::Sint32
                    | Kind::Sint64
                    | Kind::Fixed32
                    | Kind::Fixed64
                    | Kind::Sfixed32
                    | Kind::Sfixed64
                    | Kind::Float
                    | Kind::Double
                    | Kind::Enum(_)
            )
    })
}

fn has_float_field(desc: &MessageDescriptor) -> bool {
    value_fields(desc).any(|f| !f.is_list() && matches!(f.kind(), Kind::Float | Kind::Double))
}

fn has_string_field(desc: &MessageDescriptor) -> bool {
    value_fields(desc).any(|f| matches!(f.kind(), Kind::String | Kind::Bytes))
}

/// `string` fields specifically. `bytes` fields accept arbitrary octets, so
/// the UTF-8-violating arms have nothing to prove against them.
fn has_proto_string_field(desc: &MessageDescriptor) -> bool {
    value_fields(desc).any(|f| matches!(f.kind(), Kind::String))
}

fn has_list_field(desc: &MessageDescriptor) -> bool {
    desc.fields().any(|f| f.is_list() && !f.is_map())
}

fn has_map_field(desc: &MessageDescriptor) -> bool {
    desc.fields().any(|f| f.is_map())
}

fn has_message_field(desc: &MessageDescriptor) -> bool {
    desc.fields()
        .any(|f| !f.is_map() && matches!(f.kind(), Kind::Message(_)))
}

fn has_enum_field(desc: &MessageDescriptor) -> bool {
    value_fields(desc).any(|f| matches!(f.kind(), Kind::Enum(_)))
}

fn has_required_field(desc: &MessageDescriptor) -> bool {
    desc.fields()
        .any(|f| matches!(f.cardinality(), prost_reflect::Cardinality::Required))
}

pub(crate) fn has_well_known_field(desc: &MessageDescriptor, full_name: &str) -> bool {
    desc.fields().any(|f| match f.kind() {
        Kind::Message(m) => m.full_name() == full_name,
        _ => false,
    })
}

impl ScalarStrategy {
    pub fn applies_to_message(self, desc: &MessageDescriptor) -> bool {
        match self {
            Self::Double
            | Self::Halve
            | Self::SwapAdjacentBytes
            | Self::BitwiseXor
            | Self::WalkToMax
            | Self::WalkToMin => has_numeric_field(desc),
            // Dispatched to the wire-level `narrow::out_of_range`, which
            // needs a varint field narrower than 64 bits to overflow.
            Self::OutOfRange => super::narrow::has_narrow_varint_field(desc),
            _ => has_scalar_field(desc),
        }
    }
}

impl FloatStrategy {
    pub fn applies_to_message(self, desc: &MessageDescriptor) -> bool {
        has_float_field(desc)
    }
}

impl StringStrategy {
    pub fn applies_to_message(self, desc: &MessageDescriptor) -> bool {
        // proto3 mandates UTF-8 validation for `string` and says nothing
        // about `bytes`, so the arms that emit invalid UTF-8 need a real
        // `string` field to be testing anything.
        if self.breaks_utf8() {
            has_proto_string_field(desc)
        } else {
            has_string_field(desc)
        }
    }
}

impl WellKnownStrategy {
    pub fn applies_to_message(self, desc: &MessageDescriptor) -> bool {
        has_well_known_field(desc, self.target_type())
    }
}

impl RepeatedStrategy {
    pub fn applies_to_message(self, desc: &MessageDescriptor) -> bool {
        has_list_field(desc)
    }
}

impl MapStrategy {
    pub fn applies_to_message(self, desc: &MessageDescriptor) -> bool {
        has_map_field(desc)
    }
}

impl SchemaStrategy {
    pub fn applies_to_message(self, desc: &MessageDescriptor) -> bool {
        match self {
            Self::EnumOutOfRange => has_enum_field(desc),
            Self::OneofSwitch => desc.oneofs().next().is_some(),
            Self::NestedMessageMutate | Self::NestedSemanticMutate => has_message_field(desc),
            Self::RequiredFieldViolation => has_required_field(desc),
            Self::FieldTypeConfusion => desc.fields().count() >= 2,
            Self::InjectUnknownField => true,
        }
    }
}

impl RepresentationStrategy {
    pub fn applies_to_message(self, desc: &MessageDescriptor) -> bool {
        match self {
            Self::TogglePacking => desc
                .fields()
                .any(|f| f.is_list() && !f.is_map() && !matches!(f.kind(), Kind::Message(_))),
            _ => true,
        }
    }
}

impl StructuralStrategy {
    pub fn applies_to_message(self, desc: &MessageDescriptor) -> bool {
        // The map-entry arms need a `map<K, V>` field to reach into; the rest
        // corrupt framing that every message has.
        !self.is_map_entry() || has_map_field(desc)
    }
}

impl ProtocolStrategy {
    pub fn applies_to_message(self, desc: &MessageDescriptor) -> bool {
        match self {
            Self::CorruptUtf8 => has_string_field(desc),
            _ => true,
        }
    }
}

impl SemanticStrategy {
    pub fn applies_to_message(self, desc: &MessageDescriptor) -> bool {
        match self {
            Self::Scalar(s) => s.applies_to_message(desc),
            Self::Repeated(s) => s.applies_to_message(desc),
            Self::Map(s) => s.applies_to_message(desc),
            Self::Float(s) => s.applies_to_message(desc),
            Self::Schema(s) => s.applies_to_message(desc),
            Self::String(s) => s.applies_to_message(desc),
            Self::WellKnown(s) => s.applies_to_message(desc),
        }
    }
}

impl ProtobufStrategy {
    pub fn applies_to_message(self, desc: &MessageDescriptor) -> bool {
        match self {
            Self::Semantic(s) => s.applies_to_message(desc),
            Self::Representation(s) => s.applies_to_message(desc),
            Self::Structural(s) => s.applies_to_message(desc),
            Self::Protocol(s) => s.applies_to_message(desc),
        }
    }
}
