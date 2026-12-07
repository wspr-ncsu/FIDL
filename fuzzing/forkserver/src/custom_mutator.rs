use libafl::{
    corpus::CorpusId,
    inputs::{BytesInput, HasTargetBytes},
    mutators::{MutationResult, Mutator},
    state::HasRand,
    Error,
};
use libafl_bolts::{rands::Rand, AsSlice, Named};
use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::bandit::BanditScheduler;
use crate::cli::FormatConfig;
use crate::crash_metadata::SharedMutationInfo;
use crate::encodings::EncodingMutator;
use crate::mutation::MultiArmConfig;

/// Custom mutator for differential fuzzing
///
/// This mutator performs structure-aware mutations based on the configured format
/// (ASN.1, Protobuf, etc.). It delegates to format-specific mutators and handles
/// deduplication of generated inputs.
///
/// The mutator uses a multi-armed bandit (UCB1 algorithm) to adaptively select
/// mutation strategies based on their effectiveness at finding differential mismatches.
#[derive(Debug)]
pub struct CustomDifferentialMutator {
    /// Whether this mutator is disabled (no-op mode for baseline comparison)
    disabled: bool,
    /// The encoding-specific mutator (ASN.1 or Protobuf)
    encoding_mutator: Option<EncodingMutator>,
    /// Configuration for multi-arm bandit pipeline selection
    multi_arm_config: MultiArmConfig,
    /// Mutation history for deduplication
    mutation_history: HashSet<u64>,
    /// Multi-armed bandit scheduler for strategy selection. Shared so `main.rs`
    /// can take periodic snapshots for `bandit_history.csv` without owning the
    /// mutator (LibAFL consumes the mutator into its mutational stage).
    bandit_scheduler: Arc<Mutex<BanditScheduler>>,
    /// Arm-index → human-readable strategy name, resolved once at construction.
    /// Parallel to `bandit_scheduler.num_arms()`; empty when `disabled`.
    strategy_names: Vec<String>,
    /// The last pipeline of strategies selected by the bandit (for reward attribution)
    last_used_pipeline: Vec<usize>,
    /// Arms from the last pipeline that actually changed the byte buffer.
    last_applied_successful_arms: Vec<usize>,
    /// Arms from the last pipeline that returned no mutated output.
    last_failed_arms: Vec<usize>,
    /// Arms from the last pipeline that returned the input unchanged.
    last_no_op_arms: Vec<usize>,
    /// Shared state for reading differential results from the executor
    mismatch_found: Arc<AtomicBool>,
    /// Flag to prevent double reward assignment
    reward_assigned: bool,
    /// Shared state for passing mutation info to executor
    shared_mutation_info: SharedMutationInfo,
}

impl Named for CustomDifferentialMutator {
    fn name(&self) -> &Cow<'static, str> {
        static NAME: Cow<'static, str> = Cow::Borrowed("CustomDifferentialMutator");
        &NAME
    }
}

