//! Protobuf-specific mutation support
//!
//! This module provides structure-aware mutations for Protobuf messages using
//! the prost-reflect library's runtime reflection capabilities.
//!
//! # Features
//!
//! - **Runtime Reflection**: Uses prost-reflect's MessageDescriptor for runtime type introspection
//! - **Proto2/Proto3 Semantics**: Automatically detects and respects syntax differences
//! - **Field-Level Mutations**: Mutates individual fields while preserving message structure
//! - **Type-Aware Strategies**: Different mutation approaches for scalars, maps, repeated fields, etc.
//!
//! # Proto2 vs Proto3 Handling
//!
//! The mutator automatically detects the Protobuf syntax and applies appropriate semantics:
//!
//! ## Proto2:
//! - Respects `required` fields (never clears them)
//! - Honors `optional` keyword explicitly
//! - Supports default values
//!
//! ## Proto3:
//! - All fields implicitly optional
//! - Tests zero values (0, "", false, etc.)
//! - Supports map syntax natively
//!
//! # Usage Example
//!
//! ```no_run
//! use differential_harness::encodings::protobuf::{
//!     ProtobufConfig, ProtobufMutator, ProtobufStrategy, ScalarStrategy, SemanticStrategy
//! };
//! use libafl_bolts::rands::StdRand;
//! use std::path::PathBuf;
//!
//! // 1. Create config pointing to descriptor file
//! let config = ProtobufConfig {
//!     message_name: "mypackage.MyMessage".to_string(),
//!     descriptor_path: PathBuf::from("messages.desc"),
//! };
//!
//! // 2. Initialize mutator
//! let mut mutator = ProtobufMutator::new(config)
//!     .expect("Failed to load descriptor");
//!
//! // 3. Mutate a message
//! let mut rand = StdRand::with_seed(12345);
//! let input_bytes = vec![0x08, 0x2a]; // Encoded Protobuf message
//! let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Scalar(ScalarStrategy::Clear));
//! let mutated = mutator.mutate_bytes(&input_bytes, &mut rand, &strategy);
//!
//! if let Some(new_bytes) = mutated {
//!     println!("Mutation succeeded: {} bytes", new_bytes.len());
//! }
//! ```
//!
//! # Generating Descriptor Files
//!
//! To create a `.desc` file from `.proto` sources:
//!
//! ```bash
//! # Using protoc compiler
//! protoc --descriptor_set_out=messages.desc \
//!        --include_imports \
//!        mypackage/message.proto
//! ```
//!
//! # Mutation Strategies
//!
//! The mutator applies four core strategies per field:
//!
//! 1. **Clear Field** (strategy 0): Unset the field (tests absence)
//! 2. **Zero Value** (strategy 1): Set to zero/empty (proto3 default)
//! 3. **Boundary Value** (strategy 2): Min/max for type (e.g., INT32_MIN, INT32_MAX)
//! 4. **Random Value** (strategy 3): Arbitrary value within type bounds
//!
//! For proto2 required fields, only strategies 2 and 3 are used (never clear).

use libafl_bolts::rands::Rand;
use prost::Message; // For encode_to_vec() method
use prost_reflect::{DynamicMessage, FieldDescriptor, MessageDescriptor};
use std::num::NonZeroUsize;
use std::path::PathBuf;

pub mod canonical;
pub mod descriptor;
pub mod floats;
pub mod map_wire;
pub mod mutations;
pub mod narrow;
pub mod protocol;
pub mod representation;
pub mod schema;
pub mod strategies;
pub mod strings;
pub mod structural;
pub mod wellknown;
pub mod wire;

use descriptor::load_descriptor_pool;
use mutations::*;

// Re-export strategy enums
pub use strategies::{
    FloatStrategy, MapStrategy, ProtobufStrategy, ProtocolStrategy, RepeatedStrategy,
    RepresentationStrategy, ScalarStrategy, SchemaStrategy, SemanticStrategy, StringStrategy,
    StructuralStrategy, WellKnownStrategy,
};

/// Configuration for Protobuf structure-aware mutations
#[derive(Debug, Clone)]
pub struct ProtobufConfig {
    pub message_name: String,
    pub descriptor_path: PathBuf,
}

