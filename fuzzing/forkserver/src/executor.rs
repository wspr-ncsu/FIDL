use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::fmt::Debug;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use libafl::{
    executors::{Executor, ExitKind, HasObservers},
    inputs::HasTargetBytes,
    observers::{AsanBacktraceObserver, ObserverWithHashField, ObserversTuple},
    state::HasExecutions,
    Error,
};
use libafl_bolts::{tuples::MatchName, tuples::RefIndexable, AsSlice};

use crate::crash_metadata::{
    CrashClassification, CrashMetadata, MutationInfo, PendingMetadata, SecondaryDecodedOutput,
    SharedMutationInfo, CRASH_METADATA_CSV,
};
use crate::diff_feedback::{DiffPattern, DiffResultObserver};
use crate::differential::{
    compare_implementations, ComparisonDetails, MismatchType, SecondaryResult, TypeCodec,
};
use crate::secondary_process::{SecondaryProcessManager, SecondaryStatus};
use crate::shared_memory::SharedMemory;

/// Custom executor for differential fuzzing with multiple secondary processes
pub struct DifferentialExecutor<OT, S> {
    shared_memory: SharedMemory,
    process_manager: SecondaryProcessManager,
    observers: OT,
    phantom: PhantomData<S>,
    // Track already found mismatches/crashes to avoid duplicates (only stores hash, not full input)
    found_hashes: HashSet<u64>,
    // Shared state for communicating differential results to the mutator
    mismatch_found: Arc<AtomicBool>,
    // Reusable buffer for results to avoid allocations in hot path
    results_buffer: Vec<SecondaryResult>,
    // Pre-allocated buffers for each secondary's re-encoded data (zero-copy optimization)
    secondary_buffers: Vec<Vec<u8>>,
    // Debug flag to enable detailed mismatch reports
    debug: bool,
    // Test file mode flag to enable detailed output for single file testing
    test_file_mode: bool,
    // Directory where crashes are saved (for metadata files)
    crash_dir: std::path::PathBuf,
    // ASN.1 type name when configured
    type_name: Option<String>,
    // Shared state for pending metadata (saved only when LibAFL saves the crash)
    pending_metadata: PendingMetadata,
    // Shared state for reading mutation info from the mutator
    shared_mutation_info: SharedMutationInfo,
    // Check if re-encoded output matches original input (round-trip consistency)
    check_round_trip: bool,
    // Semantic comparison config for filtering byte-level differences
    semantic_config: Option<TypeCodec>,
    // Maps child PIDs to the input bytes they are currently processing
    active_inputs: HashMap<u32, Vec<u8>>,
    // Tracks which secondary indices had slow responses (>5s) in the current execution
    slow_secondaries: Vec<(usize, std::time::Duration)>,
    // Pointer to the slow-input coverage map (populated only when a secondary is slow)
    slow_map: Option<*mut u8>,
    // Pointer to the main AFL coverage map (to copy from on slow responses)
    afl_map: Option<*const u8>,
    // Size of the coverage maps
    map_size: usize,
}

