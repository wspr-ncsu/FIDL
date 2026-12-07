# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

Harness Automation is the orchestration layer for the differential fuzzing harness (`../forkserver`). It automates running fuzzing campaigns across many ASN.1 types and encoding rules (UPER, BER, DER, APER, OER, XER, JER), handling job scheduling, state persistence, and crash organization.

## Build Commands

```bash
# Build
cargo build --release

# Run tests
cargo test

# Run ignored tests (requires fuzzer binary to be built)
cargo test -- --ignored

# Lint and format
cargo clippy
cargo fmt
```

## Running

```bash
# Basic usage (auto-discovers types from inventory)
./target/release/harness_automation --config harness_config.toml

# Override timeout to 1 hour per job
./target/release/harness_automation -t 3600

# Preview what jobs will run without executing
./target/release/harness_automation --dry-run

# Parallel execution (default: CPU cores - 1)
./target/release/harness_automation -j 4

# Retry previously failed jobs
./target/release/harness_automation --retry-failed
```

## Architecture

### Execution Flow

1. **Type Discovery** (`inventory_discovery.rs`): Auto-discovers ASN.1 types from rasn's `inventory` system by linking `asn1_types` crate
2. **Job Analysis** (`job_analysis.rs`): For each type × encoding combination, checks which secondaries exist and have 2+ implementations (required for differential fuzzing)
3. **Job Generation** (`job_generation.rs`, `job.rs`): Creates `FuzzJob` structs with resolved secondary paths
4. **Parallel Execution** (`main.rs`, `executor.rs`): Runs jobs across worker threads, spawning `differential_harness` subprocess for each
5. **State Persistence** (`state.rs`): Saves progress to `.harness_automation_state.json` for resume capability
6. **Failed Job Tracking** (`failed_jobs.rs`): Tracks failures in `.failed_jobs.json` for retry with `--retry-failed`

### Key Modules

| Module | Purpose |
|--------|---------|
| `config.rs` | TOML config parsing, secondary path template resolution (`{type}`, `{encoding}`, `{asn1_file}`), asn1tools validation |
| `executor.rs` | Spawns fuzzer subprocess, manages shared memory cleanup in `/dev/shm` |
| `state.rs` | `StateManager` for persisting completed jobs, enables resume after interruption |
| `failed_jobs.rs` | `FailedJobsManager` tracks failures with retry counts |
| `progress.rs` | `ProgressTracker` for real-time progress reporting |
| `inventory_discovery.rs` | Queries `asn1_types::inventory` for registered TypeMetadata |

### Configuration Format

Configuration is TOML-based (`harness_config.toml`):

```toml
[fuzzing]
timeout_seconds = 7200
fuzzer_path = "/path/to/differential_harness"
asn1_specs_dir = "/path/to/specs"  # For resolving {asn1_file}
seeds_dir = "/path/to/seeds"
python_path = "/path/to/python"     # For asn1tools validation

[[secondaries]]
name = "impl1"
path = "/path/to/{type}_{encoding}"  # Template placeholders
encodings = ["uper", "ber"]          # Supported encodings
```

**Placeholders:** `{type}`, `{encoding}`, `{asn1_file}` - resolved per job.

### Linking with asn1_types

The `asn1_types` crate contains generated Rust types with `inventory::submit!` macros. Both `lib.rs` and `main.rs` include:
```rust
#[allow(unused_imports)]
use asn1_types as _;
```
This forces the linker to include `asn1_types`, ensuring type registrations are available at runtime.

## State Files

- `.harness_automation_state.json` - Completed job progress (auto-deleted on success)
- `.failed_jobs.json` - Failed jobs with retry counts (persistent)

## Related Components

- **Parent CLAUDE.md** (`../CLAUDE.md`): Overall project architecture and forkserver details
- **Fuzzer** (`../forkserver/`): The actual differential fuzzer this tool orchestrates
- **ASN.1 Types** (`../asn1_types/`): Generated types with inventory registrations
- **Secondary Implementations**: Built separately in `/data/git/idl-diff`
