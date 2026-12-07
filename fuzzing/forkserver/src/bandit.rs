//! Multi-armed bandit scheduler for mutation strategy selection
//!
//! This module implements the UCB1 (Upper Confidence Bound) algorithm
//!
//! # Algorithm
//!
//! UCB1 score = average_reward + sqrt(2 * ln(total_selections) / selections)
//!                └─ exploitation ─┘   └──────── exploration ────────┘
//!
//! - Unselected arms get infinite score (guaranteed exploration first)
//! - High-reward arms get higher exploitation term
//! - Infrequently-selected arms get higher exploration term
//!
//! # Reward Signal
//!

use serde::{Deserialize, Serialize};

/// Statistics for a single bandit arm (mutation strategy)
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BanditArm {
    /// Number of times this arm has been selected
    pub selections: usize,
    /// Cumulative reward received by this arm
    pub total_reward: f64,
}

impl BanditArm {
    /// Create a new bandit arm with zero selections and reward
    pub fn new() -> Self {
        Self {
            selections: 0,
            total_reward: 0.0,
        }
    }

    /// Calculate the average reward for this arm
    ///
    /// Returns 0.0 if the arm has never been selected
    pub fn average_reward(&self) -> f64 {
        if self.selections == 0 {
            0.0
        } else {
            self.total_reward / (self.selections as f64)
        }
    }

    /// Calculate the UCB1 score for this arm
    ///
    /// Returns f64::INFINITY if the arm has never been selected (exploration priority)
    pub fn ucb1_score(&self, total_selections: usize) -> f64 {
        // Ensure we explore all arms at least once
        if self.selections == 0 {
            return f64::INFINITY;
        }

        // UCB1 formula: exploitation + exploration
        let exploitation = self.average_reward();
        let exploration = (2.0 * (total_selections as f64).ln() / (self.selections as f64)).sqrt();

        exploitation + exploration
    }
}

impl Default for BanditArm {
    fn default() -> Self {
        Self::new()
    }
}

/// UCB1-based bandit scheduler for mutation strategy selection
#[derive(Debug, Serialize, Deserialize)]
pub struct BanditScheduler {
    /// All bandit arms
    arms: Vec<BanditArm>,
    /// Total number of arm selections across all arms
    total_selections: usize,
    /// The last arm that was selected (for reward attribution)
    last_selected_arm: Option<usize>,
    /// Reusable buffer for select_multiple_arms to avoid allocations in hot path
    #[serde(skip)]
    remaining_arms_buffer: Vec<usize>,
}

impl BanditScheduler {
    /// Create a new bandit scheduler with the specified number of arms
    ///
    /// All arms start with zero selections and zero reward
    pub fn new(num_arms: usize) -> Self {
        Self {
            arms: vec![BanditArm::new(); num_arms],
            total_selections: 0,
            last_selected_arm: None,
            remaining_arms_buffer: Vec::with_capacity(num_arms),
        }
    }

    /// Select the next arm using the UCB1 algorithm
    ///
    /// This method:
    /// 1. Calculates UCB1 scores for all arms (or uses forced_arm_id if provided)
    /// 2. Selects the arm with the highest score (or the forced arm)
    /// 3. Increments selection counters
    /// 4. Returns the selected arm index
    ///
    /// # Arguments
    ///
    /// * `forced_arm_id` - Optional arm ID to force selection of, bypassing UCB1
    ///
    /// # Panics
    ///
    /// Panics if `forced_arm_id` is provided but is out of bounds
    pub fn select_arm(&mut self, forced_arm_id: Option<usize>) -> usize {
        let best_arm = if let Some(arm_id) = forced_arm_id {
            // Force selection of specific arm
            assert!(
                arm_id < self.arms.len(),
                "forced_arm_id {} is out of bounds (num_arms={})",
                arm_id,
                self.arms.len()
            );
            arm_id
        } else {
            // Find the arm with the highest UCB1 score
            let mut best_arm = 0;
            let mut best_score = f64::NEG_INFINITY;

            for (idx, arm) in self.arms.iter().enumerate() {
                let score = arm.ucb1_score(self.total_selections);
                if score > best_score {
                    best_score = score;
                    best_arm = idx;
                }
            }
            best_arm
        };

        // Update selection counters
        self.arms[best_arm].selections += 1;
        self.total_selections += 1;
        self.last_selected_arm = Some(best_arm);

        best_arm
    }

