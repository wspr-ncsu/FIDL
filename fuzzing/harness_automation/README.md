# Harness Automation

Automated orchestration tool for the LibAFL differential fuzzing harness. This tool automates the process of fuzzing multiple ASN.1 types across different encoding rules (UPER, BER, DER, APER), running each type+encoding combination for a configurable duration.

## Overview

The harness automation tool:
- **Auto-discovers ASN.1 types** from the inventory (no manual configuration!)
- **Automatically checks** which secondaries exist for each type+encoding
- **Only fuzzes** when 2+ implementations available (differential fuzzing requirement)
- **Tests all encoding rules** (UPER, BER, DER, APER) for each viable type
- **Runs each combination** for a configurable timeout (default: 2 hours)
- **Tracks progress** and collects statistics
- **Manages crashes** in organized directories
- **Sequential execution** with automatic timeout handling

## Architecture

### Components

1. **Inventory Discovery** (`inventory_discovery.rs`)
   - Auto-discover ASN.1 types from rasn's inventory system
   - Query TypeMetadata for all registered types
   - Sort and deduplicate discovered types

2. **Configuration Management** (`config.rs`)
   - Load/save TOML configuration
   - Define encodings and secondary implementations
   - Resolve secondary binary paths with template substitution
   - Check which secondaries actually exist on filesystem

3. **Job Generation** (`job.rs`)
   - Create type×encoding combinations
   - Only include combinations with 2+ available secondaries
   - Build command-line arguments for fuzzer
   - Manage job-specific crash directories

4. **Executor** (`executor.rs`)
   - Spawn fuzzer processes
   - Monitor with timeout
   - Kill processes gracefully (SIGTERM then SIGKILL)
   - Count crashes after each run

5. **Progress Tracking** (`progress.rs`)
   - Track completed/failed/timeout jobs
   - Calculate statistics (crashes found, time elapsed)
   - Estimate time remaining
   - Print progress reports

6. **Main Orchestration** (`main.rs`)
   - Parse command-line arguments
   - Auto-discover all types from inventory
   - Generate job queue (only viable combinations)
   - Execute jobs sequentially
   - Print final summary

## Installation

### Prerequisites

- Rust 1.70+ (tested with latest stable)
- Differential fuzzer binary: `../forkserver/target/release/differential_harness_forkserver`
- Secondary implementation binaries (AFL++-instrumented)
- Seed corpus directory

### Build

```bash
cd harness_automation
cargo build --release
```

The binary will be at `target/release/harness_automation`.

### Run Tests

```bash
cargo test
```

To run ignored tests (requires fuzzer binary):
```bash
cargo test -- --ignored
```

# Harness Automation - Configuration and Usage

### Command-Line Options

```
Options:
  -c, --config <PATH>        Path to configuration file [default: harness_config.toml]
  -t, --timeout <SECONDS>    Override timeout (default: from config, fallback: 7200)
      --dry-run              Print jobs without executing
  -h, --help                 Print help
  -V, --version              Print version
```

### Examples

**Basic usage:**
```bash
./target/release/harness_automation --config harness_config.toml
```

**Override timeout to 1 hour:**
```bash
./target/release/harness_automation --config harness_config.toml --timeout 3600
```

**Dry run to see what will be fuzzed:**
```bash
./target/release/harness_automation --config harness_config.toml --dry-run
```

**Run in background with logging:**
```bash
nohup ./target/release/harness_automation > fuzzing.log 2>&1 &
```

## Benefits

- **Zero Manual Configuration**: No need to list ASN.1 types
- **Automatic Discovery**: New types are automatically included
- **Smart Filtering**: Only fuzzes viable combinations (2+ implementations)
- **CI/CD Ready**: Perfect for continuous integration

## Output

### Progress Reports

During execution, the tool prints progress after each job:

```
=== Progress ===
Completed: 5/20 (25.0%)
Remaining: 15
Estimated time remaining: 6h 30m 0s
Elapsed time: 2h 10m 15s

Crashes found: 12
Successful jobs: 4
Failed jobs: 1
Timeout jobs: 0
```

### Final Summary

At the end, a comprehensive summary is printed:

```
=== Fuzzing Statistics ===
Total Jobs: 20
Completed: 20
Successful: 18
Failed: 1
Timeout: 1
Total Crashes: 45
Total Time: 14h 25m 30s
Average Time per Job: 43m 16s
```

### Crash Organization

Crashes are organized by type and encoding:

```
crashes/
├── WLANName_uper/
│   ├── crash1.bin
│   └── crash2.bin
├── WLANName_ber/
│   └── crash1.bin
└── UserProfile_uper/
    ├── crash1.bin
    ├── crash2.bin
    └── crash3.bin
```

## Workflow

### Typical Workflow

1. **Prepare configuration:**
   ```bash
   cp harness_config.example.toml harness_config.toml
   # Edit harness_config.toml with your paths and types
   ```

