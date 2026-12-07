use harness_automation::config::EncodingRule;
use harness_automation::job::{FuzzJob, JobResult, JobStatus};
use harness_automation::state::{ExecutionState, JobId, StateManager};
use std::path::PathBuf;
use tempfile::TempDir;

fn create_dummy_job(type_name: &str, encoding: EncodingRule) -> FuzzJob {
    FuzzJob::new_asn1(
        type_name.to_string(),
        encoding,
        vec![PathBuf::from("/bin/true")],
        3600,
        PathBuf::from("./forkserver/target/release/differential_harness"),
        PathBuf::from("/data/git/differential_harness/forkserver/seeds"),
        5,
        129600,
        false,
        false,
    )
}

fn create_job_result(
    type_name: &str,
    encoding: EncodingRule,
    status: JobStatus,
    duration: u64,
) -> JobResult {
    JobResult {
        job: create_dummy_job(type_name, encoding),
        status,
        duration_seconds: duration,
    }
}

#[test]
fn test_job_id_creation() {
    let job_id = JobId::new("TestType".to_string(), "uper".to_string());
    assert_eq!(job_id.type_name, "TestType");
    assert_eq!(job_id.format_tag, "uper");
    assert_eq!(job_id.to_string(), "TestType_uper");
}

#[test]
fn test_execution_state_new() {
    let state = ExecutionState::new(10);
    assert_eq!(state.total_jobs, 10);
    assert_eq!(state.completed_count(), 0);
    assert_eq!(state.remaining_count(), 10);
}

#[test]
fn test_execution_state_mark_completed() {
    let mut state = ExecutionState::new(5);
    let job_id = JobId::new("Type1".to_string(), "uper".to_string());
    let result = create_job_result("Type1", EncodingRule::Uper, JobStatus::Completed, 100);

    state.mark_completed(job_id.clone(), &result);

    assert_eq!(state.completed_count(), 1);
    assert_eq!(state.remaining_count(), 4);
    assert!(state.is_completed(&job_id));
}

#[test]
fn test_execution_state_save_and_load() {
    let temp_dir = TempDir::new().unwrap();
    let state_file = temp_dir.path().join("state.json");

    let mut state = ExecutionState::new(3);
    let job_id = JobId::new("Type1".to_string(), "ber".to_string());
    let result = create_job_result("Type1", EncodingRule::Ber, JobStatus::Completed, 50);

    state.mark_completed(job_id.clone(), &result);
    state.save(&state_file).expect("state save should succeed");

    // Load it back
    let loaded = ExecutionState::load(&state_file);
    assert_eq!(loaded.total_jobs, 3);
    assert_eq!(loaded.completed_count(), 1);
    assert!(loaded.is_completed(&job_id));
}

#[test]
fn test_state_manager_load_or_create() {
    let temp_dir = TempDir::new().unwrap();
    let state_file = temp_dir.path().join("state.json");

    // First call should create new state
    let manager = StateManager::load_or_create_with_path(5, state_file.clone());
    assert_eq!(manager.state().total_jobs, 5);
    assert_eq!(manager.state().completed_count(), 0);
}

#[test]
fn test_state_manager_resume() {
    let temp_dir = TempDir::new().unwrap();
    let state_file = temp_dir.path().join("state.json");

    // Create initial state
    let mut manager = StateManager::load_or_create_with_path(10, state_file.clone());
    let job_id = JobId::new("Type1".to_string(), "uper".to_string());
    let result = create_job_result("Type1", EncodingRule::Uper, JobStatus::Completed, 60);

    manager.mark_completed(job_id.clone(), &result);

    // Load existing state
    let manager2 = StateManager::load_or_create_with_path(10, state_file.clone());
    assert_eq!(manager2.state().total_jobs, 10);
    assert_eq!(manager2.state().completed_count(), 1);
    assert!(manager2.is_completed(&job_id));
}

#[test]
fn test_state_cleanup() {
    let temp_dir = TempDir::new().unwrap();
    let state_file = temp_dir.path().join("state.json");

    let manager = StateManager::new_with_path(5, state_file.clone());
    manager.save();

    // Verify state file exists
    assert!(StateManager::state_exists_at(&state_file));

    // Clean up
    manager.cleanup();

    // Verify state file is gone
    assert!(!StateManager::state_exists_at(&state_file));
}

#[test]
fn test_execution_state_duplicate_job_completion() {
    let mut state = ExecutionState::new(5);
    let job_id = JobId::new("Type1".to_string(), "uper".to_string());
    let result1 = create_job_result("Type1", EncodingRule::Uper, JobStatus::Completed, 100);
    let result2 = create_job_result("Type1", EncodingRule::Uper, JobStatus::Completed, 200);

    state.mark_completed(job_id.clone(), &result1);
    state.mark_completed(job_id.clone(), &result2);

    // Should only count once
    assert_eq!(state.completed_count(), 1);

    // Should have updated stats from second completion
    let job_state = state.completed_jobs.get(&job_id.to_string()).unwrap();
    assert_eq!(job_state.duration_seconds, 200);
}