/// Error type for Protobuf mutation operations
#[derive(Debug)]
pub enum ProtobufMutationError {
    DescriptorLoadFailed(String),
    TypeNotFound(String),
    DecodeError,
    EncodeError,
    /// Returned when a mutation attempts to set a value that is invalid for the target field,
    /// such as a value that violates the Protobuf schema constraints or cannot be represented.
    InvalidValue,
}

impl std::fmt::Display for ProtobufMutationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DescriptorLoadFailed(msg) => write!(f, "Failed to load descriptor: {}", msg),
            Self::TypeNotFound(msg) => write!(f, "Type not found: {}", msg),
            Self::DecodeError => write!(f, "Failed to decode Protobuf message"),
            Self::EncodeError => write!(f, "Failed to encode Protobuf message"),
            Self::InvalidValue => write!(f, "Invalid value for mutation"),
        }
    }
}

impl std::error::Error for ProtobufMutationError {}

/// Protobuf-specific mutator
///
/// Implements structure-aware mutations based on prost-reflect's MessageDescriptor system.
/// Supports both proto2 and proto3 semantics, including required/optional fields, default
/// values, maps, oneofs, and unknown fields preservation.
#[derive(Debug, Clone)]
pub struct ProtobufMutator {
    /// Message descriptor for the target message type
    /// Note: MessageDescriptor owns its metadata, so we don't need to keep the DescriptorPool
    message_descriptor: MessageDescriptor,
    /// Pre-built vector of all available mutation strategies
    all_strategies: Vec<ProtobufStrategy>,
}

impl ProtobufMutator {
    /// Create a new Protobuf mutator from configuration
    pub fn new(config: ProtobufConfig) -> Result<Self, ProtobufMutationError> {
        // Load descriptor from file
        let descriptor_pool = load_descriptor_pool(&config.descriptor_path)?;

        // Find message type
        let message_descriptor = descriptor_pool
            .get_message_by_name(&config.message_name)
            .ok_or_else(|| {
                ProtobufMutationError::TypeNotFound(format!(
                    "Message '{}' not found in descriptor",
                    config.message_name
                ))
            })?;

        // Detect proto2 vs proto3
        let syntax = message_descriptor.parent_file().syntax();
        eprintln!("Detected Protobuf syntax: {:?}", syntax);

        // Drop arms that cannot fire against this schema so the bandit does
        // not spend exploration on them. Mirrors `Asn1Mutator::new`.
        let mut all_strategies: Vec<ProtobufStrategy> = ProtobufStrategy::all()
            .filter(|s| s.applies_to_message(&message_descriptor))
            .collect();
        if all_strategies.is_empty() {
            all_strategies = ProtobufStrategy::all().collect();
        }

        Ok(Self {
            message_descriptor,
            all_strategies,
        })
    }

    /// Get the message descriptor
    pub fn message_descriptor(&self) -> &MessageDescriptor {
        &self.message_descriptor
    }

    /// Get the number of available mutation strategies
    pub fn num_strategies(&self) -> usize {
        self.all_strategies.len()
    }

    /// Get a strategy by index for bandit arm selection
    pub fn get_strategy(&self, arm: usize) -> Option<&ProtobufStrategy> {
        self.all_strategies.get(arm)
    }

