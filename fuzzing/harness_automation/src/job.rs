use crate::config::EncodingRule;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::PathBuf;

/// Format-specific configuration for a fuzzing job
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum JobFormat {
    /// ASN.1 format with a specific encoding rule
    Asn1 { encoding: EncodingRule },
    /// Protobuf format with a descriptor file for structure-aware mutations
    Protobuf { descriptor_path: PathBuf },
}

impl fmt::Display for JobFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JobFormat::Asn1 { encoding } => write!(f, "{}", encoding),
            JobFormat::Protobuf { .. } => write!(f, "protobuf"),
        }
    }
}

/// Represents a single fuzzing job (type + format combination)
#[derive(Debug, Clone)]
pub struct FuzzJob {
    /// Type name (ASN.1 type or Protobuf message)
    pub type_name: String,
    /// Format-specific configuration
    pub format: JobFormat,
    /// Paths to secondary binaries
    pub secondary_paths: Vec<PathBuf>,
    /// Maximum executions without new feedback before stopping
    pub max_executions: u64,
    /// Path to the fuzzer binary
    pub fuzzer_path: PathBuf,
    /// Path to seeds directory
    pub seeds_dir: PathBuf,
    /// Maximum number of times to restart a crashed secondary process
    pub max_restart_attempts: u32,
    /// Maximum wall-clock time in seconds before stopping
    pub max_time_secs: u64,
    /// Whether to disable the custom mutator (havoc-only baseline mode)
    pub disable_custom_mutator: bool,
    /// Whether to disable differential result feedback
    pub disable_differential_feedback: bool,
}

impl fmt::Display for FuzzJob {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.type_name, self.format)
    }
}

/// Status of a fuzzing job
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobStatus {
    Pending,
    Running,
    Completed,
    Failed(String),
}

impl fmt::Display for JobStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JobStatus::Pending => write!(f, "Pending"),
            JobStatus::Running => write!(f, "Running"),
            JobStatus::Completed => write!(f, "Completed (execution limit reached)"),
            JobStatus::Failed(msg) => write!(f, "Failed: {}", msg),
        }
    }
}

#[derive(Debug, Clone)]
pub struct JobResult {
    pub job: FuzzJob,
    pub status: JobStatus,
    pub duration_seconds: u64,
}

impl FuzzJob {
    /// Create a new ASN.1 fuzzing job
    pub fn new_asn1(
        type_name: String,
        encoding: EncodingRule,
        secondary_paths: Vec<PathBuf>,
        max_executions: u64,
        fuzzer_path: PathBuf,
        seeds_dir: PathBuf,
        max_restart_attempts: u32,
        max_time_secs: u64,
        disable_custom_mutator: bool,
        disable_differential_feedback: bool,
    ) -> Self {
        Self {
            type_name,
            format: JobFormat::Asn1 { encoding },
            secondary_paths,
            max_executions,
            fuzzer_path,
            seeds_dir,
            max_restart_attempts,
            max_time_secs,
            disable_custom_mutator,
            disable_differential_feedback,
        }
    }

    /// Create a new Protobuf fuzzing job
    pub fn new_protobuf(
        message_name: String,
        descriptor_path: PathBuf,
        secondary_paths: Vec<PathBuf>,
        max_executions: u64,
        fuzzer_path: PathBuf,
        seeds_dir: PathBuf,
        max_restart_attempts: u32,
        max_time_secs: u64,
        disable_custom_mutator: bool,
        disable_differential_feedback: bool,
    ) -> Self {
        Self {
            type_name: message_name,
            format: JobFormat::Protobuf { descriptor_path },
            secondary_paths,
            max_executions,
            fuzzer_path,
            seeds_dir,
            max_restart_attempts,
            max_time_secs,
            disable_custom_mutator,
            disable_differential_feedback,
        }
    }

    /// Get the job format tag for identification (used in JobId)
    pub fn format_tag(&self) -> String {
        self.format.to_string()
    }

    /// Build command-line arguments for the fuzzer
    pub fn build_command_args(&self) -> Vec<String> {
        let mut args = Vec::new();

        // Add format-specific arguments
        match &self.format {
            JobFormat::Asn1 { encoding } => {
                args.push("--asn1-type".to_string());
                args.push(self.type_name.clone());
                args.push("--codec".to_string());
                args.push(encoding.to_string());
            }
            JobFormat::Protobuf { descriptor_path } => {
                args.push("--protobuf-message".to_string());
                args.push(self.type_name.clone());
                args.push("--protobuf-descriptor".to_string());
                args.push(descriptor_path.to_string_lossy().to_string());
            }
        }

        // Add max executions
        args.push("--max-executions".to_string());
        args.push(self.max_executions.to_string());

        // Add max restart attempts
        args.push("--max-restart-attempts".to_string());
        args.push(self.max_restart_attempts.to_string());

        // Add max wall-clock time
        args.push("--max-time-secs".to_string());
        args.push(self.max_time_secs.to_string());

        // Add seeds directory
        args.push("--seeds-dir".to_string());
        args.push(self.seeds_dir.to_string_lossy().to_string());

        // Add disable custom mutator flag if set
        if self.disable_custom_mutator {
            args.push("--disable-custom-mutator".to_string());
        }

        // Add disable differential feedback flag if set
        if self.disable_differential_feedback {
            args.push("--disable-differential-feedback".to_string());
        }

        // Add separator before programs (required by clap's last=true)
        args.push("--".to_string());

        // Add secondary paths separated by "--"
        // Note: secondary_paths may contain paths with CLI arguments (e.g., "python script.py arg1 arg2")
        // These need to be split into separate arguments for proper shell parsing
        for (i, path) in self.secondary_paths.iter().enumerate() {
            if i > 0 {
                args.push("--".to_string());
            }
            // Split the path by whitespace to separate executable and arguments
            let path_str = path.to_string_lossy();
            for part in path_str.split_whitespace() {
                args.push(part.to_string());
            }
        }

        args
    }
}