impl<OT, S> DifferentialExecutor<OT, S>
where
    OT: ObserversTuple<BytesInput, S>,
{
    /// Create a hash of the input data
    fn hash_input(input: &[u8]) -> u64 {
        let mut hasher = DefaultHasher::new();
        input.hash(&mut hasher);
        hasher.finish()
    }

    /// Create a new differential executor
    pub fn new(
        programs: &[Vec<String>],
        observers: OT,
        mismatch_found: Arc<AtomicBool>,
        debug: bool,
        test_file_mode: bool,
        crash_dir: std::path::PathBuf,
        type_name: Option<String>,
        pending_metadata: PendingMetadata,
        max_restart_attempts: usize,
        shared_mutation_info: SharedMutationInfo,
        check_round_trip: bool,
        semantic_config: Option<TypeCodec>,
        slow_map: Option<*mut u8>,
        afl_map: Option<*const u8>,
        map_size: usize,
    ) -> Result<Self, Error> {
        // Create shared memory
        let shared_memory = SharedMemory::new()
            .map_err(|e| Error::unknown(format!("Failed to create shared memory: {}", e)))?;

        // Detect AFL++ coverage
        let afl_shm_id = std::env::var("__AFL_SHM_ID").ok();
        let afl_map_size = std::env::var("__AFL_MAP_SIZE").ok();

        // Create process manager
        let mut process_manager = match SecondaryProcessManager::new(
            programs,
            shared_memory.fd(),
            afl_shm_id.as_deref(),
            afl_map_size.as_deref(),
            max_restart_attempts,
        ) {
            Ok(pm) => pm,
            Err(e) => {
                eprintln!("\nFailed to spawn secondary processes");
                eprintln!("   Error: {}\n", e);
                std::process::exit(1);
            }
        };

        eprintln!(
            "DifferentialExecutor initialized with {} secondary processes",
            process_manager.count()
        );

        // Give processes a moment to initialize
        std::thread::sleep(std::time::Duration::from_millis(100));

        // Check if all processes are still alive
        for i in 0..process_manager.count() {
            if let Some(process) = process_manager.get_mut(i) {
                if !process.is_alive() {
                    // Try to read error output
                    let stderr = process.read_stderr().unwrap_or_default();
                    if !stderr.is_empty() {
                        eprintln!(
                            "Secondary process {} died. stderr: {}",
                            i,
                            String::from_utf8_lossy(&stderr)
                        );
                    } else {
                        eprintln!("Secondary process {} died with no error output", i);
                    }
                    return Err(Error::unknown(format!(
                        "Secondary process {} died during initialization",
                        i
                    )));
                }
            }
        }

        let num_processes = process_manager.count();

        // Pre-allocate buffers for each secondary process to avoid allocations in hot path
        let mut secondary_buffers = Vec::with_capacity(num_processes);
        for _ in 0..num_processes {
            // Pre-allocate with shared memory buffer size capacity
            secondary_buffers.push(Vec::with_capacity(crate::shared_memory::SHMEM_BUFLEN));
        }

        Ok(Self {
            shared_memory,
            process_manager,
            observers,
            phantom: PhantomData,
            found_hashes: HashSet::new(),
            mismatch_found,
            results_buffer: Vec::with_capacity(num_processes),
            secondary_buffers,
            debug,
            test_file_mode,
            crash_dir,
            type_name,
            pending_metadata,
            shared_mutation_info,
            check_round_trip,
            semantic_config,
            active_inputs: HashMap::new(),
            slow_secondaries: Vec::new(),
            slow_map,
            afl_map,
            map_size,
        })
    }

    fn collect_decoded_outputs(&self) -> Vec<SecondaryDecodedOutput> {
        self.results_buffer
            .iter()
            .filter_map(|result| {
                if result.status == SecondaryStatus::DecodeReencodeSuccess {
                    result.buffer.as_ref().map(|buffer| SecondaryDecodedOutput {
                        implementation: self
                            .process_manager
                            .get_program_path(result.index)
                            .unwrap_or("unknown")
                            .to_string(),
                        decoded_bytes: buffer.clone(),
                    })
                } else {
                    None
                }
            })
            .collect()
    }

    /// Build the metadata record and the CSV path it belongs in
    fn build_metadata(
        &self,
        crash_classification: CrashClassification,
        execution_count: u64,
        input: &[u8],
    ) -> (CrashMetadata, std::path::PathBuf) {
        let input_hash = Self::hash_input(input);
        let input_hash_str = format!("{:016x}", input_hash);

        // Read mutation info from shared state (set by mutator)
        let mutation_info = self
            .shared_mutation_info
            .lock()
            .map(|info| info.clone())
            .unwrap_or_else(|_| MutationInfo::default());

        let metadata = CrashMetadata::new(
            crash_classification,
            execution_count,
            input_hash_str,
            input.len(),
            self.type_name.clone(),
            input.to_vec(),
            self.collect_decoded_outputs(),
            mutation_info,
        );

        (metadata, self.crash_dir.join(CRASH_METADATA_CSV))
    }

    /// Write crash metadata immediately.
    ///
    /// Used for the outcomes the objective always saves: parser differentials and
    /// secondary-process crashes. Both are already deduplicated here (by input hash
    /// and by ASAN backtrace hash) before they are reported, so every call
    /// corresponds to one saved solution. Writing now rather than deferring means a
    /// batch of `fuzz_one` iterations that finds several differentials records a row
    /// for each of them instead of only the last one.
    fn write_metadata_now(
        &self,
        crash_classification: CrashClassification,
        execution_count: u64,
        input: &[u8],
    ) {
        let (metadata, metadata_path) =
            self.build_metadata(crash_classification, execution_count, input);

        if let Err(e) = metadata.save_to_file(&metadata_path) {
            eprintln!(
                "Warning: Failed to save crash metadata to {}: {}",
                metadata_path.display(),
                e
            );
        }
    }

    /// Store crash metadata in shared state for later saving.
    ///
    /// Only the slow-input path uses this, because it is the one outcome the
    /// objective may discard (slow inputs are kept only when they bring new
    /// slow-path coverage). `main.rs` commits the entry if LibAFL saved a solution.
    fn store_pending_metadata(
        &self,
        crash_classification: CrashClassification,
        execution_count: u64,
        input: &[u8],
    ) {
        let entry = self.build_metadata(crash_classification, execution_count, input);

        if let Ok(mut pending) = self.pending_metadata.lock() {
            *pending = Some(entry);
        }
    }

    /// Handle a secondary process crash: parse ASAN output, deduplicate, restart process
    /// Returns ExitKind::Crash for new crashes, ExitKind::Ok for duplicates
    fn handle_secondary_crash(
        &mut self,
        process_index: usize,
        input: &[u8],
        execution_count: u64,
    ) -> Result<ExitKind, Error> {
        eprintln!(
            "\n[CRASH] Secondary process {} crashed at execution #{} (input size: {} bytes)",
            process_index,
            execution_count,
            input.len()
        );

        // IMPORTANT: avoid holding a mutable borrow to `process_manager` while we also take
        // a mutable borrow of the observers tuple.
        let (stderr, needs_restart) = {
            let process = self
                .process_manager
                .get_mut(process_index)
                .ok_or_else(|| Error::unknown(format!("Process {} not found", process_index)))?;

            // Capture stderr for crash analysis
            (process.read_stderr().unwrap_or_default(), true)
        };

        let stderr_str = String::from_utf8_lossy(&stderr);

        // Always print stderr if available, even if debug mode is off
        if !stderr_str.is_empty() {
            eprintln!("[CRASH] Process {} stderr:", process_index);
            eprintln!("{}", stderr_str);
        } else {
            eprintln!(
                "[CRASH] Process {} died with no stderr output",
                process_index
            );
        }

        // Parse ASAN output for deduplication hash.
        // Use the shared observer from the observers tuple so `NewHashFeedback`
        // (wired against the same observer in `main.rs`) can deduplicate sanitizer crashes.
        //
        // Parse ASAN output into the shared observer from the observers tuple so that
        // `NewHashFeedback::new(&asan_observer)` (wired in `main.rs`) can deduplicate sanitizer crashes.
        //
        // We access it by name via the tuple's `MatchName` API.
        let asan_hash = {
            let mut observers = self.observers_mut();
            #[allow(deprecated)]
            let asan = observers
                .match_name_mut::<AsanBacktraceObserver>("asan_observer")
                .ok_or_else(|| {
                    Error::unknown(
                        "AsanBacktraceObserver named \"asan_observer\" not found in observers tuple"
                            .to_string(),
                    )
                })?;
            asan.parse_asan_output(&stderr_str);
            asan.hash()
        };

        // Use ASAN hash if available, otherwise hash the input
        let crash_hash = asan_hash.unwrap_or_else(|| Self::hash_input(input));

        // Print debug info only if debug mode is enabled
        if self.debug {
            eprintln!("\n=== SECONDARY PROCESS {} CRASHED ===", process_index);
            if !stderr_str.is_empty() {
                eprintln!("Stderr:\n{}", stderr_str);
            }
            if asan_hash.is_some() {
                eprintln!("ASAN backtrace hash: {:016x}", crash_hash);
            } else {
                eprintln!("Input hash (no ASAN output): {:016x}", crash_hash);
            }
        }

        // Restart the crashed process
        if needs_restart {
            let process = self
                .process_manager
                .get_mut(process_index)
                .ok_or_else(|| Error::unknown(format!("Process {} not found", process_index)))?;

            let restart_succeeded = process.restart().map_err(|e| {
                Error::unknown(format!(
                    "Failed to restart secondary process {}: {}",
                    process_index, e
                ))
            })?;

            if !restart_succeeded {
                // Restart limit exceeded - stop fuzzing
                return Err(Error::unknown(format!(
                    "Secondary process {} exceeded maximum restart attempts and cannot continue",
                    process_index
                )));
            }

            // Give process time to initialize
            std::thread::sleep(std::time::Duration::from_millis(100));
        }

        // Check for duplicate crashes
        if self.found_hashes.contains(&crash_hash) {
            if self.debug {
                eprintln!("Duplicate crash, continuing...");
            }
            self.mismatch_found.store(false, Ordering::Relaxed);
            return Ok(ExitKind::Ok);
        }

        // New unique crash - record it
        self.found_hashes.insert(crash_hash);
        eprintln!(
            "Secondary process {} crashed (hash: {:016x}), input saved",
            process_index, crash_hash
        );
        self.record_process_crash_pattern(process_index);

        // Save enhanced crash metadata (skip in test file mode)
        if !self.test_file_mode {
            let crashed_impl = self
                .process_manager
                .get_program_path(process_index)
                .unwrap_or("unknown")
                .to_string();

            let crash_classification = CrashClassification::ProcessCrash {
                crashed_impl,
                signal: None, // Could parse this from stderr if needed
                asan_hash,
                stderr_output: stderr_str.to_string(),
            };
            self.write_metadata_now(crash_classification, execution_count, input);
        }

        self.mismatch_found.store(true, Ordering::Relaxed);
        Ok(ExitKind::Crash)
    }

    /// Display stdout/stderr from all secondary processes (test file mode only)
    fn display_secondary_output(&mut self) {
        println!("\n=== SECONDARY PROCESS OUTPUT ===");
        for i in 0..self.process_manager.count() {
            if let Some(process) = self.process_manager.get_mut(i) {
                let program_path = process.program_path();
                println!("\nSecondary {} ({}):", i, program_path);

                // Read and display stdout
                match process.read_stdout() {
                    Ok(stdout) if !stdout.is_empty() => {
                        println!("  STDOUT:");
                        for line in String::from_utf8_lossy(&stdout).lines() {
                            println!("    {}", line);
                        }
                    }
                    Ok(_) => {
                        println!("  STDOUT: (empty)");
                    }
                    Err(e) => {
                        println!("  STDOUT: Error reading: {}", e);
                    }
                }

                // Read and display stderr
                match process.read_stderr() {
                    Ok(stderr) if !stderr.is_empty() => {
                        println!("  STDERR:");
                        for line in String::from_utf8_lossy(&stderr).lines() {
                            println!("    {}", line);
                        }
                    }
                    Ok(_) => {
                        println!("  STDERR: (empty)");
                    }
                    Err(e) => {
                        println!("  STDERR: Error reading: {}", e);
                    }
                }
            }
        }
        println!();
    }

    /// Execute the differential fuzzing test
    fn run_target(&mut self, input: &[u8], execution_count: u64) -> Result<ExitKind, Error> {
        // Test all secondary processes - reuse buffer to avoid allocation
        self.results_buffer.clear();
        self.slow_secondaries.clear();

        // Log first few executions to help diagnose rapid restart issues
        if execution_count <= 3 {
            eprintln!(
                "Execution #{}: Testing {} bytes of input against {} secondaries",
                execution_count,
                input.len(),
                self.process_manager.count()
            );
        }

        for i in 0..self.process_manager.count() {
            self.shared_memory
                .write_data(input)
                .map_err(|e| Error::unknown(format!("Failed to write to shared memory: {}", e)))?;

            // Record what this child is working on (state tracking)
            if let Some(process) = self.process_manager.get_mut(i) {
                let pid = process.pid();
                self.active_inputs.insert(pid, input.to_vec());
            }

            let process = self
                .process_manager
                .get_mut(i)
                .ok_or_else(|| Error::unknown(format!("Process {} not found", i)))?;

            // Check if process is still alive
            if !process.is_alive() {
                self.active_inputs.remove(&process.pid());
                eprintln!(
                    "Secondary process {} died before test() call (execution #{})",
                    i, execution_count
                );
                return self.handle_secondary_crash(i, input, execution_count);
            }

            // Send test command and receive response
            let (status, elapsed) = match process.test() {
                Ok((status, elapsed)) => (status, elapsed),
                Err(e) => {
                    // Remove from active tracking
                    if let Some(p) = self.process_manager.get_mut(i) {
                        self.active_inputs.remove(&p.pid());
                    }

                    // Check if this is a timeout error (60-second timeout exhausted)
                    if e.kind() == std::io::ErrorKind::TimedOut {
                        let program_path = self
                            .process_manager
                            .get_program_path(i)
                            .unwrap_or("unknown")
                            .to_string();
                        eprintln!(
                            "\nSecondary process {} ({}) timed out (>60 seconds), killing and restarting...",
                            i, program_path
                        );

                        // Kill the hung process and restart
                        let process = self
                            .process_manager
                            .get_mut(i)
                            .ok_or_else(|| Error::unknown(format!("Process {} not found", i)))?;

                        let _killed_pid = process.kill_no_wait();

                        let restart_succeeded = process.restart().map_err(|e| {
                            Error::unknown(format!(
                                "Failed to restart timed-out secondary process {}: {}",
                                i, e
                            ))
                        })?;

                        if !restart_succeeded {
                            return Err(Error::unknown(format!(
                                "Secondary process {} exceeded maximum restart attempts after timeout and cannot continue",
                                i
                            )));
                        }

                        // Give process time to initialize
                        std::thread::sleep(std::time::Duration::from_millis(100));

                        eprintln!(
                            "Secondary process {} restarted successfully after timeout",
                            i
                        );

                        // Record as Timeout in results and continue to test remaining secondaries
                        self.results_buffer.push(SecondaryResult::new(
                            i,
                            SecondaryStatus::Timeout,
                            None,
                        ));
                        // Track as slow for metadata reporting
                        self.slow_secondaries
                            .push((i, std::time::Duration::from_secs(60)));
                        continue;
                    }
                    // Process crashed - handle as crash finding
                    return self.handle_secondary_crash(i, input, execution_count);
                }
            };

            // Remove from active tracking after successful response
            if let Some(p) = self.process_manager.get_mut(i) {
                self.active_inputs.remove(&p.pid());
            }

            // Track slow responses (>5 seconds)
            if elapsed > std::time::Duration::from_secs(5) {
                self.slow_secondaries.push((i, elapsed));
            }

            // If successful, read the re-encoded buffer from shared memory
            // Use pre-allocated buffer to avoid allocation (zero-copy optimization)
            let buffer = if status == SecondaryStatus::DecodeReencodeSuccess {
                let data = self.shared_memory.read_data();
                let buf = &mut self.secondary_buffers[i];
                buf.clear();
                buf.extend_from_slice(data);
                Some(buf.clone())
            } else {
                None
            };

            self.results_buffer
                .push(SecondaryResult::new(i, status, buffer));
        }

        // Compare all implementations
        let comparison = compare_implementations(
            &self.results_buffer,
            input,
            self.debug || self.test_file_mode,
            self.check_round_trip,
            self.semantic_config.as_ref(),
        );
        self.record_diff_pattern(comparison.structured_details.as_ref());

        if comparison.mismatch_found {
            // Calculate hash of the original input data
            let input_hash = Self::hash_input(input);

            if self.debug || self.test_file_mode {
                println!("{}", comparison.details);
            }

            // In test file mode, display stdout/stderr from all secondaries
            if self.test_file_mode {
                self.display_secondary_output();
            }

            // Check if we've already found this mismatch
            if !self.found_hashes.contains(&input_hash) {
                // Store this mismatch hash to avoid duplicates (8 bytes instead of full input)
                self.found_hashes.insert(input_hash);

                // Save enhanced crash metadata if we have structured details
                if let Some(details) = comparison.structured_details {
                    let crash_classification = match details.mismatch_type {
                        MismatchType::DecodeDisagreement => {
                            // Calculate pattern hash for grouping
                            let mut hasher = DefaultHasher::new();
                            for idx in &details.failed_indices {
                                idx.hash(&mut hasher);
                            }
                            for idx in &details.succeeded_indices {
                                idx.hash(&mut hasher);
                            }
                            let pattern_hash = hasher.finish();

                            CrashClassification::DecodeDisagreement {
                                failed_impls: details
                                    .failed_indices
                                    .iter()
                                    .map(|i| {
                                        self.process_manager
                                            .get_program_path(*i)
                                            .unwrap_or("unknown")
                                            .to_string()
                                    })
                                    .collect(),
                                succeeded_impls: details
                                    .succeeded_indices
                                    .iter()
                                    .map(|i| {
                                        self.process_manager
                                            .get_program_path(*i)
                                            .unwrap_or("unknown")
                                            .to_string()
                                    })
                                    .collect(),
                                pattern_hash,
                            }
                        }
                        MismatchType::LengthMismatch => CrashClassification::LengthMismatch {
                            impl_sizes: details
                                .impl_sizes
                                .iter()
                                .map(|(idx, size)| {
                                    (
                                        self.process_manager
                                            .get_program_path(*idx)
                                            .unwrap_or("unknown")
                                            .to_string(),
                                        *size,
                                    )
                                })
                                .collect(),
                        },
                        MismatchType::ContentMismatch => CrashClassification::ContentMismatch {
                            first_diff_byte: details.first_diff_byte.unwrap_or(0),
                            impls: details
                                .succeeded_indices
                                .iter()
                                .map(|i| {
                                    self.process_manager
                                        .get_program_path(*i)
                                        .unwrap_or("unknown")
                                        .to_string()
                                })
                                .collect(),
                            impl_outputs: Some(
                                details
                                    .succeeded_indices
                                    .iter()
                                    .filter_map(|&idx| {
                                        self.results_buffer
                                            .iter()
                                            .find(|r| r.index == idx)
                                            .and_then(|r| r.buffer.as_ref())
                                            .map(|buf| {
                                                (
                                                    self.process_manager
                                                        .get_program_path(idx)
                                                        .unwrap_or("unknown")
                                                        .to_string(),
                                                    buf.clone(),
                                                )
                                            })
                                    })
                                    .collect(),
                            ),
                        },
                        MismatchType::RoundTripMismatch => CrashClassification::RoundTripMismatch {
                            differing_impls: details
                                .round_trip_diff_indices
                                .iter()
                                .map(|i| {
                                    self.process_manager
                                        .get_program_path(*i)
                                        .unwrap_or("unknown")
                                        .to_string()
                                })
                                .collect(),
                            first_diff_byte: details.first_diff_byte,
                        },
                        MismatchType::AllMatch => {
                            // This shouldn't happen, but handle it gracefully
                            CrashClassification::DecodeDisagreement {
                                failed_impls: vec![],
                                succeeded_impls: vec![],
                                pattern_hash: 0,
                            }
                        }
                    };
                    // Only save crash metadata during normal fuzzing, not in test file mode
                    if !self.test_file_mode {
                        self.write_metadata_now(crash_classification, execution_count, input);
                    }
                }

                // Signal to the mutator that a *new* mismatch was found for this input
                self.mismatch_found.store(true, Ordering::Relaxed);
                // Return crash to trigger saving this input
                return Ok(ExitKind::Crash);
            } else {
                // Duplicate mismatch: do not reward bandit again
                self.mismatch_found.store(false, Ordering::Relaxed);
                return Ok(ExitKind::Ok);
            }
        }

        // No mismatch found for this input
        self.mismatch_found.store(false, Ordering::Relaxed);

        // In test file mode, display stdout/stderr from all secondaries even on success
        if self.test_file_mode {
            self.display_secondary_output();
        }

        // Populate slow-input coverage map: if any secondary was slow,
        // copy the AFL coverage map so MaxMapFeedback can deduplicate by coverage.
        if !self.slow_secondaries.is_empty() {
            if let (Some(slow_ptr), Some(afl_ptr)) = (self.slow_map, self.afl_map) {
                unsafe {
                    std::ptr::copy_nonoverlapping(afl_ptr, slow_ptr, self.map_size);
                }
            }
            // Store timeout metadata for the slowest secondary
            if !self.test_file_mode {
                let slowest = self
                    .slow_secondaries
                    .iter()
                    .max_by_key(|(_, d)| *d)
                    .unwrap();
                let program_path = self
                    .process_manager
                    .get_program_path(slowest.0)
                    .unwrap_or("unknown")
                    .to_string();
                let timeout_ms = slowest.1.as_millis() as u64;
                eprintln!(
                    "[SLOW] Secondary {} ({}) took {:.1}s — saving if new slow coverage",
                    slowest.0,
                    program_path,
                    slowest.1.as_secs_f64()
                );
                let crash_classification = CrashClassification::Timeout {
                    hung_impl: program_path,
                    timeout_ms,
                };
                self.store_pending_metadata(crash_classification, execution_count, input);
            }
            self.mismatch_found.store(true, Ordering::Relaxed);
            // Reported as Timeout rather than Crash: the implementations agreed on
            // this input, it was only slow. `main.rs` saves every Crash (i.e. every
            // differential) unconditionally, but keeps slow inputs gated on new
            // slow-path coverage so they cannot flood the solutions corpus.
            return Ok(ExitKind::Timeout);
        }

        Ok(ExitKind::Ok)
    }

    /// Clean up all secondary processes at shutdown
    pub fn cleanup(&mut self) {
        self.process_manager.cleanup();
    }
}

