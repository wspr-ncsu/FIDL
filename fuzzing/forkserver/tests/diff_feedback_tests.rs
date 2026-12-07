//! Tests for differential result feedback mechanism.
//!
//! This module tests the DiffPattern, DiffResultObserver, and DiffResultFeedback
//! components that track and deduplicate differential fuzzing patterns.

use differential_harness::crash_metadata::MismatchCategory;
use differential_harness::diff_feedback::{DiffPattern, DiffPatternMetadata, DiffResultFeedback};
use differential_harness::secondary_process::SecondaryStatus;

/// Stand-in for the state type parameter; `is_rare` never touches it.
type Rarity = DiffResultFeedback<()>;

#[test]
fn test_diff_pattern_success() {
    let mut pattern = DiffPattern::new(3);
    pattern.record(0, SecondaryStatus::DecodeReencodeSuccess);
    pattern.record(1, SecondaryStatus::DecodeReencodeSuccess);
    pattern.record(2, SecondaryStatus::DecodeReencodeSuccess);

    assert!(pattern.all_succeeded());
    assert!(!pattern.all_failed());
    assert!(!pattern.has_decode_disagreement());
    assert!(!pattern.is_mismatch());
}

#[test]
fn test_diff_pattern_disagreement() {
    let mut pattern = DiffPattern::new(3);
    pattern.record(0, SecondaryStatus::DecodeReencodeSuccess);
    pattern.record(1, SecondaryStatus::DecodeFail);
    pattern.record(2, SecondaryStatus::DecodeReencodeSuccess);

    assert!(!pattern.all_succeeded());
    assert!(!pattern.all_failed());
    assert!(pattern.has_decode_disagreement());
    assert!(pattern.is_mismatch());
}

#[test]
fn test_diff_pattern_content_mismatch() {
    let mut pattern = DiffPattern::new(3);
    pattern.record(0, SecondaryStatus::DecodeReencodeSuccess);
    pattern.record(1, SecondaryStatus::DecodeReencodeSuccess);
    pattern.record(2, SecondaryStatus::DecodeReencodeSuccess);
    pattern.set_content_mismatch(42);

    assert!(pattern.all_succeeded());
    assert_eq!(pattern.mismatch_category, MismatchCategory::ContentMismatch);
    assert_eq!(pattern.first_diff_bucket, 42);
    assert!(pattern.is_mismatch());
}

#[test]
fn test_diff_pattern_hash() {
    let mut pattern1 = DiffPattern::new(3);
    pattern1.record(0, SecondaryStatus::DecodeReencodeSuccess);
    pattern1.record(1, SecondaryStatus::DecodeFail);

    let mut pattern2 = DiffPattern::new(3);
    pattern2.record(0, SecondaryStatus::DecodeReencodeSuccess);
    pattern2.record(1, SecondaryStatus::DecodeFail);

    let mut pattern3 = DiffPattern::new(3);
    pattern3.record(0, SecondaryStatus::DecodeFail);
    pattern3.record(1, SecondaryStatus::DecodeReencodeSuccess);

    // Same patterns should have same hash
    assert_eq!(pattern1.to_hash(), pattern2.to_hash());

    // Different patterns should have different hash
    assert_ne!(pattern1.to_hash(), pattern3.to_hash());
}

#[test]
fn test_metadata() {
    let mut metadata = DiffPatternMetadata::new();

    assert!(!metadata.has_seen(12345));
    assert_eq!(metadata.count(), 0);

    metadata.record(12345);
    assert!(metadata.has_seen(12345));
    assert_eq!(metadata.count(), 1);

    metadata.record(67890);
    assert!(metadata.has_seen(67890));
    assert_eq!(metadata.count(), 2);

    // Recording same hash again shouldn't increase count
    metadata.record(12345);
    assert_eq!(metadata.count(), 2);
}

#[test]
fn test_diff_pattern_all_failed() {
    let mut pattern = DiffPattern::new(3);
    pattern.record(0, SecondaryStatus::DecodeFail);
    pattern.record(1, SecondaryStatus::ReencodeFail);
    pattern.record(2, SecondaryStatus::DecodeFail);

    assert!(!pattern.all_succeeded());
    assert!(pattern.all_failed());
    assert!(!pattern.has_decode_disagreement());
    assert!(!pattern.is_mismatch());
}

#[test]
fn test_diff_pattern_mixed_failures() {
    let mut pattern = DiffPattern::new(4);
    pattern.record(0, SecondaryStatus::DecodeReencodeSuccess);
    pattern.record(1, SecondaryStatus::DecodeFail);
    pattern.record(2, SecondaryStatus::ReencodeFail);
    pattern.record(3, SecondaryStatus::DecodeReencodeSuccess);

    assert!(!pattern.all_succeeded());
    assert!(!pattern.all_failed());
    assert!(pattern.has_decode_disagreement());
    assert!(pattern.is_mismatch());
}