2. **Verify with dry run:**
   ```bash
   ./target/release/harness_automation --dry-run
   ```

3. **Run fuzzing campaign:**
   ```bash
   # Run in background with logging
   nohup ./target/release/harness_automation > fuzzing.log 2>&1 &
   ```

4. **Monitor progress:**
   ```bash
   tail -f fuzzing.log
   ```

5. **Analyze results:**
   ```bash
   # Check crashes
   find crashes/ -type f | wc -l

   # Review specific crashes
   ls -lh crashes/WLANName_uper/
   ```

### Integration with CI/CD

The tool can be integrated into CI/CD pipelines:

```bash
# In CI script
./target/release/harness_automation \
    --config ci_config.toml \
    --timeout 600 \
    --filter-types "CriticalType1,CriticalType2"

# Check exit code
if [ $? -ne 0 ]; then
    echo "Fuzzing failed"
    exit 1
fi

# Check for crashes
CRASH_COUNT=$(find crashes/ -type f | wc -l)
if [ $CRASH_COUNT -gt 0 ]; then
    echo "Found $CRASH_COUNT crashes!"
    exit 1
fi
```

## Environment Variables

The executor sets these environment variables for the fuzzer:

- `PYTHON_AFL_PERSISTENT=1` - Enable AFL persistent mode for Python implementations

Additional environment variables are inherited from the parent process.

## Troubleshooting

### No jobs generated

**Problem:** Tool reports "No fuzzing jobs generated"

**Solutions:**
- Check that at least one target is `enabled = true`
- Check that at least one encoding is enabled
- Verify filters aren't too restrictive

### Fuzzer binary not found

**Problem:** "Failed to spawn fuzzer" error

**Solutions:**
- Build the fuzzer: `cd ../forkserver && cargo build --release`
- Check fuzzer path: `ls -la ./forkserver/target/release/differential_harness_forkserver`
- Verify you're running from the correct directory

### Secondary binaries not found

**Problem:** Job fails immediately with spawn error

**Solutions:**
- Verify all secondary paths exist: `ls -la /path/to/secondaries`
- Check template substitution is correct (use `--dry-run`)
- Ensure secondaries are executable: `chmod +x /path/to/secondaries/*`

### No crashes directory

**Problem:** Crashes directory not created

**Solution:** The tool creates crash directories automatically. Check parent directory permissions.

### Process doesn't terminate on timeout

**Problem:** Process runs longer than timeout

**Solution:** The tool sends SIGTERM then SIGKILL. If this fails, check for zombie processes: `ps aux | grep differential_harness`

## Development

### Project Structure

```
harness_automation/
├── Cargo.toml                      # Dependencies and build config
├── README.md                       # This file
├── harness_config.example.toml     # Example configuration
├── src/
│   ├── main.rs                     # Entry point and orchestration
│   ├── lib.rs                      # Library exports
│   ├── config.rs                   # Configuration management
│   ├── job.rs                      # Job generation
│   ├── executor.rs                 # Process execution
│   └── progress.rs                 # Progress tracking
└── tests/
    ├── config_tests.rs             # Config tests
    ├── executor_tests.rs           # Executor tests
    └── progress_tests.rs           # Progress tests
```

### Test-Driven Development

This project was developed using TDD:
1. Write tests first (defining expected behavior)
2. Implement functionality to pass tests
3. Refactor while keeping tests passing

### Running Tests

```bash
# All tests
cargo test

# Specific test file
cargo test --test config_tests

# Specific test
cargo test test_parse_valid_config

# With output
cargo test -- --nocapture

# Show full backtrace on failure
RUST_BACKTRACE=full cargo test
```

### Code Quality

```bash
# Check compilation
cargo check

# Linting
cargo clippy

# Formatting
cargo fmt

# Security audit
cargo audit
```

## Performance Considerations

- **Sequential execution**: Jobs run one at a time to avoid resource contention
- **Memory efficient**: Only tracks essential state for completed jobs
- **Graceful termination**: SIGTERM before SIGKILL to allow cleanup
- **Minimal overhead**: Checks process status every 500ms (configurable in code)

## Future Enhancements

Potential improvements:
- [ ] Parallel job execution (with resource limits)
- [ ] Restart failed jobs automatically
- [ ] Web dashboard for monitoring
- [ ] Integration with crash triage tools
- [ ] Automatic corpus minimization
- [ ] Coverage reporting
- [ ] Email/Slack notifications on completion
- [ ] Dynamic timeout based on coverage growth

## License

Same license as the parent differential_harness project.

## Contributing

1. Write tests first (TDD)
2. Ensure all tests pass: `cargo test`
3. Format code: `cargo fmt`
4. Check for issues: `cargo clippy`
5. Update documentation as needed

## Support

For issues or questions:
- Check this README and example configuration
- Review test files for usage examples
- Check parent project documentation in `../CLAUDE.md`
