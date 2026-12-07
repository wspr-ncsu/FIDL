use clap::Parser;
use harness_automation::config::Config;
use harness_automation::executor::Executor;
use harness_automation::failed_jobs::FailedJobsManager;
use harness_automation::inventory_discovery;
use harness_automation::job::FuzzJob;
use harness_automation::job::JobResult;
use harness_automation::job_analysis;
use harness_automation::progress::ProgressTracker;
use harness_automation::state::{JobId, StateManager, STATE_FILE};
use log::{error, info};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

// Force linking of asn1_types to ensure inventory registrations are included
// Without this, the linker might optimize away the asn1_types crate since it's
// not directly used in the code, causing inventory discovery to return 0 types
#[allow(unused_imports)]
use asn1_types as _;

/// Get the default number of parallel jobs based on available CPU cores
/// Reserves 1 core for the OS by returning (cores - 1), with a minimum of 1
fn default_parallelism() -> usize {
    16
}

#[derive(Parser, Debug)]
#[command(
    name = "harness_automation",
    about = "Automated differential fuzzing harness orchestrator - auto-discovers ASN.1 and Protobuf types",
    version
)]
struct Args {
    /// Path to configuration file
    #[arg(short, long, default_value = "harness_config.toml")]
    config: PathBuf,

    /// Override max executions (default: from config, fallback: 500000)
    #[arg(short = 'e', long)]
    max_executions: Option<u64>,

    /// Dry run - print jobs without executing
    #[arg(long)]
    dry_run: bool,

    /// Number of parallel jobs (default: number of CPU cores)
    #[arg(short = 'j', long, default_value_t = default_parallelism())]
    parallel_jobs: usize,

    /// Retry previously failed jobs
    #[arg(long)]
    retry_failed: bool,

    /// Maximum number of retries per job (default: 3)
    #[arg(long, default_value_t = 3)]
    max_retries: u32,
}