impl CustomDifferentialMutator {
    /// Create a new custom differential mutator with optional format config
    ///
    /// # Arguments
    ///
    /// * `format_config` - Optional configuration for format-specific mutations (ASN.1, Protobuf)
    /// * `mismatch_found` - Shared state for reading differential results from executor
    /// * `shared_mutation_info` - Shared state for passing mutation info to executor
    pub fn new(
        format_config: Option<FormatConfig>,
        mismatch_found: Arc<AtomicBool>,
        shared_mutation_info: SharedMutationInfo,
        disabled: bool,
    ) -> Self {
        if disabled {
            return Self {
                disabled: true,
                encoding_mutator: None,
                multi_arm_config: MultiArmConfig::new(1),
                mutation_history: HashSet::new(),
                bandit_scheduler: Arc::new(Mutex::new(BanditScheduler::new(1))),
                strategy_names: Vec::new(),
                last_used_pipeline: Vec::new(),
                last_applied_successful_arms: Vec::new(),
                last_failed_arms: Vec::new(),
                last_no_op_arms: Vec::new(),
                mismatch_found,
                reward_assigned: false,
                shared_mutation_info,
            };
        }

        // Initialize encoding mutator and bandit scheduler based on the configured format
        let (bandit_scheduler, encoding_mutator) = match format_config {
            Some(FormatConfig::Asn1(asn1_config)) => {
                let mutator = crate::encodings::asn1::Asn1Mutator::new(asn1_config);
                let encoding_mutator = EncodingMutator::Asn1(mutator);
                let scheduler = BanditScheduler::new(encoding_mutator.num_strategies());
                (scheduler, encoding_mutator)
            }
            Some(FormatConfig::Protobuf(proto_config)) => {
                let mutator = crate::encodings::protobuf::ProtobufMutator::new(proto_config)
                    .expect("Failed to create Protobuf mutator");
                let encoding_mutator = EncodingMutator::Protobuf(mutator);
                let scheduler = BanditScheduler::new(encoding_mutator.num_strategies());
                (scheduler, encoding_mutator)
            }
            None => {
                panic!("No encoding mutator configured - this is a configuration error");
            }
        };

        // Configure multi-arm bandit to select 1-3 strategies per mutation
        let multi_arm_config = MultiArmConfig::new(3);

        // Resolve arm_id → strategy name once; parallel to the scheduler's arms.
        let num_arms = bandit_scheduler.num_arms();
        let strategy_names: Vec<String> = (0..num_arms)
            .map(|i| {
                encoding_mutator
                    .get_strategy_name(i)
                    .unwrap_or_else(|| format!("arm_{}", i))
            })
            .collect();

        Self {
            disabled: false,
            encoding_mutator: Some(encoding_mutator),
            multi_arm_config,
            mutation_history: HashSet::new(),
            bandit_scheduler: Arc::new(Mutex::new(bandit_scheduler)),
            strategy_names,
            last_used_pipeline: Vec::new(),
            last_applied_successful_arms: Vec::new(),
            last_failed_arms: Vec::new(),
            last_no_op_arms: Vec::new(),
            mismatch_found,
            reward_assigned: false,
            shared_mutation_info,
        }
    }

    /// Shared handle to the bandit scheduler so observers (e.g. the periodic
    /// `bandit_history.csv` writer in `main.rs`) can snapshot state without
    /// owning the mutator.
    pub fn bandit_handle(&self) -> Arc<Mutex<BanditScheduler>> {
        Arc::clone(&self.bandit_scheduler)
    }

    /// Arm-index → human-readable strategy name.
    pub fn strategy_names(&self) -> &[String] {
        &self.strategy_names
    }

