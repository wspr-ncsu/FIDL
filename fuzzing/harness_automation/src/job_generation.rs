use crate::config::Config;
use crate::job::FuzzJob;
use log::{info, warn};

/// Generate fuzzing jobs from configuration
/// Only creates jobs for type+encoding combinations with 2+ available secondaries
pub fn generate_jobs(config: &Config, types: &[String], max_executions: u64) -> Vec<FuzzJob> {
    let mut jobs = Vec::new();
    let mut skipped_count = 0;

    let encodings = config.get_enabled_encodings();

    info!(
        "Generating jobs for {} types across {} encodings...",
        types.len(),
        encodings.len()
    );

    // Generate jobs for each type × encoding combination
    for type_name in types {
        for encoding in &encodings {
            // Check which secondaries exist for this type+encoding
            let secondary_paths = config.resolve_secondary_paths(type_name, *encoding);

            // Only fuzz if we have 2+ implementations to compare
            if secondary_paths.len() >= 2 {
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
                jobs.push(job);
            } else {
                skipped_count += 1;
                if secondary_paths.len() == 1 {
                    warn!(
                        "Skipping {} + {}: only 1 secondary available (need 2+ for differential fuzzing)",
                        type_name, encoding
                    );
                }
                // If 0 secondaries, silently skip (binary doesn't exist)
            }
        }
    }

    info!(
        "Generated {} jobs (skipped {} with <2 secondaries)",
        jobs.len(),
        skipped_count
    );

    jobs
}
