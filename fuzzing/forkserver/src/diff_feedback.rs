//! Differential result observer and feedback for tracking unique differential outcomes.
//!
//! This module provides:
//! - `DiffResultObserver`: Captures the pattern of which implementations succeeded/failed
//! - `DiffResultFeedback`: Marks inputs as interesting if they produce a new differential pattern
//!
//! The differential pattern is a bitmask where each bit represents whether a secondary
//! implementation successfully decoded and re-encoded the input. This allows the fuzzer
//! to explore inputs that cause different agreement/disagreement patterns between implementations.

use std::borrow::Cow;
use std::cell::Cell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

use libafl::{
    common::{HasMetadata, HasNamedMetadata},
    corpus::Testcase,
    executors::ExitKind,
    feedbacks::{Feedback, StateInitializer},
    inputs::BytesInput,
    observers::{Observer, ObserverWithHashField},
    Error,
};
use libafl_bolts::{impl_serdeany, Named};
use serde::{Deserialize, Serialize};

use crate::secondary_process::SecondaryStatus;

pub type DiffMismatchCategory = crate::crash_metadata::MismatchCategory;

/// Represents a differential outcome pattern.
///
/// This captures:
/// - A bitmask of which implementations succeeded (decode + re-encode)
/// - A bitmask of which implementations failed to decode
/// - A bitmask of which implementations failed to re-encode
/// - A bitmask of which implementations timed out
/// - A bitmask of which implementations crashed
/// - A mismatch category
/// - The number of implementations
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DiffPattern {
    /// Bitmask: bit i is set if implementation i succeeded (decode + re-encode)
    pub success_mask: u64,
    /// Bitmask: bit i is set if implementation i failed to decode
    pub decode_fail_mask: u64,
    /// Bitmask: bit i is set if implementation i failed to re-encode
    pub reencode_fail_mask: u64,
    /// Bitmask: bit i is set if implementation i timed out
    pub timeout_mask: u64,
    /// Bitmask: bit i is set if implementation i crashed
    pub process_crash_mask: u64,
    /// Bitmask: bit i is set if implementation i had a round-trip mismatch
    pub round_trip_mismatch_mask: u64,
    /// CrashClassification-style mismatch category
    pub mismatch_category: DiffMismatchCategory,
    /// Coarse bucket for the first differing byte.
    pub first_diff_bucket: u8,
    /// Coarse bucket for output length differences.
    pub length_diff_bucket: u8,
    /// Number of implementations
    pub num_implementations: u8,
}

impl DiffPattern {
    /// Create a new empty pattern
    pub fn new(num_implementations: usize) -> Self {
        Self {
            success_mask: 0,
            decode_fail_mask: 0,
            reencode_fail_mask: 0,
            timeout_mask: 0,
            process_crash_mask: 0,
            round_trip_mismatch_mask: 0,
            mismatch_category: DiffMismatchCategory::None,
            first_diff_bucket: 0,
            length_diff_bucket: 0,
            num_implementations: num_implementations as u8,
        }
    }

    /// Record the result of an implementation
    pub fn record(&mut self, index: usize, status: SecondaryStatus) {
        let bit = 1u64 << index;
        match status {
            SecondaryStatus::DecodeReencodeSuccess => {
                self.success_mask |= bit;
            }
            SecondaryStatus::DecodeFail => {
                self.decode_fail_mask |= bit;
            }
            SecondaryStatus::ReencodeFail => {
                self.reencode_fail_mask |= bit;
            }
            SecondaryStatus::Timeout => {
                self.timeout_mask |= bit;
                self.mismatch_category = DiffMismatchCategory::Timeout;
            }
            SecondaryStatus::BeginDecode => {}
        }
    }

    pub fn set_decode_disagreement(&mut self) {
        self.mismatch_category = DiffMismatchCategory::DecodeDisagreement;
    }

