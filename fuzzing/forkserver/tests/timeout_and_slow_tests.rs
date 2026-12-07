//! Tests for timeout management, slow coverage, and process cleanup features.
//!
//! These tests cover:
//! - SecondaryStatus::Timeout variant behavior
//! - SecondaryResult handling with Timeout status
//! - DiffPattern behavior with Timeout status
//! - CrashClassification::Timeout variant
//! - compare_implementations with timed-out secondaries
//! - generate_mismatch_details with Timeout entries

use differential_harness::crash_metadata::CrashClassification;
use differential_harness::diff_feedback::{DiffPattern, DiffPatternMetadata};
use differential_harness::differential::*;
use differential_harness::secondary_process::SecondaryStatus;

// ============================================================
// SecondaryStatus::Timeout enum tests
// ============================================================

#[test]
fn test_timeout_status_value() {
    assert_eq!(SecondaryStatus::Timeout as u8, 0x04);
}

#[test]
fn test_timeout_status_from_u8() {
    let status = SecondaryStatus::try_from(0x04).unwrap();
    assert_eq!(status, SecondaryStatus::Timeout);
}

#[test]
fn test_timeout_status_roundtrip() {
    let status = SecondaryStatus::Timeout;
    let byte = status as u8;
    let restored = SecondaryStatus::try_from(byte).unwrap();
    assert_eq!(restored, SecondaryStatus::Timeout);
}

#[test]
fn test_timeout_status_debug() {
    let debug_str = format!("{:?}", SecondaryStatus::Timeout);
    assert!(debug_str.contains("Timeout"));
}

#[test]
fn test_timeout_status_clone_copy() {
    let s1 = SecondaryStatus::Timeout;
    let s2 = s1.clone();
    let s3 = s1; // Copy
    assert_eq!(s1, s2);
    assert_eq!(s1, s3);
}

#[test]
fn test_timeout_not_equal_to_other_statuses() {
    assert_ne!(SecondaryStatus::Timeout, SecondaryStatus::BeginDecode);
    assert_ne!(
        SecondaryStatus::Timeout,
        SecondaryStatus::DecodeReencodeSuccess
    );
    assert_ne!(SecondaryStatus::Timeout, SecondaryStatus::DecodeFail);
    assert_ne!(SecondaryStatus::Timeout, SecondaryStatus::ReencodeFail);
}

#[test]
fn test_timeout_status_ordering() {
    // Timeout is the highest-valued status
    assert!((SecondaryStatus::ReencodeFail as u8) < (SecondaryStatus::Timeout as u8));
}

// ============================================================
// SecondaryResult with Timeout tests
// ============================================================

#[test]
fn test_secondary_result_timeout_is_failure() {
    let result = SecondaryResult::new(0, SecondaryStatus::Timeout, None);
    assert!(result.failed());
    assert!(!result.succeeded());
}

#[test]
fn test_secondary_result_timeout_has_no_buffer() {
    let result = SecondaryResult::new(2, SecondaryStatus::Timeout, None);
    assert!(result.buffer.is_none());
    assert_eq!(result.index, 2);
    assert_eq!(result.status, SecondaryStatus::Timeout);
}

// ============================================================
// DiffPattern with Timeout tests
// ============================================================

#[test]
fn test_diff_pattern_timeout_is_not_tracked_in_masks() {
    // Timeout does not count as decode/reencode success or failure masks;
    // it is recorded separately in timeout_mask.
    let mut pattern = DiffPattern::new(3);
    pattern.record(0, SecondaryStatus::DecodeReencodeSuccess);
    pattern.record(1, SecondaryStatus::Timeout);
    pattern.record(2, SecondaryStatus::DecodeReencodeSuccess);

    assert_eq!(pattern.success_mask, 0b101); // bits 0 and 2
    assert_eq!(pattern.decode_fail_mask, 0);
    assert_eq!(pattern.reencode_fail_mask, 0);
    assert_eq!(pattern.timeout_mask, 0b010);
}

#[test]
fn test_diff_pattern_timeout_not_all_succeeded() {
    let mut pattern = DiffPattern::new(3);
    pattern.record(0, SecondaryStatus::DecodeReencodeSuccess);
    pattern.record(1, SecondaryStatus::Timeout);
    pattern.record(2, SecondaryStatus::DecodeReencodeSuccess);

    // Not all succeeded because index 1 timed out (bit 1 not set in success_mask)
    assert!(!pattern.all_succeeded());
}

#[test]
fn test_diff_pattern_timeout_only_counts_as_all_failed() {
    // If all processes timed out, no success bits are set
    let mut pattern = DiffPattern::new(2);
    pattern.record(0, SecondaryStatus::Timeout);
    pattern.record(1, SecondaryStatus::Timeout);

    assert!(pattern.all_failed()); // success_mask == 0
    assert!(!pattern.has_decode_disagreement());
    assert!(pattern.is_mismatch()); // timeouts are tracked as mismatches
}

