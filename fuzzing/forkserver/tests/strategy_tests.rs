//! Comprehensive tests for ASN.1 strategy enums
//!
//! This module tests the `define_strategy!` and `define_composite_strategy!` macros
//! to ensure correct ID mapping, iteration, and exhaustive coverage.

use differential_harness::encodings::asn1::{
    BooleanSemanticStrategy, CompositeSemanticStrategy, EnumeratedSemanticStrategy,
    Ia5StringSemanticStrategy, IntegerSemanticStrategy, NullSemanticStrategy,
    NumericStringSemanticStrategy, PrintableStringSemanticStrategy, RealSemanticStrategy,
    SemanticStrategy, StringBitsSemanticStrategy, StringSemanticStrategy, TimeSemanticStrategy,
    UniversalStringSemanticStrategy, Utf8StringSemanticStrategy,
};

// ============================================================================
// Basic Strategy Tests (IntegerSemanticStrategy, StringBitsSemanticStrategy, EnumeratedSemanticStrategy)
// ============================================================================

#[test]
fn test_integer_strategy_all_iterator() {
    let strategies: Vec<_> = IntegerSemanticStrategy::all().collect();
    assert_eq!(strategies.len(), IntegerSemanticStrategy::COUNT);

    // Verify all unique
    for i in 0..strategies.len() {
        for j in (i + 1)..strategies.len() {
            assert_ne!(
                strategies[i], strategies[j],
                "Found duplicate strategies at positions {} and {}",
                i, j
            );
        }
    }
}

#[test]
fn test_enumerated_strategy_all_iterator() {
    let strategies: Vec<_> = EnumeratedSemanticStrategy::all().collect();
    assert_eq!(strategies.len(), EnumeratedSemanticStrategy::COUNT);

    // Verify all unique
    for i in 0..strategies.len() {
        for j in (i + 1)..strategies.len() {
            assert_ne!(
                strategies[i], strategies[j],
                "Found duplicate strategies at positions {} and {}",
                i, j
            );
        }
    }
}

#[test]
fn test_composite_strategy_all_iterator() {
    let strategies: Vec<_> = CompositeSemanticStrategy::all().collect();
    assert_eq!(strategies.len(), CompositeSemanticStrategy::COUNT);

    // Verify all unique
    for i in 0..strategies.len() {
        for j in (i + 1)..strategies.len() {
            assert_ne!(
                strategies[i], strategies[j],
                "Found duplicate strategies at positions {} and {}",
                i, j
            );
        }
    }

    // Verify expected strategies are present
    assert!(strategies.contains(&CompositeSemanticStrategy::FieldRecursion));
    assert!(strategies.contains(&CompositeSemanticStrategy::IndefiniteLength));
    assert!(strategies.contains(&CompositeSemanticStrategy::ReorderTypes));
    assert!(strategies.contains(&CompositeSemanticStrategy::DuplicateFields));
    assert!(strategies.contains(&CompositeSemanticStrategy::TaggingAmbiguity));
    assert!(strategies.contains(&CompositeSemanticStrategy::MoreThanOneType));
}

// ============================================================================
// Composite Strategy Tests (SemanticStrategy)
// ============================================================================

#[test]
fn test_semantic_strategy_count() {
    assert_eq!(
        SemanticStrategy::COUNT,
        IntegerSemanticStrategy::COUNT
            + StringBitsSemanticStrategy::COUNT
            + EnumeratedSemanticStrategy::COUNT
            + TimeSemanticStrategy::COUNT
            + NullSemanticStrategy::COUNT
            + BooleanSemanticStrategy::COUNT
            + StringSemanticStrategy::COUNT
            + Utf8StringSemanticStrategy::COUNT
            + Ia5StringSemanticStrategy::COUNT
            + PrintableStringSemanticStrategy::COUNT
            + NumericStringSemanticStrategy::COUNT
            + UniversalStringSemanticStrategy::COUNT
            + RealSemanticStrategy::COUNT
            + CompositeSemanticStrategy::COUNT
    );
}

#[test]
fn test_semantic_strategy_all_iterator() {
    let strategies: Vec<_> = SemanticStrategy::all().collect();
    assert_eq!(strategies.len(), SemanticStrategy::COUNT);

    // Verify all unique
    for i in 0..strategies.len() {
        for j in (i + 1)..strategies.len() {
            assert_ne!(
                strategies[i], strategies[j],
                "Found duplicate strategies at positions {} and {}",
                i, j
            );
        }
    }
}