    pub fn set_length_mismatch(&mut self, bucket: u8) {
        self.mismatch_category = DiffMismatchCategory::LengthMismatch;
        self.length_diff_bucket = bucket;
    }

    pub fn set_content_mismatch(&mut self, bucket: u8) {
        self.mismatch_category = DiffMismatchCategory::ContentMismatch;
        self.first_diff_bucket = bucket;
    }

    pub fn set_round_trip_mismatch(&mut self, indices: &[usize], bucket: u8) {
        self.mismatch_category = DiffMismatchCategory::RoundTripMismatch;
        self.first_diff_bucket = bucket;
        for &idx in indices {
            self.round_trip_mismatch_mask |= 1u64 << idx;
        }
    }

    pub fn set_process_crash(&mut self, index: usize) {
        self.process_crash_mask |= 1u64 << index;
        self.mismatch_category = DiffMismatchCategory::ProcessCrash;
    }

    /// Check if this represents a decode disagreement (some succeed, some fail)
    pub fn has_decode_disagreement(&self) -> bool {
        self.success_mask != 0 && (self.decode_fail_mask != 0 || self.reencode_fail_mask != 0)
    }

    /// Check if all implementations agreed on decode success
    pub fn all_succeeded(&self) -> bool {
        let all_bits = (1u64 << self.num_implementations) - 1;
        self.success_mask == all_bits
    }

    /// Check if all implementations agreed on decode failure
    pub fn all_failed(&self) -> bool {
        self.success_mask == 0
    }

    /// Generate a hash of this pattern for deduplication
    pub fn to_hash(&self) -> u64 {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        self.hash(&mut hasher);
        hasher.finish()
    }

    /// Check if this pattern represents any kind of mismatch
    pub fn is_mismatch(&self) -> bool {
        self.has_decode_disagreement()
            || self.timeout_mask != 0
            || self.process_crash_mask != 0
            || self.mismatch_category != DiffMismatchCategory::None
    }
}

/// Whether a pattern with this occurrence count is still rare enough to keep
/// an input for it, given the count includes the observation being judged.
///
/// The schedule is log2: sightings 1, 2, 4, 8, 16, ... are kept. A pattern the
/// fuzzer derives on nearly every execution is therefore retained a handful of
/// times over a whole campaign, while a pattern seen once or twice is retained
/// every time it appears.
pub fn is_rare(occurrences: u64) -> bool {
    occurrences > 0 && occurrences.is_power_of_two()
}

/// Testcase metadata: the hash of the differential pattern an input produced
/// when it entered the corpus. The rarity scheduler looks this hash up in
/// [`DiffPatternMetadata`] to weight the input by how often its pattern occurs.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct DiffPatternTestcaseMetadata {
    pub pattern_hash: u64,
}

impl_serdeany!(DiffPatternTestcaseMetadata);

/// State metadata: differential inputs waiting to be added to the corpus.
///
/// LibAFL stores an input that the objective accepts only in the solutions
/// corpus, and never evaluates the corpus feedback for it. Parser differentials
/// are objectives, so a rare differential is queued here by
/// [`DiffResultObserver::post_exec`] and added to the corpus by
/// `DiffPromotionStage` once the current mutational stage finishes.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PendingDiffPromotions {
    /// (input, pattern hash) pairs in the order they were found
    pub inputs: Vec<(BytesInput, u64)>,
}

impl_serdeany!(PendingDiffPromotions);

