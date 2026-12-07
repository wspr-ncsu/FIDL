use harness_automation::config::{Config, EncodingRule, Secondary, SecondaryFormat};
use harness_automation::job::JobFormat;
use harness_automation::job_generation::generate_jobs;
use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;

#[test]
fn test_generate_jobs_no_types() {
    let config = Config::default();
    let types = vec![];
    let max_executions = 3600;

    let jobs = generate_jobs(&config, &types, max_executions);
    assert_eq!(jobs.len(), 0);
}

#[test]
fn test_generate_jobs_no_secondaries() {
    let config = Config::default();
    let types = vec!["Type1".to_string(), "Type2".to_string()];
    let max_executions = 3600;

    // No secondaries configured, so no jobs should be generated
    let jobs = generate_jobs(&config, &types, max_executions);
    assert_eq!(jobs.len(), 0);
}

#[test]
fn test_generate_jobs_no_enabled_encodings() {
    let config = Config::default();
    // No secondaries means no encodings

    let types = vec!["TestType".to_string()];
    let max_executions = 7200;

    let jobs = generate_jobs(&config, &types, max_executions);
    assert_eq!(jobs.len(), 0);
}

#[test]
fn test_generate_jobs_respects_encoding_config() {
    let temp_dir = TempDir::new().unwrap();

    // Create two binaries for UPER only
    let binary1_uper = temp_dir.path().join("TestType_uper_impl1");
    let binary2_uper = temp_dir.path().join("TestType_uper_impl2");
    fs::write(&binary1_uper, b"").unwrap();
    fs::write(&binary2_uper, b"").unwrap();

    let mut config = Config::default();
    config.secondaries = vec![
        Secondary {
            name: "impl1".to_string(),
            path: binary1_uper
                .to_str()
                .unwrap()
                .replace("TestType", "{type}")
                .replace("uper", "{encoding}"),
            encodings: vec![EncodingRule::Uper], // Only UPER
            format: SecondaryFormat::Asn1,
        },
        Secondary {
            name: "impl2".to_string(),
            path: binary2_uper
                .to_str()
                .unwrap()
                .replace("TestType", "{type}")
                .replace("uper", "{encoding}"),
            encodings: vec![EncodingRule::Uper], // Only UPER
            format: SecondaryFormat::Asn1,
        },
    ];

    let types = vec!["TestType".to_string()];
    let max_executions = 7200;

    let jobs = generate_jobs(&config, &types, max_executions);

    // All jobs should be UPER only
    assert!(jobs.iter().all(|j| matches!(
        j.format,
        JobFormat::Asn1 {
            encoding: EncodingRule::Uper
        }
    )));
}

#[test]
fn test_generate_jobs_requires_two_secondaries() {
    let temp_dir = TempDir::new().unwrap();

    // Create only one binary
    let binary1 = temp_dir.path().join("TestType_uper_impl1");
    fs::write(&binary1, b"").unwrap();

    let mut config = Config::default();
    config.secondaries = vec![
        Secondary {
            name: "impl1".to_string(),
            path: binary1
                .to_str()
                .unwrap()
                .replace("TestType", "{type}")
                .replace("uper", "{encoding}"),
            encodings: vec![EncodingRule::Uper],
            format: SecondaryFormat::Asn1,
        },
        Secondary {
            name: "impl2".to_string(),
            path: "/nonexistent/{type}_{encoding}_impl2".to_string(),
            encodings: vec![EncodingRule::Uper],
            format: SecondaryFormat::Asn1,
        },
    ];

    let types = vec!["TestType".to_string()];
    let max_executions = 3600;

    // Only 1 secondary exists, so no jobs should be generated
    let jobs = generate_jobs(&config, &types, max_executions);
    assert_eq!(jobs.len(), 0);
}

#[test]
fn test_generate_jobs_with_two_secondaries() {
    let temp_dir = TempDir::new().unwrap();

    // Create two binaries for each encoding
    let binary1_uper = temp_dir.path().join("TestType_uper_impl1");
    let binary2_uper = temp_dir.path().join("TestType_uper_impl2");
    fs::write(&binary1_uper, b"").unwrap();
    fs::write(&binary2_uper, b"").unwrap();

    let mut config = Config::default();
    config.secondaries = vec![
        Secondary {
            name: "impl1".to_string(),
            path: binary1_uper
                .to_str()
                .unwrap()
                .replace("TestType", "{type}")
                .replace("uper", "{encoding}"),
            encodings: vec![EncodingRule::Uper],
            format: SecondaryFormat::Asn1,
        },
        Secondary {
            name: "impl2".to_string(),
            path: binary2_uper
                .to_str()
                .unwrap()
                .replace("TestType", "{type}")
                .replace("uper", "{encoding}"),
            encodings: vec![EncodingRule::Uper],
            format: SecondaryFormat::Asn1,
        },
    ];

    let types = vec!["TestType".to_string()];
    let max_executions = 3600;

    let jobs = generate_jobs(&config, &types, max_executions);

    // Should generate 1 job (1 type × 1 encoding with 2+ secondaries)
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].type_name, "TestType");
    assert!(matches!(
        jobs[0].format,
        JobFormat::Asn1 {
            encoding: EncodingRule::Uper
        }
    ));
    assert_eq!(jobs[0].secondary_paths.len(), 2);
    assert_eq!(jobs[0].max_executions, max_executions);
}

