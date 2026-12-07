use crate::job::{JobResult, JobStatus};
use crate::state::JobId;
use log::{info, warn};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

const FAILED_JOBS_FILE: &str = ".failed_jobs.json";

/// Record of a failed job with retry information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FailedJobRecord {
    pub job_id: JobId,
    pub failure_reason: String,
    pub first_failed_at: String,
    pub last_failed_at: String,
    pub retry_count: u32,
}

impl FailedJobRecord {
    pub fn new(job_id: JobId, failure_reason: String) -> Self {
        let now = chrono::Utc::now().to_rfc3339();
        Self {
            job_id,
            failure_reason,
            first_failed_at: now.clone(),
            last_failed_at: now,
            retry_count: 0,
        }
    }

    /// Update the record for a new retry attempt
    pub fn record_retry(&mut self, failure_reason: String) {
        self.failure_reason = failure_reason;
        self.last_failed_at = chrono::Utc::now().to_rfc3339();
        self.retry_count += 1;
    }
}

/// Persistent storage for failed jobs
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FailedJobsState {
    /// Failed jobs keyed by job ID string: "TypeName_encoding"
    pub failed_jobs: HashMap<String, FailedJobRecord>,
    /// When the state was created
    pub created_at: String,
    /// When the state was last updated
    pub updated_at: String,
}

impl FailedJobsState {
    pub fn new() -> Self {
        let now = chrono::Utc::now().to_rfc3339();
        Self {
            failed_jobs: HashMap::new(),
            created_at: now.clone(),
            updated_at: now,
        }
    }

    /// Record a failed job
    pub fn add_failure(&mut self, job_id: JobId, failure_reason: String) {
        let key = job_id.to_string();
        if let Some(record) = self.failed_jobs.get_mut(&key) {
            // Job has failed before, update retry count
            record.record_retry(failure_reason);
        } else {
            // First failure
            self.failed_jobs
                .insert(key, FailedJobRecord::new(job_id, failure_reason));
        }
        self.updated_at = chrono::Utc::now().to_rfc3339();
    }

    /// Remove a job from failed jobs (e.g., after successful retry)
    pub fn remove_failure(&mut self, job_id: &JobId) {
        self.failed_jobs.remove(&job_id.to_string());
        self.updated_at = chrono::Utc::now().to_rfc3339();
    }

    /// Check if a job has failed
    pub fn has_failed(&self, job_id: &JobId) -> bool {
        self.failed_jobs.contains_key(&job_id.to_string())
    }

    /// Get the failure record for a job
    pub fn get_failure(&self, job_id: &JobId) -> Option<&FailedJobRecord> {
        self.failed_jobs.get(&job_id.to_string())
    }

    /// Get all failed job IDs
    pub fn get_failed_job_ids(&self) -> Vec<JobId> {
        self.failed_jobs
            .values()
            .map(|record| record.job_id.clone())
            .collect()
    }

    /// Get count of failed jobs
    pub fn count(&self) -> usize {
        self.failed_jobs.len()
    }

    /// Save state to file
    pub fn save(&self, file_path: &Path) {
        match serde_json::to_string_pretty(self) {
            Ok(json) => {
                if let Err(e) = fs::write(file_path, json) {
                    warn!("Failed to write failed jobs file: {}", e);
                }
            }
            Err(e) => {
                warn!("Failed to serialize failed jobs state: {}", e);
            }
        }
    }

    /// Load state from file
    pub fn load(file_path: &Path) -> Option<Self> {
        match fs::read_to_string(file_path) {
            Ok(contents) => match serde_json::from_str(&contents) {
                Ok(state) => Some(state),
                Err(e) => {
                    warn!("Failed to parse failed jobs file: {}", e);
                    None
                }
            },
            Err(_) => None,
        }
    }

    /// Check if state file exists
    pub fn exists(file_path: &Path) -> bool {
        file_path.exists()
    }

    /// Delete state file
    pub fn delete(file_path: &Path) {
        if file_path.exists() {
            if let Err(e) = fs::remove_file(file_path) {
                warn!("Failed to delete failed jobs file: {}", e);
            } else {
                info!("Deleted failed jobs file: {}", file_path.display());
            }
        }
    }
}

/// Manager for handling failed jobs with retry logic
pub struct FailedJobsManager {
    file_path: PathBuf,
    state: FailedJobsState,
}

impl FailedJobsManager {
    /// Create a new manager with default file path
    pub fn new() -> Self {
        Self::new_with_path(PathBuf::from(FAILED_JOBS_FILE))
    }

