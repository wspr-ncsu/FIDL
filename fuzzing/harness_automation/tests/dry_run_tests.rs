use harness_automation::config::{Config, EncodingRule, Secondary, SecondaryFormat};
use harness_automation::job::JobFormat;
use harness_automation::job_analysis::{
    analyze_jobs, print_analysis_summary, print_executable_jobs, print_skipped_combinations,
};
use std::fs;
use tempfile::TempDir;

#[test]
fn test_dry_run_summary_stats() {
    let temp_dir = TempDir::new().unwrap();

    // Create a scenario with mixed availability
    let t1_uper_1 = temp_dir.path().join("Type1_uper_impl1");
    let t1_uper_2 = temp_dir.path().join("Type1_uper_impl2");
    fs::write(&t1_uper_1, b"").unwrap();
    fs::write(&t1_uper_2, b"").unwrap();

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

    // Verify the analysis is correct before testing print functions
    assert_eq!(analysis.total_types, 2);
    assert_eq!(analysis.total_encodings.len(), 2);
    assert_eq!(analysis.executable_jobs.len(), 1); // Type1:uper
    assert_eq!(analysis.skipped_combinations.len(), 3); // Type1:ber, Type2:uper, Type2:ber
    assert_eq!(analysis.total_combinations(), 4);

    // The print functions should not panic
    print_analysis_summary(&analysis);
    print_executable_jobs(&analysis);
    print_skipped_combinations(&analysis);
}

#[test]
fn test_dry_run_shows_all_executable_jobs() {
    let temp_dir = TempDir::new().unwrap();

    let types: Vec<String> = vec![
        "Type1".to_string(),
        "Type2".to_string(),
        "Type3".to_string(),
    ];

    // Create binaries for all types with UPER
    for type_name in &types {
        let binary1 = temp_dir.path().join(format!("{}_uper_impl1", type_name));
        let binary2 = temp_dir.path().join(format!("{}_uper_impl2", type_name));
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

    // All 3 types should be executable
    assert_eq!(analysis.executable_jobs.len(), 3);
    assert_eq!(analysis.skipped_combinations.len(), 0);

    // Verify all types are present
    for type_name in &types {
        assert!(analysis
            .executable_jobs
            .iter()
            .any(|j| j.type_name == *type_name));
    }

    // Print functions should work
    print_executable_jobs(&analysis);
}

#[test]
fn test_dry_run_shows_all_skipped_combinations() {
    let temp_dir = TempDir::new().unwrap();

    let mut config = Config::default();
    // Configure secondaries but no binaries exist
    config.secondaries = vec![Secondary {
        name: "impl1".to_string(),
        path: temp_dir
            .path()
            .join("{type}_{encoding}_impl1")
            .to_str()
            .unwrap()
            .to_string(),
        encodings: vec![EncodingRule::Uper, EncodingRule::Ber],
        format: SecondaryFormat::Asn1,
    }];

    let types = vec!["Type1".to_string(), "Type2".to_string()];
    let max_executions = 3600;

    let analysis = analyze_jobs(&config, &types, max_executions);

    // All combinations should be skipped
    assert_eq!(analysis.executable_jobs.len(), 0);
    assert_eq!(analysis.skipped_combinations.len(), 4); // 2 types × 2 encodings

    // Verify all combinations are present
    for type_name in &types {
        for encoding in &analysis.total_encodings {
            assert!(analysis
                .skipped_combinations
                .iter()
                .any(|s| s.type_name == *type_name && s.format_tag == encoding.to_string()));
        }
    }

    print_skipped_combinations(&analysis);
}

#[test]
fn test_dry_run_correct_counts() {
    let temp_dir = TempDir::new().unwrap();

    // Create a specific scenario:
    // Type1: UPER (2), BER (1), DER (0)
    // Type2: UPER (0), BER (2), DER (1)

    let binaries = vec![
        "Type1_uper_impl1",
        "Type1_uper_impl2",
        "Type1_ber_impl1",
        "Type2_ber_impl1",
        "Type2_ber_impl2",
        "Type2_der_impl1",
    ];

    for binary in &binaries {
        fs::write(temp_dir.path().join(binary), b"").unwrap();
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
            encodings: vec![EncodingRule::Uper, EncodingRule::Ber, EncodingRule::Der],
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
            encodings: vec![EncodingRule::Uper, EncodingRule::Ber, EncodingRule::Der],
            format: SecondaryFormat::Asn1,
        },
    ];

    let types = vec!["Type1".to_string(), "Type2".to_string()];
    let max_executions = 3600;

    let analysis = analyze_jobs(&config, &types, max_executions);

    // Expected:
    // Executable: Type1:uper, Type2:ber = 2
    // Skipped: Type1:ber (1), Type1:der (0), Type2:uper (0), Type2:der (1) = 4
    // Total: 6

    assert_eq!(analysis.total_types, 2);
    assert_eq!(analysis.total_encodings.len(), 3);
    assert_eq!(analysis.executable_jobs.len(), 2);
    assert_eq!(analysis.skipped_combinations.len(), 4);
    assert_eq!(analysis.total_combinations(), 6);

    // Verify the math
    assert_eq!(
        analysis.executable_jobs.len() + analysis.skipped_combinations.len(),
        analysis.total_types * analysis.total_encodings.len()
    );
}