#[test]
fn test_generate_jobs_multiple_types_and_encodings() {
    let temp_dir = TempDir::new().unwrap();

    // Create binaries for Type1 with UPER and BER
    let t1_uper_1 = temp_dir.path().join("Type1_uper_impl1");
    let t1_uper_2 = temp_dir.path().join("Type1_uper_impl2");
    let t1_ber_1 = temp_dir.path().join("Type1_ber_impl1");
    let t1_ber_2 = temp_dir.path().join("Type1_ber_impl2");

    // Create binaries for Type2 with UPER only
    let t2_uper_1 = temp_dir.path().join("Type2_uper_impl1");
    let t2_uper_2 = temp_dir.path().join("Type2_uper_impl2");

    for path in &[
        &t1_uper_1, &t1_uper_2, &t1_ber_1, &t1_ber_2, &t2_uper_1, &t2_uper_2,
    ] {
        fs::write(path, b"").unwrap();
    }

    let mut config = Config::default();
    config.secondaries = vec![
        Secondary {
            name: "impl1".to_string(),
            path: temp_dir
                .path()
                .join("{type}_{encoding}_impl1")
                .to_str()
                .unwrap()
                .to_string(),
            encodings: vec![EncodingRule::Uper, EncodingRule::Ber],
            format: SecondaryFormat::Asn1,
        },
        Secondary {
            name: "impl2".to_string(),
            path: temp_dir
                .path()
                .join("{type}_{encoding}_impl2")
                .to_str()
                .unwrap()
                .to_string(),
            encodings: vec![EncodingRule::Uper, EncodingRule::Ber],
            format: SecondaryFormat::Asn1,
        },
    ];

    let types = vec!["Type1".to_string(), "Type2".to_string()];
    let max_executions = 7200;

    let jobs = generate_jobs(&config, &types, max_executions);

    // Should generate 3 jobs:
    // - Type1 + UPER
    // - Type1 + BER
    // - Type2 + UPER
    assert_eq!(jobs.len(), 3);

    // Verify jobs are created for the right combinations
    assert!(jobs.iter().any(|j| j.type_name == "Type1"
        && matches!(
            j.format,
            JobFormat::Asn1 {
                encoding: EncodingRule::Uper
            }
        )));
    assert!(jobs.iter().any(|j| j.type_name == "Type1"
        && matches!(
            j.format,
            JobFormat::Asn1 {
                encoding: EncodingRule::Ber
            }
        )));
    assert!(jobs.iter().any(|j| j.type_name == "Type2"
        && matches!(
            j.format,
            JobFormat::Asn1 {
                encoding: EncodingRule::Uper
            }
        )));

    // Verify all jobs have 2 secondaries
    assert!(jobs.iter().all(|j| j.secondary_paths.len() == 2));

    // Verify timeout is set correctly
    assert!(jobs.iter().all(|j| j.max_executions == max_executions));
}

#[test]
fn test_generate_jobs_skips_missing_binaries() {
    let temp_dir = TempDir::new().unwrap();

    // Only create binaries for UPER, not BER
    let binary1_uper = temp_dir.path().join("TestType_uper_impl1");
    let binary2_uper = temp_dir.path().join("TestType_uper_impl2");
    fs::write(&binary1_uper, b"").unwrap();
    fs::write(&binary2_uper, b"").unwrap();

    let mut config = Config::default();
    config.secondaries = vec![
        Secondary {
            name: "impl1".to_string(),
            path: temp_dir
                .path()
                .join("{type}_{encoding}_impl1")
                .to_str()
                .unwrap()
                .to_string(),
            encodings: vec![EncodingRule::Uper, EncodingRule::Ber],
            format: SecondaryFormat::Asn1,
        },
        Secondary {
            name: "impl2".to_string(),
            path: temp_dir
                .path()
                .join("{type}_{encoding}_impl2")
                .to_str()
                .unwrap()
                .to_string(),
            encodings: vec![EncodingRule::Uper, EncodingRule::Ber],
            format: SecondaryFormat::Asn1,
        },
    ];

    let types = vec!["TestType".to_string()];
    let max_executions = 3600;

    let jobs = generate_jobs(&config, &types, max_executions);

    // Should only generate 1 job for UPER (BER binaries don't exist)
    assert_eq!(jobs.len(), 1);
    assert!(matches!(
        jobs[0].format,
        JobFormat::Asn1 {
            encoding: EncodingRule::Uper
        }
    ));
}