    /// Record a reward for the last selected arm
    pub fn record_reward(&mut self, reward: f64) {
        if let Some(arm_id) = self.last_selected_arm {
            if arm_id < self.arms.len() {
                self.arms[arm_id].total_reward += reward;
            } else {
                eprintln!(
                    "[BANDIT] WARNING: Attempted to record reward for invalid arm_id {} (num_arms={})",
                    arm_id, self.arms.len()
                );
            }
        }
    }

    /// Get the total number of selections across all arms
    pub fn total_selections(&self) -> usize {
        self.total_selections
    }

    pub fn get_last_selected_arm(&self) -> Option<usize> {
        self.last_selected_arm
    }

    pub fn get_arm(&mut self, arm_id: usize) -> Option<&mut BanditArm> {
        if arm_id < self.arms.len() {
            Some(&mut self.arms[arm_id])
        } else {
            None
        }
    }

    /// Get arms
    pub fn get_arms(&self) -> &[BanditArm] {
        &self.arms
    }

    /// Get the number of arms in this scheduler
    pub fn num_arms(&self) -> usize {
        self.arms.len()
    }

    /// Snapshot per-arm `(selections, total_reward)` in arm-index order.
    ///
    /// Used to emit time-series rows to `bandit_history.csv` without holding the
    /// bandit lock while doing I/O.
    pub fn snapshot(&self) -> Vec<(usize, f64)> {
        self.arms
            .iter()
            .map(|a| (a.selections, a.total_reward))
            .collect()
    }

    /// Print statistics about all arms to stderr
    ///
    /// This is useful for monitoring the bandit's learning progress during fuzzing
    pub fn print_stats(&self) {
        eprintln!(
            "\n[BANDIT] Strategy performance after {} mutations:",
            self.total_selections
        );

        for (idx, arm) in self.arms.iter().enumerate() {
            if arm.selections > 0 {
                eprintln!(
                    "  Arm {:2}: {:6} selections, avg reward {:7.3}, total reward {:8.1}",
                    idx,
                    arm.selections,
                    arm.average_reward(),
                    arm.total_reward
                );
            }
        }

        // Show which arms have never been selected
        let unselected: Vec<usize> = self
            .arms
            .iter()
            .enumerate()
            .filter(|(_, arm)| arm.selections == 0)
            .map(|(idx, _)| idx)
            .collect();

        if !unselected.is_empty() {
            eprintln!("  Unselected arms: {:?}", unselected);
        }

        eprintln!();
    }

    /// Select multiple arms for a mutation pipeline
    ///
    /// # Arguments
    /// * `config` - Configuration with max_arms
    /// * `rand` - Random number generator
    ///
    /// # Returns
    /// A vector of arm IDs to apply in sequence
    ///
    /// # Algorithm
    /// 1. Randomly choose N ∈ [1, max_arms]
    /// 2. For each position in pipeline:
    ///    a. Use UCB1 to select best arm from remaining arms
    ///    b. Remove selected arm from candidates (no duplicates)
    /// 3. Return ordered list of arm IDs
    pub fn select_multiple_arms<R: libafl_bolts::rands::Rand>(
        &mut self,
        config: &crate::mutation::MultiArmConfig,
        rand: &mut R,
    ) -> Vec<usize> {
        // 1. Adaptive pipeline length. Uniform sampling over [1, max_arms]
        //    over-weights long pipelines: with max_arms=3 each iteration spends
        //    ~⅔ of executions on 2- or 3-arm stacks even when a single strong
        //    arm would do the job. Use a truncated-geometric stop distribution
        //    whose stop probability is driven by the bandit's confidence in
        //    its top arms — high recent reward → short pipelines (exploit),
        //    low reward → longer pipelines (explore combinations).
        let pipeline_length = self.adaptive_pipeline_length(config.max_arms, rand);
        let pipeline_length = pipeline_length.min(self.arms.len());

        // 2. Select arms sequentially without replacement
        let mut selected = Vec::with_capacity(pipeline_length);

        // Reuse buffer to avoid allocation in hot path
        self.remaining_arms_buffer.clear();
        self.remaining_arms_buffer.extend(0..self.arms.len());

        for _ in 0..pipeline_length {
            if self.remaining_arms_buffer.is_empty() {
                break;
            }

            // Use UCB1 to select best from remaining arms
            let best_idx = self.select_best_from_subset(&self.remaining_arms_buffer);
            let arm_id = self.remaining_arms_buffer[best_idx];

            // Track selection (consistent with select_arm behavior)
            self.arms[arm_id].selections += 1;
            self.total_selections += 1;

            selected.push(arm_id);
            self.remaining_arms_buffer.swap_remove(best_idx);
        }

        selected
    }