fn main() {
    // Initialize logging
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let args = Args::parse();

    // Load configuration
    info!("Loading configuration from: {}", args.config.display());
    let config = Config::from_file(&args.config).expect("Failed to load configuration");
    config
        .prepare_seed_directories()
        .expect("Failed to prepare seed directories");

    // Override max executions if specified
    let max_executions = args.max_executions.unwrap_or(config.fuzzing.max_executions);
    if args.max_executions.is_some() {
        info!("Overriding max executions to {}", max_executions);
    }

    // Log parallelism setting
    let detected_cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    info!(
        "Parallelism: {} jobs (detected {} CPU cores, reserving 1 for OS)",
        args.parallel_jobs, detected_cores
    );

    // --- ASN.1 type discovery ---
    let has_asn1_secondaries = config
        .secondaries
        .iter()
        .any(|s| s.format == harness_automation::config::SecondaryFormat::Asn1);

    let asn1_analysis = if has_asn1_secondaries {
        info!("Auto-discovering ASN.1 types from inventory...");

        // Check if any secondary uses the {asn1_file} placeholder
        let uses_asn1_file = config
            .secondaries
            .iter()
            .any(|s| s.path.contains("{asn1_file}"));

        let types = if config.fuzzing.asn1_specs_dir.is_some() {
            info!("Filtering to top-level types only (asn1_specs_dir is configured)");
            inventory_discovery::discover_top_level_types_sorted(&config, uses_asn1_file)
        } else {
            if uses_asn1_file {
                panic!(
                    "Secondary path templates use {{asn1_file}} placeholder but asn1_specs_dir is not configured"
                );
            }
            inventory_discovery::discover_types_sorted()
        };
        info!("Discovered {} ASN.1 types from inventory", types.len());

        let analysis = job_analysis::analyze_jobs(&config, &types, max_executions);

        // Log ASN.1 file validation summary
        config.log_asn1_validation_summary();

        Some(analysis)
    } else {
        None
    };

    // --- Protobuf type discovery ---
    let has_protobuf_secondaries = config
        .secondaries
        .iter()
        .any(|s| s.format == harness_automation::config::SecondaryFormat::Protobuf);

    let protobuf_analysis = if has_protobuf_secondaries {
        if let Some(ref specs_dir) = config.fuzzing.protobuf_specs_dir {
            info!("Discovering Protobuf types from specs...");
            let discovered_types = protobuf_types::inventory::discover_types_from_specs(specs_dir)
                .unwrap_or_else(|e| {
                    panic!("Failed to discover Protobuf types: {}", e);
                });
            info!(
                "Discovered {} Protobuf message types",
                discovered_types.len()
            );

            Some(job_analysis::analyze_protobuf_jobs(
                &config,
                &discovered_types,
                max_executions,
            ))
        } else {
            error!("Protobuf secondaries configured but protobuf_specs_dir is not set");
            None
        }
    } else {
        None
    };

    // Merge analyses
    let analysis = match (asn1_analysis, protobuf_analysis) {
        (Some(a), Some(b)) => job_analysis::merge_analyses(a, b),
        (Some(a), None) => a,
        (None, Some(b)) => b,
        (None, None) => {
            error!("No ASN.1 or Protobuf secondaries configured");
            return;
        }
    };

    // Load failed jobs manager
    let failed_jobs_manager = FailedJobsManager::load_or_create();

    // Handle retry mode
    if args.retry_failed {
        info!("=== Retry Mode ===");
        failed_jobs_manager.print_retry_summary(args.max_retries);

        let retryable = failed_jobs_manager.get_retryable_jobs(args.max_retries);
        if retryable.is_empty() {
            info!("No failed jobs eligible for retry");
            return;
        }

        // Filter executable jobs to only include retryable failed jobs
        let retry_jobs: Vec<FuzzJob> = analysis
            .executable_jobs
            .into_iter()
            .filter(|job| {
                let job_id = JobId::from_job(job);
                retryable.contains(&job_id)
            })
            .collect();

        if retry_jobs.is_empty() {
            error!("No retryable jobs found in current job list");
            return;
        }

        info!("Retrying {} jobs", retry_jobs.len());
        execute_jobs(retry_jobs, args.parallel_jobs, args.max_retries, true);
        return;
    }

    // Dry run - print comprehensive analysis
    if args.dry_run {
        job_analysis::print_analysis_summary(&analysis);
        job_analysis::print_executable_jobs(&analysis);
        job_analysis::print_skipped_combinations(&analysis);

        // Also show failed jobs summary if any exist
        if failed_jobs_manager.state().count() > 0 {
            info!("\n");
            failed_jobs_manager.print_summary();
        }
        return;
    }

    // Real execution - check if we have any jobs to run
    if analysis.executable_jobs.is_empty() {
        error!("No fuzzing jobs can be executed. Check your configuration and secondaries.");
        info!(
            "Total combinations analyzed: {}",
            analysis.total_combinations()
        );
        info!("All combinations skipped due to insufficient secondaries (need 2+ for differential fuzzing).");
        return;
    }

    // Log summary for real execution
    info!("Total combinations: {}", analysis.total_combinations(),);
    info!(
        "Will execute: {} jobs (combinations with 2+ secondaries)",
        analysis.executable_jobs.len()
    );
    info!(
        "Skipping: {} combinations (insufficient secondaries)",
        analysis.skipped_combinations.len()
    );

    if !analysis.skipped_combinations.is_empty() {
        let no_secondaries =
            analysis.count_by_reason(job_analysis::SkipReason::NoSecondariesAvailable);
        let one_secondary = analysis.count_by_reason(job_analysis::SkipReason::OnlyOneSecondary);

        if no_secondaries > 0 {
            info!(
                "  - {} combinations: no secondaries available",
                no_secondaries
            );
        }
        if one_secondary > 0 {
            info!(
                "  - {} combinations: only 1 secondary (need 2+ for differential)",
                one_secondary
            );
            // Log warnings for combinations with 1 secondary
            job_analysis::log_skipped_warnings(&analysis);
        }
    }

    // Execute jobs with specified parallelism
    execute_jobs(
        analysis.executable_jobs,
        args.parallel_jobs,
        args.max_retries,
        false,
    );
}

