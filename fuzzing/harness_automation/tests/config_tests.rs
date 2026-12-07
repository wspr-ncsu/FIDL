use harness_automation::config::{
    Config, EncodingRule, Secondary, SecondaryFormat, SeedCorpusKind,
};
use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;

#[test]
fn test_parse_valid_config() {
    let config_content = r#"
[fuzzing]
max_executions = 500000
fuzzer_path = "/bin/fuzzer"
disable_differential_feedback = true

[[secondaries]]
name = "asn1c"
path = "/path/to/asn1c_{type}_{encoding}"
encodings = ["uper", "ber", "der"]

[[secondaries]]
name = "rasn"
path = "/path/to/rasn_{type}_{encoding}"
encodings = ["uper", "ber", "der", "aper"]
"#;

    let temp_dir = TempDir::new().unwrap();
    let config_path = temp_dir.path().join("config.toml");
    fs::write(&config_path, config_content).unwrap();

    let config = Config::from_file(&config_path).unwrap();

    assert_eq!(config.fuzzing.max_executions, 500_000);
    assert!(config.fuzzing.disable_differential_feedback);

    assert_eq!(config.secondaries.len(), 2);
    assert_eq!(config.secondaries[0].name, "asn1c");
    assert_eq!(
        config.secondaries[0].encodings,
        vec![EncodingRule::Uper, EncodingRule::Ber, EncodingRule::Der]
    );
    assert_eq!(config.secondaries[1].name, "rasn");
    assert_eq!(
        config.secondaries[1].encodings,
        vec![
            EncodingRule::Uper,
            EncodingRule::Ber,
            EncodingRule::Der,
            EncodingRule::Aper
        ]
    );
}

#[test]
fn test_default_config() {
    let config = Config::default();

    assert_eq!(config.fuzzing.max_executions, 500_000);
    assert_eq!(
        config.fuzzing.fuzzer_path,
        PathBuf::from("./forkserver/target/release/differential_harness")
    );
    assert!(!config.fuzzing.disable_differential_feedback);
    assert_eq!(config.secondaries.len(), 0); // No secondaries by default
}

#[test]
fn test_asn1_seed_dirs_parse_explicit_per_encoding_paths() {
    let config_content = r#"
[fuzzing]
max_executions = 500000
fuzzer_path = "/bin/fuzzer"
seeds_dir = "/seeds/root"
protobuf_seeds_dir = "/seeds/protobuf"

[fuzzing.asn1_seed_dirs]
ber = "/seeds/asn1/ber"
uper = "/seeds/asn1/uper"

[[secondaries]]
name = "asn1c"
path = "/path/to/asn1c_{type}_{encoding}"
encodings = ["uper", "ber"]
"#;

    let temp_dir = TempDir::new().unwrap();
    let config_path = temp_dir.path().join("config.toml");
    fs::write(&config_path, config_content).unwrap();

    let config = Config::from_file(&config_path).unwrap();

    assert_eq!(
        config.asn1_seeds_dir_for(EncodingRule::Ber),
        PathBuf::from("/seeds/asn1/ber/custom")
    );
    assert_eq!(
        config.asn1_seeds_dir_for(EncodingRule::Uper),
        PathBuf::from("/seeds/asn1/uper/custom")
    );
    assert_eq!(
        config.protobuf_seeds_dir(),
        PathBuf::from("/seeds/protobuf/custom")
    );
    assert_eq!(
        config.asn1_seeds_dir_for_corpus(EncodingRule::Ber, SeedCorpusKind::Havoc),
        PathBuf::from("/seeds/asn1/ber/havoc")
    );
}

#[test]
fn test_legacy_root_seed_dir_maps_to_asn1_encoding_subdirs() {
    let mut config = Config::default();
    config.fuzzing.seeds_dir = Some(PathBuf::from("/seeds/root"));

    assert_eq!(
        config.asn1_seeds_dir_for(EncodingRule::Ber),
        PathBuf::from("/seeds/root/ber/custom")
    );
    assert_eq!(
        config.asn1_seeds_dir_for(EncodingRule::Uper),
        PathBuf::from("/seeds/root/uper/custom")
    );
    assert_eq!(
        config.protobuf_seeds_dir(),
        PathBuf::from("/seeds/root/protobuf/custom")
    );
    config.fuzzing.disable_custom_mutator = true;
    assert_eq!(
        config.asn1_seeds_dir_for(EncodingRule::Ber),
        PathBuf::from("/seeds/root/ber/havoc")
    );
    assert_eq!(
        config.protobuf_seeds_dir(),
        PathBuf::from("/seeds/root/protobuf/havoc")
    );
}

