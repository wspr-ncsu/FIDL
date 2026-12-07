use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

/// Global cache for ASN.1 file validation results
/// Maps ASN.1 file path to whether asn1tools can load it
static ASN1_FILE_VALIDATION_CACHE: Mutex<Option<HashMap<PathBuf, bool>>> = Mutex::new(None);

/// Configuration for the fuzzing harness automation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub fuzzing: FuzzingConfig,
    pub secondaries: Vec<Secondary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FuzzingConfig {
    /// Maximum executions without new feedback before stopping (default: 500000)
    pub max_executions: u64,
    /// Path to the fuzzer binary
    pub fuzzer_path: PathBuf,
    /// Directory containing ASN.1 specification files
    /// Used to resolve the {asn1_file} placeholder in secondary paths
    #[serde(default)]
    pub asn1_specs_dir: Option<PathBuf>,
    /// Path to Python executable for asn1tools validation
    /// Defaults to "python" if not specified
    #[serde(default)]
    pub python_path: Option<PathBuf>,
    /// Path to seeds directory for initial corpus
    /// Defaults to "/data/git/differential_harness/forkserver/seeds" if not specified
    #[serde(default)]
    pub seeds_dir: Option<PathBuf>,
    /// Optional per-encoding ASN.1 seed directories.
    ///
    /// When omitted for an encoding, the directory defaults to
    /// `{seeds_dir}/{encoding}`.
    #[serde(default)]
    pub asn1_seed_dirs: HashMap<EncodingRule, PathBuf>,
    /// Optional shared Protobuf seed directory.
    ///
    /// When omitted, the directory defaults to `{seeds_dir}/protobuf`.
    #[serde(default)]
    pub protobuf_seeds_dir: Option<PathBuf>,
    /// Maximum number of times to restart a crashed secondary process (default: 5)
    #[serde(default = "default_max_restart_attempts")]
    pub max_restart_attempts: u32,
    /// Maximum wall-clock time per job in seconds (default: 129600 = 1.5 days)
    #[serde(default = "default_max_time_secs")]
    pub max_time_secs: u64,
    /// Disable structure-aware custom mutator (use havoc-only for baseline comparison)
    #[serde(default)]
    pub disable_custom_mutator: bool,
    /// Disable differential result feedback as a fuzzer interestingness signal
    #[serde(default)]
    pub disable_differential_feedback: bool,
    /// Directory containing Protobuf `.proto` specification files
    /// Used to discover Protobuf message types and compile `.desc` files
    #[serde(default)]
    pub protobuf_specs_dir: Option<PathBuf>,
}

fn default_max_restart_attempts() -> u32 {
    5
}

fn default_max_time_secs() -> u64 {
    129600
}

fn root_uper_seed_files(root: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut seeds = Vec::new();
    if !root.exists() {
        return Ok(seeds);
    }

    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("uper") {
            seeds.push(path);
        }
    }
    seeds.sort();
    Ok(seeds)
}