impl<EM, OT, S, Z> Executor<EM, BytesInput, S, Z> for DifferentialExecutor<OT, S>
where
    OT: ObserversTuple<BytesInput, S>,
    S: HasExecutions,
{
    fn run_target(
        &mut self,
        _fuzzer: &mut Z,
        state: &mut S,
        _mgr: &mut EM,
        input: &BytesInput,
    ) -> Result<ExitKind, Error> {
        *state.executions_mut() += 1;
        let execution_count = *state.executions();

        let bytes = input.target_bytes();
        let bytes_slice = bytes.as_slice();

        self.run_target(bytes_slice, execution_count)
    }
}

impl<OT, S> HasObservers for DifferentialExecutor<OT, S>
where
    OT: ObserversTuple<BytesInput, S>,
{
    type Observers = OT;

    fn observers(&self) -> RefIndexable<&Self::Observers, Self::Observers> {
        RefIndexable::from(&self.observers)
    }

    fn observers_mut(&mut self) -> RefIndexable<&mut Self::Observers, Self::Observers> {
        RefIndexable::from(&mut self.observers)
    }
}

// Import BytesInput for the executor
use libafl::inputs::BytesInput;

impl<OT, S> DifferentialExecutor<OT, S>
where
    OT: ObserversTuple<BytesInput, S> + MatchName,
{
    /// Record the differential pattern from current results into the DiffResultObserver
    fn record_diff_pattern(&mut self, details: Option<&ComparisonDetails>) {
        // Build the pattern from results_buffer
        let mut pattern = DiffPattern::new(self.results_buffer.len());

        for result in &self.results_buffer {
            pattern.record(result.index, result.status);
        }

        if let Some(details) = details {
            match details.mismatch_type {
                MismatchType::DecodeDisagreement => pattern.set_decode_disagreement(),
                MismatchType::LengthMismatch => {
                    pattern.set_length_mismatch(length_diff_bucket(&details.impl_sizes));
                }
                MismatchType::ContentMismatch => {
                    pattern.set_content_mismatch(offset_bucket(details.first_diff_byte));
                }
                MismatchType::RoundTripMismatch => pattern.set_round_trip_mismatch(
                    &details.round_trip_diff_indices,
                    offset_bucket(details.first_diff_byte),
                ),
                MismatchType::AllMatch => {}
            }
        }

        // Try to record the pattern in the observer
        #[allow(deprecated)]
        if let Some(observer) = self
            .observers
            .match_name_mut::<DiffResultObserver>("diff_result")
        {
            observer.record_pattern(pattern);
        }
    }

    fn record_process_crash_pattern(&mut self, process_index: usize) {
        let mut pattern = DiffPattern::new(self.process_manager.count());
        pattern.set_process_crash(process_index);

        #[allow(deprecated)]
        if let Some(observer) = self
            .observers
            .match_name_mut::<DiffResultObserver>("diff_result")
        {
            observer.record_pattern(pattern);
        }
    }
}

fn offset_bucket(offset: Option<usize>) -> u8 {
    match offset {
        None => 0,
        Some(0) => 1,
        Some(1..=3) => 2,
        Some(4..=15) => 3,
        Some(16..=63) => 4,
        Some(64..=255) => 5,
        Some(256..=1023) => 6,
        Some(1024..=4095) => 7,
        Some(_) => 8,
    }
}

fn length_diff_bucket(sizes: &[(usize, usize)]) -> u8 {
    let Some(min) = sizes.iter().map(|(_, size)| *size).min() else {
        return 0;
    };
    let Some(max) = sizes.iter().map(|(_, size)| *size).max() else {
        return 0;
    };
    offset_bucket(max.checked_sub(min))
}

impl<OT, S> Debug for DifferentialExecutor<OT, S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DifferentialExecutor")
            .field("process_count", &self.process_manager.count())
            .finish()
    }
}