#[test]
fn test_dry_run_with_no_jobs() {
    let config = Config::default();
    let types = vec!["Type1".to_string()];
    let max_executions = 3600;

    // No secondaries configured
    let analysis = analyze_jobs(&config, &types, max_executions);

    assert_eq!(analysis.executable_jobs.len(), 0);

    // Print functions should handle empty case gracefully
    print_analysis_summary(&analysis);
    print_executable_jobs(&analysis);
    print_skipped_combinations(&analysis);
}

#[test]
fn test_dry_run_with_all_jobs_executable() {
    let temp_dir = TempDir::new().unwrap();

    let types = vec!["Type1".to_string(), "Type2".to_string()];

    // Create binaries for all combinations
    for type_name in &types {
        for encoding in &["uper", "ber"] {
            let binary1 = temp_dir
                .path()
                .join(format!("{}_{}_impl1", type_name, encoding));
            let binary2 = temp_dir
                .path()
                .join(format!("{}_{}_impl2", type_name, encoding));
            fs::write(&binary1, b"").unwrap();
            fs::write(&binary2, b"").unwrap();
        }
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

    // All 4 combinations should be executable
    assert_eq!(analysis.executable_jobs.len(), 4);
    assert_eq!(analysis.skipped_combinations.len(), 0);
    assert_eq!(analysis.total_combinations(), 4);

    print_analysis_summary(&analysis);
    print_executable_jobs(&analysis);
    print_skipped_combinations(&analysis);
}

#[test]
fn test_dry_run_format_validation() {
    let temp_dir = TempDir::new().unwrap();

    // Create a single executable job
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
            encodings: vec![EncodingRule::Uper, EncodingRule::Ber],
            format: SecondaryFormat::Asn1,
        },
        Secondary {
            name: "impl2".to_string(),
            path: binary2
                .to_str()
                .unwrap()
                .replace("TestType", "{type}")
                .replace("uper", "{encoding}"),
            encodings: vec![EncodingRule::Uper, EncodingRule::Ber],
            format: SecondaryFormat::Asn1,
        },
    ];

    let types = vec!["TestType".to_string()];
    let max_executions = 7200;

    let analysis = analyze_jobs(&config, &types, max_executions);

    // Should have 1 executable (uper) and 1 skipped (ber)
    assert_eq!(analysis.executable_jobs.len(), 1);
    assert_eq!(analysis.skipped_combinations.len(), 1);

    let job = &analysis.executable_jobs[0];
    assert_eq!(job.type_name, "TestType");
    assert!(matches!(
        job.format,
        JobFormat::Asn1 {
            encoding: EncodingRule::Uper
        }
    ));
    assert_eq!(job.max_executions, 7200);
    assert_eq!(job.secondary_paths.len(), 2);

    let skip = &analysis.skipped_combinations[0];
    assert_eq!(skip.type_name, "TestType");
    assert_eq!(skip.format_tag, "ber");

    // Print functions should not panic
    print_analysis_summary(&analysis);
    print_executable_jobs(&analysis);
    print_skipped_combinations(&analysis);
}

#[test]
fn test_dry_run_shows_skip_reasons() {
    let temp_dir = TempDir::new().unwrap();

    // Type1: 0 secondaries for UPER
    // Type2: 1 secondary for UPER

    let t2_binary = temp_dir.path().join("Type2_uper_impl1");
    fs::write(&t2_binary, b"").unwrap();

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

    let types = vec!["Type1".to_string(), "Type2".to_string()];
    let max_executions = 3600;

    let analysis = analyze_jobs(&config, &types, max_executions);

    assert_eq!(analysis.skipped_combinations.len(), 2);

    // Find each skipped combination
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

    // Type1 should have NoSecondariesAvailable
    use harness_automation::job_analysis::SkipReason;
    assert_eq!(type1_skip.reason, SkipReason::NoSecondariesAvailable);
    assert_eq!(type1_skip.available_secondaries, 0);
    assert_eq!(type1_skip.secondary_paths.len(), 0);

    // Type2 should have OnlyOneSecondary
    assert_eq!(type2_skip.reason, SkipReason::OnlyOneSecondary);
    assert_eq!(type2_skip.available_secondaries, 1);
    assert_eq!(type2_skip.secondary_paths.len(), 1);

    print_skipped_combinations(&analysis);
}

#[test]
fn test_dry_run_with_many_types() {
    let temp_dir = TempDir::new().unwrap();

    // Simulate discovering many types (similar to real inventory)
    let types: Vec<String> = (1..=100).map(|i| format!("Type{}", i)).collect();

    // Create binaries for first 50 types only
    for i in 1..=50 {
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

    // Should have 50 executable and 50 skipped
    assert_eq!(analysis.total_types, 100);
    assert_eq!(analysis.executable_jobs.len(), 50);
    assert_eq!(analysis.skipped_combinations.len(), 50);
    assert_eq!(analysis.total_combinations(), 100);

    // Print functions should handle large numbers
    print_analysis_summary(&analysis);
    print_executable_jobs(&analysis);
    print_skipped_combinations(&analysis);
}