    /// Apply a mutation strategy to encoded Protobuf bytes.
    ///
    /// This is the main mutation entry point. Behaviour depends on the
    /// strategy's layer:
    ///
    /// - **Semantic**: mutations expressed over the decoded message.
    ///   `Scalar` / `Repeated` / `Map` run a full decode → mutate →
    ///   re-encode cycle via `prost-reflect` and return `None` when the
    ///   input is not a valid message. `Float`, `String`, `WellKnown`,
    ///   `Schema` and the `OutOfRange` scalar arm reach their targets
    ///   through the schema but rewrite bytes directly, because
    ///   `DynamicMessage` cannot represent the values they need to emit.
    /// - **Representation**: wire-level rewrites that aim to preserve the
    ///   decoded value (pad varint/tag/length, duplicate or reorder
    ///   records, toggle packed/unpacked).
    /// - **Structural**: byte-level TLV corruptions (wire-type / field
    ///   number / length rewrites, truncate, insert garbage, delete, bit
    ///   flip) plus degenerate `map<K, V>` entries. Generally produces
    ///   invalid messages by design.
    /// - **Protocol**: explicit wire-format rule violations (overlong
    ///   varints past 64 bits, reserved wire types 6/7, field number 0,
    ///   group markers, invalid UTF-8 in strings, zig-zag break,
    ///   non-canonical tag).
    ///
    /// Wire-level strategies operate on the raw byte stream and do not
    /// require a schema match; they return `None` when no suitable target
    /// record exists in the input.
    ///
    /// # Arguments
    /// * `input`    - The bytes to mutate
    /// * `rand`     - Random number generator
    /// * `strategy` - The specific mutation strategy to apply
    ///
    /// # Returns
    /// `Some(mutated_bytes)` if successful, `None` if the strategy
    /// couldn't apply (e.g. decode failed, or no candidate record
    /// available for a wire-level mutator).
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use differential_harness::encodings::protobuf::{ProtobufConfig, ProtobufMutator, ProtobufStrategy, ScalarStrategy, SemanticStrategy};
    /// # use libafl_bolts::rands::StdRand;
    /// # let config = ProtobufConfig { message_name: "test".to_string(), descriptor_path: "test.desc".into() };
    /// # let mut mutator = ProtobufMutator::new(config).unwrap();
    /// let mut rand = StdRand::with_seed(42);
    /// let input = vec![0x08, 0x2a, 0x12, 0x04, 0x74, 0x65, 0x73, 0x74];
    /// let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Scalar(ScalarStrategy::Boundary));
    ///
    /// match mutator.mutate_bytes(&input, &mut rand, &strategy) {
    ///     Some(mutated) => println!("Mutated to {} bytes", mutated.len()),
    ///     None => println!("Strategy not applicable"),
    /// }
    /// ```
    pub fn mutate_bytes<R: Rand>(
        &mut self,
        input: &[u8],
        rand: &mut R,
        strategy: &ProtobufStrategy,
    ) -> Option<Vec<u8>> {
        match strategy {
            ProtobufStrategy::Semantic(s) => self.mutate_semantic(input, rand, *s),
            ProtobufStrategy::Representation(s) => self.mutate_representation(input, rand, *s).ok(),
            ProtobufStrategy::Structural(s) => self.mutate_structural(input, rand, *s).ok(),
            ProtobufStrategy::Protocol(s) => Self::mutate_protocol(input, rand, *s).ok(),
        }
    }

    /// Semantic-layer dispatch: every mutation defined over the decoded
    /// message, whichever way it reaches the bytes.
    fn mutate_semantic<R: Rand>(
        &self,
        input: &[u8],
        rand: &mut R,
        strategy: SemanticStrategy,
    ) -> Option<Vec<u8>> {
        match strategy {
            // `OutOfRange` must bypass the reflection path: `Value::I32`
            // cannot hold a value outside `i32`, so only a wire-level
            // rewrite can put an over-wide varint on the wire.
            SemanticStrategy::Scalar(ScalarStrategy::OutOfRange) => {
                narrow::out_of_range(input, &self.message_descriptor, rand).ok()
            }
            SemanticStrategy::Scalar(_)
            | SemanticStrategy::Repeated(_)
            | SemanticStrategy::Map(_) => self.mutate_via_reflection(input, rand, strategy),
            SemanticStrategy::Float(s) => {
                floats::mutate_float(input, &self.message_descriptor, rand, s).ok()
            }
            SemanticStrategy::Schema(s) => self.mutate_schema(input, rand, s).ok(),
            SemanticStrategy::String(s) => {
                strings::mutate_string(input, &self.message_descriptor, rand, s).ok()
            }
            SemanticStrategy::WellKnown(s) => {
                wellknown::mutate_well_known(input, &self.message_descriptor, rand, s).ok()
            }
        }
    }