#[test]
fn test_prepare_seed_directories_copies_root_uper_seeds_to_empty_asn1_dirs() {
    let temp_dir = TempDir::new().unwrap();
    let root = temp_dir.path().join("seeds");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("sample_001.uper"), b"seed").unwrap();

    let mut config = Config::default();
    config.fuzzing.seeds_dir = Some(root.clone());
    config.secondaries = vec![Secondary {
        name: "impl1".to_string(),
        path: "/bin/{type}_{encoding}".to_string(),
        encodings: vec![EncodingRule::Uper, EncodingRule::Ber],
        format: SecondaryFormat::Asn1,
    }];

    config.prepare_seed_directories().unwrap();

    assert_eq!(
        fs::read(root.join("uper/custom/sample_001.uper")).unwrap(),
        b"seed"
    );
    assert_eq!(
        fs::read(root.join("uper/havoc/sample_001.uper")).unwrap(),
        b"seed"
    );
    assert_eq!(
        fs::read(root.join("ber/custom/sample_001.uper")).unwrap(),
        b"seed"
    );
    assert_eq!(
        fs::read(root.join("ber/havoc/sample_001.uper")).unwrap(),
        b"seed"
    );
}

#[test]
fn test_prepare_seed_directories_does_not_overwrite_existing_asn1_seeds() {
    let temp_dir = TempDir::new().unwrap();
    let root = temp_dir.path().join("seeds");
    let ber = root.join("ber/custom");
    fs::create_dir_all(&ber).unwrap();
    fs::write(root.join("sample_001.uper"), b"root").unwrap();
    fs::write(ber.join("existing.ber"), b"existing").unwrap();

    let mut config = Config::default();
    config.fuzzing.seeds_dir = Some(root.clone());
    config.secondaries = vec![Secondary {
        name: "impl1".to_string(),
        path: "/bin/{type}_{encoding}".to_string(),
        encodings: vec![EncodingRule::Ber],
        format: SecondaryFormat::Asn1,
    }];

    config.prepare_seed_directories().unwrap();

    assert_eq!(fs::read(ber.join("existing.ber")).unwrap(), b"existing");
    assert!(!ber.join("sample_001.uper").exists());
    assert_eq!(
        fs::read(root.join("ber/havoc/sample_001.uper")).unwrap(),
        b"root"
    );
}

#[test]
fn test_get_enabled_encodings_all() {
    let mut config = Config::default();
    config.secondaries = vec![Secondary {
        name: "impl1".to_string(),
        path: "/bin/{type}_{encoding}_impl1".to_string(),
        encodings: vec![
            EncodingRule::Uper,
            EncodingRule::Ber,
            EncodingRule::Der,
            EncodingRule::Aper,
        ],
        format: SecondaryFormat::Asn1,
    }];

    let enabled = config.get_enabled_encodings();
    assert_eq!(enabled.len(), 4);
    assert!(enabled.contains(&EncodingRule::Uper));
    assert!(enabled.contains(&EncodingRule::Ber));
    assert!(enabled.contains(&EncodingRule::Der));
    assert!(enabled.contains(&EncodingRule::Aper));
}

#[test]
fn test_get_enabled_encodings_subset() {
    let mut config = Config::default();
    config.secondaries = vec![Secondary {
        name: "impl1".to_string(),
        path: "/bin/{type}_{encoding}_impl1".to_string(),
        encodings: vec![EncodingRule::Uper, EncodingRule::Der],
        format: SecondaryFormat::Asn1,
    }];

    let enabled = config.get_enabled_encodings();
    assert_eq!(enabled.len(), 2);
    assert!(enabled.contains(&EncodingRule::Uper));
    assert!(enabled.contains(&EncodingRule::Der));
    assert!(!enabled.contains(&EncodingRule::Ber));
    assert!(!enabled.contains(&EncodingRule::Aper));
}