fn seed_dir_has_input(seed_dir: &Path) -> std::io::Result<bool> {
    if !seed_dir.exists() {
        return Ok(false);
    }

    for entry in fs::read_dir(seed_dir)? {
        let path = entry?.path();
        if !path.is_file() {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if !file_name.ends_with(".metadata") {
            return Ok(true);
        }
    }

    Ok(false)
}

fn direct_seed_files(seed_dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut seeds = Vec::new();
    if !seed_dir.exists() {
        return Ok(seeds);
    }

    for entry in fs::read_dir(seed_dir)? {
        let path = entry?.path();
        if !path.is_file() {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if !file_name.ends_with(".metadata") {
            seeds.push(path);
        }
    }
    seeds.sort();
    Ok(seeds)
}

/// Format type for a secondary implementation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SecondaryFormat {
    Asn1,
    Protobuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeedCorpusKind {
    CustomMutator,
    Havoc,
}

impl SeedCorpusKind {
    pub const fn all() -> [Self; 2] {
        [Self::CustomMutator, Self::Havoc]
    }

    pub const fn directory_component(self) -> &'static str {
        match self {
            Self::CustomMutator => "custom",
            Self::Havoc => "havoc",
        }
    }
}

fn default_format() -> SecondaryFormat {
    SecondaryFormat::Asn1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Secondary {
    /// Name of the implementation
    pub name: String,
    /// Path template for the secondary binary
    /// Supports placeholders: {type}, {encoding} (ASN.1), {asn1_file}
    pub path: String,
    /// Encoding rules supported by this secondary (ASN.1 only)
    /// Required for ASN.1 secondaries, ignored for Protobuf
    #[serde(default)]
    pub encodings: Vec<EncodingRule>,
    /// Format type: "asn1" (default) or "protobuf"
    #[serde(default = "default_format")]
    pub format: SecondaryFormat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EncodingRule {
    Uper,
    Ber,
    Der,
    Aper,
    Oer,
    Xer,
    Jer,
}

impl EncodingRule {
    /// Returns all encoding rules in their canonical order
    pub const fn all() -> [EncodingRule; 7] {
        [
            EncodingRule::Uper,
            EncodingRule::Ber,
            EncodingRule::Der,
            EncodingRule::Aper,
            EncodingRule::Oer,
            EncodingRule::Xer,
            EncodingRule::Jer,
        ]
    }
}

impl fmt::Display for EncodingRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EncodingRule::Uper => write!(f, "uper"),
            EncodingRule::Ber => write!(f, "ber"),
            EncodingRule::Der => write!(f, "der"),
            EncodingRule::Aper => write!(f, "aper"),
            EncodingRule::Oer => write!(f, "oer"),
            EncodingRule::Xer => write!(f, "xer"),
            EncodingRule::Jer => write!(f, "jer"),
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            fuzzing: FuzzingConfig {
                max_executions: 500_000,
                fuzzer_path: PathBuf::from("./forkserver/target/release/differential_harness"),
                asn1_specs_dir: None,
                python_path: None,
                seeds_dir: Some(PathBuf::from("../forkserver/seeds")),
                asn1_seed_dirs: HashMap::new(),
                protobuf_seeds_dir: None,
                max_restart_attempts: 5,
                max_time_secs: 129600,
                disable_custom_mutator: false,
                disable_differential_feedback: false,
                protobuf_specs_dir: None,
            },
            secondaries: Vec::new(),
        }
    }
}

impl Config {
    /// Load configuration from a TOML file
    pub fn from_file<P: AsRef<Path>>(path: P) -> Result<Self, Box<dyn std::error::Error>> {
        let content = fs::read_to_string(path.as_ref())
            .map_err(|e| format!("Failed to read configuration file: {}", e))?;
        let config: Config = toml::from_str(&content)
            .map_err(|e| format!("Failed to parse configuration file: {}", e))?;
        Ok(config)
    }

    /// Save configuration to a TOML file
    pub fn to_file<P: AsRef<Path>>(&self, path: P) -> Result<(), Box<dyn std::error::Error>> {
        let content = toml::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize configuration: {}", e))?;
        fs::write(path.as_ref(), content)
            .map_err(|e| format!("Failed to write configuration file: {}", e))?;
        Ok(())
    }

    /// Resolve the root seed directory from config, preserving the legacy
    /// `seeds_dir` setting as the base for format-specific seed pools.
    pub fn seeds_root_dir(&self) -> PathBuf {
        self.fuzzing
            .seeds_dir
            .clone()
            .unwrap_or_else(|| PathBuf::from("../forkserver/seeds"))
    }

    /// Resolve the ASN.1 seed base directory for a specific encoding.
    ///
    /// Explicit `fuzzing.asn1_seed_dirs.<encoding>` entries take precedence.
    /// Otherwise, older configs that only set `fuzzing.seeds_dir` map cleanly to
    /// `{seeds_dir}/{encoding}`.
    pub fn asn1_seed_base_dir_for(&self, encoding: EncodingRule) -> PathBuf {
        self.fuzzing
            .asn1_seed_dirs
            .get(&encoding)
            .cloned()
            .unwrap_or_else(|| self.seeds_root_dir().join(encoding.to_string()))
    }

