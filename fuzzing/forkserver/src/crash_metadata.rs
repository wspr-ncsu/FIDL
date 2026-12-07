use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::fs::OpenOptions;
use std::hash::{Hash, Hasher};
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

pub const CRASH_METADATA_CSV: &str = "crash_metadata.csv";

/// Coarse mismatch kind shared by crash reporting and differential-pattern feedback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MismatchCategory {
    None,
    DecodeDisagreement,
    LengthMismatch,
    ContentMismatch,
    RoundTripMismatch,
    ProcessCrash,
    Timeout,
}

impl MismatchCategory {
    /// Snake_case label for CSV/reports (`None` is `"none"`).
    pub fn as_report_label(self) -> &'static str {
        match self {
            MismatchCategory::None => "none",
            MismatchCategory::DecodeDisagreement => "decode_disagreement",
            MismatchCategory::LengthMismatch => "length_mismatch",
            MismatchCategory::ContentMismatch => "content_mismatch",
            MismatchCategory::RoundTripMismatch => "round_trip_mismatch",
            MismatchCategory::ProcessCrash => "process_crash",
            MismatchCategory::Timeout => "timeout",
        }
    }
}

/// Mutation information for tracking which strategies led to a differential
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MutationInfo {
    /// Bandit arm IDs used in the mutation pipeline
    pub arm_ids: Vec<usize>,
    /// Human-readable strategy names
    pub strategy_names: Vec<String>,
    /// Original input bytes before mutation (from corpus)
    pub original_input: Option<Vec<u8>>,
}

/// Shared state for mutation info between mutator and executor
pub type SharedMutationInfo = Arc<Mutex<MutationInfo>>;

/// Create new shared mutation info
pub fn create_shared_mutation_info() -> SharedMutationInfo {
    Arc::new(Mutex::new(MutationInfo::default()))
}

/// Decoded output bytes for a secondary that successfully decoded
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SecondaryDecodedOutput {
    pub implementation: String,
    pub decoded_bytes: Vec<u8>,
}

/// Enhanced crash metadata that includes classification information
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct CrashMetadata {
    /// LibAFL's original metadata (for compatibility)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub libafl_metadata: Option<serde_json::Value>,

    /// Detailed crash classification
    pub crash_classification: CrashClassification,

    /// Type name (ASN.1 type or Protobuf message) when available
    #[serde(skip_serializing_if = "Option::is_none")]
    pub type_name: Option<String>,

    /// When this crash was discovered
    pub timestamp: SystemTime,

    /// Number of fuzzing iterations when crash was found
    pub execution_count: u64,

    /// Hash of the input that caused the crash
    pub input_hash: String,

    /// Size of the input in bytes
    pub input_size: usize,

    /// Original input bytes that triggered the crash
    pub input_bytes: Vec<u8>,

    /// Decoded outputs from successful secondary implementations
    pub decoded_outputs: Vec<SecondaryDecodedOutput>,

    /// Bandit arm IDs that produced this input
    pub mutation_arm_ids: Vec<usize>,

    /// Human-readable strategy names
    pub mutation_strategy_names: Vec<String>,

    /// Original corpus input before mutation (if available)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub original_input: Option<Vec<u8>>,
}

/// Classification of different types of crashes/mismatches
#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CrashClassification {
    /// Some implementations succeeded decode, others failed
    DecodeDisagreement {
        failed_impls: Vec<String>,
        succeeded_impls: Vec<String>,
        /// Hash of the pattern (which impls fail vs succeed)
        pattern_hash: u64,
    },
    /// All implementations decoded successfully but produced different output lengths
    LengthMismatch {
        /// (implementation_name, output_length)
        impl_sizes: Vec<(String, usize)>,
    },
    /// All implementations decoded and produced same-length outputs with different content
    ContentMismatch {
        /// Index of first byte that differs
        first_diff_byte: usize,
        /// Which implementations had outputs (even if content differs)
        impls: Vec<String>,
        /// (implementation_name, output_bytes) - may be truncated for large outputs
        #[serde(skip_serializing_if = "Option::is_none")]
        impl_outputs: Option<Vec<(String, Vec<u8>)>>,
    },
    /// A secondary process crashed (SIGSEGV, SIGABRT, etc.)
    ProcessCrash {
        crashed_impl: String,
        signal: Option<i32>,
        asan_hash: Option<u64>,
        stderr_output: String,
    },
    /// A secondary process timed out
    Timeout { hung_impl: String, timeout_ms: u64 },
    /// Re-encoded output differs from original input (round-trip inconsistency)
    RoundTripMismatch {
        /// Implementations whose re-encoded output differs from original
        differing_impls: Vec<String>,
        /// Index of first byte that differs from original
        first_diff_byte: Option<usize>,
    },
}