    /// Compute hash of input bytes for deduplication
    fn compute_hash(input: &[u8]) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut hasher = DefaultHasher::new();
        input.hash(&mut hasher);
        hasher.finish()
    }

    /// Check if we've already generated this input
    pub fn is_duplicate(&self, input: &[u8]) -> bool {
        self.mutation_history.contains(&Self::compute_hash(input))
    }

    /// Record this input as generated
    pub fn record_mutation(&mut self, input: &[u8]) {
        self.mutation_history.insert(Self::compute_hash(input));
    }

    #[doc(hidden)]
    pub fn reward_test_mutator(successful_arms: Vec<usize>) -> Self {
        Self {
            disabled: false,
            encoding_mutator: None,
            multi_arm_config: MultiArmConfig::new(3),
            mutation_history: HashSet::new(),
            bandit_scheduler: Arc::new(Mutex::new(BanditScheduler::new(4))),
            strategy_names: Vec::new(),
            last_used_pipeline: vec![0, 1, 2],
            last_applied_successful_arms: successful_arms,
            last_failed_arms: vec![1],
            last_no_op_arms: vec![2],
            mismatch_found: Arc::new(AtomicBool::new(true)),
            reward_assigned: false,
            shared_mutation_info: crate::crash_metadata::create_shared_mutation_info(),
        }
    }

    #[doc(hidden)]
    pub fn assign_post_exec_reward(&mut self) {
        let mismatch_found = self.mismatch_found.load(Ordering::Relaxed);

        // Assign one total reward unit across only the strategies that
        // actually changed bytes when a differential mismatch was found.
        if mismatch_found {
            self.bandit_scheduler
                .lock()
                .unwrap()
                .record_pipeline_reward(&self.last_applied_successful_arms, 1.0);
        }

        // Mark reward as assigned
        self.reward_assigned = true;
    }

    /// Perform structure-aware mutation using pipeline selection
    ///
    /// Selects 1-N strategies using multi-arm bandit and applies them in sequence.
    /// If a strategy fails mid-pipeline, returns prior mutations (smart error handling).
    pub fn structure_aware_mutation<R: Rand>(
        &mut self,
        input: &mut BytesInput,
        rand: &mut R,
    ) -> MutationResult {
        if self.disabled {
            return MutationResult::Skipped;
        }

        let encoding_mutator = self
            .encoding_mutator
            .as_mut()
            .expect("encoding_mutator must be Some when not disabled");

        // Capture original input BEFORE mutation for tracking
        let original_input = input.target_bytes().as_slice().to_vec();

        // Select pipeline of strategies using bandit (UCB1 + random pipeline length).
        // Lock released immediately after selection — mutation work below runs unlocked.
        let pipeline = self
            .bandit_scheduler
            .lock()
            .unwrap()
            .select_multiple_arms(&self.multi_arm_config, rand);
        self.last_used_pipeline = pipeline.clone();
        self.last_applied_successful_arms.clear();
        self.last_failed_arms.clear();
        self.last_no_op_arms.clear();

        // Get strategy names for the pipeline
        let strategy_names: Vec<String> = pipeline
            .iter()
            .filter_map(|&arm| encoding_mutator.get_strategy_name(arm))
            .collect();

        // Store mutation info in shared state for crash metadata
        if let Ok(mut info) = self.shared_mutation_info.lock() {
            info.arm_ids = pipeline.clone();
            info.strategy_names = strategy_names;
            info.original_input = Some(original_input.clone());
        }

        // Reset reward flag for this mutation cycle
        self.reward_assigned = false;

        // Apply strategies in pipeline
        let input_bytes = input.target_bytes();
        let mut current = input_bytes.as_slice().to_vec();

        for &strategy_id in &pipeline {
            match encoding_mutator.mutate_bytes_with_strategy(&current, rand, strategy_id) {
                Some(mutated) => {
                    if mutated != current {
                        current = mutated;
                        self.last_applied_successful_arms.push(strategy_id);
                    } else {
                        self.last_no_op_arms.push(strategy_id);
                    }
                }
                None => {
                    self.last_failed_arms.push(strategy_id);

                    // Strategy failed
                    if !self.last_applied_successful_arms.is_empty() {
                        // Has prior mutations - return them and stop
                        break;
                    }
                    // No prior mutations - continue trying remaining strategies
                }
            }
        }

        // Check if pipeline produced any mutations
        if self.last_applied_successful_arms.is_empty() {
            // All strategies failed; do not penalize selected arms.
            self.reward_assigned = true;
            return MutationResult::Skipped;
        }

        // Check for duplicates
        if self.is_duplicate(&current) {
            // Pipeline produced a duplicate - no penalty to the strategy for this.
            self.reward_assigned = true;
            return MutationResult::Skipped;
        }

        // Record mutation before moving
        self.record_mutation(&current);

        // Replace input with mutated bytes
        *input = BytesInput::new(current);

        MutationResult::Mutated
    }
}

impl<S> Mutator<BytesInput, S> for CustomDifferentialMutator
where
    S: HasRand,
{
    fn mutate(&mut self, state: &mut S, input: &mut BytesInput) -> Result<MutationResult, Error> {
        let rand = state.rand_mut();
        Ok(self.structure_aware_mutation(input, rand))
    }

    fn post_exec(&mut self, _state: &mut S, _corpus_id: Option<CorpusId>) -> Result<(), Error> {
        if self.disabled || self.reward_assigned {
            return Ok(());
        }

        self.assign_post_exec_reward();

        Ok(())
    }
}