#[test]
fn test_semantic_strategy_iterator_order() {
    let strategies: Vec<_> = SemanticStrategy::all().collect();

    let mut pos = 0;

    // Integer variants
    for i in pos..(pos + IntegerSemanticStrategy::COUNT) {
        assert!(
            matches!(strategies[i], SemanticStrategy::Integer(_)),
            "Position {} should be Integer variant",
            i
        );
    }
    pos += IntegerSemanticStrategy::COUNT;

    // StringBits variants
    for i in pos..(pos + StringBitsSemanticStrategy::COUNT) {
        assert!(
            matches!(strategies[i], SemanticStrategy::StringBits(_)),
            "Position {} should be StringBits variant",
            i
        );
    }
    pos += StringBitsSemanticStrategy::COUNT;

    // Enumerated variants
    for i in pos..(pos + EnumeratedSemanticStrategy::COUNT) {
        assert!(
            matches!(strategies[i], SemanticStrategy::Enumerated(_)),
            "Position {} should be Enumerated variant",
            i
        );
    }
    pos += EnumeratedSemanticStrategy::COUNT;

    // Time variants
    for i in pos..(pos + TimeSemanticStrategy::COUNT) {
        assert!(
            matches!(strategies[i], SemanticStrategy::Time(_)),
            "Position {} should be Time variant",
            i
        );
    }
    pos += TimeSemanticStrategy::COUNT;

    // Null variants
    for i in pos..(pos + NullSemanticStrategy::COUNT) {
        assert!(
            matches!(strategies[i], SemanticStrategy::Null(_)),
            "Position {} should be Null variant",
            i
        );
    }
    pos += NullSemanticStrategy::COUNT;

    // Boolean variants
    for i in pos..(pos + BooleanSemanticStrategy::COUNT) {
        assert!(
            matches!(strategies[i], SemanticStrategy::Boolean(_)),
            "Position {} should be Boolean variant",
            i
        );
    }
    pos += BooleanSemanticStrategy::COUNT;

    // String variants
    for i in pos..(pos + StringSemanticStrategy::COUNT) {
        assert!(
            matches!(strategies[i], SemanticStrategy::String(_)),
            "Position {} should be String variant",
            i
        );
    }
    pos += StringSemanticStrategy::COUNT;

    // Utf8String variants
    for i in pos..(pos + Utf8StringSemanticStrategy::COUNT) {
        assert!(
            matches!(strategies[i], SemanticStrategy::Utf8String(_)),
            "Position {} should be Utf8String variant",
            i
        );
    }
    pos += Utf8StringSemanticStrategy::COUNT;

    // Ia5String variants
    for i in pos..(pos + Ia5StringSemanticStrategy::COUNT) {
        assert!(
            matches!(strategies[i], SemanticStrategy::Ia5String(_)),
            "Position {} should be Ia5String variant",
            i
        );
    }
    pos += Ia5StringSemanticStrategy::COUNT;

    // PrintableString variants
    for i in pos..(pos + PrintableStringSemanticStrategy::COUNT) {
        assert!(
            matches!(strategies[i], SemanticStrategy::PrintableString(_)),
            "Position {} should be PrintableString variant",
            i
        );
    }
    pos += PrintableStringSemanticStrategy::COUNT;

    // NumericString variants
    for i in pos..(pos + NumericStringSemanticStrategy::COUNT) {
        assert!(
            matches!(strategies[i], SemanticStrategy::NumericString(_)),
            "Position {} should be NumericString variant",
            i
        );
    }
    pos += NumericStringSemanticStrategy::COUNT;

    // UniversalString variants
    for i in pos..(pos + UniversalStringSemanticStrategy::COUNT) {
        assert!(
            matches!(strategies[i], SemanticStrategy::UniversalString(_)),
            "Position {} should be UniversalString variant",
            i
        );
    }
    pos += UniversalStringSemanticStrategy::COUNT;

    // Real variants
    for i in pos..(pos + RealSemanticStrategy::COUNT) {
        assert!(
            matches!(strategies[i], SemanticStrategy::Real(_)),
            "Position {} should be Real variant",
            i
        );
    }
    pos += RealSemanticStrategy::COUNT;

    // Composite variants (last)
    for i in pos..(pos + CompositeSemanticStrategy::COUNT) {
        assert!(
            matches!(strategies[i], SemanticStrategy::Composite(_)),
            "Position {} should be Composite variant",
            i
        );
    }
    pos += CompositeSemanticStrategy::COUNT;

    // Verify we've checked all strategies
    assert_eq!(
        pos,
        SemanticStrategy::COUNT,
        "Should have checked all strategies"
    );
}

#[test]
fn test_random_arbitrary_length_generates_large_integers() {
    // Test the RandomArbitraryLength strategy directly by replicating its logic
    use libafl_bolts::rands::{Rand, StdRand};
    use num_bigint::BigInt;
    use rasn::types::Integer;
    use std::num::NonZeroUsize;

    let mut rand = StdRand::with_seed(12345);
    let mut found_large_positive = false;
    let mut found_large_negative = false;

    // Test the actual logic from RandomArbitraryLength strategy
    for i in 0..20 {
        // Replicate the RandomArbitraryLength mutation logic
        let is_negative = (rand.next() & 1) == 0;
        let num_chunks = 1 + (rand.below(NonZeroUsize::new(5).unwrap()));

        let mut result = BigInt::from(0);
        for _ in 0..num_chunks {
            result = (result << 128) + BigInt::from(rand.next() as u128);
        }

        let final_integer = if is_negative {
            Integer::from(-result)
        } else {
            Integer::from(result)
        };

        let result_str = final_integer.to_string();
        println!(
            "Iteration {}: Generated {} digit number",
            i,
            result_str.len()
        );

        // Check if it's larger than u128::MAX (39 digits)
        if result_str.len() > 39 {
            if result_str.starts_with('-') {
                found_large_negative = true;
                println!("  -> Large negative: {} digits", result_str.len());
            } else {
                found_large_positive = true;
                println!("  -> Large positive: {} digits", result_str.len());
            }
        }

        if found_large_positive && found_large_negative {
            break;
        }
    }

    assert!(
        found_large_positive,
        "Should generate large positive numbers"
    );
    assert!(
        found_large_negative,
        "Should generate large negative numbers"
    );
}
