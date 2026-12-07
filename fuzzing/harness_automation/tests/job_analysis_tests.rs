use harness_automation::config::{Config, EncodingRule, Secondary, SecondaryFormat};
use harness_automation::job::JobFormat;
use harness_automation::job_analysis::{analyze_jobs, analyze_protobuf_jobs, SkipReason};
use protobuf_types::ProtobufType;
use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;

#[test]
fn test_analyze_jobs_no_types() {
    let config = Config::default();
    let types = vec![];
    let max_executions = 3600;

    let analysis = analyze_jobs(&config, &types, max_executions);

    assert_eq!(analysis.total_types, 0);
    assert_eq!(analysis.executable_jobs.len(), 0);
    assert_eq!(analysis.skipped_combinations.len(), 0);
    assert_eq!(analysis.total_combinations(), 0);
}

#[test]
fn test_analyze_jobs_no_secondaries() {
    let config = Config::default();
    let types = vec!["Type1".to_string(), "Type2".to_string()];
    let max_executions = 3600;

    // No secondaries configured - all should be skipped
    let analysis = analyze_jobs(&config, &types, max_executions);

    assert_eq!(analysis.total_types, 2);
    assert_eq!(analysis.executable_jobs.len(), 0);
    // With no secondaries configured, no encodings are enabled
    assert_eq!(analysis.total_encodings.len(), 0);
    assert_eq!(analysis.skipped_combinations.len(), 0);
}

#[test]
fn test_analyze_jobs_no_secondaries_with_encodings() {
    let temp_dir = TempDir::new().unwrap();

    let mut config = Config::default();
    // Configure secondaries but binaries don't exist
    config.secondaries = vec![Secondary {
        name: "impl1".to_string(),
        path: temp_dir
            .path()
            .join("nonexistent_{type}_{encoding}")
            .to_str()
            .unwrap()
            .to_string(),
        encodings: vec![EncodingRule::Uper],
        format: SecondaryFormat::Asn1,
    }];

    let types = vec!["Type1".to_string()];
    let max_executions = 3600;

    let analysis = analyze_jobs(&config, &types, max_executions);

    assert_eq!(analysis.total_types, 1);
    assert_eq!(analysis.total_encodings.len(), 1);
    assert_eq!(analysis.executable_jobs.len(), 0);
    assert_eq!(analysis.skipped_combinations.len(), 1);
    assert_eq!(
        analysis.skipped_combinations[0].reason,
        SkipReason::NoSecondariesAvailable
    );
}

#[test]
fn test_analyze_jobs_only_one_secondary() {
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
            path: "/nonexistent/{type}_{encoding}".to_string(),
            encodings: vec![EncodingRule::Uper],
            format: SecondaryFormat::Asn1,
        },
    ];

    let types = vec!["TestType".to_string()];
    let max_executions = 3600;

    let analysis = analyze_jobs(&config, &types, max_executions);

    assert_eq!(analysis.total_types, 1);
    assert_eq!(analysis.executable_jobs.len(), 0);
    assert_eq!(analysis.skipped_combinations.len(), 1);
    assert_eq!(
        analysis.skipped_combinations[0].reason,
        SkipReason::OnlyOneSecondary
    );
    assert_eq!(analysis.skipped_combinations[0].available_secondaries, 1);
    assert_eq!(analysis.skipped_combinations[0].secondary_paths.len(), 1);
}

#[test]
fn test_analyze_jobs_two_secondaries() {
    let temp_dir = TempDir::new().unwrap();

    // Create two binaries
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
    let max_executions = 3600;

    let analysis = analyze_jobs(&config, &types, max_executions);

    assert_eq!(analysis.total_types, 1);
    assert_eq!(analysis.executable_jobs.len(), 1);
    assert_eq!(analysis.skipped_combinations.len(), 0);
    assert_eq!(analysis.total_combinations(), 1);

    let job = &analysis.executable_jobs[0];
    assert_eq!(job.type_name, "TestType");
    assert!(matches!(
        job.format,
        JobFormat::Asn1 {
            encoding: EncodingRule::Uper
        }
    ));
    assert_eq!(job.secondary_paths.len(), 2);
}

