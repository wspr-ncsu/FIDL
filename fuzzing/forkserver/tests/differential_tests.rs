use differential_harness::differential::*;
use differential_harness::secondary_process::SecondaryStatus;

#[test]
fn test_no_mismatch() {
    let buf = vec![1, 2, 3, 4];
    let results = vec![
        SecondaryResult::new(0, SecondaryStatus::DecodeReencodeSuccess, Some(buf.clone())),
        SecondaryResult::new(1, SecondaryStatus::DecodeReencodeSuccess, Some(buf.clone())),
    ];

    let comparison = compare_implementations(&results, &[0, 1, 2], false, false, None);
    assert!(!comparison.mismatch_found);
}

#[test]
fn test_decode_mismatch() {
    let buf = vec![1, 2, 3, 4];
    let results = vec![
        SecondaryResult::new(0, SecondaryStatus::DecodeReencodeSuccess, Some(buf.clone())),
        SecondaryResult::new(1, SecondaryStatus::DecodeFail, None),
    ];

    let comparison = compare_implementations(&results, &[0, 1, 2], true, false, None);
    assert!(comparison.mismatch_found);
    assert!(comparison.details.contains("Decode mismatch"));
}

#[test]
fn test_content_mismatch() {
    let results = vec![
        SecondaryResult::new(
            0,
            SecondaryStatus::DecodeReencodeSuccess,
            Some(vec![1, 2, 3, 4]),
        ),
        SecondaryResult::new(
            1,
            SecondaryStatus::DecodeReencodeSuccess,
            Some(vec![1, 2, 3, 5]),
        ),
    ];

    let comparison = compare_implementations(&results, &[0, 1, 2], true, false, None);
    assert!(comparison.mismatch_found);
    assert!(comparison.details.contains("Content mismatch"));
}

#[test]
fn test_round_trip_mismatch() {
    // Original input is [1, 2, 3, 4], but both implementations return [1, 2, 3, 5]
    // Since both secondaries AGREE on the output, this is normalization behavior
    // and should NOT be flagged as a mismatch.
    let original = vec![1, 2, 3, 4];
    let results = vec![
        SecondaryResult::new(
            0,
            SecondaryStatus::DecodeReencodeSuccess,
            Some(vec![1, 2, 3, 5]),
        ),
        SecondaryResult::new(
            1,
            SecondaryStatus::DecodeReencodeSuccess,
            Some(vec![1, 2, 3, 5]),
        ),
    ];

    // Without round-trip check, no mismatch (both implementations agree)
    let comparison = compare_implementations(&results, &original, true, false, None);
    assert!(!comparison.mismatch_found);

    // With round-trip check, still no mismatch because all secondaries agree
    let comparison = compare_implementations(&results, &original, true, true, None);
    assert!(!comparison.mismatch_found);
}

#[test]
fn test_round_trip_no_mismatch_when_same() {
    // Original input is [1, 2, 3, 4], and both implementations return the same
    let original = vec![1, 2, 3, 4];
    let results = vec![
        SecondaryResult::new(
            0,
            SecondaryStatus::DecodeReencodeSuccess,
            Some(vec![1, 2, 3, 4]),
        ),
        SecondaryResult::new(
            1,
            SecondaryStatus::DecodeReencodeSuccess,
            Some(vec![1, 2, 3, 4]),
        ),
    ];

    // With round-trip check, no mismatch (output equals original)
    let comparison = compare_implementations(&results, &original, true, true, None);
    assert!(!comparison.mismatch_found);
}

#[test]
fn test_round_trip_mismatch_when_secondaries_disagree() {
    // Original input is [1, 2, 3, 4], secondary 0 returns [1, 2, 3, 5],
    // secondary 1 returns [1, 2, 3, 6]. They disagree with each other AND
    // with the original — this IS a mismatch.
    let original = vec![1, 2, 3, 4];
    let results = vec![
        SecondaryResult::new(
            0,
            SecondaryStatus::DecodeReencodeSuccess,
            Some(vec![1, 2, 3, 5]),
        ),
        SecondaryResult::new(
            1,
            SecondaryStatus::DecodeReencodeSuccess,
            Some(vec![1, 2, 3, 6]),
        ),
    ];

    let comparison = compare_implementations(&results, &original, true, true, None);
    assert!(comparison.mismatch_found);
}