    /// Schema-aware mutation: consults the MessageDescriptor for type info.
    fn mutate_schema<R: Rand>(
        &self,
        input: &[u8],
        rand: &mut R,
        strategy: SchemaStrategy,
    ) -> Result<Vec<u8>, ProtobufMutationError> {
        match strategy {
            SchemaStrategy::EnumOutOfRange => {
                schema::enum_out_of_range(input, &self.message_descriptor, rand)
            }
            SchemaStrategy::OneofSwitch => {
                schema::oneof_switch(input, &self.message_descriptor, rand)
            }
            SchemaStrategy::NestedMessageMutate => {
                schema::nested_message_mutate(input, &self.message_descriptor, rand)
            }
            SchemaStrategy::RequiredFieldViolation => {
                schema::required_field_violation(input, &self.message_descriptor, rand)
            }
            SchemaStrategy::FieldTypeConfusion => {
                schema::field_type_confusion(input, &self.message_descriptor, rand)
            }
            SchemaStrategy::NestedSemanticMutate => {
                schema::nested_semantic_mutate(input, &self.message_descriptor, rand)
            }
            SchemaStrategy::InjectUnknownField => {
                schema::inject_unknown_field(input, &self.message_descriptor, rand)
            }
        }
    }

    /// Reflection-based semantic mutation: decode → mutate field → re-encode.
    ///
    /// Serves the `Scalar` / `Repeated` / `Map` arms, whose values all fit in
    /// a `DynamicMessage`. The other semantic families rewrite bytes directly.
    ///
    /// Success is decided on the **decoded** message, not on the encoded
    /// bytes. `DynamicMessage` stores `map<K, V>` entries in a `HashMap`,
    /// so `encode_to_vec` emits them in an arbitrary order and two
    /// encodings of the same logical message routinely differ byte-wise.
    /// Comparing bytes therefore reported a pure map permutation as a
    /// successful mutation, which let a strategy "succeed" on a field it
    /// does not even apply to and stopped the search before it ever
    /// reached its matching field.
    ///
    /// A candidate field is accepted only when both hold:
    ///
    /// 1. `mutate_field_with_strategy` reports that the strategy applies
    ///    to that field's shape (scalar vs. list vs. map), and
    /// 2. the decoded message actually changed.
    ///
    /// If the chosen strategy/field combination is a no-op (for example
    /// `Clear` on an already-absent field, or `BitFlip` on a string where
    /// the only valid flip would invalidate UTF-8) this method tries the
    /// other fields in a random order and falls back to `None` only when
    /// every field is a no-op.
    fn mutate_via_reflection<R: Rand>(
        &self,
        input: &[u8],
        rand: &mut R,
        strategy: SemanticStrategy,
    ) -> Option<Vec<u8>> {
        let msg = match DynamicMessage::decode(self.message_descriptor.clone(), input) {
            Ok(m) => m,
            Err(_) => return None,
        };

        let fields: Vec<FieldDescriptor> = self.message_descriptor.fields().collect();
        if fields.is_empty() {
            return None;
        }

        let n = fields.len();
        let start = rand.below(NonZeroUsize::new(n).unwrap());
        for offset in 0..n {
            let field = &fields[(start + offset) % n];
            let mut candidate = msg.clone();
            if !self.mutate_field_with_strategy(&mut candidate, field, rand, strategy) {
                // Strategy does not apply to this field's shape.
                continue;
            }
            if candidate == msg {
                // Applied, but the value is unchanged.
                continue;
            }
            return Some(canonical::canonicalize_map_order(
                candidate.encode_to_vec(),
                &self.message_descriptor,
            ));
        }
        None
    }

    /// Representation-layer mutation: value-preserving wire tweaks.
    fn mutate_representation<R: Rand>(
        &self,
        input: &[u8],
        rand: &mut R,
        strategy: RepresentationStrategy,
    ) -> Result<Vec<u8>, ProtobufMutationError> {
        match strategy {
            RepresentationStrategy::PadVarint => representation::pad_varint(input, rand),
            RepresentationStrategy::DuplicateRecord => {
                representation::duplicate_record(input, rand)
            }
            RepresentationStrategy::ReorderRecords => representation::reorder_records(input, rand),
            RepresentationStrategy::PadTag => representation::pad_tag(input, rand),
            RepresentationStrategy::PadLengthPrefix => {
                representation::pad_length_prefix(input, rand)
            }
            RepresentationStrategy::TogglePacking => {
                representation::toggle_packing(input, rand, Some(&self.message_descriptor))
            }
            RepresentationStrategy::ConcatMessage => representation::concat_message(input, rand),
        }
    }

