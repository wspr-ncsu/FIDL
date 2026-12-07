#!/usr/bin/env python3
"""Protobuf compiler compatibility test harness.

Runs every feature-*.proto through build-proto-specs.sh, records per-compiler
success/failure (both at protoc generation time and at CMake/ninja build time),
and writes a JSON results file + a CSV compatibility matrix mirroring the
ASN.1 pipeline's outputs.
"""

import argparse
import csv
import datetime
import json
import pathlib
import re
import subprocess
import sys
from typing import Dict, List, Tuple

from tqdm import tqdm

SCRIPT_DIR = pathlib.Path(__file__).resolve().parent
BUILD_SCRIPT = SCRIPT_DIR / "build-proto-specs.sh"
EXAMPLES_DIR = SCRIPT_DIR / "examples"

COMPILERS = ["protobuf_c", "protobuf_cpp", "protobuf_python", "protobuf_prost", "protobuf_go"]
ENCODING = "protobuf"

NINJA_TARGET_PREFIXES: List[Tuple[str, str]] = [
    ("protobuf_c_derecode_", "protobuf_c"),
    ("protobuf_cpp_derecode_", "protobuf_cpp"),
    ("protobuf_python_target_", "protobuf_python"),
    ("build_prost_", "protobuf_prost"),
    ("build_go_", "protobuf_go"),
]

RESULT_LINE_RE = re.compile(r"^\s*(protobuf_\w+):\s*(SUCCESS|FAILED)\s*$", re.M)
NINJA_FAILED_RE = re.compile(r"^FAILED:\s*(.+)$", re.M)


def discover_specs(specs_dir: pathlib.Path, single: str = None) -> List[pathlib.Path]:
    if single:
        path = pathlib.Path(single)
        if not path.is_absolute():
            path = specs_dir / single
        return [path] if path.exists() else []
    return sorted(specs_dir.glob("feature-*.proto"))


def classify_ninja_failure(target_line: str) -> str:
    """Map a ninja FAILED: line to a compiler name, or '' if unknown.

    Ninja reports object files under CMake target directories, e.g.
        FAILED: CMakeFiles/protobuf_c_derecode_DeepNested.dir/.../foo.c.o
    so scan the whole line for any known target prefix.
    """
    for prefix, compiler in NINJA_TARGET_PREFIXES:
        if prefix in target_line:
            return compiler
    return ""


def run_build(spec: pathlib.Path, output_dir: pathlib.Path, verbose: bool) -> Tuple[str, int]:
    """Invoke build-proto-specs.sh and return (combined_output, returncode)."""
    output_dir.mkdir(parents=True, exist_ok=True)
    cmd = ["bash", str(BUILD_SCRIPT), str(spec), str(output_dir)]
    try:
        proc = subprocess.run(
            cmd,
            cwd=str(SCRIPT_DIR),
            capture_output=True,
            text=True,
            timeout=600,
        )
    except subprocess.TimeoutExpired as e:
        return (f"TIMEOUT after 600s\n{e.stdout or ''}\n{e.stderr or ''}", 124)
    combined = (proc.stdout or "") + "\n" + (proc.stderr or "")
    if verbose:
        print(combined)
    return combined, proc.returncode


def parse_results(output: str) -> Dict[str, Dict[str, object]]:
    """Parse compiler results from build-proto-specs.sh output.

    A compiler is considered successful only if:
      1. Its RESULTS: line says SUCCESS (protoc generation worked), AND
      2. No ninja `FAILED:` line matched its target prefix.
    """
    results = {c: {"success": False, "stage": "unknown", "error": None} for c in COMPILERS}

    # Stage 1: RESULTS lines from build-proto-specs.sh
    for match in RESULT_LINE_RE.finditer(output):
        compiler, status = match.group(1), match.group(2)
        if compiler not in results:
            continue
        if status == "SUCCESS":
            results[compiler]["success"] = True
            results[compiler]["stage"] = "protoc"
        else:
            results[compiler]["success"] = False
            results[compiler]["stage"] = "protoc"
            results[compiler]["error"] = "protoc generation failed"

    # Stage 2: ninja FAILED lines override success to False at build stage
    build_failures: Dict[str, List[str]] = {c: [] for c in COMPILERS}
    for match in NINJA_FAILED_RE.finditer(output):
        target_line = match.group(1)
        compiler = classify_ninja_failure(target_line)
        if compiler:
            build_failures[compiler].append(target_line.strip())

    for compiler, failed_targets in build_failures.items():
        if failed_targets:
            results[compiler]["success"] = False
            results[compiler]["stage"] = "build"
            results[compiler]["error"] = f"ninja build failed: {'; '.join(failed_targets[:3])}"

    return results


