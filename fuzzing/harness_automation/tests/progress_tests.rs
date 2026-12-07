use harness_automation::config::EncodingRule;
use harness_automation::job::{FuzzJob, JobResult, JobStatus};
use harness_automation::progress::{ProgressTracker, Statistics};
use std::path::PathBuf;
use std::time::Duration;

#[test]
fn test_progress_tracker_creation() {
    let tracker = ProgressTracker::new(10);
    assert_eq!(tracker.total_jobs(), 10);
    assert_eq!(tracker.completed_jobs(), 0);
    assert_eq!(tracker.remaining_jobs(), 10);
}

#[test]
fn test_record_job_result() {
    let mut tracker = ProgressTracker::new(3);

    let job = FuzzJob::new_asn1(
        "Type1".to_string(),
        EncodingRule::Uper,
        vec![PathBuf::from("/bin/impl1")],
        3600,
        PathBuf::from("./forkserver/target/release/differential_harness"),
        PathBuf::from("/data/git/differential_harness/forkserver/seeds"),
        5,
        129600,
        false,
        false,
    );

    let result = JobResult {
        job: job.clone(),
        status: JobStatus::Completed,
        duration_seconds: 100,
    };

    tracker.record_result(result);

    assert_eq!(tracker.completed_jobs(), 1);
    assert_eq!(tracker.remaining_jobs(), 2);
}

#[test]
fn test_calculate_statistics() {
    let mut tracker = ProgressTracker::new(5);

    // Add some completed jobs
    for i in 0..3 {
        let job = FuzzJob::new_asn1(
            format!("Type{}", i),
            EncodingRule::Uper,
            vec![PathBuf::from("/bin/impl1")],
            3600,
            PathBuf::from("./forkserver/target/release/differential_harness"),
            PathBuf::from("/data/git/differential_harness/forkserver/seeds"),
            5,
            129600,
            false,
            false,
        );

        let result = JobResult {
            job,
            status: if i == 1 {
                JobStatus::Failed("Error".to_string())
            } else {
                JobStatus::Completed
            },
            duration_seconds: 0,
        };

        tracker.record_result(result);
    }

    let stats = tracker.calculate_statistics();

    assert_eq!(stats.total_jobs, 5);
    assert_eq!(stats.completed_jobs, 3);
    assert_eq!(stats.successful_jobs, 2);
    assert_eq!(stats.failed_jobs, 1);
}

#[test]
fn test_progress_percentage() {
    let mut tracker = ProgressTracker::new(10);

    assert_eq!(tracker.progress_percentage(), 0.0);

    // Complete 5 jobs
    for i in 0..5 {
        let job = FuzzJob::new_asn1(
            format!("Type{}", i),
            EncodingRule::Uper,
            vec![PathBuf::from("/bin/impl1")],
            3600,
            PathBuf::from("./forkserver/target/release/differential_harness"),
            PathBuf::from("/data/git/differential_harness/forkserver/seeds"),
            5,
            129600,
            false,
            false,
        );

        let result = JobResult {
            job,
            status: JobStatus::Completed,
            duration_seconds: 100,
        };

        tracker.record_result(result);
    }

    assert_eq!(tracker.progress_percentage(), 50.0);
}

#[test]
fn test_estimated_time_remaining() {
    let mut tracker = ProgressTracker::new(10);

    // Complete 5 jobs with 100 seconds each
    for i in 0..5 {
        let job = FuzzJob::new_asn1(
            format!("Type{}", i),
            EncodingRule::Uper,
            vec![PathBuf::from("/bin/impl1")],
            3600,
            PathBuf::from("./forkserver/target/release/differential_harness"),
            PathBuf::from("/data/git/differential_harness/forkserver/seeds"),
            5,
            129600,
            false,
            false,
        );

        let result = JobResult {
            job,
            status: JobStatus::Completed,
            duration_seconds: 100,
        };

        tracker.record_result(result);
    }

    // Average time per job: 500 / 5 = 100 seconds
    // Remaining jobs: 5
    // Estimated remaining time: 100 * 5 = 500 seconds
    let estimated = tracker.estimated_time_remaining();
    assert_eq!(estimated, Some(500));
}

#[test]
fn test_estimated_time_remaining_no_completed() {
    let tracker = ProgressTracker::new(10);

    // No jobs completed yet
    let estimated = tracker.estimated_time_remaining();
    assert_eq!(estimated, None);
}

#[test]
fn test_get_results() {
    let mut tracker = ProgressTracker::new(3);

    let job1 = FuzzJob::new_asn1(
        "Type1".to_string(),
        EncodingRule::Uper,
        vec![PathBuf::from("/bin/impl1")],
        3600,
        PathBuf::from("./forkserver/target/release/differential_harness"),
        PathBuf::from("/data/git/differential_harness/forkserver/seeds"),
        5,
        129600,
        false,
        false,
    );

    let result1 = JobResult {
        job: job1,
        status: JobStatus::Completed,
        duration_seconds: 100,
    };

    tracker.record_result(result1);

    let results = tracker.get_results();
    assert_eq!(results.len(), 1);
}

#[test]
fn test_humantime_formatting() {
    // Verify humantime crate formats durations correctly
    assert_eq!(
        humantime::format_duration(Duration::from_secs(0)).to_string(),
        "0s"
    );
    assert_eq!(
        humantime::format_duration(Duration::from_secs(59)).to_string(),
        "59s"
    );
    assert_eq!(
        humantime::format_duration(Duration::from_secs(60)).to_string(),
        "1m"
    );
    assert_eq!(
        humantime::format_duration(Duration::from_secs(125)).to_string(),
        "2m 5s"
    );
    assert_eq!(
        humantime::format_duration(Duration::from_secs(3600)).to_string(),
        "1h"
    );
    assert_eq!(
        humantime::format_duration(Duration::from_secs(3665)).to_string(),
        "1h 1m 5s"
    );
    assert_eq!(
        humantime::format_duration(Duration::from_secs(7200)).to_string(),
        "2h"
    );
}

#[test]
fn test_statistics_display() {
    let stats = Statistics {
        total_jobs: 10,
        completed_jobs: 8,
        successful_jobs: 6,
        failed_jobs: 2,
        total_time_seconds: 28800,
        total_job_time_seconds: 1,
    };

    let display = format!("{}", stats);
    assert!(display.contains("Total Jobs: 10"));
    assert!(display.contains("Completed: 8"));
    assert!(display.contains("Successful (execution limit reached): 6"));
    assert!(display.contains("Failed (exited early): 2"));
}