impl CrashClassification {
    pub fn mismatch_category(&self) -> MismatchCategory {
        match self {
            CrashClassification::DecodeDisagreement { .. } => MismatchCategory::DecodeDisagreement,
            CrashClassification::LengthMismatch { .. } => MismatchCategory::LengthMismatch,
            CrashClassification::ContentMismatch { .. } => MismatchCategory::ContentMismatch,
            CrashClassification::ProcessCrash { .. } => MismatchCategory::ProcessCrash,
            CrashClassification::Timeout { .. } => MismatchCategory::Timeout,
            CrashClassification::RoundTripMismatch { .. } => MismatchCategory::RoundTripMismatch,
        }
    }

    /// Calculate a pattern hash for grouping similar crashes
    /// For decode disagreement, this is based on which implementations succeed/fail
    /// For other types, uses the type discriminant
    pub fn pattern_hash(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        match self {
            CrashClassification::DecodeDisagreement { pattern_hash, .. } => *pattern_hash,
            CrashClassification::LengthMismatch { impl_sizes } => {
                // Hash based on which implementations produced which sizes
                "LengthMismatch".hash(&mut hasher);
                for (impl_name, size) in impl_sizes {
                    impl_name.hash(&mut hasher);
                    size.hash(&mut hasher);
                }
                hasher.finish()
            }
            CrashClassification::ContentMismatch {
                first_diff_byte,
                impls,
                ..
            } => {
                "ContentMismatch".hash(&mut hasher);
                first_diff_byte.hash(&mut hasher);
                for impl_name in impls {
                    impl_name.hash(&mut hasher);
                }
                hasher.finish()
            }
            CrashClassification::ProcessCrash { crashed_impl, .. } => {
                "ProcessCrash".hash(&mut hasher);
                crashed_impl.hash(&mut hasher);
                hasher.finish()
            }
            CrashClassification::Timeout { hung_impl, .. } => {
                "Timeout".hash(&mut hasher);
                hung_impl.hash(&mut hasher);
                hasher.finish()
            }
            CrashClassification::RoundTripMismatch {
                differing_impls,
                first_diff_byte,
            } => {
                "RoundTripMismatch".hash(&mut hasher);
                for impl_name in differing_impls {
                    impl_name.hash(&mut hasher);
                }
                first_diff_byte.hash(&mut hasher);
                hasher.finish()
            }
        }
    }