#[test]
fn test_analyze_jobs_mixed_availability() {
    let temp_dir = TempDir::new().unwrap();

    // Type1: has 2 secondaries for UPER (executable)
    let t1_uper_1 = temp_dir.path().join("Type1_uper_impl1");
    let t1_uper_2 = temp_dir.path().join("Type1_uper_impl2");
    fs::write(&t1_uper_1, b"").unwrap();
    fs::write(&t1_uper_2, b"").unwrap();

    // Type1: has 1 secondary for BER (skipped - only one)
    let t1_ber_1 = temp_dir.path().join("Type1_ber_impl1");
    fs::write(&t1_ber_1, b"").unwrap();

    // Type2: has 0 secondaries for UPER (skipped - none)
    // Type2: has 0 secondaries for BER (skipped - none)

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
    let max_executions = 3600;

    let analysis = analyze_jobs(&config, &types, max_executions);

    assert_eq!(analysis.total_types, 2);
    assert_eq!(analysis.total_encodings.len(), 2);
    assert_eq!(analysis.executable_jobs.len(), 1); // Only Type1:uper
    assert_eq!(analysis.skipped_combinations.len(), 3); // Type1:ber, Type2:uper, Type2:ber
    assert_eq!(analysis.total_combinations(), 4);

    // Check the executable job
    assert_eq!(analysis.executable_jobs[0].type_name, "Type1");
    assert!(matches!(
        analysis.executable_jobs[0].format,
        JobFormat::Asn1 {
            encoding: EncodingRule::Uper
        }
    ));

    // Check skip reasons
    let one_secondary_count = analysis.count_by_reason(SkipReason::OnlyOneSecondary);
    let no_secondary_count = analysis.count_by_reason(SkipReason::NoSecondariesAvailable);

    assert_eq!(one_secondary_count, 1); // Type1:ber
    assert_eq!(no_secondary_count, 2); // Type2:uper, Type2:ber
}

#[test]
fn test_analyze_jobs_all_encodings() {
    let temp_dir = TempDir::new().unwrap();

    // Create binaries for all four encodings
    let encodings = ["uper", "ber", "der", "aper"];
    for encoding in &encodings {
        let binary1 = temp_dir.path().join(format!("TestType_{}_impl1", encoding));
        let binary2 = temp_dir.path().join(format!("TestType_{}_impl2", encoding));
        fs::write(&binary1, b"").unwrap();
        fs::write(&binary2, b"").unwrap();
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
            encodings: vec![
                EncodingRule::Uper,
                EncodingRule::Ber,
                EncodingRule::Der,
                EncodingRule::Aper,
            ],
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
            encodings: vec![
                EncodingRule::Uper,
                EncodingRule::Ber,
                EncodingRule::Der,
                EncodingRule::Aper,
            ],
            format: SecondaryFormat::Asn1,
        },
    ];

    let types = vec!["TestType".to_string()];
    let max_executions = 3600;

    let analysis = analyze_jobs(&config, &types, max_executions);

    assert_eq!(analysis.total_types, 1);
    assert_eq!(analysis.total_encodings.len(), 4);
    assert_eq!(analysis.executable_jobs.len(), 4); // All 4 encodings
    assert_eq!(analysis.skipped_combinations.len(), 0);
    assert_eq!(analysis.total_combinations(), 4);

    // Verify all encodings are present
    let job_encodings: Vec<EncodingRule> = analysis
        .executable_jobs
        .iter()
        .filter_map(|j| match j.format {
            JobFormat::Asn1 { encoding } => Some(encoding),
            _ => None,
        })
        .collect();
    assert!(job_encodings.contains(&EncodingRule::Uper));
    assert!(job_encodings.contains(&EncodingRule::Ber));
    assert!(job_encodings.contains(&EncodingRule::Der));
    assert!(job_encodings.contains(&EncodingRule::Aper));
}

#[test]
fn test_analyze_jobs_filters_by_encoding_support() {
    let temp_dir = TempDir::new().unwrap();

    // Create binaries for UPER only
    let binary1 = temp_dir.path().join("TestType_uper_impl1");
    let binary2 = temp_dir.path().join("TestType_uper_impl2");
    fs::write(&binary1, b"").unwrap();
    fs::write(&binary2, b"").unwrap();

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
            encodings: vec![EncodingRule::Uper], // Only UPER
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
            encodings: vec![EncodingRule::Uper], // Only UPER
            format: SecondaryFormat::Asn1,
        },
    ];

    let types = vec!["TestType".to_string()];
    let max_executions = 3600;

    let analysis = analyze_jobs(&config, &types, max_executions);

    assert_eq!(analysis.total_types, 1);
    assert_eq!(analysis.total_encodings.len(), 1); // Only UPER enabled
    assert_eq!(analysis.executable_jobs.len(), 1);
    assert_eq!(analysis.skipped_combinations.len(), 0);

    assert!(matches!(
        analysis.executable_jobs[0].format,
        JobFormat::Asn1 {
            encoding: EncodingRule::Uper
        }
    ));
}