#[test]
fn test_get_enabled_encodings_none() {
    let config = Config::default();
    // No secondaries means no encodings

    let enabled = config.get_enabled_encodings();
    assert_eq!(enabled.len(), 0);
}

#[test]
fn test_get_enabled_encodings_multiple_secondaries() {
    let mut config = Config::default();
    config.secondaries = vec![
        Secondary {
            name: "impl1".to_string(),
            path: "/bin/{type}_{encoding}_impl1".to_string(),
            encodings: vec![EncodingRule::Uper, EncodingRule::Ber],
            format: SecondaryFormat::Asn1,
        },
        Secondary {
            name: "impl2".to_string(),
            path: "/bin/{type}_{encoding}_impl2".to_string(),
            encodings: vec![EncodingRule::Ber, EncodingRule::Der],
            format: SecondaryFormat::Asn1,
        },
        Secondary {
            name: "impl3".to_string(),
            path: "/bin/{type}_{encoding}_impl3".to_string(),
            encodings: vec![EncodingRule::Aper],
            format: SecondaryFormat::Asn1,
        },
    ];

    let enabled = config.get_enabled_encodings();
    // Should get union of all encodings: Uper, Ber, Der, Aper
    assert_eq!(enabled.len(), 4);
    assert!(enabled.contains(&EncodingRule::Uper));
    assert!(enabled.contains(&EncodingRule::Ber));
    assert!(enabled.contains(&EncodingRule::Der));
    assert!(enabled.contains(&EncodingRule::Aper));
}

#[test]
fn test_resolve_secondary_paths_template_substitution() {
    let mut config = Config::default();
    config.secondaries = vec![
        Secondary {
            name: "impl1".to_string(),
            path: "/bin/{type}_{encoding}_impl1".to_string(),
            encodings: vec![EncodingRule::Uper, EncodingRule::Ber],
            format: SecondaryFormat::Asn1,
        },
        Secondary {
            name: "impl2".to_string(),
            path: "/data/{encoding}/{type}_impl2".to_string(),
            encodings: vec![EncodingRule::Uper],
            format: SecondaryFormat::Asn1,
        },
    ];

    // Note: These paths won't exist, so resolve_secondary_paths will filter them out
    let paths = config.resolve_secondary_paths("TestType", EncodingRule::Uper);

    // Since paths don't exist, we get 0 results
    assert_eq!(paths.len(), 0);
}

#[test]
fn test_resolve_secondary_paths_filters_by_encoding() {
    let temp_dir = TempDir::new().unwrap();

    // Create temp files
    let existing_path = temp_dir.path().join("TestType_uper_impl1");
    fs::write(&existing_path, b"").unwrap();

    let mut config = Config::default();
    config.secondaries = vec![
        Secondary {
            name: "impl1".to_string(),
            path: existing_path
                .to_str()
                .unwrap()
                .replace("TestType", "{type}")
                .replace("uper", "{encoding}"),
            encodings: vec![EncodingRule::Uper], // Only supports UPER
            format: SecondaryFormat::Asn1,
        },
        Secondary {
            name: "impl2".to_string(),
            path: "/nonexistent/{type}_{encoding}_impl2".to_string(),
            encodings: vec![EncodingRule::Ber, EncodingRule::Der], // Doesn't support UPER
            format: SecondaryFormat::Asn1,
        },
    ];

    let paths = config.resolve_secondary_paths("TestType", EncodingRule::Uper);

    // Only impl1 should be returned (supports UPER and binary exists)
    assert_eq!(paths.len(), 1);
    assert_eq!(paths[0], existing_path);

    // Try with BER - impl2 doesn't have existing binary
    let paths_ber = config.resolve_secondary_paths("TestType", EncodingRule::Ber);
    assert_eq!(paths_ber.len(), 0);
}

