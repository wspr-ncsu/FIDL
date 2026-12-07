// Functional tests for Protobuf mutation

use differential_harness::cli::FormatConfig;
use differential_harness::crash_metadata::create_shared_mutation_info;
use differential_harness::custom_mutator::CustomDifferentialMutator;
use differential_harness::encodings::protobuf::{
    ProtobufConfig, ProtobufMutator, ProtobufStrategy, ScalarStrategy, SemanticStrategy,
};
use libafl_bolts::rands::StdRand;
use prost::Message;
use prost_reflect::{DynamicMessage, Value};
use std::path::PathBuf;

/// Get path to test fixture
fn fixture_path(filename: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(filename)
}

#[test]
fn test_protobuf_mutator_can_load_simple_descriptor() {
    // Test that we can load the generated proto3 descriptor
    let config = ProtobufConfig {
        message_name: "test.SimpleMessage".to_string(),
        descriptor_path: fixture_path("simple_message.desc"),
    };

    let mutator = ProtobufMutator::new(config);
    assert!(mutator.is_ok(), "Failed to load simple descriptor");

    let mutator = mutator.unwrap();
    assert_eq!(
        mutator.message_descriptor().full_name(),
        "test.SimpleMessage"
    );
}

#[test]
fn test_protobuf_mutator_can_decode_valid_message() {
    let config = ProtobufConfig {
        message_name: "test.SimpleMessage".to_string(),
        descriptor_path: fixture_path("simple_message.desc"),
    };

    let mutator = ProtobufMutator::new(config).unwrap();

    // Create a valid SimpleMessage: id=42, name="test", active=true
    let mut msg = DynamicMessage::new(mutator.message_descriptor().clone());
    msg.set_field_by_name("id", Value::I32(42));
    msg.set_field_by_name("name", Value::String("test".to_string()));
    msg.set_field_by_name("active", Value::Bool(true));

    let encoded = msg.encode_to_vec();

    // Verify the mutator can decode it
    assert!(mutator.can_decode(&encoded));
}

#[test]
fn test_protobuf_mutator_produces_different_output() {
    let config = ProtobufConfig {
        message_name: "test.SimpleMessage".to_string(),
        descriptor_path: fixture_path("simple_message.desc"),
    };

    let mut mutator = ProtobufMutator::new(config).unwrap();
    let mut rand = StdRand::with_seed(12345);

    // Create initial message
    let mut msg = DynamicMessage::new(mutator.message_descriptor().clone());
    msg.set_field_by_name("id", Value::I32(42));
    msg.set_field_by_name("name", Value::String("original".to_string()));
    msg.set_field_by_name("active", Value::Bool(false));

    let original_bytes = msg.encode_to_vec();

    // Try different strategies until we find one that produces different output
    // (With bandit-based selection, we need to try different strategies explicitly)
    let mut found_difference = false;

    for scalar_strategy in ScalarStrategy::all() {
        let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Scalar(scalar_strategy));
        if let Some(mutated_bytes) = mutator.mutate_bytes(&original_bytes, &mut rand, &strategy) {
            if mutated_bytes != original_bytes {
                found_difference = true;
                break;
            }
        }
    }

    assert!(
        found_difference,
        "At least one mutation strategy should produce different output"
    );
}

#[test]
fn test_protobuf_mutator_produces_valid_messages() {
    let config = ProtobufConfig {
        message_name: "test.SimpleMessage".to_string(),
        descriptor_path: fixture_path("simple_message.desc"),
    };

    let mut mutator = ProtobufMutator::new(config).unwrap();
    let mut rand = StdRand::with_seed(12345);

    // Create initial message
    let mut msg = DynamicMessage::new(mutator.message_descriptor().clone());
    msg.set_field_by_name("id", Value::I32(100));
    msg.set_field_by_name("name", Value::String("test".to_string()));
    msg.set_field_by_name("active", Value::Bool(true));

    let original_bytes = msg.encode_to_vec();

    // Perform multiple mutations with different strategies and verify all outputs are valid
    for scalar_strategy in ScalarStrategy::all() {
        let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Scalar(scalar_strategy));
        for _ in 0..5 {
            if let Some(mutated_bytes) = mutator.mutate_bytes(&original_bytes, &mut rand, &strategy)
            {
                // Mutated message should be decodable
                assert!(
                    mutator.can_decode(&mutated_bytes),
                    "Mutated message should be valid"
                );

                // Should be able to decode it as a DynamicMessage
                let decoded = DynamicMessage::decode(
                    mutator.message_descriptor().clone(),
                    mutated_bytes.as_slice(),
                );
                assert!(decoded.is_ok(), "Should be able to decode mutated message");
            }
        }
    }
}