    /// Resolve the shared Protobuf seed base directory.
    ///
    /// Protobuf has no encoding-specific split; all Protobuf jobs share this one
    /// format-level corpus directory before custom/havoc separation is applied.
    pub fn protobuf_seed_base_dir(&self) -> PathBuf {
        self.fuzzing
            .protobuf_seeds_dir
            .clone()
            .unwrap_or_else(|| self.seeds_root_dir().join("protobuf"))
    }

    /// Return which corpus kind this config will actively use for generated jobs.
    pub fn active_seed_corpus_kind(&self) -> SeedCorpusKind {
        if self.fuzzing.disable_custom_mutator {
            SeedCorpusKind::Havoc
        } else {
            SeedCorpusKind::CustomMutator
        }
    }

    /// Resolve the ASN.1 seed directory for a specific encoding and corpus kind.
    pub fn asn1_seeds_dir_for_corpus(
        &self,
        encoding: EncodingRule,
        corpus_kind: SeedCorpusKind,
    ) -> PathBuf {
        self.asn1_seed_base_dir_for(encoding)
            .join(corpus_kind.directory_component())
    }

    /// Resolve the active ASN.1 seed directory for a specific encoding.
    pub fn asn1_seeds_dir_for(&self, encoding: EncodingRule) -> PathBuf {
        self.asn1_seeds_dir_for_corpus(encoding, self.active_seed_corpus_kind())
    }

    /// Resolve the Protobuf seed directory for a specific corpus kind.
    pub fn protobuf_seeds_dir_for_corpus(&self, corpus_kind: SeedCorpusKind) -> PathBuf {
        self.protobuf_seed_base_dir()
            .join(corpus_kind.directory_component())
    }

    /// Resolve the active shared Protobuf seed directory.
    pub fn protobuf_seeds_dir(&self) -> PathBuf {
        self.protobuf_seeds_dir_for_corpus(self.active_seed_corpus_kind())
    }

    /// Resolve the seeds directory to pass to a job by format tag.
    ///
    /// Prefer `asn1_seeds_dir_for` and `protobuf_seeds_dir` in new code.
    pub fn seeds_dir_for(&self, subdir: &str) -> PathBuf {
        match subdir {
            "uper" => self.asn1_seeds_dir_for(EncodingRule::Uper),
            "ber" => self.asn1_seeds_dir_for(EncodingRule::Ber),
            "der" => self.asn1_seeds_dir_for(EncodingRule::Der),
            "aper" => self.asn1_seeds_dir_for(EncodingRule::Aper),
            "oer" => self.asn1_seeds_dir_for(EncodingRule::Oer),
            "xer" => self.asn1_seeds_dir_for(EncodingRule::Xer),
            "jer" => self.asn1_seeds_dir_for(EncodingRule::Jer),
            "protobuf" => self.protobuf_seeds_dir(),
            other => self.seeds_root_dir().join(other),
        }
    }

