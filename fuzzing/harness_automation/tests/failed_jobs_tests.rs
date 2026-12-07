use harness_automation::config::EncodingRule;
use harness_automation::failed_jobs::{FailedJobsManager, FailedJobsState};
use harness_automation::job::{FuzzJob, JobResult, JobStatus};
use harness_automation::state::JobId;
use std::path::PathBuf;
use tempfile::TempDir;

fn create_test_job(type_name: &str, encoding: EncodingRule) -> FuzzJob {
    FuzzJob::new_asn1(
        type_name.to_string(),
        encoding,
        vec![PathBuf::from("/bin/test1"), PathBuf::from("/bin/test2")],
        60,
        PathBuf::from("/bin/fuzzer"),
        PathBuf::from("/seeds"),
        5,
        129600,
        false,
        false,
    )
}

fn create_failed_result(job: FuzzJob, reason: &str) -> JobResult {
    JobResult {
        job,
        status: JobStatus::Failed(reason.to_string()),
        duration_seconds: 10,
    }
}

fn create_success_result(job: FuzzJob) -> JobResult {
    JobResult {
        job,
        status: JobStatus::Completed,
        duration_seconds: 60,
    }
}

#[test]
fn test_failed_jobs_state_new() {
    let state = FailedJobsState::new();
    assert_eq!(state.count(), 0);
    assert!(state.failed_jobs.is_empty());
}

#[test]
fn test_add_failure() {
    let mut state = FailedJobsState::new();
    let job_id = JobId::new("TestType".to_string(), "uper".to_string());

    state.add_failure(job_id.clone(), "Test failure".to_string());

    assert_eq!(state.count(), 1);
    assert!(state.has_failed(&job_id));

    let record = state.get_failure(&job_id).unwrap();
    assert_eq!(record.job_id, job_id);
    assert_eq!(record.failure_reason, "Test failure");
    assert_eq!(record.retry_count, 0);
}

#[test]
fn test_add_failure_multiple_times() {
    let mut state = FailedJobsState::new();
    let job_id = JobId::new("TestType".to_string(), "uper".to_string());

    state.add_failure(job_id.clone(), "First failure".to_string());
    state.add_failure(job_id.clone(), "Second failure".to_string());
    state.add_failure(job_id.clone(), "Third failure".to_string());

    assert_eq!(state.count(), 1);

    let record = state.get_failure(&job_id).unwrap();
    assert_eq!(record.retry_count, 2);
    assert_eq!(record.failure_reason, "Third failure");
}

#[test]
fn test_remove_failure() {
    let mut state = FailedJobsState::new();
    let job_id = JobId::new("TestType".to_string(), "uper".to_string());

    state.add_failure(job_id.clone(), "Test failure".to_string());
    assert!(state.has_failed(&job_id));

    state.remove_failure(&job_id);
    assert!(!state.has_failed(&job_id));
    assert_eq!(state.count(), 0);
}

#[test]
fn test_get_failed_job_ids() {
    let mut state = FailedJobsState::new();

    let job1 = JobId::new("Type1".to_string(), "uper".to_string());
    let job2 = JobId::new("Type2".to_string(), "ber".to_string());
    let job3 = JobId::new("Type3".to_string(), "aper".to_string());

    state.add_failure(job1.clone(), "Failure 1".to_string());
    state.add_failure(job2.clone(), "Failure 2".to_string());
    state.add_failure(job3.clone(), "Failure 3".to_string());

    let failed_ids = state.get_failed_job_ids();
    assert_eq!(failed_ids.len(), 3);
    assert!(failed_ids.contains(&job1));
    assert!(failed_ids.contains(&job2));
    assert!(failed_ids.contains(&job3));
}

#[test]
fn test_save_and_load() {
    let temp_dir = TempDir::new().unwrap();
    let file_path = temp_dir.path().join("test_failed_jobs.json");

    let mut state = FailedJobsState::new();
    let job_id = JobId::new("TestType".to_string(), "uper".to_string());

    state.add_failure(job_id.clone(), "Test failure".to_string());
    state.save(&file_path);

    assert!(file_path.exists());

    let loaded_state = FailedJobsState::load(&file_path).unwrap();
    assert_eq!(loaded_state.count(), 1);
    assert!(loaded_state.has_failed(&job_id));

    let record = loaded_state.get_failure(&job_id).unwrap();
    assert_eq!(record.failure_reason, "Test failure");
}

#[test]
fn test_manager_record_failure() {
    let temp_dir = TempDir::new().unwrap();
    let file_path = temp_dir.path().join("test_failed_jobs.json");

    let mut manager = FailedJobsManager::new_with_path(file_path.clone());

    let job = create_test_job("TestType", EncodingRule::Uper);
    let result = create_failed_result(job.clone(), "Process crashed");

    manager.record_failure(&result);

    let job_id = JobId::new("TestType".to_string(), "uper".to_string());
    assert!(manager.state().has_failed(&job_id));
    assert!(file_path.exists());
}

