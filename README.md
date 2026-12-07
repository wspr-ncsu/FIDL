# FIDL — Differential Fuzzing for IDL Codecs

FIDL finds **interoperability bugs between independent implementations of the same interface description language (IDL)**. It compiles one schema with several different code generators, runs every generated decoder against identical inputs, and reports any case where the implementations disagree.

The core insight: a *specification* has exactly one correct interpretation, so if `asn1c`, `rasn`, `asn1scc`, and `asn1tools` decode the same bytes into different values — or one accepts what another rejects — at least one of them is wrong. The fuzzer uses that disagreement as its own oracle.

---

## How it works (high level)

- **Schema-derived corpus.** `spec-creation/` mines a corpus of real-world ASN.1 and Protobuf files, tests which compilers actually support which language features, and synthesizes a handful of *representative specs* (`Group0..GroupXRepresentative`) that concentrate the constructs a given group of compilers all support. This maximizes the number of implementations that can be compared on the same schema.

- **Praser generation.** For each representative spec, `build-specs.sh` / `build-proto-specs.sh` run every available code generator (asn1c, asn1scc, esnaccng, rasn, asn1tools; protobuf-c, protobuf C++, prost, Python, Go), then render Mustache templates into a small *fuzzing harnesses * per type x encoding. Each secondary is a decode -> re-encode loop compiled with AFL++ instrumentation.

- **Fork-server IPC.** The Rust fuzzer (`fuzzing/forkserver/`) spawns all secondaries once and keeps them alive. Input travels through a 1 MB POSIX shared-memory region (`IDLDIFF_SHMEM`); a Unix socket (`IDLDIFF_NOTIFY`) carries one-byte commands and status codes. All secondaries write edge coverage into a *single shared* AFL++ map (`__AFL_SHM_ID`), so coverage from every implementation, in every language, merges into one code coverage feedback.

- **Structure-aware mutation.** Instead of flipping bits, the mutator decodes the input using `TypeMetadata` — field names, constraints, extension markers, permitted alphabets, and any other information output by the IDL compiler when creating the parser. Mutations are applied to the *decoded value* and re-encoded, across four layers: **Semantic**, **Representation** **Structural**, and **Protocol**.

