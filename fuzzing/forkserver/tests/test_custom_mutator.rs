use differential_harness::crash_metadata::create_shared_mutation_info;
use differential_harness::custom_mutator::CustomDifferentialMutator;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

#[test]
#[should_panic(expected = "No encoding mutator configured")]
fn test_mutator_initialization_requires_format() {
    // Test that mutator initialization panics without format config
    let mismatch_found = Arc::new(AtomicBool::new(false));
    let shared_mutation_info = create_shared_mutation_info();
    let _mutator =
        CustomDifferentialMutator::new(None, mismatch_found, shared_mutation_info, false);
}

#[test]
fn test_mutator_initialization_with_asn1() {
    use differential_harness::cli::FormatConfig;
    use differential_harness::encodings::asn1::{parse_codec, Asn1Config};
    use rasn::types::TypeMetadata;

    // Pick a concrete ASN.1 type with an identifier dynamically from the shared
    // inventory so the test remains stable even as the asn1_types crate evolves.
    let metadata = inventory::iter::<TypeMetadata>()
        .find(|m| m.identifier.is_some())
        .expect("Inventory should contain at least one ASN.1 type with an identifier");

    let asn1_config = Asn1Config {
        type_name: metadata.identifier.unwrap().to_string(),
        codec: parse_codec("uper").expect("Failed to parse codec"),
    };

    let format_config = Some(FormatConfig::Asn1(asn1_config));
    let mismatch_found = Arc::new(AtomicBool::new(false));
    let shared_mutation_info = create_shared_mutation_info();

    // This should not panic since we have a valid format config
    let _mutator =
        CustomDifferentialMutator::new(format_config, mismatch_found, shared_mutation_info, false);
    // Test passes if construction does not panic
}

#[test]
fn test_integer_encode_decode() {
    use rasn::types::Integer;

    // Create a sample INTEGER value
    let value = Integer::from(42);
    let input_bytes = rasn::uper::encode(&value).expect("Failed to encode");

    println!("Original bytes: {:?}", input_bytes);
    println!("Original value: {}", value);

    // Test that we can decode it back
    let decoded: Integer = rasn::uper::decode(&input_bytes).expect("Failed to decode");
    assert_eq!(value, decoded);
}

#[test]
fn test_octet_string_encode_decode() {
    use rasn::types::OctetString;

    // Create a sample OCTET STRING value
    let value = OctetString::from(vec![0x48, 0x65, 0x6c, 0x6c, 0x6f]); // "Hello"
    let input_bytes = rasn::uper::encode(&value).expect("Failed to encode");

    println!("Original bytes: {:?}", input_bytes);

    // Test that we can decode it back
    let decoded: OctetString = rasn::uper::decode(&input_bytes).expect("Failed to decode");
    assert_eq!(value, decoded);
}

#[test]
fn test_build_succeeds() {
    // Simple test to ensure the project builds successfully
    println!("Custom mutator implementation compiled successfully!");
}

#[test]
fn post_exec_rewards_only_arms_that_changed_bytes() {
    let mut mutator = CustomDifferentialMutator::reward_test_mutator(vec![0]);

    mutator.assign_post_exec_reward();

    let scheduler = mutator.bandit_handle();
    let scheduler = scheduler.lock().unwrap();
    let arms = scheduler.get_arms();
    assert_eq!(arms[0].total_reward, 1.0);
    assert_eq!(arms[1].total_reward, 0.0);
    assert_eq!(arms[2].total_reward, 0.0);
    assert_eq!(arms[3].total_reward, 0.0);
}

#[test]
fn post_exec_splits_reward_across_successfully_applied_arms() {
    let mut mutator = CustomDifferentialMutator::reward_test_mutator(vec![0, 3]);

    mutator.assign_post_exec_reward();

    let scheduler = mutator.bandit_handle();
    let scheduler = scheduler.lock().unwrap();
    let arms = scheduler.get_arms();
    assert_eq!(arms[0].total_reward, 0.5);
    assert_eq!(arms[1].total_reward, 0.0);
    assert_eq!(arms[2].total_reward, 0.0);
    assert_eq!(arms[3].total_reward, 0.5);
}
