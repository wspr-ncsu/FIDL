#!/usr/bin/env python3
"""
Generate a CDF line plot of cumulative differentials over time, per compiler.

Uses majority-vote heuristic to attribute differentials:
  - 2 compilers disagree → both blamed
  - 3+ compilers → minority is blamed
  - process_crash / timeout → single compiler blamed

Usage:
  python3 plot_differentials.py --crashes-dir harness_automation/crashes
  python3 plot_differentials.py --crashes-dir harness_automation/crashes --filter "*_ber"
  python3 plot_differentials.py --crashes-dir harness_automation/crashes --x-axis executions
"""

import argparse
import csv
import glob
import json
import os
import re
import sys
from collections import Counter, defaultdict
from datetime import datetime

# Increase CSV field size limit for large hex-encoded input fields
csv.field_size_limit(sys.maxsize)


def extract_compiler_name(impl_path: str) -> str:
    """
    Extract compiler name from an implementation binary path.

    Examples:
      /data/git/idl-diff/harness/build/asn1c_derecode_Data_ber → asn1c
      /data/git/idl-diff/harness/rasn/target/release/rasn_Data_ber → rasn
      /data/.../asn1scc_Data_ber → asn1scc
    """
    basename = os.path.basename(impl_path)
    # The compiler name is the prefix before the first _ that starts a known suffix
    # Pattern: <compiler>_<optional_mode>_<TypeName>_<encoding>
    # For asn1c: asn1c_derecode_FeatureSetDownlinkPerCC_v1730_aper
    #   → compiler is "asn1c"
    # For rasn: rasn_FeatureSetDownlinkPerCC-v1730_aper
    #   → compiler is "rasn"
    # Heuristic: take everything before the first _ as compiler name,
    # BUT handle "asn1c_derecode" as a known compound prefix
    known_prefixes = ["asn1c_derecode", "asn1c"]
    for prefix in known_prefixes:
        if basename.startswith(prefix + "_") or basename == prefix:
            return "asn1c"

    # Otherwise, take the first component before _
    parts = basename.split("_")
    return parts[0]


def attribute_differential(crash_category: str, classification: dict) -> list[str]:
    """
    Given a crash classification, return a list of compiler names that are
    'blamed' for the differential using majority-vote heuristic.
    """
    if crash_category == "decode_disagreement":
        failed = classification.get("failed_impls", [])
        succeeded = classification.get("succeeded_impls", [])
        failed_compilers = [extract_compiler_name(p) for p in failed]
        succeeded_compilers = [extract_compiler_name(p) for p in succeeded]

        if len(failed) == 0 and len(succeeded) == 0:
            return []

        # Majority vote: minority is blamed
        if len(failed) < len(succeeded):
            return failed_compilers  # fewer failed → they're the odd ones out
        elif len(succeeded) < len(failed):
            return succeeded_compilers  # fewer succeeded → they decoded when they shouldn't have
        else:
            # Equal split (e.g., 1 vs 1) → blame both sides
            return failed_compilers + succeeded_compilers

    elif crash_category == "process_crash":
        impl_name = classification.get("crashed_impl", "")
        return [extract_compiler_name(impl_name)] if impl_name else []

    elif crash_category == "timeout":
        impl_name = classification.get("hung_impl", "")
        return [extract_compiler_name(impl_name)] if impl_name else []

    elif crash_category == "round_trip_mismatch":
        impls = classification.get("differing_impls", [])
        compilers = [extract_compiler_name(p) for p in impls]
        # Majority vote among all compilers in the run
        # Since we only have the differing ones listed, all are blamed
        # (they all differ from the original)
        return compilers

    elif crash_category in ("content_mismatch", "length_mismatch"):
        impls = classification.get("impls", [])
        if not impls:
            # For length_mismatch, data is in impl_sizes
            impl_sizes = classification.get("impl_sizes", [])
            if impl_sizes:
                # Group by output size, minority is blamed
                size_groups = defaultdict(list)
                for impl_entry in impl_sizes:
                    if isinstance(impl_entry, list) and len(impl_entry) == 2:
                        name, size = impl_entry
                        compiler = extract_compiler_name(name)
                        size_groups[size].append(compiler)

                if len(size_groups) >= 2:
                    # Find the majority size
                    sorted_groups = sorted(size_groups.items(), key=lambda x: len(x[1]), reverse=True)
                    majority_count = len(sorted_groups[0][1])
                    blamed = []
                    for size, compilers_in_group in sorted_groups:
                        if len(compilers_in_group) < majority_count:
                            blamed.extend(compilers_in_group)
                    # If all groups are the same size, blame everyone
                    if not blamed:
                        for _, compilers_in_group in sorted_groups:
                            blamed.extend(compilers_in_group)
                    return blamed
            return []

        compilers = [extract_compiler_name(p) for p in impls]
        # For content_mismatch with impls list, all are involved
        # Could do majority vote if we had the actual output bytes, but we don't here
        return compilers

    return []


