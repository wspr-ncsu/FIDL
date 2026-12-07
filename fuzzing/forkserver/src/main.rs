// Modules are defined in lib.rs - use them from the library crate
use differential_harness::cli::{parse_and_validate_args, FormatConfig};
use differential_harness::crash_metadata::{create_pending_metadata, create_shared_mutation_info};
use differential_harness::custom_mutator::CustomDifferentialMutator;
use differential_harness::diff_feedback::{DiffResultFeedback, DiffResultObserver};
use differential_harness::diff_scheduler::{
    DiffPromotionStage, DiffRarityScheduler, PROMOTED_INPUT_PREFIX,
};
use differential_harness::differential::TypeCodec;
use differential_harness::encodings::asn1::find_type_metadata;
use differential_harness::executor::DifferentialExecutor;
use std::fs;
use std::io::Write;
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use libafl::{
    corpus::{CachedOnDiskCorpus, Corpus, OnDiskCorpus},
    events::{ProgressReporter, SimpleEventManager},
    executors::{Executor, ExitKind},
    feedback_and, feedback_or,
    feedbacks::{CrashFeedback, MaxMapFeedback},
    fuzzer::{Fuzzer, StdFuzzer},
    inputs::BytesInput,
    monitors::{statsd::StatsdMonitorTagFlavor, MultiMonitor, StatsdMonitor},
    mutators::{havoc_mutations::havoc_mutations, scheduled::HavocScheduledMutator},
    observers::{ConstMapObserver, HitcountsMapObserver},
    schedulers::QueueScheduler,
    stages::mutational::StdMutationalStage,
    state::{HasCorpus, HasExecutions, HasSolutions, StdState},
};

use libafl_bolts::{
    rands::StdRand,
    shmem::{ShMem, ShMemProvider},
    tuples::tuple_list,
    AsSliceMut,
};

use libafl::feedbacks::TimeFeedback;
use libafl::feedbacks::TimeoutFeedback;
use libafl::observers::AsanBacktraceObserver;
use libafl::observers::TimeObserver;

#[cfg(not(target_vendor = "apple"))]
use libafl_bolts::shmem::StdShMemProvider;
#[cfg(target_vendor = "apple")]
use libafl_bolts::shmem::UnixShMemProvider;

/// Global flag to signal shutdown
static SHUTDOWN_REQUESTED: AtomicBool = AtomicBool::new(false);

/// Global storage for the System V shared memory ID to clean up on exit
static mut SYSV_SHMEM_ID: i32 = -1;

/// Remove duplicate seed files from `dir`, keyed by blake3 hash of file contents.
/// Returns the number of duplicate files removed.
///
/// LibAFL's on-disk corpora assign sequential filenames (e.g. `id:000001`), so
/// byte-identical inputs rediscovered across runs accumulate as separate files.
/// Deduplicating at startup keeps the shared per-encoding seed pool bounded.
fn dedupe_seed_dir(dir: &Path) -> std::io::Result<usize> {
    if !dir.exists() {
        return Ok(0);
    }

    let mut seen: std::collections::HashMap<[u8; 32], std::path::PathBuf> =
        std::collections::HashMap::new();
    let mut removed = 0usize;

    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if !is_seed_input_file(&path) {
            continue;
        }
        let bytes = match fs::read(&path) {
            Ok(b) => b,
            Err(_) => continue,
        };
        let hash: [u8; 32] = *blake3::hash(&bytes).as_bytes();
        match seen.entry(hash) {
            std::collections::hash_map::Entry::Vacant(v) => {
                v.insert(path);
            }
            std::collections::hash_map::Entry::Occupied(_) => {
                if fs::remove_file(&path).is_ok() {
                    removed += 1;
                }
            }
        }
    }

    Ok(removed)
}

fn is_seed_input_file(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }

    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            !name.starts_with('.')
                && !name.ends_with(".metadata")
                && !name.starts_with(PROMOTED_INPUT_PREFIX)
        })
}

fn collect_seed_files(seed_dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut pending = vec![seed_dir.to_path_buf()];
    let mut seed_files = Vec::new();

    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if is_seed_input_file(&path) {
                seed_files.push(path);
            }
        }
    }

    seed_files.sort();
    Ok(seed_files)
}