    /// Adaptively choose a pipeline length in [1, max_arms].
    ///
    /// Uses a truncated-geometric distribution: each step we "stop" with
    /// probability `p`, where `p` is driven by the average reward of the
    /// top-3 reasonably-sampled arms. Strong arms → high `p` → short
    /// pipelines (exploit). Weak reward → low `p` → longer
    /// pipelines (combination-explore).
    ///
    /// Returns at least 1.
    fn adaptive_pipeline_length<R: libafl_bolts::rands::Rand>(
        &self,
        max_arms: usize,
        rand: &mut R,
    ) -> usize {
        const MIN_SAMPLES: usize = 3;
        const P_MIN: f64 = 0.35;
        const P_MAX: f64 = 0.75;

        // Mean reward of the top-K reasonably-sampled arms. Anchored to 0 when
        // we don't yet have enough data.
        let mut rewards: Vec<f64> = self
            .arms
            .iter()
            .filter(|a| a.selections >= MIN_SAMPLES)
            .map(|a| a.average_reward())
            .collect();
        rewards.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
        let top_avg = if rewards.is_empty() {
            0.0
        } else {
            let take = rewards.len().min(3);
            rewards.iter().take(take).sum::<f64>() / take as f64
        };

        // Map top_avg ∈ [0, +1] (runtime rewards are non-negative and bounded
        // by one total reward unit per successful pipeline) to a stop
        // probability in [P_MIN, P_MAX]. Zero reward → P_MIN (explore longer
        // pipelines). Positive reward → P_MAX.
        let normalized = top_avg.clamp(0.0, 1.0);
        let p = P_MIN + (P_MAX - P_MIN) * normalized;

        let mut k = 1usize;
        while k < max_arms {
            // Coin flip with stop-probability p
            let r = (rand.next() as f64) / (u64::MAX as f64) + f64::EPSILON;
            if r < p {
                break;
            }
            k += 1;
        }
        k
    }

    /// Select best arm from a subset using UCB1
    ///
    /// Returns the INDEX in the subset (not the arm ID)
    pub fn select_best_from_subset(&self, subset: &[usize]) -> usize {
        if subset.is_empty() {
            panic!("Cannot select from empty subset");
        }

        // Exploration phase: Select first unexplored arm in subset
        if self.total_selections < self.arms.len() {
            for (idx, &arm) in subset.iter().enumerate() {
                if self.arms[arm].selections == 0 {
                    return idx;
                }
            }
        }

        // Find arm with highest UCB value
        let mut best_idx = 0;
        let mut best_score = f64::NEG_INFINITY;

        for (idx, &arm) in subset.iter().enumerate() {
            let score = self.arms[arm].ucb1_score(self.total_selections);
            if score > best_score {
                best_score = score;
                best_idx = idx;
            }
        }

        best_idx
    }

    /// Record a total reward for a pipeline of arms
    ///
    /// Each selected arm gets an equal share: `reward / arms.len()`.
    ///
    /// Note: Does not increment selection counters - those are incremented
    /// when the arm is selected via select_multiple_arms()
    pub fn record_pipeline_reward(&mut self, arms: &[usize], reward: f64) {
        if arms.is_empty() {
            return;
        }

        let reward_per_arm = reward / arms.len() as f64;
        for &arm in arms {
            if arm < self.arms.len() {
                self.arms[arm].total_reward += reward_per_arm;
            }
        }
    }

    /// Record reward for a specific arm
    ///
    /// This allows direct reward attribution to a specific arm.
    /// Note: Does not increment selection counters - if the arm was selected
    /// via select_arm() or select_multiple_arms(), the counter was already incremented.
    pub fn record_reward_for_arm(&mut self, arm: usize, reward: f64) {
        if arm < self.arms.len() {
            self.arms[arm].total_reward += reward;
        }
    }
}