def parse_csv_files(crashes_dir: str, filter_pattern: str = None) -> list[dict]:
    """
    Find and parse all crash_metadata.csv files under the crashes directory.
    Returns a list of dicts with: timestamp, execution_count, blamed_compilers, crash_category, tuple_name
    """
    if filter_pattern:
        pattern = os.path.join(crashes_dir, filter_pattern, "crash_metadata.csv")
    else:
        pattern = os.path.join(crashes_dir, "*", "crash_metadata.csv")

    csv_files = sorted(glob.glob(pattern))
    if not csv_files:
        print(f"No crash_metadata.csv files found matching: {pattern}", file=sys.stderr)
        sys.exit(1)

    print(f"Found {len(csv_files)} crash_metadata.csv files", file=sys.stderr)

    events = []
    parse_errors = 0

    for csv_path in csv_files:
        tuple_name = os.path.basename(os.path.dirname(csv_path))
        try:
            with open(csv_path, "r") as f:
                reader = csv.DictReader(f)
                for row in reader:
                    try:
                        ts_str = row["timestamp"]
                        # Parse RFC3339 timestamp
                        # Handle both +00:00 and Z suffixes
                        ts_str_clean = ts_str.replace("+00:00", "+0000").replace("Z", "+0000")
                        # Python 3.7+ fromisoformat doesn't handle all RFC3339 variants
                        # Use a more robust approach
                        try:
                            ts = datetime.fromisoformat(ts_str.replace("Z", "+00:00"))
                        except ValueError:
                            # Fallback: strip fractional seconds
                            ts = datetime.fromisoformat(
                                re.sub(r"\.\d+", "", ts_str).replace("Z", "+00:00")
                            )

                        exec_count = int(row["execution_count"])
                        crash_category = row["crash_category"]
                        classification_json = row["crash_classification_json"]
                        classification = json.loads(classification_json)

                        blamed = attribute_differential(crash_category, classification)
                        if blamed:
                            events.append({
                                "timestamp": ts,
                                "execution_count": exec_count,
                                "blamed_compilers": blamed,
                                "crash_category": crash_category,
                                "tuple_name": tuple_name,
                            })
                    except (KeyError, ValueError, json.JSONDecodeError) as e:
                        parse_errors += 1
                        continue
        except Exception as e:
            print(f"Error reading {csv_path}: {e}", file=sys.stderr)
            continue

    if parse_errors > 0:
        print(f"Warning: {parse_errors} rows had parse errors and were skipped", file=sys.stderr)

    print(f"Parsed {len(events)} differential events total", file=sys.stderr)
    return events


def compute_cdf(events: list[dict], x_axis: str = "time") -> dict[str, list]:
    """
    Compute CDF data: for each compiler, a sorted list of (x_value, cumulative_count) pairs.
    """
    # Collect all (x_val, compiler) tuples
    compiler_events = defaultdict(list)

    for event in events:
        if x_axis == "time":
            x_val = event["timestamp"]
        else:
            x_val = event["execution_count"]

        for compiler in event["blamed_compilers"]:
            compiler_events[compiler].append(x_val)

    # Sort and compute cumulative counts
    cdf_data = {}
    for compiler, x_vals in compiler_events.items():
        x_vals.sort()
        cdf_points = []
        for i, x in enumerate(x_vals, 1):
            cdf_points.append((x, i))
        cdf_data[compiler] = cdf_points

    return cdf_data


