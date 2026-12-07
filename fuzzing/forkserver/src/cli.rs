use clap::Parser;
use std::path::PathBuf;

use crate::encodings::asn1::{parse_codec, validate_asn1_type, Asn1Config};
use crate::encodings::protobuf::ProtobufConfig;

/// Format configuration for structure-aware mutations
#[derive(Debug, Clone)]
pub enum FormatConfig {
    Asn1(Asn1Config),
    Protobuf(ProtobufConfig),
}

impl FormatConfig {
    /// Get the crashes directory path for this format configuration
    pub fn crashes_dir(&self) -> PathBuf {
        match self {
            FormatConfig::Asn1(config) => {
                let codec_name = format!("{:?}", config.codec).to_lowercase();
                PathBuf::from(format!("./crashes/{}_{}", config.type_name, codec_name))
            }
            FormatConfig::Protobuf(config) => {
                PathBuf::from(format!("./crashes/{}", config.message_name))
            }
        }
    }
}

/// Command-line arguments for the differential harness
#[derive(Parser, Debug)]
#[command(name = "differential_harness")]
#[command(about = "LibAFL-based differential fuzzer for ASN.1 and Protobuf implementations", long_about = None)]
pub struct CliArgs {
    /// ASN.1 type name for structure-aware mutations (e.g., "WLANName")
    #[arg(long, group = "format")]
    pub asn1_type: Option<String>,

    /// Codec for ASN.1 encoding: aper, ber, der, uper
    #[arg(long)]
    pub codec: Option<String>,

    /// Protobuf message name for structure-aware mutations
    #[arg(long, group = "format")]
    pub protobuf_message: Option<String>,

    /// Path to Protobuf descriptor file (.desc or .proto)
    #[arg(long)]
    pub protobuf_descriptor: Option<PathBuf>,

    /// Path to seeds directory (default: ./seeds)
    #[arg(long)]
    pub seeds_dir: Option<PathBuf>,

    /// Test a single file instead of fuzzing (pass file to all programs and exit)
    #[arg(long)]
    pub test_file: Option<PathBuf>,

    /// Enable debug output (generate detailed mismatch reports)
    #[arg(long)]
    pub debug: bool,

    /// StatsD aggregator host for metrics (default: 127.0.0.1)
    #[arg(long, default_value = "127.0.0.1")]
    pub statsd_host: String,

    /// StatsD aggregator UDP port (default: 8125)
    #[arg(long, default_value_t = 8125)]
    pub statsd_port: u16,

    /// Unique identifier for this fuzzer instance (auto-generated if not provided)
    #[arg(long)]
    pub statsd_tag: Option<String>,

    /// Maximum executions without new feedback before stopping (default: 500000)
    #[arg(long, default_value_t = 500_000)]
    pub max_executions: u64,

    /// Maximum wall-clock time in seconds before stopping (default: 129600 = 1.5 days)
    #[arg(long, default_value_t = 129600)]
    pub max_time_secs: u64,

    /// Maximum number of times to restart a crashed secondary process (default: 5)
    #[arg(long, default_value_t = 5)]
    pub max_restart_attempts: u32,

    /// Disable structure-aware custom mutator (use havoc-only mutations for baseline comparison)
    #[arg(long, default_value_t = false)]
    pub disable_custom_mutator: bool,

    /// Disable differential result feedback as an interestingness signal
    #[arg(long, default_value_t = false)]
    pub disable_differential_feedback: bool,

    /// Check if re-encoded output matches original input (round-trip consistency)
    #[arg(long, default_value_t = true)]
    pub check_round_trip: bool,

    /// Skip findings where different byte outputs are semantically equivalent via rasn
    /// When enabled, byte-level differences are ignored if both decode to the same value
    #[arg(long, default_value_t = true)]
    pub skip_semantic_equivalent: bool,

    /// Secondary programs (separated by "--")
    /// Must be preceded by -- separator
    /// Example: -- prog1 -- prog2 -- prog3
    #[arg(last = true)]
    pub programs: Vec<String>,
}

