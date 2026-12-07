//! Corpus scheduling and promotion driven by differential-pattern rarity.
//!
//! - [`DiffRarityScheduler`] samples the next seed with a probability that
//!   favors seeds whose differential pattern has rarely been observed.
//! - [`DiffPromotionStage`] adds rare parser differentials to the corpus.
//!   LibAFL stores an input that the objective accepts only as a solution, so
//!   without this stage no differential ever becomes a seed.

use libafl::{
    common::{HasMetadata, HasNamedMetadata},
    corpus::{Corpus, CorpusId, Testcase},
    fuzzer::HasScheduler,
    inputs::{BytesInput, Input},
    schedulers::{QueueScheduler, RemovableScheduler, Scheduler},
    stages::{Restartable, Stage},
    state::{HasCorpus, HasExecutions, HasRand},
    Error,
};
use libafl_bolts::rands::Rand;

use crate::diff_feedback::{
    DiffPatternMetadata, DiffPatternTestcaseMetadata, PendingDiffPromotions,
    DIFF_PATTERN_METADATA_NAME,
};

/// File-name prefix for promoted differentials in the on-disk corpus.
///
/// The corpus directory is shared between jobs that use the same encoding, and
/// seed loading skips files with this prefix, so a differential found by one
/// job is never replayed (and re-reported) by a later one.
pub const PROMOTED_INPUT_PREFIX: &str = "diffpromo-";

/// Scheduler that favors seeds whose differential pattern is rare.
///
/// When enabled, each call to `next` samples a seed with probability
/// proportional to [`DiffRarityScheduler::weight_for`] of the current
/// occurrence count of the seed's pattern. Counts keep growing during the
/// campaign, so weights are recomputed on every call. Seeds without pattern
/// metadata get the mean weight of the seeds that have it.
///
/// When disabled, it walks the corpus round-robin, exactly like LibAFL's
/// `QueueScheduler` (which it delegates to).
#[derive(Debug, Clone)]
pub struct DiffRarityScheduler {
    favor_rare: bool,
    queue: QueueScheduler,
}

impl DiffRarityScheduler {
    pub fn new(favor_rare: bool) -> Self {
        Self {
            favor_rare,
            queue: QueueScheduler::new(),
        }
    }

    /// Selection weight of a seed whose pattern has been observed
    /// `occurrences` times: `1 / (log10(occurrences) + 1)`.
    ///
    /// This is the damping LibAFL's `CorpusWeight` (from AFL++) applies to
    /// path frequency, with the differential pattern in place of the path.
    /// The log keeps a pattern that its own mutations cannot reproduce (whose
    /// count therefore never grows) from taking over the schedule: a pattern
    /// seen once weighs 1.0, one seen a million times still weighs 1/7.
    pub fn weight_for(occurrences: u64) -> f64 {
        1.0 / ((occurrences.max(1) as f64).log10() + 1.0)
    }

    /// Weight of every enabled corpus entry, in corpus order.
    pub fn weights<I, S>(state: &S) -> Result<Vec<(CorpusId, f64)>, Error>
    where
        S: HasCorpus<I> + HasNamedMetadata,
    {
        let counts = state
            .named_metadata_map()
            .get::<DiffPatternMetadata>(DIFF_PATTERN_METADATA_NAME);

        let mut entries: Vec<(CorpusId, Option<f64>)> = Vec::with_capacity(state.corpus().count());
        for id in state.corpus().ids() {
            let testcase = state.corpus().get(id)?.borrow();
            let weight = testcase
                .metadata::<DiffPatternTestcaseMetadata>()
                .ok()
                .map(|meta| {
                    let occurrences = counts.map_or(0, |c| c.occurrences(meta.pattern_hash));
                    Self::weight_for(occurrences)
                });
            entries.push((id, weight));
        }

        let known: Vec<f64> = entries.iter().filter_map(|(_, w)| *w).collect();
        let fallback = if known.is_empty() {
            1.0
        } else {
            known.iter().sum::<f64>() / known.len() as f64
        };

        Ok(entries
            .into_iter()
            .map(|(id, w)| (id, w.unwrap_or(fallback)))
            .collect())
    }
}