    /// Create a new manager with custom file path
    pub fn new_with_path(file_path: PathBuf) -> Self {
        let state = FailedJobsState::new();
        Self { file_path, state }
    }

    /// Load existing state or create new
    pub fn load_or_create() -> Self {
        Self::load_or_create_with_path(PathBuf::from(FAILED_JOBS_FILE))
    }

    /// Load existing state or create new with custom file path
    pub fn load_or_create_with_path(file_path: PathBuf) -> Self {
        let state = if FailedJobsState::exists(&file_path) {
            info!("Found existing failed jobs file: {}", file_path.display());
            FailedJobsState::load(&file_path).unwrap_or_else(FailedJobsState::new)
        } else {
            FailedJobsState::new()
        };

        Self { file_path, state }
    }

    /// Check if failed jobs file exists
    pub fn exists() -> bool {
        FailedJobsState::exists(&PathBuf::from(FAILED_JOBS_FILE))
    }

    /// Get the current state
    pub fn state(&self) -> &FailedJobsState {
        &self.state
    }

    /// Record a failed job result
    pub fn record_failure(&mut self, result: &JobResult) {
        if let JobStatus::Failed(reason) = &result.status {
            let job_id = JobId::from_job(&result.job);
            self.state.add_failure(job_id, reason.clone());
            self.save();
        }
    }

    /// Record a successful retry (removes from failed jobs)
    pub fn record_success(&mut self, job_id: &JobId) {
        if self.state.has_failed(job_id) {
            info!(
                "Job {} succeeded on retry, removing from failed jobs",
                job_id
            );
            self.state.remove_failure(job_id);
            self.save();
        }
    }

    /// Check if a job should be retried based on max retries
    pub fn should_retry(&self, job_id: &JobId, max_retries: u32) -> bool {
        if let Some(record) = self.state.get_failure(job_id) {
            record.retry_count < max_retries
        } else {
            false
        }
    }

    /// Get all failed jobs that are eligible for retry
    pub fn get_retryable_jobs(&self, max_retries: u32) -> Vec<JobId> {
        self.state
            .failed_jobs
            .values()
            .filter(|record| record.retry_count < max_retries)
            .map(|record| record.job_id.clone())
            .collect()
    }

    /// Save current state to file
    pub fn save(&self) {
        self.state.save(&self.file_path);
    }

    /// Clean up failed jobs file
    pub fn cleanup(&self) {
        FailedJobsState::delete(&self.file_path);
    }

    /// Print summary of failed jobs
    pub fn print_summary(&self) {
        if self.state.count() == 0 {
            info!("No failed jobs recorded");
            return;
        }

        info!("\n=== Failed Jobs Summary ===");
        info!("Total failed jobs: {}", self.state.count());
        info!("Created at: {}", self.state.created_at);
        info!("Last updated: {}", self.state.updated_at);
        info!("\nFailed jobs:");

        // Sort by job ID for consistent output
        let mut records: Vec<_> = self.state.failed_jobs.values().collect();
        records.sort_by(|a, b| a.job_id.to_string().cmp(&b.job_id.to_string()));

        for record in records {
            info!(
                "  - {} (retries: {}, last failed: {})",
                record.job_id, record.retry_count, record.last_failed_at
            );
            info!("    Reason: {}", record.failure_reason);
        }
    }

    /// Print retry summary
    pub fn print_retry_summary(&self, max_retries: u32) {
        let retryable = self.get_retryable_jobs(max_retries);
        let exhausted = self.state.count() - retryable.len();

        info!("\n=== Retry Summary ===");
        info!("Total failed jobs: {}", self.state.count());
        info!(
            "Retryable jobs (retries < {}): {}",
            max_retries,
            retryable.len()
        );
        info!("Exhausted retries: {}", exhausted);

        if !retryable.is_empty() {
            info!("\nJobs eligible for retry:");
            for job_id in &retryable {
                if let Some(record) = self.state.get_failure(job_id) {
                    info!(
                        "  - {} (retry {}/{})",
                        job_id, record.retry_count, max_retries
                    );
                }
            }
        }

        if exhausted > 0 {
            info!("\nJobs that exhausted retries:");
            for record in self.state.failed_jobs.values() {
                if record.retry_count >= max_retries {
                    info!(
                        "  - {} ({} attempts)",
                        record.job_id,
                        record.retry_count + 1
                    );
                }
            }
        }
    }
}

impl Default for FailedJobsManager {
    fn default() -> Self {
        Self::new()
    }
}