#[test]
fn test_manager_record_success() {
    let temp_dir = TempDir::new().unwrap();
    let file_path = temp_dir.path().join("test_failed_jobs.json");

    let mut manager = FailedJobsManager::new_with_path(file_path);

    // Record a failure first
    let job = create_test_job("TestType", EncodingRule::Uper);
    let result = create_failed_result(job.clone(), "Initial failure");
    manager.record_failure(&result);

    let job_id = JobId::new("TestType".to_string(), "uper".to_string());
    assert!(manager.state().has_failed(&job_id));

    // Now record success
    manager.record_success(&job_id);
    assert!(!manager.state().has_failed(&job_id));
}

#[test]
fn test_should_retry() {
    let temp_dir = TempDir::new().unwrap();
    let file_path = temp_dir.path().join("test_failed_jobs.json");

    let mut manager = FailedJobsManager::new_with_path(file_path);
    let job = create_test_job("TestType", EncodingRule::Uper);
    let job_id = JobId::new("TestType".to_string(), "uper".to_string());

    manager.record_failure(&create_failed_result(job.clone(), "Failure 1"));
    assert!(manager.should_retry(&job_id, 3));

    manager.record_failure(&create_failed_result(job.clone(), "Failure 2"));
    assert!(manager.should_retry(&job_id, 3));

    manager.record_failure(&create_failed_result(job.clone(), "Failure 3"));
    assert!(manager.should_retry(&job_id, 3));

    manager.record_failure(&create_failed_result(job.clone(), "Failure 4"));
    assert!(!manager.should_retry(&job_id, 3));
}

#[test]
fn test_get_retryable_jobs() {
    let temp_dir = TempDir::new().unwrap();
    let file_path = temp_dir.path().join("test_failed_jobs.json");

    let mut manager = FailedJobsManager::new_with_path(file_path);

    let job1_fuzz = create_test_job("Type1", EncodingRule::Uper);
    let job2_fuzz = create_test_job("Type2", EncodingRule::Ber);
    let job3_fuzz = create_test_job("Type3", EncodingRule::Aper);

    let job1 = JobId::new("Type1".to_string(), "uper".to_string());
    let job2 = JobId::new("Type2".to_string(), "ber".to_string());
    let job3 = JobId::new("Type3".to_string(), "aper".to_string());

    // Add failures with different retry counts
    // job1: 1 failure (0 retries)
    manager.record_failure(&create_failed_result(job1_fuzz.clone(), "Failure 1"));

    // job2: 3 failures (2 retries)
    manager.record_failure(&create_failed_result(job2_fuzz.clone(), "Failure 2a"));
    manager.record_failure(&create_failed_result(job2_fuzz.clone(), "Failure 2b"));
    manager.record_failure(&create_failed_result(job2_fuzz.clone(), "Failure 2c"));

    // job3: 4 failures (3 retries)
    manager.record_failure(&create_failed_result(job3_fuzz.clone(), "Failure 3a"));
    manager.record_failure(&create_failed_result(job3_fuzz.clone(), "Failure 3b"));
    manager.record_failure(&create_failed_result(job3_fuzz.clone(), "Failure 3c"));
    manager.record_failure(&create_failed_result(job3_fuzz.clone(), "Failure 3d"));

    let retryable = manager.get_retryable_jobs(3);

    // job1 has 0 retries, job2 has 2 retries, job3 has 3 retries
    // With max_retries=3, only job1 and job2 should be retryable
    assert_eq!(retryable.len(), 2);
    assert!(retryable.contains(&job1));
    assert!(retryable.contains(&job2));
    assert!(!retryable.contains(&job3));
}

#[test]
fn test_manager_handles_non_failed_status() {
    let temp_dir = TempDir::new().unwrap();
    let file_path = temp_dir.path().join("test_failed_jobs.json");

    let mut manager = FailedJobsManager::new_with_path(file_path);

    let job = create_test_job("TestType", EncodingRule::Uper);
    let result = create_success_result(job);

    // Should not record anything for successful jobs
    manager.record_failure(&result);

    assert_eq!(manager.state().count(), 0);
}

#[test]
fn test_multiple_job_types() {
    let temp_dir = TempDir::new().unwrap();
    let file_path = temp_dir.path().join("test_failed_jobs.json");

    let mut manager = FailedJobsManager::new_with_path(file_path.clone());

    // Add failures for different type/encoding combinations
    let job1 = create_test_job("WLANName", EncodingRule::Uper);
    let job2 = create_test_job("WLANName", EncodingRule::Ber);
    let job3 = create_test_job("Address", EncodingRule::Uper);

    manager.record_failure(&create_failed_result(job1, "Failure 1"));
    manager.record_failure(&create_failed_result(job2, "Failure 2"));
    manager.record_failure(&create_failed_result(job3, "Failure 3"));

    assert_eq!(manager.state().count(), 3);

    // Save and reload to verify persistence
    manager.save();
    let reloaded = FailedJobsManager::load_or_create_with_path(file_path);

    assert_eq!(reloaded.state().count(), 3);
}