def plot_cdf(cdf_data: dict, x_axis: str, output_path: str, title: str = None):
    """
    Plot CDF lines using matplotlib.
    """
    try:
        import matplotlib
        matplotlib.use("Agg")  # Non-interactive backend
        import matplotlib.pyplot as plt
        import matplotlib.dates as mdates
    except ImportError:
        print("Error: matplotlib is required. Install with: pip install matplotlib", file=sys.stderr)
        sys.exit(1)

    # Color palette for compilers
    colors = ["#e74c3c", "#3498db", "#2ecc71", "#f39c12", "#9b59b6", "#1abc9c", "#e67e22", "#34495e"]

    fig, ax = plt.subplots(figsize=(10, 6))

    sorted_compilers = sorted(cdf_data.keys())
    for i, compiler in enumerate(sorted_compilers):
        points = cdf_data[compiler]
        x_vals = [p[0] for p in points]
        y_vals = [p[1] for p in points]
        color = colors[i % len(colors)]
        ax.step(x_vals, y_vals, where="post", label=compiler, color=color, linewidth=2)

    if x_axis == "time":
        ax.set_xlabel("Time", fontsize=12)
        fig.autofmt_xdate()
        ax.xaxis.set_major_formatter(mdates.DateFormatter("%H:%M"))
    else:
        ax.set_xlabel("Execution Count", fontsize=12)
        from matplotlib.ticker import FuncFormatter
        def human_readable_count(x, pos):
            if x >= 1_000_000:
                return f"{x / 1_000_000:.0f}M" if x % 1_000_000 == 0 else f"{x / 1_000_000:.1f}M"
            elif x >= 1_000:
                return f"{x / 1_000:.0f}k" if x % 1_000 == 0 else f"{x / 1_000:.1f}k"
            else:
                return f"{x:.0f}"
        ax.xaxis.set_major_formatter(FuncFormatter(human_readable_count))

    ax.set_ylabel("Cumulative Differentials Found", fontsize=12)
    ax.legend(fontsize=11, loc="upper left")
    ax.grid(True, alpha=0.3)

    if title:
        ax.set_title(title, fontsize=14)
    else:
        ax.set_title("Cumulative Differentials Over Time by Compiler", fontsize=14)

    plt.tight_layout()
    plt.savefig(output_path, dpi=150, bbox_inches="tight")
    print(f"Plot saved to: {output_path}", file=sys.stderr)


def main():
    parser = argparse.ArgumentParser(
        description="Generate CDF line plot of differentials per compiler"
    )
    parser.add_argument(
        "--crashes-dir",
        default="harness_automation/crashes",
        help="Directory containing crash subdirectories (default: harness_automation/crashes)",
    )
    parser.add_argument(
        "--filter",
        default=None,
        help="Glob pattern to filter (type, encoding) tuples (e.g., '*_ber', 'Data_*')",
    )
    parser.add_argument(
        "--x-axis",
        choices=["time", "executions"],
        default="executions",
        help="X-axis metric: wall-clock time or execution count (default: executions)",
    )
    parser.add_argument(
        "--output",
        default="differential_cdf.png",
        help="Output image file path (default: differential_cdf.png)",
    )
    parser.add_argument(
        "--title",
        default=None,
        help="Custom plot title",
    )

    args = parser.parse_args()

    events = parse_csv_files(args.crashes_dir, args.filter)
    if not events:
        print("No differential events found.", file=sys.stderr)
        sys.exit(1)

    cdf_data = compute_cdf(events, args.x_axis)

    # Print summary
    print("\nCompiler differential counts:", file=sys.stderr)
    for compiler in sorted(cdf_data.keys()):
        count = len(cdf_data[compiler])
        print(f"  {compiler}: {count} differentials", file=sys.stderr)

    plot_cdf(cdf_data, args.x_axis, args.output, args.title)


if __name__ == "__main__":
    main()