    /// Structural-layer mutation: byte-level wire corruptions.
    fn mutate_structural<R: Rand>(
        &self,
        input: &[u8],
        rand: &mut R,
        strategy: StructuralStrategy,
    ) -> Result<Vec<u8>, ProtobufMutationError> {
        match strategy {
            StructuralStrategy::FlipWireType => structural::flip_wire_type(input, rand),
            StructuralStrategy::MutateFieldNumber => structural::mutate_field_number(input, rand),
            StructuralStrategy::CorruptLength => structural::corrupt_length(input, rand),
            StructuralStrategy::Truncate => structural::truncate(input, rand),
            StructuralStrategy::InsertGarbage => structural::insert_garbage(input, rand),
            StructuralStrategy::DeleteRecord => structural::delete_record(input, rand),
            StructuralStrategy::FlipPayloadBits => structural::flip_payload_bits(input, rand),
            StructuralStrategy::SwapRecords => structural::swap_records(input, rand),
            StructuralStrategy::EmptyMessage => structural::empty_message(input, rand),
            StructuralStrategy::RecurseIntoLen => structural::recurse_into_len(input, rand),
            StructuralStrategy::PayloadAllZeros => structural::fill_payload(input, rand, 0x00),
            StructuralStrategy::PayloadAllOnes => structural::fill_payload(input, rand, 0xFF),
            StructuralStrategy::DuplicatePayload => structural::duplicate_payload(input, rand),
            // Map-entry framing needs the schema to locate `map<K, V>` fields.
            StructuralStrategy::MapDuplicateKey
            | StructuralStrategy::MapMissingKey
            | StructuralStrategy::MapMissingValue
            | StructuralStrategy::MapExtraField => {
                map_wire::mutate_map_wire(input, &self.message_descriptor, rand, strategy)
            }
        }
    }

    /// Protocol-layer mutation: explicit wire-format rule violations.
    fn mutate_protocol<R: Rand>(
        input: &[u8],
        rand: &mut R,
        strategy: ProtocolStrategy,
    ) -> Result<Vec<u8>, ProtobufMutationError> {
        match strategy {
            ProtocolStrategy::OverlongVarint => protocol::overlong_varint(input, rand),
            ProtocolStrategy::ReservedWireType => protocol::reserved_wire_type(input, rand),
            ProtocolStrategy::FieldNumberZero => protocol::field_number_zero(input, rand),
            ProtocolStrategy::InjectGroup => protocol::inject_group(input, rand),
            ProtocolStrategy::CorruptUtf8 => protocol::corrupt_utf8(input, rand),
            ProtocolStrategy::BreakZigzag => protocol::break_zigzag(input, rand),
            ProtocolStrategy::NonCanonicalTag => protocol::non_canonical_tag(input, rand),
        }
    }