#[test]
fn test_analyze_jobs_counts_match() {
    let temp_dir = TempDir::new().unwrap();

    // Create complex scenario with multiple types and encodings
    let types = vec![
        "Type1".to_string(),
        "Type2".to_string(),
        "Type3".to_string(),
    ];

    // Type1: UPER (2 secondaries), BER (1 secondary)
    // Type2: UPER (0 secondaries), BER (2 secondaries)
    // Type3: UPER (1 secondary), BER (0 secondaries)

    let binaries = vec![
        "Type1_uper_impl1",
        "Type1_uper_impl2",
        "Type1_ber_impl1",
        "Type2_ber_impl1",
        "Type2_ber_impl2",
        "Type3_uper_impl1",
    ];

    for binary in &binaries {
        let path = temp_dir.path().join(binary);
        fs::write(&path, b"").unwrap();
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

    let max_executions = 3600;

    let analysis = analyze_jobs(&config, &types, max_executions);

    // Expected:
    // Executable: Type1:uper, Type2:ber = 2
    // Skipped (1 secondary): Type1:ber, Type3:uper = 2
    // Skipped (0 secondaries): Type2:uper, Type3:ber = 2
    // Total: 6 combinations

    assert_eq!(analysis.total_types, 3);
    assert_eq!(analysis.total_encodings.len(), 2);
    assert_eq!(analysis.executable_jobs.len(), 2);
    assert_eq!(analysis.skipped_combinations.len(), 4);
    assert_eq!(analysis.total_combinations(), 6);

    assert_eq!(analysis.count_by_reason(SkipReason::OnlyOneSecondary), 2);
    assert_eq!(
        analysis.count_by_reason(SkipReason::NoSecondariesAvailable),
        2
    );
}

#[test]
fn test_analyze_jobs_multiple_types() {
    let temp_dir = TempDir::new().unwrap();

    let types: Vec<String> = (1..=10).map(|i| format!("Type{}", i)).collect();

    // Create binaries for Type1-Type5 only
    for i in 1..=5 {
        let binary1 = temp_dir.path().join(format!("Type{}_uper_impl1", i));
        let binary2 = temp_dir.path().join(format!("Type{}_uper_impl2", i));
        fs::write(&binary1, b"").unwrap();
        fs::write(&binary2, b"").unwrap();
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
            encodings: vec![EncodingRule::Uper],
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
            encodings: vec![EncodingRule::Uper],
            format: SecondaryFormat::Asn1,
        },
    ];

    let max_executions = 3600;

    let analysis = analyze_jobs(&config, &types, max_executions);

    assert_eq!(analysis.total_types, 10);
    assert_eq!(analysis.executable_jobs.len(), 5); // Type1-Type5
    assert_eq!(analysis.skipped_combinations.len(), 5); // Type6-Type10
    assert_eq!(analysis.total_combinations(), 10);
}

#[test]
fn test_skip_reason_classification() {
    let temp_dir = TempDir::new().unwrap();

    // Type1: 0 secondaries
    // Type2: 1 secondary
    // Type3: 2 secondaries

    let t2_binary = temp_dir.path().join("Type2_uper_impl1");
    let t3_binary1 = temp_dir.path().join("Type3_uper_impl1");
    let t3_binary2 = temp_dir.path().join("Type3_uper_impl2");

    fs::write(&t2_binary, b"").unwrap();
    fs::write(&t3_binary1, b"").unwrap();
    fs::write(&t3_binary2, b"").unwrap();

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
            encodings: vec![EncodingRule::Uper],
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
            encodings: vec![EncodingRule::Uper],
            format: SecondaryFormat::Asn1,
        },
    ];

    let types = vec![
        "Type1".to_string(),
        "Type2".to_string(),
        "Type3".to_string(),
    ];
    let max_executions = 3600;

    let analysis = analyze_jobs(&config, &types, max_executions);

    assert_eq!(analysis.executable_jobs.len(), 1); // Type3
    assert_eq!(analysis.skipped_combinations.len(), 2); // Type1, Type2

    // Find Type1 and Type2 in skipped combinations
    let type1_skip = analysis
        .skipped_combinations
        .iter()
        .find(|s| s.type_name == "Type1")
        .unwrap();
    let type2_skip = analysis
        .skipped_combinations
        .iter()
        .find(|s| s.type_name == "Type2")
        .unwrap();

    assert_eq!(type1_skip.reason, SkipReason::NoSecondariesAvailable);
    assert_eq!(type1_skip.available_secondaries, 0);

    assert_eq!(type2_skip.reason, SkipReason::OnlyOneSecondary);
    assert_eq!(type2_skip.available_secondaries, 1);
}

#[test]
fn test_analyze_protobuf_jobs_uses_single_shared_seed_dir() {
    let temp_dir = TempDir::new().unwrap();

    let binary1 = temp_dir.path().join("Message_impl1");
    let binary2 = temp_dir.path().join("Message_impl2");
    fs::write(&binary1, b"").unwrap();
    fs::write(&binary2, b"").unwrap();

    let mut config = Config::default();
    config.fuzzing.seeds_dir = Some(PathBuf::from("/seed-root"));
    config.secondaries = vec![
        Secondary {
            name: "protobuf_impl1".to_string(),
            path: binary1.to_str().unwrap().replace("Message", "{type}"),
            encodings: vec![],
            format: SecondaryFormat::Protobuf,
        },
        Secondary {
            name: "protobuf_impl2".to_string(),
            path: binary2.to_str().unwrap().replace("Message", "{type}"),
            encodings: vec![],
            format: SecondaryFormat::Protobuf,
        },
    ];

    let protobuf_types = vec![ProtobufType {
        full_name: "pkg.Message".to_string(),
        descriptor_path: PathBuf::from("/schema.desc"),
    }];

    let analysis = analyze_protobuf_jobs(&config, &protobuf_types, 3600);

    assert_eq!(analysis.executable_jobs.len(), 1);
    assert_eq!(
        analysis.executable_jobs[0].seeds_dir,
        PathBuf::from("/seed-root/protobuf/custom")
    );
}
