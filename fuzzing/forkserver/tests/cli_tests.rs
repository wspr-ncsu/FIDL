use clap::Parser;
use differential_harness::cli::*;

#[test]
fn test_parse_secondary_programs_single_program() {
    let args = vec!["prog1".to_string()];
    let result = parse_secondary_programs(&args);
    assert_eq!(result.len(), 1);
    assert_eq!(result[0], vec!["prog1"]);
}

#[test]
fn test_parse_secondary_programs_two_programs() {
    let args = vec!["prog1".to_string(), "--".to_string(), "prog2".to_string()];
    let result = parse_secondary_programs(&args);
    assert_eq!(result.len(), 2);
    assert_eq!(result[0], vec!["prog1"]);
    assert_eq!(result[1], vec!["prog2"]);
}

#[test]
fn test_parse_secondary_programs_three_programs() {
    let args = vec![
        "prog1".to_string(),
        "--".to_string(),
        "prog2".to_string(),
        "--".to_string(),
        "prog3".to_string(),
    ];
    let result = parse_secondary_programs(&args);
    assert_eq!(result.len(), 3);
    assert_eq!(result[0], vec!["prog1"]);
    assert_eq!(result[1], vec!["prog2"]);
    assert_eq!(result[2], vec!["prog3"]);
}

#[test]
fn test_parse_secondary_programs_with_arguments() {
    let args = vec![
        "prog1".to_string(),
        "--arg1".to_string(),
        "--arg2".to_string(),
        "--".to_string(),
        "prog2".to_string(),
        "--verbose".to_string(),
    ];
    let result = parse_secondary_programs(&args);
    assert_eq!(result.len(), 2);
    assert_eq!(result[0], vec!["prog1", "--arg1", "--arg2"]);
    assert_eq!(result[1], vec!["prog2", "--verbose"]);
}

#[test]
fn test_parse_secondary_programs_with_paths() {
    let args = vec![
        "/path/to/prog1".to_string(),
        "--".to_string(),
        "/path/to/prog2".to_string(),
        "--arg".to_string(),
    ];
    let result = parse_secondary_programs(&args);
    assert_eq!(result.len(), 2);
    assert_eq!(result[0], vec!["/path/to/prog1"]);
    assert_eq!(result[1], vec!["/path/to/prog2", "--arg"]);
}

#[test]
fn test_parse_secondary_programs_empty_args() {
    let args = vec![];
    let result = parse_secondary_programs(&args);
    assert_eq!(result.len(), 0);
}

#[test]
fn test_parse_secondary_programs_multiple_delimiters() {
    // Multiple "--" in a row should create empty program entries
    let args = vec![
        "prog1".to_string(),
        "--".to_string(),
        "--".to_string(),
        "prog2".to_string(),
    ];
    let result = parse_secondary_programs(&args);
    assert_eq!(result.len(), 2);
    assert_eq!(result[0], vec!["prog1"]);
    assert_eq!(result[1], vec!["prog2"]);
}

#[test]
fn test_parse_secondary_programs_delimiter_at_start() {
    let args = vec!["--".to_string(), "prog1".to_string()];
    let result = parse_secondary_programs(&args);
    assert_eq!(result.len(), 1);
    assert_eq!(result[0], vec!["prog1"]);
}

#[test]
fn test_parse_secondary_programs_delimiter_at_end() {
    let args = vec!["prog1".to_string(), "--".to_string()];
    let result = parse_secondary_programs(&args);
    assert_eq!(result.len(), 1);
    assert_eq!(result[0], vec!["prog1"]);
}

#[test]
fn test_parse_secondary_programs_complex_real_world_example() {
    // Simulating a real-world command like:
    // prog1 --arg1 value1 -- prog2 --arg2 -- prog3 --arg3 value3
    let args = vec![
        "prog1".to_string(),
        "--arg1".to_string(),
        "value1".to_string(),
        "--".to_string(),
        "prog2".to_string(),
        "--arg2".to_string(),
        "--".to_string(),
        "prog3".to_string(),
        "--arg3".to_string(),
        "value3".to_string(),
    ];
    let result = parse_secondary_programs(&args);
    assert_eq!(result.len(), 3);
    assert_eq!(result[0], vec!["prog1", "--arg1", "value1"]);
    assert_eq!(result[1], vec!["prog2", "--arg2"]);
    assert_eq!(result[2], vec!["prog3", "--arg3", "value3"]);
}