#[test]
fn test_diff_pattern_timeout_with_success_no_disagreement() {
    // Timeout doesn't set decode_fail or reencode_fail bits, so
    // has_decode_disagreement() is false even though one process succeeded
    // and one timed out.
    let mut pattern = DiffPattern::new(2);
    pattern.record(0, SecondaryStatus::DecodeReencodeSuccess);
    pattern.record(1, SecondaryStatus::Timeout);

    assert!(!pattern.has_decode_disagreement());
    assert!(pattern.is_mismatch()); // any timeout counts as a differential mismatch
}

#[test]
fn test_diff_pattern_timeout_hash_differs_from_decode_fail() {
    // A pattern where index 1 timed out should differ from one where index 1 decode-failed,
    // because Timeout doesn't set decode_fail_mask while DecodeFail does.
    let mut pattern_timeout = DiffPattern::new(2);
    pattern_timeout.record(0, SecondaryStatus::DecodeReencodeSuccess);
    pattern_timeout.record(1, SecondaryStatus::Timeout);

    let mut pattern_fail = DiffPattern::new(2);
    pattern_fail.record(0, SecondaryStatus::DecodeReencodeSuccess);
    pattern_fail.record(1, SecondaryStatus::DecodeFail);

    assert_ne!(pattern_timeout.to_hash(), pattern_fail.to_hash());
}

// ============================================================
// compare_implementations with Timeout tests
// ============================================================

#[test]
fn test_compare_timeout_vs_success_is_mismatch() {
    // One secondary succeeded, one timed out — this is a decode disagreement
    // because succeeded is non-empty and failed (Timeout) is non-empty.
    let results = vec![
        SecondaryResult::new(
            0,
            SecondaryStatus::DecodeReencodeSuccess,
            Some(vec![1, 2, 3]),
        ),
        SecondaryResult::new(1, SecondaryStatus::Timeout, None),
    ];

    let comparison = compare_implementations(&results, &[1, 2, 3], true, false, None);
    assert!(comparison.mismatch_found);
    assert!(comparison.details.contains("Decode mismatch"));
}

#[test]
fn test_compare_timeout_vs_decode_fail_no_mismatch() {
    // Both failed (one timeout, one decode fail) — no successful implementations,
    // so there's no disagreement.
    let results = vec![
        SecondaryResult::new(0, SecondaryStatus::DecodeFail, None),
        SecondaryResult::new(1, SecondaryStatus::Timeout, None),
    ];

    let comparison = compare_implementations(&results, &[1, 2, 3], true, false, None);
    assert!(!comparison.mismatch_found);
}

#[test]
fn test_compare_all_timeout_no_mismatch() {
    // All timed out — all failed, no disagreement
    let results = vec![
        SecondaryResult::new(0, SecondaryStatus::Timeout, None),
        SecondaryResult::new(1, SecondaryStatus::Timeout, None),
        SecondaryResult::new(2, SecondaryStatus::Timeout, None),
    ];

    let comparison = compare_implementations(&results, &[1, 2, 3], true, false, None);
    assert!(!comparison.mismatch_found);
}

#[test]
fn test_compare_timeout_generates_details_with_timeout_label() {
    let results = vec![
        SecondaryResult::new(0, SecondaryStatus::DecodeReencodeSuccess, Some(vec![0xAA])),
        SecondaryResult::new(1, SecondaryStatus::Timeout, None),
    ];

    let comparison = compare_implementations(&results, &[0xAA], true, false, None);
    assert!(comparison.mismatch_found);
    // The details should mention "Timed out" for the timed-out secondary
    assert!(comparison.details.contains("Timed out"));
}

#[test]
fn test_compare_timeout_structured_details() {
    let results = vec![
        SecondaryResult::new(0, SecondaryStatus::DecodeReencodeSuccess, Some(vec![1, 2])),
        SecondaryResult::new(1, SecondaryStatus::Timeout, None),
        SecondaryResult::new(2, SecondaryStatus::DecodeReencodeSuccess, Some(vec![1, 2])),
    ];

    let comparison = compare_implementations(&results, &[1, 2], true, false, None);
    assert!(comparison.mismatch_found);

    let details = comparison.structured_details.unwrap();
    assert_eq!(details.mismatch_type, MismatchType::DecodeDisagreement);
    // Index 1 should be in failed_indices
    assert!(details.failed_indices.contains(&1));
    // Indices 0 and 2 should be in succeeded_indices
    assert!(details.succeeded_indices.contains(&0));
    assert!(details.succeeded_indices.contains(&2));
}