#[test]
fn test_diff_pattern_hash_with_content_mismatch() {
    let mut pattern1 = DiffPattern::new(2);
    pattern1.record(0, SecondaryStatus::DecodeReencodeSuccess);
    pattern1.record(1, SecondaryStatus::DecodeReencodeSuccess);
    pattern1.set_content_mismatch(1);

    let mut pattern2 = DiffPattern::new(2);
    pattern2.record(0, SecondaryStatus::DecodeReencodeSuccess);
    pattern2.record(1, SecondaryStatus::DecodeReencodeSuccess);
    pattern2.set_content_mismatch(2);

    // Same outcome masks but different first-diff buckets should yield distinct hashes
    assert_ne!(pattern1.to_hash(), pattern2.to_hash());
}

#[test]
fn test_metadata_multiple_patterns() {
    let mut metadata = DiffPatternMetadata::new();

    // Create several different patterns
    let mut pattern1 = DiffPattern::new(2);
    pattern1.record(0, SecondaryStatus::DecodeReencodeSuccess);
    pattern1.record(1, SecondaryStatus::DecodeFail);

    let mut pattern2 = DiffPattern::new(2);
    pattern2.record(0, SecondaryStatus::DecodeFail);
    pattern2.record(1, SecondaryStatus::DecodeReencodeSuccess);

    let mut pattern3 = DiffPattern::new(2);
    pattern3.record(0, SecondaryStatus::DecodeReencodeSuccess);
    pattern3.record(1, SecondaryStatus::DecodeReencodeSuccess);

    // Record them
    metadata.record(pattern1.to_hash());
    metadata.record(pattern2.to_hash());
    metadata.record(pattern3.to_hash());

    assert_eq!(metadata.count(), 3);
    assert!(metadata.has_seen(pattern1.to_hash()));
    assert!(metadata.has_seen(pattern2.to_hash()));
    assert!(metadata.has_seen(pattern3.to_hash()));
}

#[test]
fn test_metadata_counts_occurrences() {
    let mut metadata = DiffPatternMetadata::new();

    assert_eq!(metadata.occurrences(42), 0);
    assert_eq!(metadata.total_observations(), 0);

    assert_eq!(metadata.record(42), 1);
    assert_eq!(metadata.record(42), 2);
    assert_eq!(metadata.record(42), 3);
    assert_eq!(metadata.occurrences(42), 3);

    // A second pattern counts independently
    assert_eq!(metadata.record(99), 1);
    assert_eq!(metadata.occurrences(99), 1);
    assert_eq!(metadata.occurrences(42), 3);

    // Unique patterns vs total observations
    assert_eq!(metadata.count(), 2);
    assert_eq!(metadata.total_observations(), 4);
}

#[test]
fn test_rarity_favors_low_counts() {
    // First sighting of a pattern is always interesting
    assert!(Rarity::is_rare(1));

    // Log2 schedule: the payout rate decays as the count grows
    for occurrences in [2u64, 4, 8, 16, 1024, 1 << 20] {
        assert!(
            Rarity::is_rare(occurrences),
            "expected {occurrences} to be on the rarity schedule"
        );
    }
    for occurrences in [3u64, 5, 6, 7, 9, 100, 1000] {
        assert!(
            !Rarity::is_rare(occurrences),
            "expected {occurrences} to be skipped"
        );
    }

    // A rare pattern is retained more often than a common one over the same window
    let retained = |up_to: u64| (1..=up_to).filter(|c| Rarity::is_rare(*c)).count();
    assert!(retained(4) as f64 / 4.0 > retained(1024) as f64 / 1024.0);

    // Zero occurrences is not a sighting at all
    assert!(!Rarity::is_rare(0));
}

#[test]
fn test_rarity_is_driven_by_the_recorded_count() {
    let mut metadata = DiffPatternMetadata::new();

    let mut common = DiffPattern::new(2);
    common.record(0, SecondaryStatus::DecodeReencodeSuccess);
    common.record(1, SecondaryStatus::DecodeReencodeSuccess);

    let mut rare = DiffPattern::new(2);
    rare.record(0, SecondaryStatus::DecodeReencodeSuccess);
    rare.record(1, SecondaryStatus::DecodeFail);

    // Drive the common pattern hard, the rare one twice
    let common_kept = (0..64)
        .filter(|_| Rarity::is_rare(metadata.record(common.to_hash())))
        .count();
    let rare_kept = (0..2)
        .filter(|_| Rarity::is_rare(metadata.record(rare.to_hash())))
        .count();

    assert_eq!(metadata.occurrences(common.to_hash()), 64);
    assert_eq!(metadata.occurrences(rare.to_hash()), 2);

    // 64 sightings of the common pattern are kept 7 times (1,2,4,8,16,32,64);
    // both sightings of the rare pattern are kept.
    assert_eq!(common_kept, 7);
    assert_eq!(rare_kept, 2);
}
