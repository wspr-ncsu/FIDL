//! Tests for differential-pattern counting, promotion of differentials into the
//! corpus, and rarity-weighted seed scheduling.

use differential_harness::diff_feedback::{
    is_rare, DiffPattern, DiffPatternMetadata, DiffPatternTestcaseMetadata, DiffResultFeedback,
    DiffResultObserver, PendingDiffPromotions, DIFF_PATTERN_METADATA_NAME,
};
use differential_harness::diff_scheduler::{
    DiffPromotionStage, DiffRarityScheduler, PROMOTED_INPUT_PREFIX,
};
use differential_harness::secondary_process::SecondaryStatus;
use libafl::{
    common::{HasMetadata, HasNamedMetadata},
    corpus::{Corpus, CorpusId, InMemoryCorpus, Testcase},
    executors::ExitKind,
    feedbacks::{ConstFeedback, Feedback},
    fuzzer::StdFuzzer,
    inputs::BytesInput,
    observers::Observer,
    schedulers::{QueueScheduler, Scheduler},
    stages::Stage,
    state::{HasCorpus, StdState},
};
use libafl_bolts::{rands::StdRand, tuples::tuple_list};
use std::collections::HashMap;

type TestState =
    StdState<InMemoryCorpus<BytesInput>, BytesInput, StdRand, InMemoryCorpus<BytesInput>>;

fn new_state(seed: u64) -> TestState {
    StdState::new(
        StdRand::with_seed(seed),
        InMemoryCorpus::new(),
        InMemoryCorpus::new(),
        &mut ConstFeedback::new(false),
        &mut ConstFeedback::new(false),
    )
    .unwrap()
}

fn agree_pattern() -> DiffPattern {
    let mut p = DiffPattern::new(2);
    p.record(0, SecondaryStatus::DecodeReencodeSuccess);
    p.record(1, SecondaryStatus::DecodeReencodeSuccess);
    p
}

fn disagreement_pattern() -> DiffPattern {
    let mut p = DiffPattern::new(2);
    p.record(0, SecondaryStatus::DecodeReencodeSuccess);
    p.record(1, SecondaryStatus::DecodeFail);
    p.set_decode_disagreement();
    p
}

fn process_crash_pattern() -> DiffPattern {
    let mut p = DiffPattern::new(2);
    p.set_process_crash(1);
    p
}

/// Run one simulated execution through the observer's pre/post hooks.
fn execute(
    observer: &mut DiffResultObserver,
    state: &mut TestState,
    input: &[u8],
    pattern: DiffPattern,
    exit_kind: ExitKind,
) {
    let input = BytesInput::new(input.to_vec());
    Observer::<BytesInput, TestState>::pre_exec(observer, state, &input).unwrap();
    observer.record_pattern(pattern);
    Observer::<BytesInput, TestState>::post_exec(observer, state, &input, &exit_kind).unwrap();
}

fn occurrences(state: &TestState, hash: u64) -> u64 {
    state
        .named_metadata_map()
        .get::<DiffPatternMetadata>(DIFF_PATTERN_METADATA_NAME)
        .map_or(0, |m| m.occurrences(hash))
}