- **Bandit-scheduled strategies.** Every strategy is an arm of a UCB1 multi-armed bandit (`bandit.rs`). We use the methodology described by [You et al., 2025](https://www.usenix.org/system/files/usenixsecurity25-you.pdf) at USENIX 2025.

- **Differential oracle + triage.** After each execution the harness compares decode/re-encode status and output bytes across all implementations, classifying disagreements as `DecodeDisagreement`, `LengthMismatch`, `ContentMismatch`, `RoundTripMismatch`, `ProcessCrash`, or `Timeout`. Findings that are merely *byte*-different but *semantically* equal (verified by re-decoding through rasn) are suppressed by default. Survivors are deduplicated by pattern hash.

---

## Repository layout

```
FIDL/
├── fuzzing/                       # The fuzzer and everything it needs at runtime
│   ├── forkserver/                # ★ Main differential fuzzer (LibAFL 0.15.4)
│   │   ├── src/
│   │   │   ├── main.rs            #   LibAFL wiring: corpus, feedbacks, monitor, fuzz loop
│   │   │   ├── cli.rs             #   clap argument parsing + validation (FormatConfig)
│   │   │   ├── executor.rs        #   DifferentialExecutor: drives all secondaries per input
│   │   │   ├── secondary_process.rs #  Spawn/kill/restart child processes, AFL++ env setup
│   │   │   ├── shared_memory.rs   #   1 MB POSIX shmem region + RAII cleanup
│   │   │   ├── differential.rs    #   compare_implementations(): mismatch detection
│   │   │   ├── diff_feedback.rs   #   Differential outcome patterns as a LibAFL feedback
│   │   │   ├── custom_mutator.rs  #   Top-level structure-aware mutator
│   │   │   ├── bandit.rs          #   UCB1 multi-armed bandit strategy scheduler
│   │   │   ├── crash_metadata.rs  #   Crash classification, dedup, CSV export
│   │   │   ├── mutation/          #   Mutation config + shared context types
│   │   │   └── encodings/         #   Format-specific mutation logic
│   │   │       ├── asn1/          #     semantic/ representation/ structural/ protocol/
│   │   │       └── protobuf/      #     scalar/repeated/map/schema
│   │   └── tests/                 #   Integration tests + protobuf fixtures
│   ├── harness_automation/        # ★ Campaign orchestrator over the fuzzer
│   │   ├── src/                   #   config, job analysis/generation, executor, state, progress
│   │   ├── tests/                 #   Unit + dry-run tests
│   │   └── graphs/                #   Matplotlib analysis scripts
│   │       ├── scripts/           #     Differentials over time, bandit rewards, strategy usage
│   │       └── scripts/eval/      #     Ablation study: custom mutator vs. havoc baseline
│   ├── asn1_types/                # Generated Rust types for the representative specs;
│   │                              #   registers TypeMetadata into the `inventory` registry
│   ├── protobuf_types/            # Protobuf message discovery + descriptor compilation
│   ├── librasn/                   # Vendored FORK of rasn, extended with the TypeMetadata
│   │   ├── rasn/                  #   system that makes structure-aware mutation possible
│   │   ├── compiler/              #   rasn-compiler (ASN.1 → Rust codegen)
│   │   └── examples/metadata_inspector/  # Standalone demo of the metadata API
│   ├── prometheus/                # docker-compose: StatsD exporter + Prometheus + Grafana
│   ├── run_crash.sh               # Replay every crash file for one type/codec
│   └── run_all_crashes.sh         # Replay an entire crashes/ tree, auto-detecting secondaries
│
└── spec-creation/                 # Corpus mining → representative specs → secondary binaries
    ├── python/                    # ASN.1 side
    │   ├── test_asn1_compilers.py #   Test each compiler against feature specs → matrix
    │   ├── generate_specs.py      #   Synthesize GroupNRepresentative.asn1 from the matrix
    │   ├── spec_stat_analyzer.py  #   Corpus-wide statistics over ASN.1 constructs
    │   ├── generate_compatibility_report.py  # Human-readable compatibility reports
    │   ├── asn1-specs/            #   feature-*/combo-* micro-specs used for feature testing
    │   └── simplified_specs/      #   Generated representative specs
    ├── harness/                   # ASN.1 secondary-process generation
    │   ├── build-specs.sh         #   Full pipeline: compile → template → CMake+Ninja build
    │   ├── spec_analyzer.py       #   ASN.1 spec → per-structure JSON for templating
    │   ├── template_creator.py    #   Renders Mustache templates from that JSON
    │   ├── templates/             #   asn1c / asn1scc / esnaccng / rasn / CMakeLists
    │   └── rasn/                  #   Cargo project holding generated rasn secondaries
    └── protobuf/                  # Protobuf side (mirrors the ASN.1 pipeline)
        ├── build-proto-specs.sh   #   Full protobuf pipeline
        ├── protobuf_template_creator.py  # .proto → FileDescriptorSet → JSON
        ├── protobuf_generator.py  #   Mustache rendering
        ├── generate_protobuf_specs.py    # Representative .proto synthesis
        ├── detect_repo_compilers.py      # Mine GitHub for which compilers repos use
        ├── templates/             #   protobuf-c / C++ / Python / prost / CMakeLists
        └── examples/              #   feature-*.proto granular test suite
```

---

## Requirements

**Build the fuzzer**

- Rust 1.70+ (stable), Cargo
- Linux (POSIX shared memory, Unix sockets, `fork`) — Windows is explicitly unsupported
- `protoc` on `$PATH` (the forkserver's `build.rs` generates test descriptors)

**Build the secondary implementations** (`spec-creation/`)

- AFL++ (`afl-clang-fast`) — every secondary must write edge coverage to `__AFL_SHM_ID`
- CMake + Ninja
- ASN.1 compilers: [`asn1c`](https://github.com/mouse07410/asn1c), `asn1scc`, `esnacc`, `rasn_compiler_cli`, `asn1tools` (Python)
- Protobuf compilers: `protoc`, `protoc-c`, `libprotobuf-dev`, `libprotobuf-c-dev`, `prost` (Cargo), Go toolchain
- Python 3.8+ with `click`, `pystache`, `tqdm`, `pycrate`, `python-afl`, `PyGithub`

**Analysis / monitoring (optional)**

- Docker + Docker Compose (Prometheus, StatsD exporter, Grafana)

> **Note on paths.** This artifact was developed against  `/data/git/idl-diff`. The shell scripts (`run_crash.sh`, `build-specs.sh`, `pocs/test_exploits.sh`) contain absolute paths to that tree and to local compiler installs; edit them for your environment before use.

---

## Installation

```bash
git clone <repo-url> FIDL && cd FIDL

# 1. Build the fuzzer
cd fuzzing/forkserver
cargo build --release           # → target/release/differential_harness

# 2. Build the campaign orchestrator
cd ../harness_automation
cargo build --release           # → target/release/harness_automation

# 3. Python tooling for spec creation
cd ../../spec-creation
python3 -m venv venv && source venv/bin/activate
pip install -r protobuf/requirements.txt
pip install tqdm pycrate asn1tools

# 4. Build secondary implementations for one spec
cd harness
./build-specs.sh /path/to/Group1Representative.asn1 /path/to/output_dir
```

Run the test suites:

```bash
cd fuzzing/forkserver       && cargo test
cd fuzzing/harness_automation && cargo test
cd fuzzing/harness_automation && cargo test -- --ignored   # needs the fuzzer binary
cd spec-creation/protobuf   && ./test_protobuf_templates.sh
```

---

## Usage

### 1. `differential_harness` — the fuzzer

Secondary programs are passed after a `--` separator, each additional program separated by another `--`. **At least two are required.**

```bash
cd fuzzing/forkserver

PYTHON_AFL_PERSISTENT=1 ./target/release/differential_harness \
    --asn1-type QosFlowPerTNLInformation \
    --codec uper \
    -- /path/to/asn1c_derecode_QosFlowPerTNLInformation_uper \
    -- /path/to/rasn_QosFlowPerTNLInformation_uper \
    -- /path/to/asn1scc_derecode_QosFlowPerTNLInformation_uper \
    -- python /path/to/secondary_asn1tools.py Group3Representative.asn1 uper QosFlowPerTNLInformation
```

Protobuf mode:

```bash
protoc --descriptor_set_out=messages.desc --include_imports mypackage/messages.proto

./target/release/differential_harness \
    --protobuf-message mypackage.MyMessage \
    --protobuf-descriptor messages.desc \
    -- /path/to/impl1 -- /path/to/impl2
```

Replay a single input against all implementations and exit (exit `0` = all agree, `1` = mismatch):

```bash
./target/release/differential_harness \
    --test-file ./crashes/QosFlowPerTNLInformation_uper/crash_0001.bin \
    --asn1-type QosFlowPerTNLInformation --codec uper --debug \
    -- /path/to/impl1 -- /path/to/impl2
```

#### CLI flags

| Flag | Default | Meaning |
|---|---|---|
| `--asn1-type <NAME>` | — | ASN.1 type identifier to fuzz; validated against the `asn1_types` inventory (matched on the ASN.1 identifier, not the Rust struct name). Mutually exclusive with `--protobuf-message`. Requires `--codec`. |
| `--codec <RULE>` | — | ASN.1 encoding rule. The built-in help lists `aper`, `ber`, `der`, `uper`, `oer`, `xer`, and `jer`. Required with `--asn1-type`. |
| `--protobuf-message <NAME>` | — | Fully-qualified Protobuf message name (e.g. `pkg.MyMessage`). Requires `--protobuf-descriptor`. |
| `--protobuf-descriptor <PATH>` | — | Path to a `.desc` FileDescriptorSet (or `.proto`). Must exist. |
| `--seeds-dir <PATH>` | `./seeds` | Initial corpus directory. |
| `--test-file <PATH>` | — | Single-shot mode: send this file to every implementation, print results, exit. No fuzzing. |
| `--debug` | off | Emit detailed per-implementation mismatch reports (hex dumps, decoded values). |
| `--statsd-host <HOST>` | `127.0.0.1` | StatsD aggregator host for live metrics. |
| `--statsd-port <PORT>` | `8125` | StatsD UDP port. |
| `--statsd-tag <TAG>` | `<type>_<codec>` | Instance identifier in metrics; auto-derived from the format config. |
| `--max-executions <N>` | `500000` | Stop after N executions **without new feedback** (coverage or differential). |
| `--max-time-secs <N>` | `129600` (1.5 d) | Wall-clock budget before stopping. |
| `--max-restart-attempts <N>` | `5` | How many times a crashed secondary may be respawned before the job aborts. |
| `--disable-custom-mutator` | `false` | Turn off structure-aware mutation; use LibAFL havoc only. This is the **ablation baseline**. |
| `--disable-differential-feedback` | `false` | Stop treating novel differential outcome patterns as "interesting"; coverage-only guidance. |
| `--check-round-trip` | `true` | Flag inputs where an implementation's re-encoded output differs from the original bytes. |
| `--skip-semantic-equivalent` | `true` | Suppress findings where differing bytes still decode (via rasn) to the same value. |
| `-- <prog> [-- <prog>…]` | — | Secondary programs, each preceded by `--`. Minimum 2. Arguments after a program name belong to that program. |

**Outputs** land in `./crashes/<Type>_<codec>/` (or `./crashes/<Message>/`, or `./crashes/generic/`):

| File | Contents |
|---|---|
| `<crash files>` | The raw inputs that triggered a disagreement, deduplicated by pattern hash |
| `crash_metadata.csv` | One row per finding: classification, per-implementation status, input hex, decoded outputs |
| `metrics.csv` | Time series of executions, coverage, corpus size, differentials found |
| `bandit_history.csv` | Per-arm selection counts and rewards over time (custom-mutator runs only) |

**Environment variables** the harness sets for each secondary: `IDLDIFF_SHMEM` (shmem fd), `IDLDIFF_NOTIFY` (socket fd), `__AFL_SHM_ID` / `__AFL_MAP_SIZE` (coverage map), `AFL_DEFER_FORKSRV`. Set `PYTHON_AFL_PERSISTENT=1` yourself when a secondary is a `python-afl` script.

---

### 2. `harness_automation` — campaign orchestrator

Auto-discovers every ASN.1 type from the `inventory` registry, works out which type x encoding combinations have **2 or more** available secondaries, and runs the fuzzer over each in parallel with resume support.

```bash
cd fuzzing/harness_automation

./target/release/harness_automation --dry-run                 # preview the job queue
./target/release/harness_automation -c harness_config.toml    # run the campaign
./target/release/harness_automation -j 8 -e 1000000           # 8 workers, 1M execs per job
./target/release/harness_automation --retry-failed            # re-run jobs that failed
nohup ./target/release/harness_automation > fuzzing.log 2>&1 &
```

| Flag | Default | Meaning |
|---|---|---|
| `-c, --config <PATH>` | `harness_config.toml` | TOML configuration file. |
| `-e, --max-executions <N>` | from config (`500000`) | Override the per-job execution budget. |
| `--dry-run` | off | Print the generated job queue and exit without fuzzing. |
| `-j, --parallel-jobs <N>` | `16` | Number of concurrent fuzzing jobs. |
| `--retry-failed` | off | Re-queue jobs recorded in `.failed_jobs.json`. |
| `--max-retries <N>` | `3` | Retry ceiling per job. |
| `-h, --help` / `-V, --version` | — | Help / version. |

**Configuration** (`harness_config.toml`):

```toml
[fuzzing]
fuzzer_path        = "../forkserver/target/release/differential_harness"
max_executions     = 500000
max_time_secs      = 129600
max_restart_attempts = 5
asn1_specs_dir     = "/path/to/simplified_specs"   # resolves {asn1_file}
protobuf_specs_dir = "/path/to/proto_specs"        # enables protobuf discovery
seeds_dir          = "/path/to/seeds"
python_path        = "/path/to/venv/bin/python"    # for asn1tools spec validation
protobuf_seeds_dir = "/path/to/seeds/protobuf"
disable_custom_mutator      = false
disable_differential_feedback = false

[fuzzing.asn1_seed_dirs]                            # optional per-encoding overrides
uper = "/path/to/seeds/uper"
ber  = "/path/to/seeds/ber"

[[secondaries]]
name      = "asn1c"
path      = "/path/to/build/asn1c_derecode_{type}_{encoding}"
encodings = ["uper", "ber", "der", "aper"]
format    = "asn1"

[[secondaries]]
name      = "asn1tools"
path      = "python /path/to/secondary_asn1tools.py {asn1_file} {encoding} {type}"
encodings = ["uper", "ber"]
format    = "asn1"
```

Path templates expand `{type}`, `{encoding}`, and `{asn1_file}` per job. Supported encoding rules: `uper`, `ber`, `der`, `aper`, `oer`, `xer`, `jer`.

**State files:** `.harness_automation_state.json` (completed jobs, enables resume; removed on clean finish) and `.failed_jobs.json` (failures + retry counts, persistent).

---

### 3. Spec creation

**ASN.1 pipeline:**

```bash
cd spec-creation/python

# Test which compilers support which ASN.1 features
python test_asn1_compilers.py --specs-dir asn1-specs \
    --results-file compiler_compatibility_results.json \
    --csv-file compiler_compatibility_matrix.csv --cleanup

# Human-readable report
python generate_compatibility_report.py compiler_compatibility_results.json \
    --format all -o report.txt

# Synthesize representative specs from the matrix
python generate_specs.py --compatibility_file compiler_compatibility_matrix.csv \
    --asn1_specs_dir ../asn1-specs --output_dir simplified_specs

# Corpus statistics
python spec_stat_analyzer.py <spec_folder> <output_dir>
```

| Tool | Key flags |
|---|---|
| `test_asn1_compilers.py` | `--specs-dir`, `--output-dir`, `--results-file`, `--csv-file`, `--cleanup/--no-cleanup` |
| `generate_compatibility_report.py` | positional `results_file`; `--format {summary,matrix,failures,csv,all}`, `-o/--output` |
| `generate_specs.py` | `--compatibility_file`, `--asn1_specs_dir`, `--test_asn1_specs_dir`, `--output_dir` |
| `spec_stat_analyzer.py` | positional `spec_folder`, `output-dir` |

**Building ASN.1 fuzzing harnesses:**

```bash
cd spec-creation/harness
./build-specs.sh <spec.asn1> <output_dir>
```

Runs asn1c, asn1scc, esnacc, rasn-compiler, and asn1tools; records which succeeded; renders only those templates; generates `CMakeLists.txt`; then builds with `cmake -G Ninja && ninja`. The individual stages can be driven directly:

| Tool | Key flags |
|---|---|
| `spec_analyzer.py` | positional `spec_file`, `output-dir` — emits per-structure JSON for templating |
| `template_creator.py` | `--template` (required), `--output-dir` (required), `--data` (required), `--compatibility` (default `compatibility.json`), `--compilers` (default all) |

**Protobuf pipeline:**

```bash
cd spec-creation/protobuf
./build-proto-specs.sh examples/simple.proto /tmp/output/    # full pipeline
./test_protobuf_templates.sh                                 # 41-test validation suite

python3 protobuf_template_creator.py --proto-file examples/simple.proto --output-dir data/
python3 protobuf_generator.py --template templates/protobuf_c.mustache --data data/ --output-dir generated/
python3 protobuf_generator.py --template templates/CMakeLists.mustache --data data/ \
    --output-dir generated/ --spec-path examples/simple.proto
```

| Tool | Key flags |
|---|---|
| `protobuf_template_creator.py` | `--proto-file` (required), `--output-dir` (required), `--go-import-path`, `-v/--verbose` |
| `protobuf_generator.py` | `--template` (required), `--data` (required), `--output-dir` (required), `--spec-path` (needed for CMakeLists), `--enabled-compilers`, `-v/--verbose` |
| `generate_protobuf_specs.py` | `--compatibility-csv`, `--proto-specs-dir`, `--output-dir`, `--simplified-specs-dir` |
| `test_protobuf_compilers.py` | `--specs-dir`, `--spec`, `--output-root`, `--results-file`, `--csv-file`, `-v/--verbose` |
| `detect_repo_compilers.py` | `--specs-root`, `--token` (or `$GITHUB_TOKEN`), `--cache-dir`, `--output-json`, `--output-csv`, `--only`, `--limit` |

---

### 4. Analysis and monitoring

Live dashboards (Grafana on `:3000`, Prometheus on `:9090`, StatsD ingest on UDP `:8125`):

```bash
cd fuzzing/prometheus && docker compose up -d
```

Post-hoc graphs (read `crashes/**/metrics.csv`, `crash_metadata.csv`, `bandit_history.csv`):

```bash
cd fuzzing/harness_automation/graphs

python3 scripts/plot_differentials.py --crashes-dir ../crashes --x-axis executions
python3 scripts/plot_differentials.py --crashes-dir ../crashes --filter "*_ber"
python3 scripts/plot_bandit_rewards.py --crashes-dir ../crashes --top 20 --time-series
python3 scripts/plot_mutation_strategies.py --crashes-dir ../crashes --top 15
python3 scripts/plot_differentials_by_type.py --crashes-dir ../crashes --top 20
python3 scripts/plot_inconsistent_pairs.py --all-mutators-dir ../crashes_custom --naive-dir ../crashes_havoc
```

| Script | Flags |
|---|---|
| `plot_differentials.py` | `--crashes-dir`, `--filter`, `--x-axis`, `--output`, `--title` |
| `plot_differentials_by_type.py` | `--crashes-dir`, `--filter`, `--x-axis`, `--top`, `--output`, `--title` |
| `plot_differentials_by_encoding.py` | `--crashes-dir`, `--filter`, `--x-axis`, `--output`, `--title` |
| `plot_mutation_strategies.py` | `--crashes-dir`, `--filter`, `--top`, `--output`, `--title` |
| `plot_bandit_rewards.py` | `--crashes-dir`, `--filter`, `--file`, `--time-series`, `--top`, `--output`, `--title` |
| `plot_inconsistent_pairs.py` | `--all-mutators-dir`, `--naive-dir`, `--output`, `--max-executions` |

Ablation study — structure-aware mutator vs. the `--disable-custom-mutator` havoc baseline:

```bash
python3 eval/eval_summary.py --custom-dir ../crashes_custom --havoc-dir ../crashes_havoc
python3 scripts/eval/compute_auc.py --custom-dir ... --havoc-dir ... --metric coverage --csv-output auc.csv
python3 scripts/eval/plot_coverage_comparison.py --custom-dir ... --havoc-dir ... --output-dir ./out --per-job
```

| Script | Flags |
|---|---|
| `eval_summary.py` | `--custom-dir`, `--havoc-dir` |
| `compute_auc.py` | `--custom-dir`, `--havoc-dir`, `--metric`, `--csv-output`, `--output`, `--label-a`, `--label-b` |
| `plot_coverage_comparison.py` | `--custom-dir`, `--havoc-dir`, `--output-dir`, `--metric`, `--max-time`, `--per-job` |
| `plot_coverage_plateau_slope.py` | `--custom-dir`, `--naive-dir`, `--tail-fraction`, `--output` |
| `plot_per_type_coverage_waterfall.py` | `--custom-dir`, `--naive-dir`, `--top-n`, `--bottom-n`, `--output` |
| `plot_complexity_vs_delta.py`, `plot_crash_category_composition.py`, `plot_diffs_per_million_execs.py`, `plot_per_encoding_delta.py` | `--custom-dir`, `--naive-dir`, `--output` |

Crash replay:

```bash
cd fuzzing
./run_crash.sh          # replay one type/codec (edit TYPE/CODEC at the top)
./run_all_crashes.sh    # walk a whole crashes/ tree, auto-detecting available secondaries
```

---

## Writing a secondary process

A secondary is a decode → re-encode loop. It must be AFL++-instrumented (`afl-clang-fast` for C/C++, `afl.rs` for Rust, `python-afl` for Python) so its edge coverage reaches `__AFL_SHM_ID`. Reference implementations live in `spec-creation/*/templates/`.

1. Read `IDLDIFF_SHMEM` and `IDLDIFF_NOTIFY` from the environment; map the shared memory as `[8-byte length][1 MB buffer]`.
2. Signal readiness by writing one byte to the socket.
3. Loop: wait for a command byte, read the input from shared memory, decode it, re-encode it, write the result back (length first), then reply with a status byte:

| Code | Meaning |
|---|---|
| `0x00` | `BeginDecode` — command sent *by* the harness |
| `0x01` | `DecodeReencodeSuccess` — both succeeded; re-encoded bytes are in the buffer |
| `0x02` | `DecodeFail` — decode rejected the input |
| `0x03` | `ReencodeFail` — decode succeeded, re-encode did not |

(`0x04` is reserved by the harness as an internal timeout marker and is never sent by a secondary.)

The harness compares status codes and output buffers across all secondaries itself — there is no separate oracle process in the Rust implementation. Some templates also define oracle codes `0x04`–`0x08` (a `BEGIN_ORACLE` command and its replies) left over from an older protocol; the Rust harness never sends `BEGIN_ORACLE`, so secondaries only ever reply with `0x01`–`0x03`.

---