def categorize_feature(spec_name: str) -> str:
    """Derive a feature category from a feature-*.proto filename."""
    stem = pathlib.Path(spec_name).stem
    if stem.startswith("feature-"):
        return stem[len("feature-"):]
    return stem


def build_summary(results: Dict[str, Dict]) -> Dict:
    per_compiler = {}
    failed_specs = []
    for compiler in COMPILERS:
        success_count = 0
        failed = []
        for spec_name, spec_result in results.items():
            cr = spec_result["compiler_results"][compiler]
            if cr["success"]:
                success_count += 1
            else:
                failed.append(spec_name)
        per_compiler[compiler] = {
            "success_count": success_count,
            "total": len(results),
            "failed_specs": failed,
        }
    for spec_name, spec_result in results.items():
        failing = [c for c in COMPILERS if not spec_result["compiler_results"][c]["success"]]
        if failing:
            failed_specs.append({"spec": spec_name, "failed_compilers": failing})
    return {
        "total_specs": len(results),
        "per_compiler": per_compiler,
        "failed_specs": failed_specs,
    }


def save_json(results: Dict, path: pathlib.Path):
    with open(path, "w") as f:
        json.dump(results, f, indent=2, sort_keys=True)
    print(f"Results saved to {path}")


def save_csv(results: Dict, path: pathlib.Path):
    with open(path, "w", newline="") as f:
        writer = csv.writer(f)
        writer.writerow([
            "Protobuf Library",
            "Type of Feature",
            "Specification File",
            "Supported",
            "Failure Stage",
            "Encoding",
        ])
        for spec_name, spec_result in results["results"].items():
            feature = categorize_feature(spec_name)
            for compiler in COMPILERS:
                cr = spec_result["compiler_results"][compiler]
                writer.writerow([
                    compiler,
                    feature,
                    spec_name,
                    cr["success"],
                    "" if cr["success"] else cr.get("stage", "unknown"),
                    ENCODING if cr["success"] else "N/A",
                ])
    print(f"CSV report saved to {path}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--specs-dir", type=pathlib.Path, default=EXAMPLES_DIR,
                        help="Directory containing feature-*.proto files")
    parser.add_argument("--spec", default=None,
                        help="Test a single .proto file (path or name in --specs-dir)")
    parser.add_argument("--output-root", type=pathlib.Path, default=SCRIPT_DIR / "output",
                        help="Root directory for per-spec build trees")
    parser.add_argument("--results-file", type=pathlib.Path,
                        default=SCRIPT_DIR / "protobuf_compatibility_results.json")
    parser.add_argument("--csv-file", type=pathlib.Path,
                        default=SCRIPT_DIR / "protobuf_compatibility_matrix.csv")
    parser.add_argument("--verbose", "-v", action="store_true",
                        help="Stream build output for each spec")
    args = parser.parse_args()

    specs = discover_specs(args.specs_dir, args.spec)
    if not specs:
        print(f"No specs found in {args.specs_dir}", file=sys.stderr)
        return 1

    print(f"Testing {len(specs)} proto spec(s) against {len(COMPILERS)} compilers")

    per_spec: Dict[str, Dict] = {}
    for spec in tqdm(specs, desc="Building", unit="spec"):
        spec_output = args.output_root / spec.stem
        output, rc = run_build(spec, spec_output, args.verbose)
        compiler_results = parse_results(output)
        per_spec[spec.name] = {
            "compiler_results": compiler_results,
            "build_script_returncode": rc,
            "output_dir": str(spec_output),
        }

    payload = {
        "metadata": {
            "date": datetime.datetime.now().isoformat(),
            "compilers": COMPILERS,
            "encoding": ENCODING,
            "total_specs": len(per_spec),
        },
        "results": per_spec,
        "summary": build_summary(per_spec),
    }

    save_json(payload, args.results_file)
    save_csv(payload, args.csv_file)

    print("\n" + "=" * 60)
    print("PROTOBUF COMPILER COMPATIBILITY SUMMARY")
    print("=" * 60)
    print(f"Total specifications tested: {payload['summary']['total_specs']}")
    print("\nCompiler success rates:")
    for compiler in COMPILERS:
        stats = payload["summary"]["per_compiler"][compiler]
        pct = (stats["success_count"] / stats["total"] * 100) if stats["total"] else 0
        print(f"  {compiler:20s} {stats['success_count']}/{stats['total']} ({pct:.1f}%)")

    failed = payload["summary"]["failed_specs"]
    if failed:
        print(f"\nSpecs with at least one failing compiler: {len(failed)}")
        for entry in failed[:10]:
            print(f"  {entry['spec']}: {', '.join(entry['failed_compilers'])}")
        if len(failed) > 10:
            print(f"  ... and {len(failed) - 10} more")

    return 0


if __name__ == "__main__":
    sys.exit(main())