/// Parsed and validated configuration from CLI arguments
#[derive(Debug)]
pub struct ParsedConfig {
    pub programs: Vec<Vec<String>>,
    pub format_config: Option<FormatConfig>,
    pub seeds_dir: PathBuf,
    pub test_file: Option<PathBuf>,
    pub debug: bool,
    pub statsd_host: String,
    pub statsd_port: u16,
    pub statsd_tag: String,
    pub max_executions: u64,
    pub max_time_secs: u64,
    pub max_restart_attempts: u32,
    pub check_round_trip: bool,
    pub skip_semantic_equivalent: bool,
    pub disable_custom_mutator: bool,
    pub disable_differential_feedback: bool,
}

impl ParsedConfig {
    /// Get the crashes directory path based on format configuration
    pub fn crashes_dir(&self) -> PathBuf {
        match &self.format_config {
            Some(config) => config.crashes_dir(),
            None => PathBuf::from("./crashes/generic"),
        }
    }
}

/// Parse secondary programs from raw args (split by "--")
pub fn parse_secondary_programs(raw_args: &[String]) -> Vec<Vec<String>> {
    let mut programs = Vec::new();
    let mut current_program = Vec::new();

    for arg in raw_args {
        if arg == "--" {
            if !current_program.is_empty() {
                programs.push(current_program.clone());
                current_program.clear();
            }
        } else {
            current_program.push(arg.clone());
        }
    }

    // Add the last program if any
    if !current_program.is_empty() {
        programs.push(current_program);
    }

    programs
}

/// Build ASN.1 configuration from CLI arguments
fn build_asn1_config(
    type_name: Option<String>,
    codec_str: Option<String>,
) -> Result<Option<Asn1Config>, String> {
    match (type_name, codec_str) {
        (Some(type_name), Some(codec_str)) => {
            // Parse codec string to rasn::Codec
            let codec = parse_codec(&codec_str)?;

            // Validate type exists in inventory
            validate_asn1_type(&type_name)?;

            Ok(Some(Asn1Config { type_name, codec }))
        }
        (None, None) => Ok(None),
        _ => Err("Both --asn1-type and --codec must be provided together".to_string()),
    }
}

/// Build Protobuf configuration from CLI arguments
fn build_protobuf_config(
    message_name: Option<String>,
    descriptor_path: Option<PathBuf>,
) -> Result<Option<ProtobufConfig>, String> {
    match (message_name, descriptor_path) {
        (Some(message_name), Some(descriptor_path)) => {
            // Validate descriptor file exists
            if !descriptor_path.exists() {
                return Err(format!(
                    "Protobuf descriptor file not found: {}",
                    descriptor_path.display()
                ));
            }

            Ok(Some(ProtobufConfig {
                message_name,
                descriptor_path,
            }))
        }
        (None, None) => Ok(None),
        _ => Err(
            "Both --protobuf-message and --protobuf-descriptor must be provided together"
                .to_string(),
        ),
    }
}

/// Print usage examples to stderr
fn print_usage_examples() {
    let program_name = std::env::args()
        .next()
        .unwrap_or_else(|| "differential_harness".to_string());
    eprintln!("Error: No secondary programs specified");
    eprintln!();
    eprintln!("Usage examples:");
    eprintln!("  # Without structure-aware mutations (bit-level only):");
    eprintln!("  {} -- prog1 -- prog2", program_name);
    eprintln!();
    eprintln!("  # With ASN.1 structure-aware mutations:");
    eprintln!(
        "  {} --asn1-type MyStructure --codec uper -- prog1 -- prog2",
        program_name
    );
    eprintln!();
    eprintln!("  # With Protobuf structure-aware mutations:");
    eprintln!(
        "  {} --protobuf-message MyMessage --protobuf-descriptor messages.desc -- prog1 -- prog2",
        program_name
    );
}