/// Execute all fuzzing jobs with the specified level of parallelism
fn execute_jobs(jobs: Vec<FuzzJob>, num_parallel: usize, _max_retries: u32, retry_mode: bool) {
    let total_jobs = jobs.len();

    // Ensure at least 1 parallel job
    let num_parallel = num_parallel.max(1);

    info!(
        "Starting execution with {} parallel worker(s)",
        num_parallel
    );

    // Thread-safe state manager
    let state_manager = Arc::new(Mutex::new(StateManager::load_or_create(total_jobs)));

    // Thread-safe failed jobs manager
    let failed_jobs_manager = Arc::new(Mutex::new(FailedJobsManager::load_or_create()));

    // Check if resuming from previous execution
    {
        let state_guard = state_manager.lock().unwrap_or_else(|e| e.into_inner());
        if state_guard.state().completed_count() > 0 {
            state_guard.print_resume_summary();
        }
    }

    // Filter jobs to skip already-completed ones
    let jobs_to_run: Vec<FuzzJob> = {
        let state_guard = state_manager.lock().unwrap_or_else(|e| e.into_inner());
        let failed_guard = failed_jobs_manager
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        jobs.iter()
            .filter(|job| {
                let job_id = JobId::from_job(job);
                let is_failed = retry_mode && failed_guard.state().has_failed(&job_id);
                if !is_failed && state_guard.is_completed(&job_id) {
                    info!("Skipping already completed job: {}", job_id);
                    false
                } else {
                    true
                }
            })
            .cloned()
            .collect()
    };

    if jobs_to_run.is_empty() {
        info!("All jobs already completed!");
        state_manager
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .cleanup();
        return;
    }

    // Thread-safe progress tracker
    let tracker = Arc::new(Mutex::new(ProgressTracker::new(total_jobs)));

    // Pre-populate tracker with completed jobs from state
    if !retry_mode {
        let state_guard = state_manager.lock().unwrap_or_else(|e| e.into_inner());
        let mut tracker_guard = tracker.lock().unwrap_or_else(|e| e.into_inner());

        for (job_id_str, job_state) in state_guard.state().completed_jobs.iter() {
            // Find the matching job from the original jobs list
            if let Some(job) = jobs
                .iter()
                .find(|j| JobId::from_job(j).to_string() == *job_id_str)
            {
                // Reconstruct JobResult for the tracker
                let result = JobResult {
                    job: (*job).clone(),
                    status: job_state.status.clone(),
                    duration_seconds: job_state.duration_seconds,
                };
                tracker_guard.record_result(result);
                info!(
                    "Restored completed job: {} ({}s)",
                    job_state.job_id, job_state.duration_seconds
                );
            }
        }
    }

    let remaining_count = jobs_to_run.len();
    info!(
        "Starting execution of {} remaining jobs (out of {} total)",
        remaining_count, total_jobs
    );

    // Atomic counter for grabbing next job index
    let next_job_index = Arc::new(AtomicUsize::new(0));

    // Counter for completed jobs (for logging)
    let completed_count = Arc::new(AtomicUsize::new(0));

    // Use scoped threads for safe borrowing
    std::thread::scope(|scope| {
        for worker_id in 0..num_parallel {
            let jobs_ref = &jobs_to_run;
            let next_idx = Arc::clone(&next_job_index);
            let state = Arc::clone(&state_manager);
            let failed_jobs = Arc::clone(&failed_jobs_manager);
            let progress = Arc::clone(&tracker);
            let completed = Arc::clone(&completed_count);

            scope.spawn(move || {
                let executor = Executor::new();

                loop {
                    // Atomically grab next job index
                    let idx = next_idx.fetch_add(1, Ordering::SeqCst);
                    if idx >= jobs_ref.len() {
                        break; // No more jobs
                    }

                    let job = &jobs_ref[idx];
                    let job_id = JobId::from_job(job);

                    // Log job start
                    let job_num = completed.load(Ordering::SeqCst) + 1;
                    info!(
                        "[Worker {}] Starting job {}/{}: {} (max_executions: {})",
                        worker_id, job_num, remaining_count, job_id, job.max_executions
                    );

                    // Execute the job
                    let result = executor.execute_job(job);

                    // Update completed count
                    let finished_num = completed.fetch_add(1, Ordering::SeqCst) + 1;

                    // Log job completion
                    info!(
                        "[Worker {}] Completed job {}/{}: {} - {} ({}s)",
                        worker_id,
                        finished_num,
                        remaining_count,
                        job_id,
                        result.status,
                        result.duration_seconds
                    );

                    // Update state (locked)
                    {
                        let mut state_guard = state.lock().unwrap_or_else(|e| e.into_inner());
                        state_guard.mark_completed(job_id.clone(), &result);
                    }

                    // Update failed jobs manager (locked)
                    {
                        let mut failed_guard =
                            failed_jobs.lock().unwrap_or_else(|e| e.into_inner());
                        match &result.status {
                            harness_automation::job::JobStatus::Failed(_) => {
                                failed_guard.record_failure(&result);
                            }
                            harness_automation::job::JobStatus::Completed => {
                                failed_guard.record_success(&job_id);
                            }
                            _ => {}
                        }
                    }

                    // Update progress (locked)
                    {
                        let mut tracker_guard = progress.lock().unwrap_or_else(|e| e.into_inner());
                        tracker_guard.record_result(result);
                        tracker_guard.print_progress();
                    }
                }

                info!("[Worker {}] Finished - no more jobs", worker_id);
            });
        }
    });

    // Print final summary
    info!("\n=== All Jobs Completed ===");
    {
        let tracker_guard = tracker.lock().unwrap_or_else(|e| e.into_inner());
        tracker_guard.print_summary();
    }

    // Print failed jobs summary if any and determine cleanup behavior
    let has_failed_jobs = {
        let failed_guard = failed_jobs_manager
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let count = failed_guard.state().count();
        if count > 0 {
            info!("\n");
            failed_guard.print_summary();
            info!("\nTo retry failed jobs, run with: --retry-failed");
        }
        count > 0
    };

    // Clean up state file only if all jobs succeeded
    {
        let state_guard = state_manager.lock().unwrap_or_else(|e| e.into_inner());
        if has_failed_jobs {
            info!(
                "\nState file preserved for failed job retry: {}",
                STATE_FILE
            );
        } else {
            state_guard.cleanup();
        }
    }
}