#[test]
fn test_proto2_required_field_never_cleared() {
    let config = ProtobufConfig {
        message_name: "test.Proto2Message".to_string(),
        descriptor_path: fixture_path("proto2_message.desc"),
    };

    let mut mutator = ProtobufMutator::new(config).unwrap();
    let mut rand = StdRand::with_seed(12345);

    // Create initial proto2 message with required id field set
    let mut msg = DynamicMessage::new(mutator.message_descriptor().clone());
    msg.set_field_by_name("id", Value::I32(42));
    msg.set_field_by_name("name", Value::String("test".to_string()));

    let original_bytes = msg.encode_to_vec();

    // Perform many mutations with different strategies
    for scalar_strategy in ScalarStrategy::all() {
        let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Scalar(scalar_strategy));
        for _ in 0..12 {
            if let Some(mutated_bytes) = mutator.mutate_bytes(&original_bytes, &mut rand, &strategy)
            {
                // Decode the mutated message
                if let Ok(decoded_msg) = DynamicMessage::decode(
                    mutator.message_descriptor().clone(),
                    mutated_bytes.as_slice(),
                ) {
                    // Check that the required 'id' field is never cleared
                    let id_field = mutator
                        .message_descriptor()
                        .get_field_by_name("id")
                        .expect("id field should exist");

                    let id_value = decoded_msg.get_field(&id_field);

                    // The id field should always have a value (never default/unset)
                    match id_value.as_ref() {
                        Value::I32(_) => {
                            // Good - required field has a value
                        }
                        _ => {
                            panic!(
                                "Required field 'id' should always be I32, got: {:?}",
                                id_value
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn test_proto3_fields_can_be_cleared() {
    let config = ProtobufConfig {
        message_name: "test.SimpleMessage".to_string(),
        descriptor_path: fixture_path("simple_message.desc"),
    };

    let mut mutator = ProtobufMutator::new(config).unwrap();
    let mut rand = StdRand::with_seed(12345);

    // Create initial message with all fields set
    let mut msg = DynamicMessage::new(mutator.message_descriptor().clone());
    msg.set_field_by_name("id", Value::I32(42));
    msg.set_field_by_name("name", Value::String("test".to_string()));
    msg.set_field_by_name("active", Value::Bool(true));

    let original_bytes = msg.encode_to_vec();

    // Test that proto3 fields can be cleared using the clear and zero-value strategies
    let mut found_cleared_field = false;

    // Try multiple times with different strategies since mutation picks a random field
    for scalar_strategy in ScalarStrategy::all() {
        let strategy = ProtobufStrategy::Semantic(SemanticStrategy::Scalar(scalar_strategy));
        for _ in 0..10 {
            // Multiple attempts since field selection might be random
            if let Some(mutated_bytes) = mutator.mutate_bytes(&original_bytes, &mut rand, &strategy)
            {
                if let Ok(decoded_msg) = DynamicMessage::decode(
                    mutator.message_descriptor().clone(),
                    mutated_bytes.as_slice(),
                ) {
                    // Check if any string field is at its zero value (empty string)
                    let name_field = mutator
                        .message_descriptor()
                        .get_field_by_name("name")
                        .unwrap();
                    let name_value = decoded_msg.get_field(&name_field);

                    if matches!(name_value.as_ref(), Value::String(s) if s.is_empty()) {
                        found_cleared_field = true;
                        break;
                    }

                    // Also check the id field for zero value
                    let id_field = mutator
                        .message_descriptor()
                        .get_field_by_name("id")
                        .unwrap();
                    let id_value = decoded_msg.get_field(&id_field);

                    if matches!(id_value.as_ref(), Value::I32(0)) {
                        found_cleared_field = true;
                        break;
                    }
                }
            }
            if found_cleared_field {
                break;
            }
        }
        if found_cleared_field {
            break;
        }
    }

    // In proto3, fields should be clearable using clear/zero strategies
    assert!(
        found_cleared_field,
        "Proto3 fields should be cleared to zero values with clear/zero strategies"
    );
}

#[test]
fn test_custom_mutator_initialization_with_protobuf() {
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;

    // Test that CustomDifferentialMutator can be initialized with Protobuf config
    let protobuf_config = ProtobufConfig {
        message_name: "test.SimpleMessage".to_string(),
        descriptor_path: fixture_path("simple_message.desc"),
    };

    let mismatch_found = Arc::new(AtomicBool::new(false));
    let shared_mutation_info = create_shared_mutation_info();
    let mutator = CustomDifferentialMutator::new(
        Some(FormatConfig::Protobuf(protobuf_config)),
        mismatch_found,
        shared_mutation_info,
        false,
    );

    // Verify mutator was created successfully
    assert!(format!("{:?}", mutator).contains("CustomDifferentialMutator"));
}

#[test]
fn test_protobuf_mutation_does_not_duplicate() {
    let config = ProtobufConfig {
        message_name: "test.SimpleMessage".to_string(),
        descriptor_path: fixture_path("simple_message.desc"),
    };

    let mut mutator = ProtobufMutator::new(config).unwrap();
    let mut rand = StdRand::with_seed(12345);

    // Create initial message
    let mut msg = DynamicMessage::new(mutator.message_descriptor().clone());
    msg.set_field_by_name("id", Value::I32(42));
    let original_bytes = msg.encode_to_vec();

    // Generate multiple mutations using different strategies
    let mut mutations = Vec::new();

    // Cycle through all Protobuf strategies to get diversity
    for strategy in ProtobufStrategy::all() {
        for _ in 0..2 {
            // Try each strategy twice
            if let Some(mutated) = mutator.mutate_bytes(&original_bytes, &mut rand, &strategy) {
                mutations.push(mutated);
            }
        }
    }

    // With different strategies, we should see variety (not all identical)
    let unique_count = mutations
        .iter()
        .collect::<std::collections::HashSet<_>>()
        .len();

    assert!(
        unique_count > 1,
        "Should generate diverse mutations using different strategies, got {} unique out of {}",
        unique_count,
        mutations.len()
    );
}