    /// Ensure enabled ASN.1 seed directories exist and have at least one seed.
    ///
    /// Existing custom/havoc seed directories are left untouched. Empty ASN.1
    /// directories are bootstrapped by copying direct seeds from the
    /// encoding-specific base directory and root `*.uper` seeds, which keeps
    /// legacy repositories with only root UPER fixtures usable after the
    /// per-encoding and per-mutator seed split.
    pub fn prepare_seed_directories(&self) -> Result<(), String> {
        let root = self.seeds_root_dir();
        fs::create_dir_all(&root).map_err(|e| {
            format!(
                "Failed to create root seed directory {}: {}",
                root.display(),
                e
            )
        })?;

        let root_uper_seeds = root_uper_seed_files(&root).map_err(|e| {
            format!(
                "Failed to inspect root seed directory {}: {}",
                root.display(),
                e
            )
        })?;

        for encoding in self.get_enabled_encodings() {
            let base_seed_dir = self.asn1_seed_base_dir_for(encoding);
            fs::create_dir_all(&base_seed_dir).map_err(|e| {
                format!(
                    "Failed to create ASN.1 {} seed base directory {}: {}",
                    encoding,
                    base_seed_dir.display(),
                    e
                )
            })?;

            let mut source_seeds = direct_seed_files(&base_seed_dir).map_err(|e| {
                format!(
                    "Failed to inspect ASN.1 {} seed base directory {}: {}",
                    encoding,
                    base_seed_dir.display(),
                    e
                )
            })?;
            source_seeds.extend(root_uper_seeds.iter().cloned());
            source_seeds.sort();
            source_seeds.dedup();

            for corpus_kind in SeedCorpusKind::all() {
                let seed_dir = self.asn1_seeds_dir_for_corpus(encoding, corpus_kind);
                fs::create_dir_all(&seed_dir).map_err(|e| {
                    format!(
                        "Failed to create ASN.1 {} {} seed directory {}: {}",
                        encoding,
                        corpus_kind.directory_component(),
                        seed_dir.display(),
                        e
                    )
                })?;

                if seed_dir_has_input(&seed_dir).map_err(|e| {
                    format!(
                        "Failed to inspect ASN.1 {} {} seed directory {}: {}",
                        encoding,
                        corpus_kind.directory_component(),
                        seed_dir.display(),
                        e
                    )
                })? {
                    continue;
                }

                if source_seeds.is_empty() {
                    return Err(format!(
                        "ASN.1 {} {} seed directory {} is empty and no seed files were found in {} or root *.uper seeds in {}",
                        encoding,
                        corpus_kind.directory_component(),
                        seed_dir.display(),
                        base_seed_dir.display(),
                        root.display()
                    ));
                }

                for source in &source_seeds {
                    let Some(file_name) = source.file_name() else {
                        continue;
                    };
                    let destination = seed_dir.join(file_name);
                    if destination.exists() {
                        continue;
                    }
                    fs::copy(source, &destination).map_err(|e| {
                        format!(
                            "Failed to copy seed {} to {}: {}",
                            source.display(),
                            destination.display(),
                            e
                        )
                    })?;
                }
            }
        }

        if self
            .secondaries
            .iter()
            .any(|s| s.format == SecondaryFormat::Protobuf)
        {
            let protobuf_base_dir = self.protobuf_seed_base_dir();
            for corpus_kind in SeedCorpusKind::all() {
                let protobuf_dir = protobuf_base_dir.join(corpus_kind.directory_component());
                fs::create_dir_all(&protobuf_dir).map_err(|e| {
                    format!(
                        "Failed to create Protobuf {} seed directory {}: {}",
                        corpus_kind.directory_component(),
                        protobuf_dir.display(),
                        e
                    )
                })?;
            }
        }

        Ok(())
    }

    /// Get all encoding rules supported by at least one ASN.1 secondary
    /// Returns unique encodings sorted by their definition order
    pub fn get_enabled_encodings(&self) -> Vec<EncodingRule> {
        let mut encodings = HashSet::new();

        // Collect all unique encodings from ASN.1 secondaries only
        for secondary in &self.secondaries {
            if secondary.format == SecondaryFormat::Asn1 {
                for encoding in &secondary.encodings {
                    encodings.insert(*encoding);
                }
            }
        }

        // Return in consistent order
        EncodingRule::all()
            .iter()
            .filter(|enc| encodings.contains(enc))
            .copied()
            .collect()
    }