/// Parse and validate command-line arguments
pub fn parse_and_validate_args() -> Result<ParsedConfig, String> {
    let cli = CliArgs::parse();

    // Parse secondary programs from raw args (split by "--")
    let programs = parse_secondary_programs(&cli.programs);

    if programs.is_empty() {
        print_usage_examples();
        return Err("No secondary programs specified".to_string());
    }

    // Build format configuration (ASN.1 or Protobuf)
    let format_config = match (
        build_asn1_config(cli.asn1_type, cli.codec)?,
        build_protobuf_config(cli.protobuf_message, cli.protobuf_descriptor)?,
    ) {
        (Some(asn1_config), None) => {
            eprintln!("ASN.1 structure-aware mutations enabled:");
            eprintln!("  Type: {}", asn1_config.type_name);
            eprintln!("  Codec: {:?}", asn1_config.codec);
            Some(FormatConfig::Asn1(asn1_config))
        }
        (None, Some(protobuf_config)) => {
            eprintln!("Protobuf structure-aware mutations enabled:");
            eprintln!("  Message: {}", protobuf_config.message_name);
            eprintln!(
                "  Descriptor: {}",
                protobuf_config.descriptor_path.display()
            );
            Some(FormatConfig::Protobuf(protobuf_config))
        }
        (None, None) => {
            eprintln!("Structure-aware mutations: disabled (using bit-level mutations only)");
            None
        }
        (Some(_), Some(_)) => {
            return Err(
                "Cannot specify both ASN.1 and Protobuf formats at the same time".to_string(),
            );
        }
    };

    eprintln!("Parsed {} secondary programs:", programs.len());
    for (i, prog) in programs.iter().enumerate() {
        eprintln!("  Program {}: {:?}", i, prog);
    }

    // Validate minimum number of secondaries for differential fuzzing
    if programs.len() < 2 {
        return Err(format!(
            "Differential fuzzing requires at least 2 secondary programs, but only {} provided.\n\
            Please provide at least 2 implementations separated by '--'.\n\
            Example: {} -- impl1 -- impl2",
            programs.len(),
            std::env::args()
                .next()
                .unwrap_or_else(|| "differential_harness".to_string())
        ));
    }

    // Determine seeds directory (use provided path or default to ./seeds)
    let seeds_dir = cli.seeds_dir.unwrap_or_else(|| PathBuf::from("./seeds"));

    // Validate test file if provided
    let test_file = if let Some(path) = cli.test_file {
        if !path.exists() {
            return Err(format!("Test file not found: {}", path.display()));
        }
        eprintln!("Test mode: Will test file {} and exit", path.display());
        Some(path)
    } else {
        None
    };

    // Generate unique StatsD tag if not provided
    let statsd_tag = cli.statsd_tag.unwrap_or_else(|| match &format_config {
        Some(FormatConfig::Asn1(config)) => {
            format!("{}_{}", config.type_name, config.codec)
        }
        Some(FormatConfig::Protobuf(config)) => {
            format!("protobuf_{}", config.message_name)
        }
        None => {
            use std::time::{SystemTime, UNIX_EPOCH};
            let timestamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs();
            format!("fuzzer-{}", timestamp)
        }
    });

    let parsed_config = ParsedConfig {
        programs,
        format_config,
        seeds_dir,
        test_file,
        debug: cli.debug,
        statsd_host: cli.statsd_host,
        statsd_port: cli.statsd_port,
        statsd_tag,
        max_executions: cli.max_executions,
        max_time_secs: cli.max_time_secs,
        max_restart_attempts: cli.max_restart_attempts,
        check_round_trip: cli.check_round_trip,
        skip_semantic_equivalent: cli.skip_semantic_equivalent,
        disable_custom_mutator: cli.disable_custom_mutator,
        disable_differential_feedback: cli.disable_differential_feedback,
    };

    if parsed_config.test_file.is_none() {
        eprintln!(
            "Crashes will be saved to: {}",
            parsed_config.crashes_dir().display()
        );
    }

    Ok(parsed_config)
}