/// Observer that captures differential test outcomes.
///
/// This observer records the pattern of which implementations succeeded or failed
/// during each test execution. It should be updated by the executor after testing
/// all secondary implementations.
///
/// It also owns the pattern occurrence counts: `post_exec` runs after every
/// execution, before LibAFL evaluates the objective or the corpus feedback, so
/// every pattern is counted, including the ones whose inputs become solutions.
#[derive(Debug, Serialize, Deserialize)]
pub struct DiffResultObserver {
    name: Cow<'static, str>,
    /// Queue rare parser differentials for promotion into the corpus
    promote_differentials: bool,
    /// The current differential pattern from the last execution
    #[serde(skip)]
    current_pattern: Cell<Option<DiffPattern>>,
    /// Hash of the current pattern for use with NewHashFeedback-style dedup
    #[serde(skip)]
    current_hash: Cell<Option<u64>>,
    /// Occurrence count of the current pattern, including this execution
    #[serde(skip)]
    current_occurrences: Cell<Option<u64>>,
}

impl DiffResultObserver {
    /// Create a new differential result observer (promotion disabled)
    pub fn new(name: &'static str) -> Self {
        Self {
            name: Cow::Borrowed(name),
            promote_differentials: false,
            current_pattern: Cell::new(None),
            current_hash: Cell::new(None),
            current_occurrences: Cell::new(None),
        }
    }

    /// Queue rare parser differentials for promotion into the corpus.
    ///
    /// A differential is queued when the executor reports it as a new
    /// `ExitKind::Crash`, it is not a secondary-process crash, and its pattern
    /// count is on the [`is_rare`] schedule.
    pub fn with_promotion(mut self, enabled: bool) -> Self {
        self.promote_differentials = enabled;
        self
    }

    /// Record the differential pattern from the current execution
    pub fn record_pattern(&self, pattern: DiffPattern) {
        let hash = pattern.to_hash();
        self.current_pattern.set(Some(pattern));
        self.current_hash.set(Some(hash));
    }

    /// Get the current pattern
    pub fn pattern(&self) -> Option<DiffPattern> {
        self.current_pattern.get()
    }

    /// Occurrence count of the current pattern, including this execution.
    /// `None` until `post_exec` has counted a recorded pattern.
    pub fn occurrences(&self) -> Option<u64> {
        self.current_occurrences.get()
    }

    /// Clear the current pattern (called before each execution)
    pub fn clear(&self) {
        self.current_pattern.set(None);
        self.current_hash.set(None);
        self.current_occurrences.set(None);
    }
}

impl Clone for DiffResultObserver {
    fn clone(&self) -> Self {
        Self {
            name: self.name.clone(),
            promote_differentials: self.promote_differentials,
            current_pattern: Cell::new(self.current_pattern.get()),
            current_hash: Cell::new(self.current_hash.get()),
            current_occurrences: Cell::new(self.current_occurrences.get()),
        }
    }
}

impl Named for DiffResultObserver {
    fn name(&self) -> &Cow<'static, str> {
        &self.name
    }
}

impl<S> Observer<BytesInput, S> for DiffResultObserver
where
    S: HasNamedMetadata + HasMetadata,
{
    fn pre_exec(&mut self, _state: &mut S, _input: &BytesInput) -> Result<(), Error> {
        // Clear previous pattern before each execution
        self.clear();
        Ok(())
    }

    fn post_exec(
        &mut self,
        state: &mut S,
        input: &BytesInput,
        exit_kind: &ExitKind,
    ) -> Result<(), Error> {
        let Some(pattern) = self.current_pattern.get() else {
            return Ok(());
        };
        let hash = pattern.to_hash();

        let occurrences = state
            .named_metadata_or_insert_with(DIFF_PATTERN_METADATA_NAME, DiffPatternMetadata::new)
            .record(hash);
        self.current_occurrences.set(Some(occurrences));

        // The executor returns Crash only for new differentials and new process
        // crashes, and Crash always satisfies the objective. Secondary-process
        // crashes are left out of the corpus: fuzzing around them mostly
        // re-crashes and restarts the secondary.
        if self.promote_differentials
            && *exit_kind == ExitKind::Crash
            && pattern.process_crash_mask == 0
            && is_rare(occurrences)
        {
            state
                .metadata_or_insert_with(PendingDiffPromotions::default)
                .inputs
                .push((input.clone(), hash));
        }
        Ok(())
    }
}