fn pending(state: &TestState) -> Vec<(BytesInput, u64)> {
    state
        .metadata_map()
        .get::<PendingDiffPromotions>()
        .map(|p| p.inputs.clone())
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Observer: counting
// ---------------------------------------------------------------------------

#[test]
fn observer_counts_every_execution_including_solutions() {
    let mut state = new_state(1);
    let mut observer = DiffResultObserver::new("diff_result");

    execute(&mut observer, &mut state, b"a", agree_pattern(), ExitKind::Ok);
    assert_eq!(observer.occurrences(), Some(1));
    execute(&mut observer, &mut state, b"b", agree_pattern(), ExitKind::Ok);
    assert_eq!(observer.occurrences(), Some(2));

    // A new differential is an objective (Crash); it must still be counted.
    execute(&mut observer, &mut state, b"c", disagreement_pattern(), ExitKind::Crash);
    assert_eq!(observer.occurrences(), Some(1));

    assert_eq!(occurrences(&state, agree_pattern().to_hash()), 2);
    assert_eq!(occurrences(&state, disagreement_pattern().to_hash()), 1);
}

#[test]
fn observer_without_pattern_counts_nothing() {
    let mut state = new_state(1);
    let mut observer = DiffResultObserver::new("diff_result");
    let input = BytesInput::new(b"x".to_vec());

    Observer::<BytesInput, TestState>::pre_exec(&mut observer, &mut state, &input).unwrap();
    Observer::<BytesInput, TestState>::post_exec(&mut observer, &mut state, &input, &ExitKind::Ok)
        .unwrap();

    assert_eq!(observer.occurrences(), None);
    assert_eq!(occurrences(&state, agree_pattern().to_hash()), 0);
}

#[test]
fn pre_exec_clears_previous_occurrences() {
    let mut state = new_state(1);
    let mut observer = DiffResultObserver::new("diff_result");
    execute(&mut observer, &mut state, b"a", agree_pattern(), ExitKind::Ok);
    assert!(observer.occurrences().is_some());

    let input = BytesInput::new(b"b".to_vec());
    Observer::<BytesInput, TestState>::pre_exec(&mut observer, &mut state, &input).unwrap();
    assert_eq!(observer.occurrences(), None);
    assert_eq!(observer.pattern(), None);
}

// ---------------------------------------------------------------------------
// Observer: promotion queue
// ---------------------------------------------------------------------------

#[test]
fn rare_differentials_are_queued_on_the_log2_schedule() {
    let mut state = new_state(1);
    let mut observer = DiffResultObserver::new("diff_result").with_promotion(true);

    for i in 0..9u8 {
        execute(&mut observer, &mut state, &[i], disagreement_pattern(), ExitKind::Crash);
    }

    // Sightings 1, 2, 4, 8 are rare
    let queued: Vec<Vec<u8>> = pending(&state)
        .iter()
        .map(|(input, _)| input.as_ref().to_vec())
        .collect();
    assert_eq!(queued, vec![vec![0u8], vec![1], vec![3], vec![7]]);
    assert!(pending(&state)
        .iter()
        .all(|(_, hash)| *hash == disagreement_pattern().to_hash()));
}

#[test]
fn promotion_disabled_queues_nothing() {
    let mut state = new_state(1);
    let mut observer = DiffResultObserver::new("diff_result");
    execute(&mut observer, &mut state, b"a", disagreement_pattern(), ExitKind::Crash);
    assert!(pending(&state).is_empty());
    // Counting still happens
    assert_eq!(occurrences(&state, disagreement_pattern().to_hash()), 1);
}

#[test]
fn only_parser_differentials_reported_as_crash_are_queued() {
    let mut state = new_state(1);
    let mut observer = DiffResultObserver::new("diff_result").with_promotion(true);

    // Not an objective: the corpus feedback handles these
    execute(&mut observer, &mut state, b"ok", agree_pattern(), ExitKind::Ok);
    execute(&mut observer, &mut state, b"dup", disagreement_pattern(), ExitKind::Ok);
    execute(&mut observer, &mut state, b"slow", agree_pattern(), ExitKind::Timeout);
    // Secondary-process crashes stay out of the corpus
    execute(&mut observer, &mut state, b"asan", process_crash_pattern(), ExitKind::Crash);

    assert!(pending(&state).is_empty());
}

// ---------------------------------------------------------------------------
// Feedback
// ---------------------------------------------------------------------------

#[test]
fn feedback_reads_the_count_from_the_observer() {
    let mut state = new_state(1);
    let mut feedback =
        DiffResultFeedback::tracking_all_patterns_enabled(&DiffResultObserver::new("diff_result"), true);
    let mut observers = tuple_list!(DiffResultObserver::new("diff_result"));
    let input = BytesInput::new(b"a".to_vec());

    let mut interesting = Vec::new();
    for _ in 0..5 {
        execute(&mut observers.0, &mut state, b"a", agree_pattern(), ExitKind::Ok);
        interesting.push(
            feedback
                .is_interesting(&mut state, &mut (), &input, &observers, &ExitKind::Ok)
                .unwrap(),
        );
    }
    // Sightings 1, 2, 4 are interesting; 3 and 5 are not
    assert_eq!(interesting, vec![true, true, false, true, false]);

    // Judging an input does not count it a second time
    assert_eq!(occurrences(&state, agree_pattern().to_hash()), 5);
}

#[test]
fn disabled_feedback_is_never_interesting() {
    let mut state = new_state(1);
    let mut feedback = DiffResultFeedback::tracking_all_patterns_enabled(
        &DiffResultObserver::new("diff_result"),
        false,
    );
    let mut observers = tuple_list!(DiffResultObserver::new("diff_result"));
    execute(&mut observers.0, &mut state, b"a", agree_pattern(), ExitKind::Ok);
    let input = BytesInput::new(b"a".to_vec());
    assert!(!feedback
        .is_interesting(&mut state, &mut (), &input, &observers, &ExitKind::Ok)
        .unwrap());
}

#[test]
fn feedback_tags_corpus_entries_with_their_pattern() {
    let mut state = new_state(1);
    let mut feedback =
        DiffResultFeedback::tracking_all_patterns_enabled(&DiffResultObserver::new("diff_result"), true);
    let mut observers = tuple_list!(DiffResultObserver::new("diff_result"));
    execute(&mut observers.0, &mut state, b"a", agree_pattern(), ExitKind::Ok);

    let mut testcase = Testcase::new(BytesInput::new(b"a".to_vec()));
    feedback
        .append_metadata(&mut state, &mut (), &observers, &mut testcase)
        .unwrap();
    assert_eq!(
        testcase
            .metadata::<DiffPatternTestcaseMetadata>()
            .unwrap()
            .pattern_hash,
        agree_pattern().to_hash()
    );
}

// ---------------------------------------------------------------------------
// Promotion stage
// ---------------------------------------------------------------------------

#[test]
fn promotion_stage_moves_queued_differentials_into_the_corpus() {
    let mut state = new_state(1);
    let mut observer = DiffResultObserver::new("diff_result").with_promotion(true);

    // A seed is being fuzzed when the differentials are found
    let parent = state
        .corpus_mut()
        .add(Testcase::new(BytesInput::new(b"seed".to_vec())))
        .unwrap();
    *state.corpus_mut().current_mut() = Some(parent);

    execute(&mut observer, &mut state, b"d1", disagreement_pattern(), ExitKind::Crash);
    execute(&mut observer, &mut state, b"d2", disagreement_pattern(), ExitKind::Crash);
    execute(&mut observer, &mut state, b"d3", disagreement_pattern(), ExitKind::Crash); // 3rd: not rare
    assert_eq!(pending(&state).len(), 2);

    let mut fuzzer = StdFuzzer::new(
        DiffRarityScheduler::new(true),
        ConstFeedback::new(false),
        ConstFeedback::new(false),
    );
    let mut stage = DiffPromotionStage::new();
    stage.perform(&mut fuzzer, &mut (), &mut state, &mut ()).unwrap();

    assert_eq!(stage.promoted(), 2);
    assert_eq!(state.corpus().count(), 3);
    assert!(pending(&state).is_empty());

    for id in state.corpus().ids().filter(|id| *id != parent) {
        let tc = state.corpus().get(id).unwrap().borrow();
        assert_eq!(
            tc.metadata::<DiffPatternTestcaseMetadata>().unwrap().pattern_hash,
            disagreement_pattern().to_hash()
        );
        assert_eq!(tc.parent_id(), Some(parent));
        assert!(tc
            .filename()
            .as_ref()
            .unwrap()
            .starts_with(PROMOTED_INPUT_PREFIX));
    }

    // Running again with nothing queued is a no-op
    stage.perform(&mut fuzzer, &mut (), &mut state, &mut ()).unwrap();
    assert_eq!(state.corpus().count(), 3);
}

// ---------------------------------------------------------------------------
// Scheduler
// ---------------------------------------------------------------------------

#[test]
fn weight_decreases_logarithmically_with_occurrences() {
    assert_eq!(DiffRarityScheduler::weight_for(1), 1.0);
    assert_eq!(DiffRarityScheduler::weight_for(10), 0.5);
    assert!((DiffRarityScheduler::weight_for(1_000_000) - 1.0 / 7.0).abs() < 1e-12);
    // Unknown (zero) counts are treated as a single sighting
    assert_eq!(DiffRarityScheduler::weight_for(0), 1.0);

    let mut previous = f64::INFINITY;
    for c in [1u64, 2, 3, 10, 100, 1 << 20, u64::MAX] {
        let w = DiffRarityScheduler::weight_for(c);
        assert!(w > 0.0 && w <= previous);
        previous = w;
    }
}

/// Add a seed tagged with `pattern`, and set that pattern's count.
fn add_seed(state: &mut TestState, bytes: &[u8], pattern_hash: u64, count: u64) -> CorpusId {
    let mut tc = Testcase::new(BytesInput::new(bytes.to_vec()));
    tc.add_metadata(DiffPatternTestcaseMetadata { pattern_hash });
    let id = state.corpus_mut().add(tc).unwrap();
    let meta = state
        .named_metadata_or_insert_with(DIFF_PATTERN_METADATA_NAME, DiffPatternMetadata::new);
    while meta.occurrences(pattern_hash) < count {
        meta.record(pattern_hash);
    }
    id
}

#[test]
fn disabled_scheduler_matches_queue_scheduler_order() {
    let mut a = new_state(7);
    let mut b = new_state(7);
    for i in 0..5u8 {
        add_seed(&mut a, &[i], u64::from(i), 1 + u64::from(i) * 1000);
        add_seed(&mut b, &[i], u64::from(i), 1 + u64::from(i) * 1000);
    }

    let mut ours = DiffRarityScheduler::new(false);
    let mut queue = QueueScheduler::new();
    for _ in 0..23 {
        let x = Scheduler::<BytesInput, TestState>::next(&mut ours, &mut a).unwrap();
        let y = Scheduler::<BytesInput, TestState>::next(&mut queue, &mut b).unwrap();
        assert_eq!(x, y);
    }
}

#[test]
fn enabled_scheduler_favors_rare_patterns_without_starving_common_ones() {
    let mut state = new_state(42);
    let rare = add_seed(&mut state, b"rare", 1, 1);
    let mut common = Vec::new();
    for i in 0..9u8 {
        common.push(add_seed(&mut state, &[i], 2, 1_000_000));
    }

    let mut scheduler = DiffRarityScheduler::new(true);
    let draws = 100_000;
    let mut picks: HashMap<CorpusId, u64> = HashMap::new();
    for _ in 0..draws {
        let id = Scheduler::<BytesInput, TestState>::next(&mut scheduler, &mut state).unwrap();
        assert_eq!(*state.corpus().current(), Some(id));
        *picks.entry(id).or_default() += 1;
    }

    // Expected share: 1 / (1 + 9 * (1/7)) = 7/16 for the rare seed
    let rare_share = picks[&rare] as f64 / draws as f64;
    assert!((rare_share - 7.0 / 16.0).abs() < 0.01, "rare share {rare_share}");

    // Every common seed is still scheduled (each expected 1/16 of draws)
    for id in &common {
        let share = picks.get(id).copied().unwrap_or(0) as f64 / draws as f64;
        assert!((share - 1.0 / 16.0).abs() < 0.01, "common share {share}");
    }
}

#[test]
fn scheduler_tracks_counts_as_they_grow() {
    let mut state = new_state(3);
    let a = add_seed(&mut state, b"a", 10, 1);
    let b = add_seed(&mut state, b"b", 20, 1);

    let weights = DiffRarityScheduler::weights::<BytesInput, TestState>(&state).unwrap();
    assert_eq!(weights, vec![(a, 1.0), (b, 1.0)]);

    // Pattern 10 is then observed many more times; its seed loses weight
    add_seed(&mut state, b"a2", 10, 10_000);
    let weights: HashMap<CorpusId, f64> =
        DiffRarityScheduler::weights::<BytesInput, TestState>(&state)
            .unwrap()
            .into_iter()
            .collect();
    assert_eq!(weights[&a], 0.2);
    assert_eq!(weights[&b], 1.0);
}

#[test]
fn seeds_without_pattern_get_the_mean_weight() {
    let mut state = new_state(3);
    add_seed(&mut state, b"a", 1, 1); // weight 1.0
    add_seed(&mut state, b"b", 2, 10); // weight 0.5
    let untagged = state
        .corpus_mut()
        .add(Testcase::new(BytesInput::new(b"c".to_vec())))
        .unwrap();

    let weights: HashMap<CorpusId, f64> =
        DiffRarityScheduler::weights::<BytesInput, TestState>(&state)
            .unwrap()
            .into_iter()
            .collect();
    assert_eq!(weights[&untagged], 0.75);
}

#[test]
fn scheduler_errors_on_empty_corpus() {
    let mut state = new_state(1);
    let mut scheduler = DiffRarityScheduler::new(true);
    assert!(Scheduler::<BytesInput, TestState>::next(&mut scheduler, &mut state).is_err());
}

#[test]
fn free_is_rare_matches_feedback_is_rare() {
    for c in 0..2000u64 {
        assert_eq!(is_rare(c), DiffResultFeedback::<()>::is_rare(c));
    }
}