#[test]
fn test_generate_jobs_uses_correct_config_paths() {
    let temp_dir = TempDir::new().unwrap();

    let binary1 = temp_dir.path().join("TestType_uper_impl1");
    let binary2 = temp_dir.path().join("TestType_uper_impl2");
    fs::write(&binary1, b"").unwrap();
    fs::write(&binary2, b"").unwrap();

    let mut config = Config::default();

    config.secondaries = vec![
        Secondary {
            name: "impl1".to_string(),
            path: binary1
                .to_str()
                .unwrap()
                .replace("TestType", "{type}")
                .replace("uper", "{encoding}"),
            encodings: vec![EncodingRule::Uper],
            format: SecondaryFormat::Asn1,
        },
        Secondary {
            name: "impl2".to_string(),
            path: binary2
                .to_str()
                .unwrap()
                .replace("TestType", "{type}")
                .replace("uper", "{encoding}"),
            encodings: vec![EncodingRule::Uper],
            format: SecondaryFormat::Asn1,
        },
    ];

    let types = vec!["TestType".to_string()];
    let max_executions = 1800;

    let jobs = generate_jobs(&config, &types, max_executions);

    assert_eq!(jobs.len(), 1);
    assert_eq!(
        jobs[0].fuzzer_path,
        std::path::PathBuf::from("./forkserver/target/release/differential_harness")
    );
}

#[test]
fn test_generate_jobs_uses_asn1_encoding_seed_dirs_with_custom_mutator() {
    let temp_dir = TempDir::new().unwrap();

    for encoding in ["uper", "ber"] {
        fs::write(
            temp_dir.path().join(format!("TestType_{}_impl1", encoding)),
            b"",
        )
        .unwrap();
        fs::write(
            temp_dir.path().join(format!("TestType_{}_impl2", encoding)),
            b"",
        )
        .unwrap();
    }

    let mut config = Config::default();
    config.fuzzing.seeds_dir = Some(temp_dir.path().join("seeds"));
    config.fuzzing.disable_custom_mutator = false;
    config.secondaries = vec![
        Secondary {
            name: "impl1".to_string(),
            path: temp_dir
                .path()
                .join("{type}_{encoding}_impl1")
                .to_str()
                .unwrap()
                .to_string(),
            encodings: vec![EncodingRule::Uper, EncodingRule::Ber],
            format: SecondaryFormat::Asn1,
        },
        Secondary {
            name: "impl2".to_string(),
            path: temp_dir
                .path()
                .join("{type}_{encoding}_impl2")
                .to_str()
                .unwrap()
                .to_string(),
            encodings: vec![EncodingRule::Uper, EncodingRule::Ber],
            format: SecondaryFormat::Asn1,
        },
    ];

    let jobs = generate_jobs(&config, &["TestType".to_string()], 3600);

    let ber = jobs
        .iter()
        .find(|job| {
            matches!(
                job.format,
                JobFormat::Asn1 {
                    encoding: EncodingRule::Ber
                }
            )
        })
        .unwrap();
    let uper = jobs
        .iter()
        .find(|job| {
            matches!(
                job.format,
                JobFormat::Asn1 {
                    encoding: EncodingRule::Uper
                }
            )
        })
        .unwrap();

    assert_eq!(ber.seeds_dir, temp_dir.path().join("seeds/ber/custom"));
    assert_eq!(uper.seeds_dir, temp_dir.path().join("seeds/uper/custom"));
    assert!(!ber.disable_custom_mutator);
    assert!(!uper.disable_custom_mutator);

    let ber_args = ber.build_command_args();
    assert_eq!(
        ber_args[ber_args
            .iter()
            .position(|arg| arg == "--seeds-dir")
            .unwrap()
            + 1],
        temp_dir
            .path()
            .join("seeds/ber/custom")
            .to_string_lossy()
            .to_string()
    );
    let uper_args = uper.build_command_args();
    assert_eq!(
        uper_args[uper_args
            .iter()
            .position(|arg| arg == "--seeds-dir")
            .unwrap()
            + 1],
        temp_dir
            .path()
            .join("seeds/uper/custom")
            .to_string_lossy()
            .to_string()
    );
}

#[test]
fn test_generate_jobs_uses_asn1_encoding_seed_dirs_with_havoc_only() {
    let temp_dir = TempDir::new().unwrap();

    let binary1 = temp_dir.path().join("TestType_ber_impl1");
    let binary2 = temp_dir.path().join("TestType_ber_impl2");
    fs::write(&binary1, b"").unwrap();
    fs::write(&binary2, b"").unwrap();

    let mut config = Config::default();
    config.fuzzing.seeds_dir = Some(PathBuf::from("/seed-root"));
    config.fuzzing.disable_custom_mutator = true;
    config.secondaries = vec![
        Secondary {
            name: "impl1".to_string(),
            path: binary1
                .to_str()
                .unwrap()
                .replace("TestType", "{type}")
                .replace("ber", "{encoding}"),
            encodings: vec![EncodingRule::Ber],
            format: SecondaryFormat::Asn1,
        },
        Secondary {
            name: "impl2".to_string(),
            path: binary2
                .to_str()
                .unwrap()
                .replace("TestType", "{type}")
                .replace("ber", "{encoding}"),
            encodings: vec![EncodingRule::Ber],
            format: SecondaryFormat::Asn1,
        },
    ];

    let jobs = generate_jobs(&config, &["TestType".to_string()], 3600);

    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].seeds_dir, PathBuf::from("/seed-root/ber/havoc"));
    assert!(jobs[0].disable_custom_mutator);
}