impl ObserverWithHashField for DiffResultObserver {
    fn hash(&self) -> Option<u64> {
        self.current_hash.get()
    }
}

/// Metadata for tracking observed differential patterns and how often each occurred.
///
/// The pattern hash (statuses + where the difference lands) is the key; the value
/// is the number of times that pattern has been observed. The occurrence count is
/// the third component of the differential feedback signal: rare patterns stay
/// interesting, common ones stop paying out.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffPatternMetadata {
    /// Pattern hash -> number of times it has been observed
    pattern_counts: HashMap<u64, u64>,
    /// Total observations across all patterns
    total_observations: u64,
}

impl_serdeany!(DiffPatternMetadata);

impl DiffPatternMetadata {
    /// Create new metadata
    pub fn new() -> Self {
        Self {
            pattern_counts: HashMap::new(),
            total_observations: 0,
        }
    }

    /// Check if a pattern hash has been seen
    pub fn has_seen(&self, hash: u64) -> bool {
        self.pattern_counts.contains_key(&hash)
    }

    /// Number of times this pattern has been observed (0 if never)
    pub fn occurrences(&self, hash: u64) -> u64 {
        self.pattern_counts.get(&hash).copied().unwrap_or(0)
    }

    /// Record one occurrence of a pattern hash, returning its new count
    pub fn record(&mut self, hash: u64) -> u64 {
        self.total_observations += 1;
        let counter = self.pattern_counts.entry(hash).or_insert(0);
        *counter += 1;
        *counter
    }

    /// Get the number of unique patterns seen
    pub fn count(&self) -> usize {
        self.pattern_counts.len()
    }

    /// Total number of pattern observations recorded
    pub fn total_observations(&self) -> u64 {
        self.total_observations
    }
}

impl Default for DiffPatternMetadata {
    fn default() -> Self {
        Self::new()
    }
}

/// Constant name for the differential pattern metadata
pub const DIFF_PATTERN_METADATA_NAME: &str = "diff_pattern_metadata";

/// Feedback that marks inputs as interesting when they produce a rarely-seen
/// differential pattern.
///
/// This feedback works with `DiffResultObserver` to track which combinations of
/// implementation success/failure have been seen, and how often. An input is
/// interesting on the first sighting of its pattern and then on a decaying
/// schedule (see [`is_rare`]), so the fuzzer keeps spending its budget near
/// patterns it has rarely produced instead of re-collecting the ones it already
/// produces constantly. The counting itself happens in
/// [`DiffResultObserver::post_exec`], which also sees executions that become
/// solutions; this feedback only judges executions LibAFL considers for the
/// corpus.
///
/// This is particularly useful for differential fuzzing because it encourages
/// the fuzzer to explore inputs that cause different implementations to behave
/// differently in new ways.
#[derive(Debug)]
pub struct DiffResultFeedback<S> {
    name: Cow<'static, str>,
    observer_name: Cow<'static, str>,
    /// If false, this feedback never marks inputs as interesting.
    enabled: bool,
    /// Only mark as interesting if the pattern represents a mismatch
    require_mismatch: bool,
    phantom: PhantomData<S>,
}

impl<S> DiffResultFeedback<S> {
    /// Create a new differential result feedback
    ///
    /// # Arguments
    /// * `observer` - The differential result observer to use
    /// * `require_mismatch` - If true, only patterns that represent mismatches are interesting
    pub fn new(observer: &DiffResultObserver, require_mismatch: bool) -> Self {
        Self::with_enabled(observer, require_mismatch, true)
    }

    /// Create a new differential result feedback with an explicit enabled flag
    pub fn with_enabled(
        observer: &DiffResultObserver,
        require_mismatch: bool,
        enabled: bool,
    ) -> Self {
        Self {
            name: Cow::Borrowed("DiffResultFeedback"),
            observer_name: observer.name().clone(),
            enabled,
            require_mismatch,
            phantom: PhantomData,
        }
    }

