use crate::config::{Config, EncodingRule};
use crate::job::FuzzJob;

use log::{info, warn};
use std::path::PathBuf;

/// Comprehensive analysis of all type+encoding combinations
#[derive(Debug, Clone)]
pub struct JobAnalysis {
    /// Total number of types discovered
    pub total_types: usize,
    /// Encoding rules that are enabled (ASN.1 only)
    pub total_encodings: Vec<EncodingRule>,
    /// Jobs that can be executed (2+ secondaries available)
    pub executable_jobs: Vec<FuzzJob>,
    /// Combinations that are skipped (0 or 1 secondaries)
    pub skipped_combinations: Vec<SkippedCombination>,
}

/// A type+format combination that cannot be fuzzed
#[derive(Debug, Clone)]
pub struct SkippedCombination {
    /// Type name (ASN.1 type or Protobuf message)
    pub type_name: String,
    /// Format tag for display
    pub format_tag: String,
    /// Number of available secondaries
    pub available_secondaries: usize,
    /// Paths to available secondaries (if any)
    pub secondary_paths: Vec<PathBuf>,
    /// Reason why this combination is skipped
    pub reason: SkipReason,
}

/// Reason why a type+encoding combination cannot be fuzzed
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkipReason {
    /// No secondary implementations available at all
    NoSecondariesAvailable,
    /// Only one secondary available (need 2+ for differential fuzzing)
    OnlyOneSecondary,
}

impl JobAnalysis {
    /// Get total number of combinations analyzed
    pub fn total_combinations(&self) -> usize {
        self.executable_jobs.len() + self.skipped_combinations.len()
    }

    /// Count skipped combinations by reason
    pub fn count_by_reason(&self, reason: SkipReason) -> usize {
        self.skipped_combinations
            .iter()
            .filter(|sc| sc.reason == reason)
            .count()
    }
}

/// Analyze all ASN.1 type+encoding combinations and classify them
///
/// # Arguments
/// * `config` - Configuration with secondaries and encoding settings
/// * `types` - List of discovered ASN.1 type names
/// * `max_executions` - Max executions without new feedback for each job
///
/// # Returns
/// * `JobAnalysis` containing both executable jobs and skipped combinations
pub fn analyze_jobs(config: &Config, types: &[String], max_executions: u64) -> JobAnalysis {
    let encodings = config.get_enabled_encodings();

    info!(
        "Analyzing ASN.1 job combinations for {} types across {} encodings...",
        types.len(),
        encodings.len()
    );

    let mut executable_jobs = Vec::new();
    let mut skipped_combinations = Vec::new();

    // Analyze each type × encoding combination
    for type_name in types {
        for encoding in &encodings {
            // Check which secondaries exist for this type+encoding
            let secondary_paths = config.resolve_secondary_paths(type_name, *encoding);

            match secondary_paths.len() {
                0 => {
                    // No secondaries available
                    skipped_combinations.push(SkippedCombination {
                        type_name: type_name.clone(),
                        format_tag: encoding.to_string(),
                        available_secondaries: 0,
                        secondary_paths: vec![],
                        reason: SkipReason::NoSecondariesAvailable,
                    });
                }
                1 => {
                    // Only one secondary (need 2+ for differential fuzzing)
                    skipped_combinations.push(SkippedCombination {
                        type_name: type_name.clone(),
                        format_tag: encoding.to_string(),
                        available_secondaries: 1,
                        secondary_paths: secondary_paths.clone(),
                        reason: SkipReason::OnlyOneSecondary,
                    });
                }
                _ => {
                    // 2+ secondaries - can execute differential fuzzing
                    let job = FuzzJob::new_asn1(
                        type_name.clone(),
                        *encoding,
                        secondary_paths,
                        max_executions,
                        config.fuzzing.fuzzer_path.clone(),
                        config.asn1_seeds_dir_for(*encoding),
                        config.fuzzing.max_restart_attempts,
                        config.fuzzing.max_time_secs,
                        config.fuzzing.disable_custom_mutator,
                        config.fuzzing.disable_differential_feedback,
                    );
                    executable_jobs.push(job);
                }
            }
        }
    }

    let analysis = JobAnalysis {
        total_types: types.len(),
        total_encodings: encodings,
        executable_jobs,
        skipped_combinations,
    };

    info!(
        "ASN.1 analysis complete: {} executable jobs, {} skipped combinations",
        analysis.executable_jobs.len(),
        analysis.skipped_combinations.len()
    );

    analysis
}