    /// Find the ASN.1 specification file that contains the definition for a given type
    /// Searches all .asn1 files in the asn1_specs_dir for a line matching "TypeName ::="
    ///
    /// The asn1_identifier parameter is the ASN.1 type identifier (e.g., "WLAN-Name-r16").
    /// This is the identifier as it appears in the ASN.1 specification files.
    ///
    /// Returns the full path to the file if found, None otherwise
    pub fn find_asn1_file_for_type(&self, asn1_identifier: &str) -> Option<PathBuf> {
        let specs_dir = self.fuzzing.asn1_specs_dir.as_ref()?;

        if !specs_dir.exists() || !specs_dir.is_dir() {
            panic!(
                "ASN.1 specs directory does not exist or is not a directory: {}",
                specs_dir.display()
            );
        }

        log::debug!("Looking for ASN.1 type definition: '{}'", asn1_identifier);

        // Build the pattern to search for: "TypeName ::="
        // We look for the type name at the start of a line (or after whitespace)
        let pattern = format!("{} ::=", asn1_identifier);

        // Iterate through all .asn1 files in the directory
        let entries = match fs::read_dir(specs_dir) {
            Ok(entries) => entries,
            Err(e) => {
                panic!("Failed to read ASN.1 specs directory: {}", e);
            }
        };

        for entry in entries.flatten() {
            let path = entry.path();

            // Only process .asn1 files
            if path.extension().and_then(|s| s.to_str()) != Some("asn1") {
                continue;
            }

            // Read file contents and search for the pattern
            if let Ok(content) = fs::read_to_string(&path) {
                // Check if any line contains the type definition
                // The pattern "TypeName ::=" should appear at the start of a definition
                for line in content.lines() {
                    let trimmed = line.trim();
                    if trimmed.starts_with(&pattern) {
                        log::debug!(
                            "Found type '{}' in file: {}",
                            asn1_identifier,
                            path.display()
                        );
                        return Some(path);
                    }
                }
            }
        }

        log::debug!(
            "Could not find ASN.1 file containing type '{}' in {} (may be a nested/field type)",
            asn1_identifier,
            specs_dir.display()
        );
        None
    }

    /// Check if a type is a top-level ASN.1 type (has a standalone definition in spec files)
    /// Returns true if the type has a "TypeName ::=" definition, false if it's a nested/field type
    pub fn is_top_level_type(&self, asn1_identifier: &str) -> bool {
        // Anonymous types are always nested types generated by rasn
        if asn1_identifier.starts_with("Anonymous") {
            return false;
        }

        // Check if we can find a definition in the spec files
        self.find_asn1_file_for_type(asn1_identifier).is_some()
    }

    /// Log a summary of ASN.1 file validation results
    /// This should be called after job analysis to show which spec files are valid/invalid
    pub fn log_asn1_validation_summary(&self) {
        let cache = ASN1_FILE_VALIDATION_CACHE.lock().unwrap();
        if let Some(ref map) = *cache {
            if map.is_empty() {
                return;
            }

            let valid_count = map.values().filter(|&&v| v).count();
            let invalid_count = map.values().filter(|&&v| !v).count();

            log::info!(
                "ASN.1 file validation summary: {} valid, {} invalid for asn1tools",
                valid_count,
                invalid_count
            );

            // Log which files are invalid
            for (path, &is_valid) in map.iter() {
                if !is_valid {
                    log::info!(
                        "  - {} cannot be loaded by asn1tools (types from this file excluded)",
                        path.display()
                    );
                }
            }
        }
    }

    /// Validate that asn1tools can load a specific ASN.1 specification file
    /// Returns true if the file can be loaded, false otherwise
    /// Results are cached to avoid repeated validation of the same file
    pub fn validate_asn1_file_for_asn1tools(&self, asn1_file: &Path) -> bool {
        // Check cache first
        {
            let cache = ASN1_FILE_VALIDATION_CACHE.lock().unwrap();
            if let Some(ref map) = *cache {
                if let Some(&result) = map.get(asn1_file) {
                    log::debug!(
                        "Using cached asn1tools validation for {}: {}",
                        asn1_file.display(),
                        if result { "OK" } else { "FAILED" }
                    );
                    return result;
                }
            }
        }

        // Get Python path from config or use default
        let python_path = self
            .fuzzing
            .python_path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| "python".to_string());

        // Run Python to test if asn1tools can load the file
        let test_script = format!(
            "import asn1tools; asn1tools.compile_files('{}')",
            asn1_file.display()
        );

        log::debug!(
            "Validating ASN.1 file for asn1tools: {}",
            asn1_file.display()
        );

        let output = Command::new(&python_path)
            .arg("-c")
            .arg(&test_script)
            .output();

