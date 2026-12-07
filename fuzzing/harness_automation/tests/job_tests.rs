use harness_automation::config::EncodingRule;
use harness_automation::job::{FuzzJob, JobStatus};
use std::path::PathBuf;

#[test]
fn test_job_display() {
    let job = FuzzJob::new_asn1(
        "TestType".to_string(),
        EncodingRule::Uper,
        vec![],
        3600,
        PathBuf::from("/bin/fuzzer"),
        PathBuf::from("/data/git/differential_harness/forkserver/seeds"),
        5,
        129600,
        false,
        false,
    );
    assert_eq!(format!("{}", job), "TestType:uper");
}

#[test]
fn test_job_status_display() {
    assert_eq!(format!("{}", JobStatus::Pending), "Pending");
    assert_eq!(format!("{}", JobStatus::Running), "Running");
    assert_eq!(
        format!("{}", JobStatus::Completed),
        "Completed (execution limit reached)"
    );
    assert_eq!(
        format!("{}", JobStatus::Failed("error".to_string())),
        "Failed: error"
    );
}

#[test]
fn test_build_command_args() {
    let job = FuzzJob::new_asn1(
        "TestType".to_string(),
        EncodingRule::Uper,
        vec![
            PathBuf::from("/bin/impl1"),
            PathBuf::from("/bin/impl2"),
            PathBuf::from("/bin/impl3"),
        ],
        3600,
        PathBuf::from("/bin/fuzzer"),
        PathBuf::from("/data/git/differential_harness/forkserver/seeds"),
        5,
        129600,
        false,
        false,
    );

    let args = job.build_command_args();
    assert_eq!(args.len(), 18);
    assert_eq!(args[0], "--asn1-type");
    assert_eq!(args[1], "TestType");
    assert_eq!(args[2], "--codec");
    assert_eq!(args[3], "uper");
    assert_eq!(args[4], "--max-executions");
    assert_eq!(args[5], "3600");
    assert_eq!(args[6], "--max-restart-attempts");
    assert_eq!(args[7], "5");
    assert_eq!(args[8], "--max-time-secs");
    assert_eq!(args[9], "129600");
    assert_eq!(args[10], "--seeds-dir");
    assert_eq!(args[11], "/data/git/differential_harness/forkserver/seeds");
    assert_eq!(args[12], "--");
    assert_eq!(args[13], "/bin/impl1");
    assert_eq!(args[14], "--");
    assert_eq!(args[15], "/bin/impl2");
    assert_eq!(args[16], "--");
    assert_eq!(args[17], "/bin/impl3");
}

#[test]
fn test_build_command_args_with_cli_arguments() {
    // Test that secondary paths with CLI arguments are properly split
    let job = FuzzJob::new_asn1(
        "CellIdentity".to_string(),
        EncodingRule::Ber,
        vec![
            PathBuf::from("/bin/impl1"),
            PathBuf::from("python /path/to/script.py /path/to/spec.asn1 ber CellIdentity"),
        ],
        3600,
        PathBuf::from("/bin/fuzzer"),
        PathBuf::from("/data/git/differential_harness/forkserver/seeds"),
        5,
        129600,
        false,
        false,
    );

    let args = job.build_command_args();
    // The second secondary should be split into 5 separate arguments
    assert_eq!(args.len(), 20);
    assert_eq!(args[0], "--asn1-type");
    assert_eq!(args[1], "CellIdentity");
    assert_eq!(args[2], "--codec");
    assert_eq!(args[3], "ber");
    assert_eq!(args[4], "--max-executions");
    assert_eq!(args[5], "3600");
    assert_eq!(args[6], "--max-restart-attempts");
    assert_eq!(args[7], "5");
    assert_eq!(args[8], "--max-time-secs");
    assert_eq!(args[9], "129600");
    assert_eq!(args[10], "--seeds-dir");
    assert_eq!(args[11], "/data/git/differential_harness/forkserver/seeds");
    assert_eq!(args[12], "--");
    assert_eq!(args[13], "/bin/impl1");
    assert_eq!(args[14], "--");
    // The python command should be split into separate arguments
    assert_eq!(args[15], "python");
    assert_eq!(args[16], "/path/to/script.py");
    assert_eq!(args[17], "/path/to/spec.asn1");
    assert_eq!(args[18], "ber");
    assert_eq!(args[19], "CellIdentity");
}

#[test]
fn test_build_command_args_with_differential_feedback_disabled() {
    let job = FuzzJob::new_asn1(
        "TestType".to_string(),
        EncodingRule::Uper,
        vec![PathBuf::from("/bin/impl1"), PathBuf::from("/bin/impl2")],
        3600,
        PathBuf::from("/bin/fuzzer"),
        PathBuf::from("/data/git/differential_harness/forkserver/seeds"),
        5,
        129600,
        false,
        true,
    );

    let args = job.build_command_args();
    assert!(args.contains(&"--disable-differential-feedback".to_string()));
    let flag_pos = args
        .iter()
        .position(|arg| arg == "--disable-differential-feedback")
        .unwrap();
    let separator_pos = args.iter().position(|arg| arg == "--").unwrap();
    assert!(flag_pos < separator_pos);
}