impl<I, S> RemovableScheduler<I, S> for DiffRarityScheduler {}

impl<I, S> Scheduler<I, S> for DiffRarityScheduler
where
    S: HasCorpus<I> + HasNamedMetadata + HasRand,
{
    fn on_add(&mut self, state: &mut S, id: CorpusId) -> Result<(), Error> {
        // Records the parent id, same as QueueScheduler
        <QueueScheduler as Scheduler<I, S>>::on_add(&mut self.queue, state, id)
    }

    fn next(&mut self, state: &mut S) -> Result<CorpusId, Error> {
        if !self.favor_rare {
            return <QueueScheduler as Scheduler<I, S>>::next(&mut self.queue, state);
        }
        if state.corpus().count() == 0 {
            return Err(Error::empty(
                "No entries in corpus. This often implies the target is not properly instrumented.",
            ));
        }

        let weights = Self::weights::<I, S>(state)?;
        let total: f64 = weights.iter().map(|(_, w)| w).sum();
        let mut point = state.rand_mut().next_float() * total;

        let mut chosen = weights.last().map(|(id, _)| *id).unwrap();
        for (id, weight) in &weights {
            if point < *weight {
                chosen = *id;
                break;
            }
            point -= weight;
        }

        <Self as Scheduler<I, S>>::set_current_scheduled(self, state, Some(chosen))?;
        Ok(chosen)
    }

    fn set_current_scheduled(
        &mut self,
        state: &mut S,
        next_id: Option<CorpusId>,
    ) -> Result<(), Error> {
        *state.corpus_mut().current_mut() = next_id;
        Ok(())
    }
}

/// Stage that moves differentials queued by `DiffResultObserver` into the
/// corpus, tagged with their pattern so the scheduler can weight them.
///
/// Place it after the mutational stages; it drains everything queued while
/// the current seed was fuzzed. The parent of a promoted input is the seed
/// being fuzzed when it was found.
#[derive(Debug, Clone, Default)]
pub struct DiffPromotionStage {
    promoted: u64,
}

impl DiffPromotionStage {
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of differentials this stage has added to the corpus
    pub fn promoted(&self) -> u64 {
        self.promoted
    }
}

impl<E, EM, S, Z> Stage<E, EM, S, Z> for DiffPromotionStage
where
    S: HasCorpus<BytesInput> + HasMetadata + HasExecutions,
    Z: HasScheduler<BytesInput, S>,
{
    fn perform(
        &mut self,
        fuzzer: &mut Z,
        _executor: &mut E,
        state: &mut S,
        _manager: &mut EM,
    ) -> Result<(), Error> {
        let pending = match state.metadata_map_mut().get_mut::<PendingDiffPromotions>() {
            Some(p) if !p.inputs.is_empty() => std::mem::take(&mut p.inputs),
            _ => return Ok(()),
        };

        for (input, pattern_hash) in pending {
            let name = format!("{PROMOTED_INPUT_PREFIX}{}", input.generate_name(None));
            let mut testcase = Testcase::with_filename(input, name);
            testcase.set_executions(*state.executions());
            testcase.add_metadata(DiffPatternTestcaseMetadata { pattern_hash });

            let id = state.corpus_mut().add(testcase)?;
            fuzzer.scheduler_mut().on_add(state, id)?;
            self.promoted += 1;
        }
        Ok(())
    }
}

impl<S> Restartable<S> for DiffPromotionStage {
    fn should_restart(&mut self, _state: &mut S) -> Result<bool, Error> {
        Ok(true)
    }

    fn clear_progress(&mut self, _state: &mut S) -> Result<(), Error> {
        Ok(())
    }
}