/// Clean up stale libafl shared memory files from previous runs.
/// These files are created in /dev/shm/ and may persist if the process is killed.
fn cleanup_stale_shmem() {
    let shm_path = Path::new("/dev/shm");
    if !shm_path.exists() {
        return;
    }

    if let Ok(entries) = fs::read_dir(shm_path) {
        for entry in entries.flatten() {
            let path = entry.path();
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                // Clean up libafl shared memory files and IDLDiff shared memory
                if name.starts_with("libafl_") || name.starts_with("IDLDiff_") {
                    // Check if the file is stale by trying to get process info
                    // Files from dead processes can be safely removed
                    if let Ok(metadata) = fs::metadata(&path) {
                        // Only remove files older than 60 seconds to avoid race conditions
                        if let Ok(modified) = metadata.modified() {
                            if let Ok(elapsed) = modified.elapsed() {
                                if elapsed.as_secs() > 60 {
                                    if fs::remove_file(&path).is_ok() {
                                        eprintln!("Cleaned up stale shared memory file: {}", name);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Also clean up stale System V shared memory segments
    // Parse /proc/sysvipc/shm to find orphaned segments
    cleanup_stale_sysv_shmem();
}

/// Clean up stale System V shared memory segments.
/// This reads /proc/sysvipc/shm to find segments that may be orphaned.
fn cleanup_stale_sysv_shmem() {
    let sysvipc_path = Path::new("/proc/sysvipc/shm");
    if !sysvipc_path.exists() {
        return;
    }

    if let Ok(content) = fs::read_to_string(sysvipc_path) {
        let current_uid = unsafe { libc::getuid() };

        for line in content.lines().skip(1) {
            // Parse: key shmid perms size cpid lpid nattch uid gid cuid cgid atime dtime ctime rss swap
            let fields: Vec<&str> = line.split_whitespace().collect();
            if fields.len() >= 8 {
                if let (Ok(shmid), Ok(nattch), Ok(uid)) = (
                    fields[1].parse::<i32>(),
                    fields[6].parse::<i32>(),
                    fields[7].parse::<u32>(),
                ) {
                    // Only clean up our own segments with no attachments
                    if uid == current_uid && nattch == 0 {
                        // Check if this looks like a libafl segment (size 65536 is common)
                        if let Ok(size) = fields[3].parse::<usize>() {
                            if size == 65536 {
                                unsafe {
                                    if libc::shmctl(shmid, libc::IPC_RMID, std::ptr::null_mut())
                                        == 0
                                    {
                                        eprintln!(
                                            "Cleaned up stale System V shared memory segment: {}",
                                            shmid
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Mark the current shared memory segment for removal when all processes detach.
/// This ensures cleanup even if the process is killed.
fn mark_shmem_for_removal(shmid: i32) {
    unsafe {
        // IPC_RMID marks the segment for removal when all attached processes detach
        libc::shmctl(shmid, libc::IPC_RMID, std::ptr::null_mut());
    }
}

/// Set up signal handlers for graceful shutdown
fn setup_signal_handlers() {
    unsafe {
        // Handle SIGTERM (from kill command or process manager)
        libc::signal(libc::SIGTERM, handle_signal as *const () as usize);
        // Handle SIGINT (Ctrl+C)
        libc::signal(libc::SIGINT, handle_signal as *const () as usize);
        // Handle SIGHUP (terminal hangup)
        libc::signal(libc::SIGHUP, handle_signal as *const () as usize);
    }
}

/// Signal handler function
extern "C" fn handle_signal(_sig: libc::c_int) {
    SHUTDOWN_REQUESTED.store(true, Ordering::SeqCst);

    // Try to clean up shared memory on signal
    unsafe {
        if SYSV_SHMEM_ID >= 0 {
            libc::shmctl(SYSV_SHMEM_ID, libc::IPC_RMID, std::ptr::null_mut());
        }
    }
}

/// Loads a test file and returns a BytesInput for test mode.
/// Prints status messages and exits the process on error.
fn load_test_input(test_file_path: &Path, num_programs: usize) -> BytesInput {
    eprintln!("\n=== Test File Mode ===");
    eprintln!("Reading test file: {}", test_file_path.display());

    let test_data = match fs::read(test_file_path) {
        Ok(data) => data,
        Err(e) => {
            eprintln!("Error reading test file: {}", e);
            std::process::exit(1);
        }
    };

    eprintln!("Test file size: {} bytes", test_data.len());
    eprintln!("Testing against {} programs...\n", num_programs);

    BytesInput::new(test_data)
}

/// Handles the result of a test execution and exits with the appropriate code.
fn handle_test_result(result: Result<ExitKind, libafl::Error>) -> ! {
    match result {
        Ok(ExitKind::Ok) => {
            eprintln!("\n=== Test Result: SUCCESS ===");
            eprintln!("All programs produced consistent results.");
            std::process::exit(0);
        }
        Ok(ExitKind::Crash) => {
            eprintln!("\n=== Test Result: MISMATCH DETECTED ===");
            eprintln!("Programs produced different results!");
            std::process::exit(1);
        }
        Ok(other) => {
            eprintln!("\n=== Test Result: {:?} ===", other);
            std::process::exit(2);
        }
        Err(e) => {
            eprintln!("\n=== Test Result: ERROR ===");
            eprintln!("Error during test execution: {}", e);
            std::process::exit(3);
        }
    }
}

pub fn main() {
    // Set up signal handlers early for graceful shutdown
    setup_signal_handlers();

    // Clean up any stale shared memory from previous runs
    cleanup_stale_shmem();

    const MAP_SIZE: usize = 65536;

    // Parse and validate command line arguments
    let config = match parse_and_validate_args() {
        Ok(config) => config,
        Err(e) => {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    };

    let crashes_dir = config.crashes_dir();
    let metrics_dir = crashes_dir.clone();
    let programs = config.programs.clone();
    let format_config = config.format_config;
    let test_file = config.test_file;
    let type_name = match &format_config {
        Some(FormatConfig::Asn1(config)) => Some(config.type_name.clone()),
        Some(FormatConfig::Protobuf(config)) => Some(config.message_name.clone()),
        None => None,
    };

    // Build TypeCodec for semantic comparison if ASN.1 mode and flag enabled
    let type_codec = if config.skip_semantic_equivalent {
        match &format_config {
            Some(FormatConfig::Asn1(asn1_config)) => find_type_metadata(&asn1_config.type_name)
                .map(|metadata| TypeCodec::new(metadata, asn1_config.codec)),
            _ => None,
        }
    } else {
        None
    };

    // Coverage map shared between observer and executor
    // Use StdShMemProvider which uses System V shared memory on Linux
    // This is compatible with AFL++ instrumented binaries that use shmat()
    #[cfg(target_vendor = "apple")]
    let mut shmem_provider = UnixShMemProvider::new().unwrap();

    #[cfg(not(target_vendor = "apple"))]
    let mut shmem_provider = StdShMemProvider::new().unwrap();

    let mut shmem = shmem_provider.new_shmem(MAP_SIZE).unwrap();

    // Get the shared memory ID for cleanup purposes
    // The ID string format is the shmid for System V shared memory
    let shmem_id_str = shmem.id().to_string();
    if let Ok(shmid) = shmem_id_str.parse::<i32>() {
        unsafe {
            SYSV_SHMEM_ID = shmid;
        }
        // Mark the segment for removal when all processes detach
        // This ensures cleanup even if we're killed with SIGKILL
        mark_shmem_for_removal(shmid);
        eprintln!(
            "Shared memory segment {} marked for automatic cleanup",
            shmid
        );
    }

    // Let the secondary processes know about the AFL shared memory
    unsafe {
        shmem.write_to_env("__AFL_SHM_ID").unwrap();
    }

    // Set the map size as an environment variable for the executor
    std::env::set_var("__AFL_MAP_SIZE", MAP_SIZE.to_string());

    let shmem_map: &mut [u8; MAP_SIZE] = shmem
        .as_slice_mut()
        .try_into()
        .expect("could not convert slice to sized slice.");

    // Grab a raw pointer to the AFL coverage map before the mutable borrow
    let afl_map_ptr = shmem_map.as_ptr();

    // Create an observation channel using the coverage map
    let edges_observer = HitcountsMapObserver::new(ConstMapObserver::<_, MAP_SIZE>::new(
        "shared_mem",
        shmem_map,
    ));

    // Observe sanitizer crashes (ASAN/UBSAN/etc) by parsing stderr into a backtrace hash.
    // The executor uses this hash to deduplicate unique sanitizer crashes before it
    // reports them, so a repeated crash never reaches the objective.
    let asan_observer = AsanBacktraceObserver::new("asan_observer");

    // Create an observation channel to keep track of the execution time
    let time_observer = TimeObserver::new("time");

    // Differential feedback covers three things: corpus admission of rare
    // patterns, promotion of rare differentials into the corpus, and seed
    // scheduling that favors rare patterns. The disabled arm keeps none of them.
    let differential_feedback_enabled = !config.disable_differential_feedback;

    // Create differential result observer to track which implementations agree/disagree
    // This observer is updated by the executor after each differential test, and
    // counts how often each pattern occurs.
    let diff_observer =
        DiffResultObserver::new("diff_result").with_promotion(differential_feedback_enabled);

    // Create a separate coverage map for slow-input deduplication.
    // The executor copies the AFL map here only when a secondary responds slowly (>5s).
    // MaxMapFeedback on this observer ensures slow inputs are saved only when they
    // bring new coverage relative to previously-seen slow inputs.
    let slow_map: &'static mut [u8; MAP_SIZE] = Box::leak(Box::new([0u8; MAP_SIZE]));
    let slow_map_ptr = slow_map.as_mut_ptr();
    let slow_observer = ConstMapObserver::<_, MAP_SIZE>::new("slow_coverage", slow_map);

    let map_feedback = MaxMapFeedback::with_name("mapfeedback", &edges_observer);

    let diff_feedback = DiffResultFeedback::tracking_all_patterns_enabled(
        &diff_observer,
        differential_feedback_enabled,
    );

    // Feedback to rate the interestingness of an input.
    let mut feedback = feedback_or!(
        map_feedback,
        TimeFeedback::new(&time_observer),
        diff_feedback,
    );

    // Objective: what gets saved to the solutions corpus.
    //
    // Every differential is saved, with no coverage gate. The executor reports
    // ExitKind::Crash only for parser differentials and secondary-process crashes
    // it has not already seen (it deduplicates by input hash and by ASAN backtrace
    // hash before returning), so gating these on new edge coverage would discard
    // exactly the findings this fuzzer exists to collect: two decoders disagreeing
    // on the same code path.
    //
    // Slow inputs are reported as ExitKind::Timeout instead, and stay gated on new
    // slow-path coverage so a uniformly slow implementation cannot flood the corpus.
    let mut objective = feedback_or!(
        CrashFeedback::new(),
        feedback_and!(
            TimeoutFeedback::new(),
            MaxMapFeedback::with_name("slow_map_objective", &slow_observer),
        ),
    );

    // Ensure the seeds directory exists so the on-disk corpus can write to it.
    if let Err(e) = fs::create_dir_all(&config.seeds_dir) {
        eprintln!(
            "Warning: Failed to create seeds directory {}: {}",
            config.seeds_dir.display(),
            e
        );
    }

    // Deduplicate seed files by content hash. LibAFL's on-disk corpora write
    // sequentially-numbered files, so repeated runs accumulate byte-identical
    // duplicates. Dedup keeps the pool tight and avoids redundant executor work.
    match dedupe_seed_dir(&config.seeds_dir) {
        Ok(0) => {}
        Ok(n) => eprintln!(
            "Deduplicated {} seed files in {}",
            n,
            config.seeds_dir.display()
        ),
        Err(e) => eprintln!(
            "Warning: Failed to dedupe seeds directory {}: {}",
            config.seeds_dir.display(),
            e
        ),
    }

    // Create a State from scratch. The working corpus is on-disk so that
    // newly-discovered interesting inputs are persisted across runs and can
    // seed subsequent jobs (e.g. other ASN.1 types sharing the same encoding).
    let mut state: StdState<
        CachedOnDiskCorpus<BytesInput>,
        BytesInput,
        StdRand,
        OnDiskCorpus<BytesInput>,
    > = StdState::new(
        StdRand::new(),
        CachedOnDiskCorpus::<BytesInput>::with_meta_format_and_prefix(
            config.seeds_dir.clone(),
            4096,
            None,
            None,
            false,
        )
        .unwrap(),
        OnDiskCorpus::new(crashes_dir.clone()).unwrap(),
        &mut feedback,
        &mut objective,
    )
    .unwrap();

    // Determine if we're in test file mode
    let test_file_mode = test_file.is_some();

    // Create shared mismatch flag for communication between executor and mutator
    let mismatch_found = Arc::new(AtomicBool::new(false));

    // Create shared state for pending crash metadata
    let pending_metadata = create_pending_metadata();

    // Create shared state for mutation info tracking
    let shared_mutation_info = create_shared_mutation_info();

    // Create our custom differential executor with the secondary programs
    let mut executor = DifferentialExecutor::new(
        &programs,
        tuple_list!(
            edges_observer,
            time_observer,
            asan_observer,
            diff_observer,
            slow_observer
        ),
        mismatch_found.clone(),
        config.debug,
        test_file_mode,
        crashes_dir,
        type_name,
        pending_metadata.clone(),
        config.max_restart_attempts as usize,
        shared_mutation_info.clone(),
        config.check_round_trip,
        type_codec,
        Some(slow_map_ptr),
        Some(afl_map_ptr),
        MAP_SIZE,
    )
    .expect("Failed to create differential executor");

    // If test file mode is enabled, run with console-only monitoring and exit
    // (skip StatsD — no need to report metrics for a one-shot test)
    if let Some(ref test_file_path) = test_file {
        let print_monitor = MultiMonitor::new(|s| println!("{s}"));
        let mut mgr: SimpleEventManager<
            BytesInput,
            _,
            StdState<CachedOnDiskCorpus<BytesInput>, BytesInput, StdRand, OnDiskCorpus<BytesInput>>,
        > = SimpleEventManager::new(tuple_list!(print_monitor));
        let scheduler = QueueScheduler::new();
        let mut fuzzer = StdFuzzer::new(scheduler, feedback, objective);

        let test_input = load_test_input(test_file_path, config.programs.len());
        let result = executor.run_target(&mut fuzzer, &mut state, &mut mgr, &test_input);
        handle_test_result(result);
    }

    // The Monitor trait defines how the fuzzer stats are reported to the user
    let tag_flavor = StatsdMonitorTagFlavor::DogStatsd {
        tag_identifier: config.statsd_tag.clone().into(),
        custom_tags: vec![],
    };

    let print_monitor = MultiMonitor::new(|s| println!("{s}"));
    let statsd_monitor =
        StatsdMonitor::new(config.statsd_host.clone(), config.statsd_port, tag_flavor);
    let monitor = tuple_list!(print_monitor, statsd_monitor);

    // The event manager handles the various events generated during the fuzzing loop
    let mut mgr = SimpleEventManager::new(monitor);

    // Favor seeds whose differential pattern is rare; round-robin when
    // differential feedback is disabled.
    let scheduler = DiffRarityScheduler::new(differential_feedback_enabled);

    // A fuzzer with feedbacks and a corpus scheduler
    let mut fuzzer = StdFuzzer::new(scheduler, feedback, objective);

    // Load initial inputs from seed directory
    let seed_dir = std::fs::canonicalize(&config.seeds_dir).unwrap_or_else(|_| {
        eprintln!(
            "Warning: Could not resolve absolute path for seeds directory: {:?}",
            config.seeds_dir
        );
        config.seeds_dir.clone()
    });

    if seed_dir.exists() {
        match collect_seed_files(&seed_dir) {
            Ok(seed_files) if seed_files.is_empty() => {
                eprintln!(
                    "Warning: Seed directory '{}' has no input files. Starting with empty corpus.",
                    seed_dir.display()
                );
            }
            Ok(seed_files) => {
                state
                    .load_initial_inputs_by_filenames(
                        &mut fuzzer,
                        &mut executor,
                        &mut mgr,
                        &seed_files,
                    )
                    .unwrap_or_else(|err| {
                        eprintln!("Warning: Failed to load initial corpus: {:?}", err);
                        eprintln!("Continuing with empty corpus...");
                    });
            }
            Err(err) => {
                eprintln!(
                    "Warning: Failed to scan seed directory '{}': {}. Starting with empty corpus.",
                    seed_dir.display(),
                    err
                );
            }
        }
    } else {
        eprintln!("Warning: Seed directory './seeds' not found. Starting with empty corpus.");
    }

    println!("We have {} inputs in the corpus.", state.corpus().count());

    // Setup a mutational stage with havoc mutations
    let mutator = HavocScheduledMutator::with_max_stack_pow(havoc_mutations(), 2);

    let disable_custom_mutator = config.disable_custom_mutator;
    let my_mut = CustomDifferentialMutator::new(
        format_config,
        mismatch_found.clone(),
        shared_mutation_info.clone(),
        disable_custom_mutator,
    );

    if disable_custom_mutator {
        eprintln!("Custom mutator: DISABLED (havoc-only baseline mode)");
    } else {
        eprintln!("Custom mutator: ENABLED (structure-aware mutations active)");
    }
    if differential_feedback_enabled {
        eprintln!(
            "Differential feedback: ENABLED (rare-pattern admission, differential promotion, rarity-weighted scheduling)"
        );
    } else {
        eprintln!("Differential feedback: DISABLED (round-robin scheduling)");
    }

    // Grab shared handles BEFORE the mutator is moved into the stage, so the
    // periodic bandit_history.csv writer below can snapshot arm state.
    let bandit_handle = my_mut.bandit_handle();
    let strategy_names = my_mut.strategy_names().to_vec();

    let mut stages = tuple_list!(
        StdMutationalStage::new(mutator),
        StdMutationalStage::new(my_mut),
        DiffPromotionStage::new(),
    );

    // Execution-based stopping: reset when new coverage is found
    let max_stale = config.max_executions;
    let mut last_progress_execs: u64 = 0;
    let monitor_timeout = Duration::from_secs(15);
    let fuzzing_start_time = std::time::Instant::now();
    let max_wall_time = Duration::from_secs(config.max_time_secs);
    eprintln!(
        "Max stale executions: {} (resets on new coverage)",
        max_stale
    );
    eprintln!("Max wall-clock time: {} seconds", config.max_time_secs);

    // Set up metrics CSV for coverage-over-time tracking.
    // Failure to create the metrics file is fatal: the eval pipeline depends
    // on this file being present, so silent failure would corrupt results.
    let metrics_path = metrics_dir.join("metrics.csv");
    if let Err(e) = fs::create_dir_all(&metrics_dir) {
        eprintln!(
            "Fatal: Could not create metrics directory {}: {}",
            metrics_dir.display(),
            e
        );
        std::process::exit(1);
    }

    // Advisory exclusive lock prevents two fuzzers from sharing a crashes_dir
    // and interleaving writes into metrics.csv / bandit_history.csv (orphaned
    // children from a Ctrl+C'd orchestrator have caused this).
    let lock_path = metrics_dir.join(".fuzzer.lock");
    let lock_file = match fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(&lock_path)
    {
        Ok(f) => f,
        Err(e) => {
            eprintln!(
                "Fatal: Could not open lock file {}: {}",
                lock_path.display(),
                e
            );
            std::process::exit(1);
        }
    };
    let rc = unsafe { libc::flock(lock_file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if rc != 0 {
        let err = std::io::Error::last_os_error();
        eprintln!(
            "Fatal: another fuzzer is already running for {} (flock: {}). \
             Exiting to avoid corrupting metrics.csv/bandit_history.csv. \
             If you Ctrl+C'd a previous orchestrator run, kill leftover \
             differential_harness processes before retrying.",
            metrics_dir.display(),
            err
        );
        std::process::exit(2);
    }
    // Hold the lock for the lifetime of the process; dropping releases it.
    let _fuzzer_lock = lock_file;

    let mut metrics_file = match fs::File::create(&metrics_path) {
        Ok(mut f) => {
            if let Err(e) = writeln!(
                f,
                "timestamp_secs,executions,corpus_size,edge_coverage,solutions"
            ) {
                eprintln!(
                    "Fatal: Could not write metrics CSV header to {}: {}",
                    metrics_path.display(),
                    e
                );
                std::process::exit(1);
            }
            f
        }
        Err(e) => {
            eprintln!(
                "Fatal: Could not create metrics CSV at {}: {}",
                metrics_path.display(),
                e
            );
            std::process::exit(1);
        }
    };
    let mut last_metrics_time = std::time::Instant::now();
    eprintln!("Metrics CSV: {}", metrics_path.display());

    // Set up bandit_history.csv (custom-mutator runs only). The baseline
    // mutator uses a 1-arm placeholder scheduler; emitting a file there would
    // clutter paired analysis.
    let mut bandit_history_file = if !disable_custom_mutator {
        let path = metrics_dir.join("bandit_history.csv");
        match fs::File::create(&path) {
            Ok(mut f) => {
                if let Err(e) = writeln!(
                    f,
                    "elapsed_secs,arm_id,strategy_name,selections,total_reward,average_reward"
                ) {
                    eprintln!(
                        "Fatal: Could not write bandit_history CSV header to {}: {}",
                        path.display(),
                        e
                    );
                    std::process::exit(1);
                }
                eprintln!("Bandit history CSV: {}", path.display());
                Some(f)
            }
            Err(e) => {
                eprintln!(
                    "Fatal: Could not create bandit_history CSV at {}: {}",
                    path.display(),
                    e
                );
                std::process::exit(1);
            }
        }
    } else {
        None
    };

    // Run the fuzzing loop with periodic shutdown checks
    loop {
        // Check for shutdown signal
        if SHUTDOWN_REQUESTED.load(Ordering::SeqCst) {
            eprintln!("Shutdown signal received, exiting gracefully");
            break;
        }

        // Check execution-based stopping
        let current_execs = *state.executions();
        if current_execs.saturating_sub(last_progress_execs) >= max_stale {
            eprintln!(
                "Stale execution limit reached ({} executions since last new coverage), exiting gracefully",
                current_execs.saturating_sub(last_progress_execs)
            );
            break;
        }

        // Check wall-clock time limit
        if fuzzing_start_time.elapsed() >= max_wall_time {
            eprintln!(
                "Wall-clock time limit reached ({} seconds), exiting gracefully",
                config.max_time_secs
            );
            break;
        }

        // Periodically report progress so monitors (console + StatsD) fire
        mgr.maybe_report_progress(&mut state, monitor_timeout)
            .unwrap_or_else(|e| eprintln!("Warning: Failed to report progress: {:?}", e));

        // Write metrics CSV row every 15 seconds
        if last_metrics_time.elapsed() >= monitor_timeout {
            let elapsed_secs = fuzzing_start_time.elapsed().as_secs();
            let executions = *state.executions();
            let corpus_size = state.corpus().count();
            let solutions = state.solutions().count();
            let edge_coverage = unsafe {
                std::slice::from_raw_parts(afl_map_ptr, MAP_SIZE)
                    .iter()
                    .filter(|&&b| b != 0)
                    .count()
            };
            let _ = writeln!(
                metrics_file,
                "{},{},{},{},{}",
                elapsed_secs, executions, corpus_size, edge_coverage, solutions
            );
            let _ = metrics_file.flush();

            // Bandit arm snapshot. Hold the lock only for the copy; release
            // before formatting/IO so mutations are never blocked on CSV work.
            if let Some(f) = bandit_history_file.as_mut() {
                let snap = {
                    let b = bandit_handle.lock().unwrap();
                    b.snapshot()
                };
                for (arm_id, (selections, total_reward)) in snap.iter().enumerate() {
                    let avg = if *selections == 0 {
                        0.0
                    } else {
                        total_reward / (*selections as f64)
                    };
                    let name = strategy_names.get(arm_id).map(String::as_str).unwrap_or("");
                    let _ = writeln!(
                        f,
                        "{},{},{},{},{},{}",
                        elapsed_secs, arm_id, name, selections, total_reward, avg
                    );
                }
                let _ = f.flush();
            }

            last_metrics_time = std::time::Instant::now();
        }

        // Track corpus sizes before fuzzing
        let prev_solutions_count = state.solutions().count();
        let prev_corpus_count = state.corpus().count();

        // Run a batch of fuzzing iterations
        match fuzzer.fuzz_one(&mut stages, &mut executor, &mut state, &mut mgr) {
            Ok(_) => {
                // Differential and process-crash metadata is written by the executor
                // as it is found. Only slow-input metadata is deferred to here, since
                // that is the one outcome the objective can discard.
                let new_solutions_count = state.solutions().count();
                if new_solutions_count > prev_solutions_count {
                    // LibAFL saved a solution - commit the pending slow-input metadata
                    if let Ok(mut pending) = pending_metadata.lock() {
                        if let Some((metadata, path)) = pending.take() {
                            if let Err(e) = metadata.save_to_file(&path) {
                                if config.debug {
                                    eprintln!(
                                        "Warning: Failed to save crash metadata to {}: {}",
                                        path.display(),
                                        e
                                    );
                                }
                            } else if config.debug {
                                eprintln!("Saved crash metadata to {}", path.display());
                            }
                        }
                    }
                } else {
                    // Nothing was saved - silently discard any pending slow-input metadata
                    if let Ok(mut pending) = pending_metadata.lock() {
                        let _ = pending.take();
                    }
                }

                // Check for new coverage (corpus growth)
                let new_corpus_count = state.corpus().count();
                if new_corpus_count > prev_corpus_count {
                    last_progress_execs = *state.executions();
                }
            }
            Err(libafl::Error::ShuttingDown) => {
                eprintln!("\nFuzzer shutting down...");
                break;
            }
            Err(e) => {
                eprintln!("Error in fuzzing loop: {:?}", e);
                break;
            }
        }
    }

    executor.cleanup();
    eprintln!("Fuzzing completed, exiting gracefully");
    std::process::exit(0);
}

#[cfg(test)]
mod tests {
    use super::{collect_seed_files, is_seed_input_file};
    use std::{fs, io::Write};

    #[test]
    fn seed_input_file_filter_skips_libafl_sidecars() {
        let dir = tempfile::tempdir().unwrap();
        let seed = dir.path().join("sample.uper");
        let lock = dir.path().join(".sample.uper");
        let metadata = dir.path().join(".sample.uper_1.metadata");

        fs::write(&seed, b"seed").unwrap();
        fs::write(&lock, b"1").unwrap();
        fs::write(&metadata, b"{}").unwrap();

        assert!(is_seed_input_file(&seed));
        assert!(!is_seed_input_file(&lock));
        assert!(!is_seed_input_file(&metadata));
    }

    #[test]
    fn seed_input_file_filter_skips_promoted_differentials() {
        let dir = tempfile::tempdir().unwrap();
        let promoted = dir
            .path()
            .join(format!("{}00ff00ff00ff00ff", super::PROMOTED_INPUT_PREFIX));
        fs::write(&promoted, b"differential").unwrap();

        assert!(!is_seed_input_file(&promoted));
        assert!(collect_seed_files(dir.path()).unwrap().is_empty());
    }

    #[test]
    fn collect_seed_files_ignores_sidecars_and_keeps_nested_inputs() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("nested");
        fs::create_dir(&nested).unwrap();

        let root_seed = dir.path().join("root.uper");
        let nested_seed = nested.join("nested.uper");
        fs::write(&root_seed, b"root").unwrap();
        fs::write(&nested_seed, b"nested").unwrap();

        let mut sidecar = fs::File::create(dir.path().join(".root.uper_1.metadata")).unwrap();
        writeln!(sidecar, "{{}}").unwrap();

        let files = collect_seed_files(dir.path()).unwrap();
        let mut expected = vec![root_seed, nested_seed];
        expected.sort();
        assert_eq!(files, expected);
    }
}