/// Analyze Protobuf message types and classify them
///
/// # Arguments
/// * `config` - Configuration with protobuf secondaries
/// * `protobuf_types` - List of discovered Protobuf types (each with its descriptor path)
/// * `max_executions` - Max executions without new feedback for each job
///
/// # Returns
/// * `JobAnalysis` containing both executable jobs and skipped combinations
pub fn analyze_protobuf_jobs(
    config: &Config,
    protobuf_types: &[protobuf_types::ProtobufType],
    max_executions: u64,
) -> JobAnalysis {
    info!(
        "Analyzing Protobuf job combinations for {} message types...",
        protobuf_types.len()
    );

    let mut executable_jobs = Vec::new();
    let mut skipped_combinations = Vec::new();

    for ptype in protobuf_types {
        let secondary_paths = config.resolve_protobuf_secondary_paths(&ptype.full_name);

        match secondary_paths.len() {
            0 => {
                skipped_combinations.push(SkippedCombination {
                    type_name: ptype.full_name.clone(),
                    format_tag: "protobuf".to_string(),
                    available_secondaries: 0,
                    secondary_paths: vec![],
                    reason: SkipReason::NoSecondariesAvailable,
                });
            }
            1 => {
                skipped_combinations.push(SkippedCombination {
                    type_name: ptype.full_name.clone(),
                    format_tag: "protobuf".to_string(),
                    available_secondaries: 1,
                    secondary_paths: secondary_paths.clone(),
                    reason: SkipReason::OnlyOneSecondary,
                });
            }
            _ => {
                let job = FuzzJob::new_protobuf(
                    ptype.full_name.clone(),
                    ptype.descriptor_path.clone(),
                    secondary_paths,
                    max_executions,
                    config.fuzzing.fuzzer_path.clone(),
                    config.protobuf_seeds_dir(),
                    config.fuzzing.max_restart_attempts,
                    config.fuzzing.max_time_secs,
                    config.fuzzing.disable_custom_mutator,
                    config.fuzzing.disable_differential_feedback,
                );
                executable_jobs.push(job);
            }
        }
    }

    let analysis = JobAnalysis {
        total_types: protobuf_types.len(),
        total_encodings: vec![],
        executable_jobs,
        skipped_combinations,
    };

    info!(
        "Protobuf analysis complete: {} executable jobs, {} skipped combinations",
        analysis.executable_jobs.len(),
        analysis.skipped_combinations.len()
    );

    analysis
}

/// Merge two JobAnalysis results into one
pub fn merge_analyses(a: JobAnalysis, b: JobAnalysis) -> JobAnalysis {
    let mut executable_jobs = a.executable_jobs;
    executable_jobs.extend(b.executable_jobs);

    let mut skipped_combinations = a.skipped_combinations;
    skipped_combinations.extend(b.skipped_combinations);

    JobAnalysis {
        total_types: a.total_types + b.total_types,
        total_encodings: a.total_encodings,
        executable_jobs,
        skipped_combinations,
    }
}

/// Print detailed analysis summary
pub fn print_analysis_summary(analysis: &JobAnalysis) {
    println!("\n=== Job Analysis Summary ===");
    println!("Total types discovered: {}", analysis.total_types);

    if !analysis.total_encodings.is_empty() {
        let encoding_names: Vec<String> = analysis
            .total_encodings
            .iter()
            .map(|e| e.to_string())
            .collect();
        println!(
            "ASN.1 encodings enabled: {} ({} total)",
            encoding_names.join(", "),
            analysis.total_encodings.len()
        );
    }

    println!("Total combinations: {}", analysis.total_combinations(),);
    println!();
    println!(
        "Executable jobs: {} (combinations with 2+ secondaries)",
        analysis.executable_jobs.len()
    );
    println!(
        "Skipped combinations: {}",
        analysis.skipped_combinations.len()
    );

    let no_secondaries = analysis.count_by_reason(SkipReason::NoSecondariesAvailable);
    let one_secondary = analysis.count_by_reason(SkipReason::OnlyOneSecondary);

    if no_secondaries > 0 {
        println!("  - No secondaries available: {}", no_secondaries);
    }
    if one_secondary > 0 {
        println!("  - Only 1 secondary (need 2+): {}", one_secondary);
    }
}

/// Print all executable jobs in dry-run format
pub fn print_executable_jobs(analysis: &JobAnalysis) {
    if analysis.executable_jobs.is_empty() {
        println!("\n=== No Jobs Will Execute ===");
        println!("All type+format combinations are skipped due to insufficient secondaries.");
        return;
    }

    println!(
        "\n=== Jobs That Will Execute ({}) ===\n",
        analysis.executable_jobs.len()
    );

    for (i, job) in analysis.executable_jobs.iter().enumerate() {
        println!("Job {}: {}", i + 1, job);
        println!("  Max Executions: {}", job.max_executions);
        println!("  Secondaries: {}", job.secondary_paths.len());
        for (j, path) in job.secondary_paths.iter().enumerate() {
            println!("    [{}] {}", j + 1, path.display());
        }
        println!();
    }
}

/// Print all skipped combinations with reasons
pub fn print_skipped_combinations(analysis: &JobAnalysis) {
    if analysis.skipped_combinations.is_empty() {
        println!("\n=== No Skipped Combinations ===");
        println!("All type+format combinations can be executed!");
        return;
    }

    println!(
        "\n=== Skipped Combinations ({}) ===\n",
        analysis.skipped_combinations.len()
    );

    for skip in &analysis.skipped_combinations {
        let reason_text = match skip.reason {
            SkipReason::NoSecondariesAvailable => "0 secondaries available",
            SkipReason::OnlyOneSecondary => "1 secondary (need 2+)",
        };

        println!("{}:{} - {}", skip.type_name, skip.format_tag, reason_text);

        // If there's 1 secondary, show which one it is
        if skip.available_secondaries == 1 && !skip.secondary_paths.is_empty() {
            println!("  Available: {}", skip.secondary_paths[0].display());
        }
    }
}

/// Log warnings for skipped combinations during real execution
pub fn log_skipped_warnings(analysis: &JobAnalysis) {
    // Only warn about combinations with 1 secondary (user might want to add more)
    // Don't warn about combinations with 0 secondaries (less noisy)
    for skip in &analysis.skipped_combinations {
        if skip.reason == SkipReason::OnlyOneSecondary {
            warn!(
                "Type '{}' format '{}': only 1 secondary available (need 2+ for differential fuzzing)",
                skip.type_name, skip.format_tag
            );
        }
    }
}