    /// Mutate a specific field using an explicit strategy from the bandit.
    ///
    /// Returns `true` when the strategy applies to this field's shape and
    /// was attempted, `false` when the field is the wrong shape for the
    /// strategy (e.g. a `Scalar` arm handed a `map` field). A `true`
    /// return does not promise the value changed — the caller compares
    /// the decoded message to decide that.
    fn mutate_field_with_strategy<R: Rand>(
        &self,
        msg: &mut DynamicMessage,
        field: &FieldDescriptor,
        rand: &mut R,
        strategy: SemanticStrategy,
    ) -> bool {
        match strategy {
            SemanticStrategy::Scalar(scalar_strategy) => {
                if field.is_list() || field.is_map() {
                    // Scalar strategy doesn't match field type
                    return false;
                }

                // Handle proto2 required fields (never clear)
                let cardinality = field.cardinality();
                let is_required = matches!(cardinality, prost_reflect::Cardinality::Required);

                if is_required && matches!(scalar_strategy, ScalarStrategy::Clear) {
                    // Can't clear required fields - use boundary value instead
                    set_boundary_value(msg, field, rand);
                    return true;
                }

                match scalar_strategy {
                    ScalarStrategy::Clear => msg.clear_field(field),
                    ScalarStrategy::Zero => set_zero_value(msg, field),
                    ScalarStrategy::Boundary => set_boundary_value(msg, field, rand),
                    ScalarStrategy::Random => mutate_field_value(msg, field, rand),
                    ScalarStrategy::BitFlip => bit_flip_field(msg, field, rand),
                    ScalarStrategy::Increment => delta_field(msg, field, rand, true),
                    ScalarStrategy::Decrement => delta_field(msg, field, rand, false),
                    ScalarStrategy::Negate => negate_field(msg, field),
                    ScalarStrategy::OutOfRange => out_of_range_field(msg, field, rand),
                    ScalarStrategy::AddSmallDelta => add_delta_field(msg, field, rand, false),
                    ScalarStrategy::AddLargeDelta => add_delta_field(msg, field, rand, true),
                    ScalarStrategy::Double => scale_field(msg, field, rand, true),
                    ScalarStrategy::Halve => scale_field(msg, field, rand, false),
                    ScalarStrategy::SwapAdjacentBytes => {
                        swap_adjacent_bytes_field(msg, field, rand)
                    }
                    ScalarStrategy::BitwiseXor => xor_field(msg, field, rand),
                    ScalarStrategy::WalkToMax => walk_toward_bound_field(msg, field, rand, true),
                    ScalarStrategy::WalkToMin => walk_toward_bound_field(msg, field, rand, false),
                }
                true
            }
            SemanticStrategy::Repeated(repeated_strategy) => {
                if !field.is_list() {
                    // Repeated strategy doesn't match field type
                    // (`is_list()` is already false for map fields).
                    return false;
                }
                mutate_repeated_field_with_strategy(msg, field, rand, repeated_strategy);
                true
            }
            SemanticStrategy::Map(map_strategy) => {
                if !field.is_map() {
                    // Map strategy doesn't match field type
                    return false;
                }
                mutate_map_field_with_strategy(msg, field, rand, map_strategy);
                true
            }
            // The remaining semantic families rewrite bytes through the
            // schema and are dispatched before this function is called.
            SemanticStrategy::Schema(_)
            | SemanticStrategy::Float(_)
            | SemanticStrategy::String(_)
            | SemanticStrategy::WellKnown(_) => false,
        }
    }

    /// Mutate a specific field in the message (legacy - uses random selection)
    #[allow(dead_code)]
    fn mutate_field<R: Rand>(
        &self,
        msg: &mut DynamicMessage,
        field: &FieldDescriptor,
        rand: &mut R,
    ) {
        // Handle repeated fields specially
        if field.is_list() {
            mutate_repeated_field(msg, field, rand);
            return;
        }

        // Handle map fields specially
        if field.is_map() {
            mutate_map_field(msg, field, rand);
            return;
        }

        // Handle proto2/proto3 differences
        let syntax = field.parent_message().parent_file().syntax();
        let is_proto3 = matches!(syntax, prost_reflect::Syntax::Proto3);

        // For proto2, check if field is required
        let cardinality = field.cardinality();
        let is_required = matches!(cardinality, prost_reflect::Cardinality::Required);

        // Select mutation strategy
        let strategy = if is_proto3 {
            // Proto3: fields are implicitly optional, test zero values
            rand.below(NonZeroUsize::new(4).unwrap())
        } else if is_required {
            // Proto2 required: never clear, only mutate value
            rand.below(NonZeroUsize::new(2).unwrap()) + 2 // strategies 2 and 3
        } else {
            // Proto2 optional: can clear or mutate
            rand.below(NonZeroUsize::new(4).unwrap())
        };

        match strategy {
            0 => {
                // Clear field (unset)
                msg.clear_field(field);
            }
            1 => {
                // Set to zero/default value
                set_zero_value(msg, field);
            }
            2 => {
                // Set to boundary value
                set_boundary_value(msg, field, rand);
            }
            3 => {
                // Set to random value
                mutate_field_value(msg, field, rand);
            }
            _ => unreachable!(),
        }
    }

    /// Validate that input can be decoded
    pub fn can_decode(&self, input: &[u8]) -> bool {
        DynamicMessage::decode(self.message_descriptor.clone(), input).is_ok()
    }
}
