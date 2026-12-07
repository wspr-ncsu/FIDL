use crate::job::{FuzzJob, JobResult, JobStatus};
use log::{debug, info};
use std::fs;
use std::path::Path;
use std::process::{Child, Command};
use std::time::Instant;

/// Executor for running fuzzing jobs
pub struct Executor {
    /// Additional environment variables to set
    env_vars: Vec<(String, String)>,
}

/// Clean up shared memory files that may have been left by the fuzzer process.
/// This helps prevent shared memory leaks when processes are killed.
fn cleanup_shmem_for_pid(pid: u32) {
    let shm_path = Path::new("/dev/shm");
    if !shm_path.exists() {
        return;
    }

    if let Ok(entries) = fs::read_dir(shm_path) {
        for entry in entries.flatten() {
            let path = entry.path();
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                // Clean up libafl shared memory files and IDLDiff shared memory
                // that contain the PID of the terminated process
                let pid_str = pid.to_string();
                if (name.starts_with("libafl_") || name.starts_with("IDLDiff_"))
                    && name.contains(&pid_str)
                {
                    if fs::remove_file(&path).is_ok() {
                        debug!("Cleaned up shared memory for PID {}: {}", pid, name);
                    }
                }
            }
        }
    }
}

/// Clean up all stale shared memory files from /dev/shm.
/// This removes any libafl or IDLDiff shared memory files older than 60 seconds.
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
                    // Check if the file is stale by checking modification time
                    if let Ok(metadata) = fs::metadata(&path) {
                        if let Ok(modified) = metadata.modified() {
                            if let Ok(elapsed) = modified.elapsed() {
                                // Only remove files older than 60 seconds
                                if elapsed.as_secs() > 60 {
                                    if fs::remove_file(&path).is_ok() {
                                        info!("Cleaned up stale shared memory file: {}", name);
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
                                        info!(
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

impl Executor {
    /// Create a new executor
    pub fn new() -> Self {
        Self {
            env_vars: Self::default_env_vars(),
        }
    }

    /// Get default environment variables for fuzzing
    fn default_env_vars() -> Vec<(String, String)> {
        vec![("PYTHON_AFL_PERSISTENT".to_string(), "1".to_string())]
    }

    /// Build environment variables for the fuzzer process
    pub fn build_environment_vars(&self) -> Vec<(String, String)> {
        self.env_vars.clone()
    }

    /// Validate a job before execution
    pub fn validate_job(&self, job: &FuzzJob) {
        // Check that we have at least two secondaries for differential fuzzing
        if job.secondary_paths.is_empty() {
            panic!("Job must have at least one secondary process");
        }
        if job.secondary_paths.len() < 2 {
            panic!(
                "Differential fuzzing requires at least 2 secondary programs, but only {} provided",
                job.secondary_paths.len()
            );
        }
    }

    /// Execute a fuzzing job
    pub fn execute_job(&self, job: &FuzzJob) -> JobResult {
        info!("Starting job: {}", job);

        // Clean up any stale shared memory before starting
        cleanup_stale_shmem();

        // Validate job
        self.validate_job(job);

        // Ensure crashes directory exists

        let start_time = Instant::now();

        // Spawn the fuzzer process
        let mut child = self.spawn_fuzzer(job);
        let child_pid = child.id();

        // Monitor the process (forkserver manages its own timeout)
        let status = self.monitor_process(&mut child);

        // Clean up any shared memory left by the child process
        cleanup_shmem_for_pid(child_pid);

        let duration = start_time.elapsed();

        info!(
            "Job {} finished with status: {} (duration: {}s)",
            job,
            status,
            duration.as_secs(),
        );

        JobResult {
            job: job.clone(),
            status,
            duration_seconds: duration.as_secs(),
        }
    }

    /// Spawn the fuzzer process
    fn spawn_fuzzer(&self, job: &FuzzJob) -> Child {
        let fuzzer_path = job.fuzzer_path.clone();
        let args = job.build_command_args();

        debug!("Spawning fuzzer: {} {:?}", fuzzer_path.display(), args);

        let mut command = Command::new(&fuzzer_path);
        command.args(&args);

        // Set environment variables
        for (key, value) in &self.env_vars {
            command.env(key, value);
        }

        // Spawn the process
        let child = command
            .spawn()
            .unwrap_or_else(|e| panic!("Failed to spawn fuzzer {}: {}", fuzzer_path.display(), e));

        debug!("Spawned fuzzer with PID: {}", child.id());

        child
    }

    /// Monitor a process until it exits
    fn monitor_process(&self, child: &mut Child) -> JobStatus {
        match child.wait() {
            Ok(status) => {
                if status.success() {
                    JobStatus::Completed
                } else {
                    let code = status.code().unwrap_or(-1);
                    JobStatus::Failed(format!("Process exited with code: {}", code))
                }
            }
            Err(e) => JobStatus::Failed(format!("Error waiting for process: {}", e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::EncodingRule;
    use std::path::PathBuf;

    #[test]
    fn test_default_env_vars() {
        let vars = Executor::default_env_vars();
        assert!(vars
            .iter()
            .any(|(k, v)| k == "PYTHON_AFL_PERSISTENT" && v == "1"));
    }

    #[test]
    #[should_panic(expected = "Job must have at least one secondary process")]
    fn test_validate_job_no_secondaries() {
        let executor = Executor::new();
        let job = FuzzJob::new_asn1(
            "Test".to_string(),
            EncodingRule::Uper,
            vec![],
            3600,
            PathBuf::from("./forkserver/target/release/differential_harness"),
            PathBuf::from("/data/git/differential_harness/forkserver/seeds"),
            5,
            129600,
            false,
            false,
        );

        executor.validate_job(&job);
    }

    #[test]
    fn test_validate_job_with_secondaries() {
        let executor = Executor::new();
        let job = FuzzJob::new_asn1(
            "Test".to_string(),
            EncodingRule::Uper,
            vec![PathBuf::from("/bin/ls"), PathBuf::from("/bin/cat")],
            3600,
            PathBuf::from("./forkserver/target/release/differential_harness"),
            PathBuf::from("/data/git/differential_harness/forkserver/seeds"),
            5,
            129600,
            false,
            false,
        );

        executor.validate_job(&job);
    }
}