#[test]
fn test_resolve_secondary_paths_only_returns_existing() {
    let mut config = Config::default();

    // Create temp files to test existence checking
    let temp_dir = TempDir::new().unwrap();
    let existing_path = temp_dir.path().join("TestType_uper_impl1");
    fs::write(&existing_path, b"").unwrap();

    config.secondaries = vec![
        Secondary {
            name: "impl1".to_string(),
            path: existing_path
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

    let paths = config.resolve_secondary_paths("TestType", EncodingRule::Uper);

    // Only the existing file should be returned
    assert_eq!(paths.len(), 1);
    assert_eq!(paths[0], existing_path);
}

#[test]
fn test_encoding_rule_to_string() {
    assert_eq!(EncodingRule::Uper.to_string(), "uper");
    assert_eq!(EncodingRule::Ber.to_string(), "ber");
    assert_eq!(EncodingRule::Der.to_string(), "der");
    assert_eq!(EncodingRule::Aper.to_string(), "aper");
}

#[test]
fn test_encoding_rule_display() {
    assert_eq!(format!("{}", EncodingRule::Uper), "uper");
    assert_eq!(format!("{}", EncodingRule::Ber), "ber");
    assert_eq!(format!("{}", EncodingRule::Der), "der");
    assert_eq!(format!("{}", EncodingRule::Aper), "aper");
}

#[test]
fn test_invalid_config_file() {
    let temp_dir = TempDir::new().unwrap();
    let config_path = temp_dir.path().join("nonexistent.toml");

    let result = Config::from_file(&config_path);
    assert!(result.is_err());
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("Failed to read configuration file"));
}

#[test]
fn test_malformed_config_file() {
    let config_content = r#"
[fuzzing
max_executions = "not a number"
"#;

    let temp_dir = TempDir::new().unwrap();
    let config_path = temp_dir.path().join("config.toml");
    fs::write(&config_path, config_content).unwrap();

    let result = Config::from_file(&config_path);
    assert!(result.is_err());
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("Failed to parse configuration file"));
}

#[test]
fn test_config_roundtrip() {
    let mut config = Config::default();
    config.fuzzing.max_executions = 3600;
    config.secondaries.push(Secondary {
        name: "test".to_string(),
        path: "/test/{type}_{encoding}".to_string(),
        encodings: vec![EncodingRule::Uper, EncodingRule::Ber],
        format: SecondaryFormat::Asn1,
    });

    let temp_dir = TempDir::new().unwrap();
    let config_path = temp_dir.path().join("config.toml");

    // Write config
    config.to_file(&config_path).unwrap();

    // Read it back
    let loaded = Config::from_file(&config_path).unwrap();

    assert_eq!(loaded.fuzzing.max_executions, 3600);
    assert_eq!(loaded.secondaries.len(), 1);
    assert_eq!(loaded.secondaries[0].name, "test");
    assert_eq!(
        loaded.secondaries[0].encodings,
        vec![EncodingRule::Uper, EncodingRule::Ber]
    );
}

#[test]
fn test_secondary_path_with_arguments() {
    let mut config = Config::default();

    // Create temp file to test path with arguments
    let temp_dir = TempDir::new().unwrap();
    let script_path = temp_dir.path().join("python");
    fs::write(&script_path, b"").unwrap();

    config.secondaries = vec![Secondary {
        name: "python_impl".to_string(),
        path: format!(
            "{} /path/to/script.py {{type}} {{encoding}}",
            script_path.display()
        ),
        encodings: vec![EncodingRule::Uper],
        format: SecondaryFormat::Asn1,
    }];

    let paths = config.resolve_secondary_paths("TestType", EncodingRule::Uper);

    // Should find the python binary (first part before space)
    assert_eq!(paths.len(), 1);
}

#[test]
fn test_config_missing_encodings_field() {
    let config_content = r#"
[fuzzing]
max_executions = 500000
fuzzer_path = "/bin/fuzzer"

[[secondaries]]
name = "asn1c"
path = "/path/to/asn1c_{type}_{encoding}"
# Missing encodings field - now defaults to empty vec (protobuf secondaries don't need it)
"#;

    let temp_dir = TempDir::new().unwrap();
    let config_path = temp_dir.path().join("config.toml");
    fs::write(&config_path, config_content).unwrap();

    let result = Config::from_file(&config_path);
    // encodings defaults to empty vec when omitted
    assert!(result.is_ok());
    let config = result.unwrap();
    assert_eq!(config.secondaries.len(), 1);
    assert!(config.secondaries[0].encodings.is_empty());
}
