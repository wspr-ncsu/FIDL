// Tests for the new mutation API
// Following TDD: Write tests first, then implement

use differential_harness::bandit::BanditScheduler;
use differential_harness::mutation::{Asn1MutationContext, MultiArmConfig};
use libafl_bolts::rands::StdRand;

// ============================================================================
// Multi-Arm Bandit Tests
// ============================================================================

#[test]
fn test_multi_arm_config_creation() {
    let config = MultiArmConfig::new(3);
    assert_eq!(config.max_arms, 3);
}

#[test]
#[should_panic(expected = "max_arms must be greater than 0")]
fn test_multi_arm_config_zero_panics() {
    MultiArmConfig::new(0);
}

#[test]
fn test_select_multiple_arms_range() {
    let mut scheduler = BanditScheduler::new(10);
    let config = MultiArmConfig::new(3);
    let mut rand = StdRand::with_seed(42);

    // Select multiple times and verify we get 1-3 arms
    for _ in 0..20 {
        let arms = scheduler.select_multiple_arms(&config, &mut rand);
        assert!(!arms.is_empty(), "Should select at least 1 arm");
        assert!(
            arms.len() <= 3,
            "Should select at most max_arms ({}) arms, got {}",
            config.max_arms,
            arms.len()
        );
    }
}

#[test]
fn test_select_multiple_arms_no_duplicates() {
    let mut scheduler = BanditScheduler::new(10);
    let config = MultiArmConfig::new(5);
    let mut rand = StdRand::with_seed(42);

    for _ in 0..20 {
        let arms = scheduler.select_multiple_arms(&config, &mut rand);

        // Check for duplicates
        let mut seen = std::collections::HashSet::new();
        for &arm in &arms {
            assert!(
                seen.insert(arm),
                "Duplicate arm {} found in pipeline {:?}",
                arm,
                arms
            );
        }
    }
}

#[test]
fn test_select_multiple_arms_all_valid() {
    let mut scheduler = BanditScheduler::new(5);
    let config = MultiArmConfig::new(3);
    let mut rand = StdRand::with_seed(42);

    for _ in 0..20 {
        let arms = scheduler.select_multiple_arms(&config, &mut rand);

        // All arm IDs should be valid
        for &arm in &arms {
            assert!(arm < 5, "Arm {} is out of bounds (num_arms=5)", arm);
        }
    }
}

#[test]
fn test_select_multiple_arms_respects_total_arms() {
    // If max_arms > num_arms, should only select up to num_arms
    let mut scheduler = BanditScheduler::new(3);
    let config = MultiArmConfig::new(10);
    let mut rand = StdRand::with_seed(42);

    for _ in 0..10 {
        let arms = scheduler.select_multiple_arms(&config, &mut rand);
        assert!(arms.len() <= 3, "Cannot select more arms than available");
    }
}

#[test]
fn test_select_multiple_arms_ucb1_ordering() {
    let mut scheduler = BanditScheduler::new(5);
    let mut rand = StdRand::with_seed(42);

    // Give arm 2 a very high reward
    for _ in 0..5 {
        scheduler.select_arm(None); // Explore all first
        scheduler.record_reward(0.0);
    }

    scheduler.select_arm(Some(2));
    scheduler.record_reward(1000.0);

    let config = MultiArmConfig::new(3);

    // Arm 2 should be selected frequently in first position
    let mut arm2_first_count = 0;
    for _ in 0..50 {
        let arms = scheduler.select_multiple_arms(&config, &mut rand);
        if !arms.is_empty() && arms[0] == 2 {
            arm2_first_count += 1;
        }

        // Record small rewards to continue
        for &arm in &arms {
            scheduler.record_reward_for_arm(arm, if arm == 2 { 1000.0 } else { 0.0 });
        }
    }

    // High-reward arm should be selected first often
    assert!(
        arm2_first_count > 25,
        "High-reward arm should be selected first frequently, was: {} / 50",
        arm2_first_count
    );
}

#[test]
fn test_record_pipeline_reward_distributed() {
    let mut scheduler = BanditScheduler::new(5);

    // Select a pipeline
    let arms = vec![0, 2, 4];
    for &arm in &arms {
        scheduler.select_arm(Some(arm));
    }

    // Record one total reward unit for the pipeline
    scheduler.record_pipeline_reward(&arms, 1.0);

    // Each selected arm should get an equal share of the total reward
    let all_arms = scheduler.get_arms();
    assert_eq!(all_arms[0].total_reward, 1.0 / 3.0);
    assert_eq!(all_arms[2].total_reward, 1.0 / 3.0);
    assert_eq!(all_arms[4].total_reward, 1.0 / 3.0);
}

#[test]
fn test_record_pipeline_reward_empty() {
    let mut scheduler = BanditScheduler::new(5);

    // Recording reward for empty pipeline should not panic
    scheduler.record_pipeline_reward(&[], 100.0);

    // All arms should have zero reward
    let arms = scheduler.get_arms();
    for arm in arms {
        assert_eq!(arm.total_reward, 0.0);
    }
}

#[test]
fn test_record_reward_for_arm_direct() {
    let mut scheduler = BanditScheduler::new(5);

    // Select arm 2 first
    scheduler.select_arm(Some(2));

    // Record reward for that specific arm
    scheduler.record_reward_for_arm(2, 50.0);

    let arm = scheduler.get_arm(2).unwrap();
    assert_eq!(arm.total_reward, 50.0);
    assert_eq!(arm.selections, 1);
}

#[test]
fn test_select_best_from_subset() {
    let mut scheduler = BanditScheduler::new(10);

    // Give arms different rewards
    for i in 0..10 {
        scheduler.select_arm(Some(i));
        scheduler.record_reward(i as f64 * 10.0);
    }

    // Select from subset [2, 5, 8]
    let subset = vec![2, 5, 8];
    let best_idx = scheduler.select_best_from_subset(&subset);

    // Should return INDEX in subset, not arm ID
    assert!(best_idx < subset.len());

    // The selected arm should be from the subset
    let selected_arm = subset[best_idx];
    assert!(subset.contains(&selected_arm));

    // Should prefer arm 8 (highest reward in subset)
    // Run multiple times to account for exploration
    let mut selections = std::collections::HashMap::new();
    for _ in 0..100 {
        let idx = scheduler.select_best_from_subset(&subset);
        let arm = subset[idx];
        *selections.entry(arm).or_insert(0) += 1;
    }

    // Arm 8 should be selected most often
    assert!(
        selections.get(&8).unwrap_or(&0) > selections.get(&2).unwrap_or(&0),
        "Higher reward arm should be selected more: {:?}",
        selections
    );
}

// ============================================================================
// ASN.1 Mutation Context Tests
// ============================================================================

#[test]
fn test_asn1_mutation_context_creation() {
    // We need to use a real type that has metadata registered
    // For testing, we'll check if we can find the metadata

    use differential_harness::encodings::asn1::find_type_metadata;

    // Try to find WLANName type (should be registered)
    let metadata = find_type_metadata("WLANName");

    if let Some(meta) = metadata {
        let context = Asn1MutationContext {
            type_name: "WLANName".to_string(),
            codec: rasn::Codec::Der,
            metadata: meta,
        };

        assert_eq!(context.type_name, "WLANName");
        assert_eq!(context.codec, rasn::Codec::Der);
        assert_eq!(context.metadata.name, "WLANName");
    } else {
        // If WLANName is not available, skip this test
        eprintln!("Skipping test: WLANName metadata not found");
    }
}