    /// Create feedback that marks ANY new pattern as interesting (even all-success or all-fail)
    pub fn tracking_all_patterns(observer: &DiffResultObserver) -> Self {
        Self::new(observer, false)
    }

    /// Create feedback that marks ANY new pattern as interesting when enabled
    pub fn tracking_all_patterns_enabled(observer: &DiffResultObserver, enabled: bool) -> Self {
        Self::with_enabled(observer, false, enabled)
    }

    /// Create feedback that only marks mismatch patterns as interesting
    pub fn tracking_mismatches_only(observer: &DiffResultObserver) -> Self {
        Self::new(observer, true)
    }

    /// See the free function [`is_rare`].
    pub fn is_rare(occurrences: u64) -> bool {
        is_rare(occurrences)
    }

    fn observer<'a, OT>(&self, observers: &'a OT) -> Option<&'a DiffResultObserver>
    where
        OT: libafl_bolts::tuples::MatchName,
    {
        #[allow(deprecated)]
        observers.match_name(&self.observer_name)
    }
}

impl<S> Clone for DiffResultFeedback<S> {
    fn clone(&self) -> Self {
        Self {
            name: self.name.clone(),
            observer_name: self.observer_name.clone(),
            enabled: self.enabled,
            require_mismatch: self.require_mismatch,
            phantom: PhantomData,
        }
    }
}

impl<S> Named for DiffResultFeedback<S> {
    fn name(&self) -> &Cow<'static, str> {
        &self.name
    }
}

impl<S> StateInitializer<S> for DiffResultFeedback<S>
where
    S: HasNamedMetadata,
{
    fn init_state(&mut self, state: &mut S) -> Result<(), Error> {
        // Initialize metadata if not present
        if state
            .named_metadata_map()
            .get::<DiffPatternMetadata>(DIFF_PATTERN_METADATA_NAME)
            .is_none()
        {
            state
                .named_metadata_map_mut()
                .insert(DIFF_PATTERN_METADATA_NAME, DiffPatternMetadata::new());
        }
        Ok(())
    }
}

impl<EM, OT, S> Feedback<EM, BytesInput, OT, S> for DiffResultFeedback<S>
where
    OT: libafl_bolts::tuples::MatchName,
    S: HasNamedMetadata,
{
    fn is_interesting(
        &mut self,
        _state: &mut S,
        _manager: &mut EM,
        _input: &BytesInput,
        observers: &OT,
        _exit_kind: &ExitKind,
    ) -> Result<bool, Error> {
        if !self.enabled {
            return Ok(false);
        }

        // Observer not found - not interesting (might not be configured)
        let Some(observer) = self.observer(observers) else {
            return Ok(false);
        };

        // No pattern recorded - not interesting
        let Some(pattern) = observer.pattern() else {
            return Ok(false);
        };

        // If we require mismatches and this isn't one, not interesting
        if self.require_mismatch && !pattern.is_mismatch() {
            return Ok(false);
        }

        // The observer counted this sighting in post_exec; judge the input on
        // how rare the pattern is.
        Ok(observer.occurrences().is_some_and(is_rare))
    }

    /// Tag every corpus entry with the pattern it produced, so the rarity
    /// scheduler can weight it. LibAFL calls this for every input added to
    /// the corpus, whichever feedback found it interesting.
    fn append_metadata(
        &mut self,
        _state: &mut S,
        _manager: &mut EM,
        observers: &OT,
        testcase: &mut Testcase<BytesInput>,
    ) -> Result<(), Error> {
        if let Some(pattern) = self.observer(observers).and_then(|o| o.pattern()) {
            testcase.add_metadata(DiffPatternTestcaseMetadata {
                pattern_hash: pattern.to_hash(),
            });
        }
        Ok(())
    }
}