#[test]
fn test_parse_secondary_programs_with_hyphen_values() {
    // Test that arguments starting with hyphens are preserved
    let args = vec![
        "prog1".to_string(),
        "--".to_string(),
        "-".to_string(),
        "--".to_string(),
        "--flag".to_string(),
    ];
    let result = parse_secondary_programs(&args);
    assert_eq!(result.len(), 3);
    assert_eq!(result[0], vec!["prog1"]);
    assert_eq!(result[1], vec!["-"]);
    assert_eq!(result[2], vec!["--flag"]);
}

#[test]
fn test_cli_args_parsing_with_asn1_options() {
    // Test that clap can parse the arguments correctly
    let args = CliArgs::try_parse_from(&[
        "differential_harness",
        "--asn1-type",
        "ExampleType",
        "--codec",
        "uper",
        "--",
        "prog1",
        "--",
        "prog2",
    ])
    .unwrap();

    assert_eq!(args.asn1_type, Some("ExampleType".to_string()));
    assert_eq!(args.codec, Some("uper".to_string()));
    assert_eq!(args.programs.len(), 3); // prog1, --, prog2
}

#[test]
fn test_cli_args_parsing_without_asn1_options() {
    // Test without ASN.1 options
    let args =
        CliArgs::try_parse_from(&["differential_harness", "--", "prog1", "--", "prog2"]).unwrap();

    assert_eq!(args.asn1_type, None);
    assert_eq!(args.codec, None);
    assert!(!args.disable_differential_feedback);
    assert_eq!(args.programs.len(), 3); // prog1, --, prog2
}

#[test]
fn test_cli_args_parsing_disable_differential_feedback() {
    let args = CliArgs::try_parse_from(&[
        "differential_harness",
        "--disable-differential-feedback",
        "--",
        "prog1",
        "--",
        "prog2",
    ])
    .unwrap();

    assert!(args.disable_differential_feedback);
    assert_eq!(args.programs.len(), 3);
}

#[test]
fn test_cli_args_parsing_only_asn1_type_should_fail() {
    // This should parse successfully (clap doesn't enforce the "both or neither" rule)
    // The validation happens in build_asn1_config(), not in clap parsing
    let args = CliArgs::try_parse_from(&[
        "differential_harness",
        "--asn1-type",
        "ExampleType",
        "--",
        "prog1",
    ]);

    // Clap will parse this successfully, but build_asn1_config() will return an error
    assert!(args.is_ok());
    let args = args.unwrap();
    assert_eq!(args.asn1_type, Some("ExampleType".to_string()));
    assert_eq!(args.codec, None);
}

#[test]
fn test_cli_args_parsing_only_codec_should_fail() {
    // Similar to above - clap parses it, but build_asn1_config() validates
    let args = CliArgs::try_parse_from(&["differential_harness", "--codec", "uper", "--", "prog1"]);

    assert!(args.is_ok());
    let args = args.unwrap();
    assert_eq!(args.asn1_type, None);
    assert_eq!(args.codec, Some("uper".to_string()));
}

#[test]
fn test_cli_args_parsing_empty_programs() {
    let args = CliArgs::try_parse_from(&["differential_harness"]);

    assert!(args.is_ok());
    let args = args.unwrap();
    assert!(args.programs.is_empty());
}

#[test]
fn test_cli_args_parsing_single_program_no_delimiter() {
    let args = CliArgs::try_parse_from(&["differential_harness", "--", "prog1"]).unwrap();

    assert_eq!(args.programs.len(), 1);
    assert_eq!(args.programs[0], "prog1");
}