        let is_valid = match output {
            Ok(output) => {
                if output.status.success() {
                    log::debug!("asn1tools can load: {}", asn1_file.display());
                    true
                } else {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    log::warn!(
                        "asn1tools cannot load {}: {}",
                        asn1_file.display(),
                        stderr.lines().next().unwrap_or("unknown error")
                    );
                    false
                }
            }
            Err(e) => {
                log::warn!("Failed to run Python for asn1tools validation: {}", e);
                false
            }
        };

        // Update cache
        {
            let mut cache = ASN1_FILE_VALIDATION_CACHE.lock().unwrap();
            if cache.is_none() {
                *cache = Some(HashMap::new());
            }
            if let Some(ref mut map) = *cache {
                map.insert(asn1_file.to_path_buf(), is_valid);
            }
        }

        is_valid
    }

    /// Check if the executable exists in a resolved path string
    /// Extracts the first argument (executable) and checks if it exists on the filesystem
    /// Returns true if the executable exists, false otherwise
    fn executable_exists(resolved_path: &str) -> bool {
        // Extract just the executable path (first argument before any spaces)
        // This handles cases like "python /path/to/script.py args..."
        let executable = resolved_path
            .split_whitespace()
            .next()
            .unwrap_or(resolved_path);

        // Check if the executable exists
        Path::new(executable).exists()
    }

    /// Resolve secondary binary paths for a Protobuf message type.
    ///
    /// Replaces `{type}` in the path template (using only the simple message name,
    /// stripping any package/nesting prefix) and returns paths that exist on disk.
    /// Types whose binaries don't exist (e.g. nested messages) are silently skipped.
    pub fn resolve_protobuf_secondary_paths(&self, message_name: &str) -> Vec<PathBuf> {
        // Strip all package/nesting prefixes: "pkg.Outer.Inner" → "Inner"
        let short_name = message_name
            .rsplit_once('.')
            .map(|(_, name)| name)
            .unwrap_or(message_name);

        self.secondaries
            .iter()
            .filter(|sec| sec.format == SecondaryFormat::Protobuf)
            .filter_map(|sec| {
                let resolved_path = sec.path.replace("{type}", short_name);

                let path_to_check = match resolved_path.split_once(' ') {
                    Some((first, rest)) => {
                        if first == "python" {
                            rest.split_whitespace().next().unwrap_or(rest)
                        } else {
                            first
                        }
                    }
                    None => resolved_path.as_str(),
                };

                if Self::executable_exists(path_to_check) {
                    Some(PathBuf::from(resolved_path))
                } else {
                    None
                }
            })
            .collect()
    }

    /// Get all Protobuf secondaries
    pub fn get_protobuf_secondaries(&self) -> Vec<&Secondary> {
        self.secondaries
            .iter()
            .filter(|s| s.format == SecondaryFormat::Protobuf)
            .collect()
    }

    /// Resolve secondary binary paths for a given type and encoding (ASN.1)
    /// Only returns paths that actually exist on the filesystem
    /// Filters to only ASN.1 secondaries that support the given encoding
    pub fn resolve_secondary_paths(&self, type_name: &str, encoding: EncodingRule) -> Vec<PathBuf> {
        // Pre-compute the ASN.1 file path for this type (if needed)
        let asn1_file = self.find_asn1_file_for_type(type_name);
        let asn1_file_str = asn1_file
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();

        self.secondaries
            .iter()
            // Filter to only secondaries that support this encoding
            .filter(|sec| sec.encodings.contains(&encoding))
            .filter_map(|sec| {
                // Check if this secondary uses the {asn1_file} placeholder
                if sec.path.contains("{asn1_file}") {
                    if asn1_file.is_none() {
                        panic!(
                            "Secondary '{}' requires an ASN.1 file for type '{}', but the file could not be found. \
                            Please ensure the ASN.1 file exists in one of the configured asn1_paths.",
                            sec.name,
                            type_name
                        );
                    }

                    // For asn1tools secondary, validate that the ASN.1 file can be loaded
                    if sec.name == "asn1tools" {
                        if let Some(ref asn1_path) = asn1_file {
                            if !self.validate_asn1_file_for_asn1tools(asn1_path) {
                                log::debug!(
                                    "Skipping secondary '{}' for type '{}': asn1tools cannot load {}",
                                    sec.name,
                                    type_name,
                                    asn1_path.display()
                                );
                                return None;
                            }
                        }
                    }
                }

                // For asn1c, convert hyphens to underscores in type name
                // (C identifiers don't allow hyphens, so asn1c always converts them)
                let type_for_path = if sec.name == "asn1c" || sec.name == "asn1scc" {
                    type_name.replace('-', "_")
                } else {
                    type_name.to_string()
                };

                // Resolve path template with type, encoding, and asn1_file
                let resolved_path = sec
                    .path
                    .replace("{type}", &type_for_path)
                    .replace("{encoding}", &encoding.to_string())
                    .replace("{asn1_file}", &asn1_file_str);

                // Split by first space - first part is executable path, rest is CLI arguments
                let path_to_check = match resolved_path.split_once(' ') {
                    Some((first, rest)) => {
                        // If first argument is "python", check the second argument (script path) for existence
                        if first == "python" {
                            // Extract the script path (second argument) from the rest
                            rest.split_whitespace().next().unwrap_or(rest)
                        } else {
                            // Otherwise, check the first argument (executable path)
                            first
                        }
                    }
                    None => resolved_path.as_str(),
                };

                // Only check if the executable/script exists
                if Self::executable_exists(path_to_check) {
                    Some(PathBuf::from(resolved_path))
                } else {
                    None
                }
            })
            .collect()
    }

    /// Validate configuration and log warnings for potential issues
    /// Checks if secondaries that declare support for an encoding actually have binaries for any type
    pub fn validate(&self, types: &[String]) {
        // Validate asn1_specs_dir if any secondary uses {asn1_file} placeholder
        let uses_asn1_file = self
            .secondaries
            .iter()
            .any(|s| s.path.contains("{asn1_file}"));
        if uses_asn1_file {
            match &self.fuzzing.asn1_specs_dir {
                None => {
                    panic!(
                        "Some secondaries use {{asn1_file}} placeholder but asn1_specs_dir is not configured"
                    );
                }
                Some(dir) if !dir.exists() => {
                    panic!("asn1_specs_dir '{}' does not exist", dir.display());
                }
                _ => {}
            }
        }

        for secondary in &self.secondaries {
            for encoding in &secondary.encodings {
                // Check if at least one type has a binary for this secondary+encoding
                let has_any_binary = types.iter().any(|type_name| {
                    // Get ASN.1 file for this type if needed
                    let asn1_file = self.find_asn1_file_for_type(type_name);
                    let asn1_file_str = asn1_file
                        .as_ref()
                        .map(|p| p.to_string_lossy().into_owned())
                        .unwrap_or_default();

                    // Skip if secondary needs asn1_file but we couldn't find it
                    if secondary.path.contains("{asn1_file}") && asn1_file.is_none() {
                        return false;
                    }

                    // For asn1c, convert hyphens to underscores in type name
                    let type_for_path = if secondary.name == "asn1c" || secondary.name == "asn1scc"
                    {
                        type_name.replace('-', "_")
                    } else {
                        type_name.to_string()
                    };

                    let resolved_path = secondary
                        .path
                        .replace("{type}", &type_for_path)
                        .replace("{encoding}", &encoding.to_string())
                        .replace("{asn1_file}", &asn1_file_str);

                    // Split by first space - if first is "python", check second argument
                    let path_to_check = match resolved_path.split_once(' ') {
                        Some((first, rest)) => {
                            if first == "python" {
                                rest.split_whitespace().next().unwrap_or(rest)
                            } else {
                                first
                            }
                        }
                        None => resolved_path.as_str(),
                    };

                    // Use shared helper to check if executable/script exists
                    Self::executable_exists(path_to_check)
                });

                if !has_any_binary {
                    panic!(
                        "Secondary '{}' declares support for {} encoding, but no binaries were found for any type",
                        secondary.name, encoding
                    );
                }
            }
        }
    }
}
