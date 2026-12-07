use crate::job::{JobResult, JobStatus};
use log::{error, info, warn};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const STATE_FILE: &str = ".harness_automation_state.json";

/// Job identifier (type + format tag)
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct JobId {
    pub type_name: String,
    /// Format tag: encoding name for ASN.1 (e.g., "uper"), "protobuf" for Protobuf
    pub format_tag: String,
}

impl JobId {
    pub fn new(type_name: String, format_tag: String) -> Self {
        Self {
            type_name,
            format_tag,
        }
    }

    /// Create a JobId from a FuzzJob
    pub fn from_job(job: &crate::job::FuzzJob) -> Self {
        Self {
            type_name: job.type_name.clone(),
            format_tag: job.format_tag(),
        }
    }
}

impl std::fmt::Display for JobId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}_{}", self.type_name, self.format_tag)
    }
}

/// State of a single job
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobState {
    pub job_id: JobId,
    pub status: JobStatus,
    pub duration_seconds: u64,
    pub completed_at: Option<String>, // ISO 8601 timestamp
}

impl JobState {
    pub fn from_result(job_id: JobId, result: &JobResult) -> Self {
        Self {
            job_id,
            status: result.status.clone(),
            duration_seconds: result.duration_seconds,
            completed_at: Some(chrono::Utc::now().to_rfc3339()),
        }
    }
}

/// Overall execution state
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionState {
    /// Total number of jobs
    pub total_jobs: usize,
    /// Completed jobs (keyed by job ID string: "TypeName_encoding")
    pub completed_jobs: HashMap<String, JobState>,
    /// When the execution started
    pub started_at: String,
    /// When the execution was last updated
    pub updated_at: String,
}

impl ExecutionState {
    pub fn new(total_jobs: usize) -> Self {
        let now = chrono::Utc::now().to_rfc3339();
        Self {
            total_jobs,
            completed_jobs: HashMap::new(),
            started_at: now.clone(),
            updated_at: now,
        }
    }

    /// Check if a job is already completed
    pub fn is_completed(&self, job_id: &JobId) -> bool {
        self.completed_jobs.contains_key(&job_id.to_string())
    }

    /// Mark a job as completed
    pub fn mark_completed(&mut self, job_id: JobId, result: &JobResult) {
        let state = JobState::from_result(job_id.clone(), result);
        self.completed_jobs.insert(job_id.to_string(), state);
        self.updated_at = chrono::Utc::now().to_rfc3339();
    }

    /// Get number of completed jobs
    pub fn completed_count(&self) -> usize {
        self.completed_jobs.len()
    }

    /// Get number of remaining jobs
    pub fn remaining_count(&self) -> usize {
        self.total_jobs.saturating_sub(self.completed_count())
    }

    /// Save state to file. Returns an error instead of panicking on failure.
    pub fn save(&self, state_file: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize state: {}", e))?;
        fs::write(state_file, &json).map_err(|e| {
            format!(
                "Failed to write state file '{}': {}",
                state_file.display(),
                e
            )
        })?;
        Ok(())
    }

    /// Load state from file
    pub fn load(state_file: &Path) -> Self {
        let contents = fs::read_to_string(state_file).expect("Failed to read state file");
        let state: ExecutionState =
            serde_json::from_str(&contents).expect("Failed to parse state file");
        state
    }

    /// Check if state file exists
    pub fn exists(state_file: &Path) -> bool {
        state_file.exists()
    }

    /// Delete state file
    pub fn delete(state_file: &Path) {
        if state_file.exists() {
            if let Err(e) = fs::remove_file(state_file) {
                warn!(
                    "Failed to delete state file '{}': {}",
                    state_file.display(),
                    e
                );
            } else {
                info!("Deleted state file: {}", state_file.display());
            }
        }
    }
}

/// State manager for handling execution state
pub struct StateManager {
    state_file: PathBuf,
    state: ExecutionState,
}

impl StateManager {
    /// Create a new state manager with default state file
    pub fn new(total_jobs: usize) -> Self {
        Self::new_with_path(total_jobs, PathBuf::from(STATE_FILE))
    }

    /// Create a new state manager with custom state file path
    pub fn new_with_path(total_jobs: usize, state_file: PathBuf) -> Self {
        let state = ExecutionState::new(total_jobs);
        Self { state_file, state }
    }

    /// Load existing state or create new with default state file
    pub fn load_or_create(total_jobs: usize) -> Self {
        Self::load_or_create_with_path(total_jobs, PathBuf::from(STATE_FILE))
    }

    /// Load existing state or create new with custom state file path
    pub fn load_or_create_with_path(total_jobs: usize, state_file: PathBuf) -> Self {
        let state = if ExecutionState::exists(&state_file) {
            info!("Found existing state file: {}", state_file.display());
            ExecutionState::load(&state_file)
        } else {
            info!("No existing state file, creating new state");
            ExecutionState::new(total_jobs)
        };

        Self { state_file, state }
    }

    /// Check if previous state exists (using default state file)
    pub fn has_previous_state() -> bool {
        ExecutionState::exists(&PathBuf::from(STATE_FILE))
    }

    /// Check if state file exists at given path
    pub fn state_exists_at(path: &Path) -> bool {
        ExecutionState::exists(path)
    }

    /// Get the current state
    pub fn state(&self) -> &ExecutionState {
        &self.state
    }

    /// Check if a job is completed
    pub fn is_completed(&self, job_id: &JobId) -> bool {
        self.state.is_completed(job_id)
    }

    /// Mark a job as completed and save state
    pub fn mark_completed(&mut self, job_id: JobId, result: &JobResult) {
        self.state.mark_completed(job_id, result);
        self.save();
    }

    /// Save current state to file. Logs an error on failure instead of panicking.
    pub fn save(&self) {
        if let Err(e) = self.state.save(&self.state_file) {
            error!("State save failed (progress may be lost on restart): {}", e);
        }
    }

    /// Clean up state file (call when all jobs are done)
    pub fn cleanup(&self) {
        ExecutionState::delete(&self.state_file);
    }

    /// Print resume summary
    pub fn print_resume_summary(&self) {
        info!("=== Resuming Previous Execution ===");
        info!("Total jobs: {}", self.state.total_jobs);
        info!("Completed jobs: {}", self.state.completed_count());
        info!("Remaining jobs: {}", self.state.remaining_count());
        info!("Started at: {}", self.state.started_at);
        info!("Last updated: {}", self.state.updated_at);

        if !self.state.completed_jobs.is_empty() {
            info!("\nCompleted jobs:");
            for (job_id, job_state) in &self.state.completed_jobs {
                info!(
                    "  - {} (status: {}, duration: {}s)",
                    job_id, job_state.status, job_state.duration_seconds
                );
            }
        }
    }
}