    /// Get a human-readable category name
    pub fn category_name(&self) -> &'static str {
        self.mismatch_category().as_report_label()
    }

    /// Get a short description of the crash
    pub fn description(&self) -> String {
        match self {
            CrashClassification::DecodeDisagreement {
                failed_impls,
                succeeded_impls,
                ..
            } => {
                format!(
                    "{}/{} impls succeeded, {} failed: {}",
                    succeeded_impls.len(),
                    succeeded_impls.len() + failed_impls.len(),
                    failed_impls.len(),
                    failed_impls.join(", ")
                )
            }
            CrashClassification::LengthMismatch { impl_sizes } => {
                let sizes: Vec<String> = impl_sizes
                    .iter()
                    .map(|(name, size)| format!("{}:{}B", name, size))
                    .collect();
                format!("Output size mismatch: {}", sizes.join(", "))
            }
            CrashClassification::ContentMismatch {
                first_diff_byte,
                impls,
                ..
            } => {
                format!(
                    "Content differs at byte {} ({})",
                    first_diff_byte,
                    impls.join(", ")
                )
            }
            CrashClassification::ProcessCrash {
                crashed_impl,
                signal,
                ..
            } => {
                if let Some(sig) = signal {
                    format!("{} crashed (signal {})", crashed_impl, sig)
                } else {
                    format!("{} crashed", crashed_impl)
                }
            }
            CrashClassification::Timeout {
                hung_impl,
                timeout_ms,
            } => {
                format!("{} timed out after {}ms", hung_impl, timeout_ms)
            }
            CrashClassification::RoundTripMismatch {
                differing_impls,
                first_diff_byte,
            } => {
                let impls_str = differing_impls.join(", ");
                if let Some(byte_idx) = first_diff_byte {
                    format!("Round-trip mismatch at byte {} ({})", byte_idx, impls_str)
                } else {
                    format!("Round-trip mismatch ({})", impls_str)
                }
            }
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct CrashMetadataCsvRow {
    pub input_hash: String,
    pub timestamp: String,
    pub execution_count: u64,
    pub input_size: usize,
    pub crash_category: String,
    pub crash_description: String,
    pub crash_classification_json: String,
    pub type_name: Option<String>,
    pub input_hex: String,
    pub decoded_outputs_json: String,
    pub libafl_metadata_json: Option<String>,
    /// JSON array of bandit arm IDs
    pub mutation_arm_ids_json: String,
    /// JSON array of strategy names
    pub mutation_strategy_names_json: String,
    /// Hex-encoded original input before mutation
    pub original_input_hex: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
struct DecodedOutputCsv {
    implementation: String,
    decoded_hex: String,
}

impl CrashMetadata {
    /// Create new crash metadata
    pub fn new(
        crash_classification: CrashClassification,
        execution_count: u64,
        input_hash: String,
        input_size: usize,
        type_name: Option<String>,
        input_bytes: Vec<u8>,
        decoded_outputs: Vec<SecondaryDecodedOutput>,
        mutation_info: MutationInfo,
    ) -> Self {
        Self {
            libafl_metadata: None,
            crash_classification,
            type_name,
            timestamp: SystemTime::now(),
            execution_count,
            input_hash,
            input_size,
            input_bytes,
            decoded_outputs,
            mutation_arm_ids: mutation_info.arm_ids,
            mutation_strategy_names: mutation_info.strategy_names,
            original_input: mutation_info.original_input,
        }
    }

    /// Save metadata to a CSV file (append a new row)
    pub fn save_to_file(&self, path: &std::path::Path) -> std::io::Result<()> {
        let file_has_data = path
            .metadata()
            .map(|metadata| metadata.len() > 0)
            .unwrap_or(false);
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        let mut writer = csv::WriterBuilder::new()
            .has_headers(!file_has_data)
            .from_writer(file);
        let row = self.to_csv_row()?;
        writer
            .serialize(row)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        writer
            .flush()
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
        Ok(())
    }

    fn to_csv_row(&self) -> io::Result<CrashMetadataCsvRow> {
        let decoded_outputs: Vec<DecodedOutputCsv> = self
            .decoded_outputs
            .iter()
            .map(|output| DecodedOutputCsv {
                implementation: output.implementation.clone(),
                decoded_hex: bytes_to_hex(&output.decoded_bytes),
            })
            .collect();
        let decoded_outputs_json = serde_json::to_string(&decoded_outputs)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let crash_classification_json = serde_json::to_string(&self.crash_classification)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let libafl_metadata_json = match &self.libafl_metadata {
            Some(value) => Some(
                serde_json::to_string(value)
                    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?,
            ),
            None => None,
        };
        let mutation_arm_ids_json = serde_json::to_string(&self.mutation_arm_ids)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let mutation_strategy_names_json = serde_json::to_string(&self.mutation_strategy_names)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let original_input_hex = self
            .original_input
            .as_ref()
            .map(|bytes| bytes_to_hex(bytes));

        Ok(CrashMetadataCsvRow {
            input_hash: self.input_hash.clone(),
            timestamp: system_time_to_rfc3339(self.timestamp),
            execution_count: self.execution_count,
            input_size: self.input_size,
            crash_category: self.crash_classification.category_name().to_string(),
            crash_description: self.crash_classification.description(),
            crash_classification_json,
            type_name: self.type_name.clone(),
            input_hex: bytes_to_hex(&self.input_bytes),
            decoded_outputs_json,
            libafl_metadata_json,
            mutation_arm_ids_json,
            mutation_strategy_names_json,
            original_input_hex,
        })
    }
}

pub fn load_csv_rows(path: &std::path::Path) -> io::Result<Vec<CrashMetadataCsvRow>> {
    let file = std::fs::File::open(path)?;
    let mut reader = csv::Reader::from_reader(file);
    let mut rows = Vec::new();
    for result in reader.deserialize() {
        let row: CrashMetadataCsvRow =
            result.map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        rows.push(row);
    }
    Ok(rows)
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

fn system_time_to_rfc3339(time: SystemTime) -> String {
    let duration = time
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_else(|_| std::time::Duration::from_secs(0));
    let timestamp =
        DateTime::<Utc>::from_timestamp(duration.as_secs() as i64, duration.subsec_nanos())
            .unwrap_or_else(|| DateTime::<Utc>::from_timestamp(0, 0).unwrap());
    timestamp.to_rfc3339()
}

/// Shared state for pending crash metadata between executor and main fuzzing loop
/// The executor stores metadata here when a crash is detected, and the main loop
/// saves it to disk only when LibAFL actually saves the crash file
pub type PendingMetadata = Arc<Mutex<Option<(CrashMetadata, PathBuf)>>>;

/// Create a new pending metadata shared state
pub fn create_pending_metadata() -> PendingMetadata {
    Arc::new(Mutex::new(None))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_crash_classification_category() {
        let decode_disagree = CrashClassification::DecodeDisagreement {
            failed_impls: vec!["sec_0".to_string()],
            succeeded_impls: vec!["sec_1".to_string()],
            pattern_hash: 12345,
        };
        assert_eq!(decode_disagree.category_name(), "decode_disagreement");

        let process_crash = CrashClassification::ProcessCrash {
            crashed_impl: "sec_0".to_string(),
            signal: Some(11),
            asan_hash: None,
            stderr_output: String::new(),
        };
        assert_eq!(process_crash.category_name(), "process_crash");
    }

    #[test]
    fn test_pattern_hash_consistency() {
        let crash1 = CrashClassification::DecodeDisagreement {
            failed_impls: vec!["sec_0".to_string()],
            succeeded_impls: vec!["sec_1".to_string()],
            pattern_hash: 12345,
        };
        assert_eq!(crash1.pattern_hash(), 12345);

        let crash2 = CrashClassification::ProcessCrash {
            crashed_impl: "sec_0".to_string(),
            signal: Some(11),
            asan_hash: None,
            stderr_output: "error".to_string(),
        };
        let hash1 = crash2.pattern_hash();
        let hash2 = crash2.pattern_hash();
        assert_eq!(hash1, hash2);
    }
}