#[test]
fn test_compare_timeout_mixed_with_content_mismatch() {
    // One timed out, two succeeded with different content.
    // The decode disagreement (timeout vs success) takes priority.
    let results = vec![
        SecondaryResult::new(
            0,
            SecondaryStatus::DecodeReencodeSuccess,
            Some(vec![1, 2, 3]),
        ),
        SecondaryResult::new(1, SecondaryStatus::Timeout, None),
        SecondaryResult::new(
            2,
            SecondaryStatus::DecodeReencodeSuccess,
            Some(vec![1, 2, 4]),
        ),
    ];

    let comparison = compare_implementations(&results, &[1, 2, 3], true, false, None);
    assert!(comparison.mismatch_found);

    let details = comparison.structured_details.unwrap();
    // DecodeDisagreement takes priority over ContentMismatch
    assert_eq!(details.mismatch_type, MismatchType::DecodeDisagreement);
}

// ============================================================
// CrashClassification::Timeout tests
// ============================================================

#[test]
fn test_crash_classification_timeout_category() {
    let classification = CrashClassification::Timeout {
        hung_impl: "impl_a".to_string(),
        timeout_ms: 300_000,
    };
    assert_eq!(classification.category_name(), "timeout");
}

#[test]
fn test_crash_classification_timeout_description() {
    let classification = CrashClassification::Timeout {
        hung_impl: "asn1c_decoder".to_string(),
        timeout_ms: 5432,
    };
    let desc = classification.description();
    assert!(desc.contains("asn1c_decoder"));
    assert!(desc.contains("5432"));
    assert!(desc.contains("timed out"));
}

#[test]
fn test_crash_classification_timeout_pattern_hash_deterministic() {
    let c1 = CrashClassification::Timeout {
        hung_impl: "impl_x".to_string(),
        timeout_ms: 10_000,
    };
    let c2 = CrashClassification::Timeout {
        hung_impl: "impl_x".to_string(),
        timeout_ms: 20_000, // Different timeout, same impl
    };
    // Pattern hash is based on "Timeout" + hung_impl, so same impl → same hash
    assert_eq!(c1.pattern_hash(), c2.pattern_hash());
}

#[test]
fn test_crash_classification_timeout_different_impls_different_hash() {
    let c1 = CrashClassification::Timeout {
        hung_impl: "impl_a".to_string(),
        timeout_ms: 300_000,
    };
    let c2 = CrashClassification::Timeout {
        hung_impl: "impl_b".to_string(),
        timeout_ms: 300_000,
    };
    assert_ne!(c1.pattern_hash(), c2.pattern_hash());
}

#[test]
fn test_crash_classification_timeout_serialization() {
    let classification = CrashClassification::Timeout {
        hung_impl: "rasn_decoder".to_string(),
        timeout_ms: 300_000,
    };
    let json = serde_json::to_string(&classification).unwrap();
    assert!(json.contains("\"type\":\"timeout\""));
    assert!(json.contains("\"hung_impl\":\"rasn_decoder\""));
    assert!(json.contains("\"timeout_ms\":300000"));

    // Roundtrip
    let deserialized: CrashClassification = serde_json::from_str(&json).unwrap();
    if let CrashClassification::Timeout {
        hung_impl,
        timeout_ms,
    } = deserialized
    {
        assert_eq!(hung_impl, "rasn_decoder");
        assert_eq!(timeout_ms, 300_000);
    } else {
        panic!("Expected Timeout variant after deserialization");
    }
}

// ============================================================
// DiffPattern metadata deduplication with Timeout patterns
// ============================================================

#[test]
fn test_diff_pattern_metadata_deduplicates_timeout_patterns() {
    let mut metadata = DiffPatternMetadata::new();

    // Two identical timeout patterns should produce the same hash
    let mut p1 = DiffPattern::new(2);
    p1.record(0, SecondaryStatus::DecodeReencodeSuccess);
    p1.record(1, SecondaryStatus::Timeout);

    let mut p2 = DiffPattern::new(2);
    p2.record(0, SecondaryStatus::DecodeReencodeSuccess);
    p2.record(1, SecondaryStatus::Timeout);

    metadata.record(p1.to_hash());
    metadata.record(p2.to_hash());

    // Only 1 unique pattern recorded
    assert_eq!(metadata.count(), 1);
}

#[test]
fn test_diff_pattern_timeout_vs_fail_are_distinct() {
    let mut metadata = DiffPatternMetadata::new();

    let mut p_timeout = DiffPattern::new(2);
    p_timeout.record(0, SecondaryStatus::DecodeReencodeSuccess);
    p_timeout.record(1, SecondaryStatus::Timeout);

    let mut p_fail = DiffPattern::new(2);
    p_fail.record(0, SecondaryStatus::DecodeReencodeSuccess);
    p_fail.record(1, SecondaryStatus::DecodeFail);

    metadata.record(p_timeout.to_hash());
    metadata.record(p_fail.to_hash());

    // These are different patterns
    assert_eq!(metadata.count(), 2);
}
