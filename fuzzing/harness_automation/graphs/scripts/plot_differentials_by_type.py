#!/usr/bin/env python3
"""
Generate a CDF line plot of cumulative differentials over time, per ASN.1 type.

ASN.1 type is read from the ``asn1_type`` column in each crash_metadata.csv.
If the column is missing or empty, the type is extracted from the crash
directory name (pattern: TypeName_encoding).

This aggregates across all encoding types so you can see which ASN.1 types
produce the most differentials overall.

Usage:
  python3 plot_differentials_by_type.py --crashes-dir harness_automation/crashes
  python3 plot_differentials_by_type.py --crashes-dir harness_automation/crashes --x-axis executions
  python3 plot_differentials_by_type.py --crashes-dir harness_automation/crashes --top 10
"""

import argparse
import csv
import glob
import json
import os
import re
import sys
from collections import defaultdict
from datetime import datetime

# Increase CSV field size limit for large hex-encoded input fields
csv.field_size_limit(sys.maxsize)

KNOWN_ENCODINGS = {"ber", "aper", "uper", "oer", "jer", "xer", "per"}


def extract_type_from_dirname(tuple_name: str) -> str:
    """
    Extract ASN.1 type name from a (type, encoding) tuple directory name.

    Examples:
      Data_ber → Data
      FeatureSetDownlinkPerCC-v1730_aper → FeatureSetDownlinkPerCC-v1730
      GNSS-ID_uper → GNSS-ID
    """
    parts = tuple_name.rsplit("_", 1)
    if len(parts) == 2 and parts[1].lower() in KNOWN_ENCODINGS:
        return parts[0]
    return tuple_name


def parse_csv_files(crashes_dir: str, filter_pattern: str = None) -> list[dict]:
    """
    Find and parse all crash_metadata.csv files under the crashes directory.
    Returns a list of dicts with: timestamp, execution_count, asn1_type, tuple_name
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
        fallback_type = extract_type_from_dirname(tuple_name)

        try:
            with open(csv_path, "r") as f:
                reader = csv.DictReader(f)
                for row in reader:
                    try:
                        ts_str = row["timestamp"]
                        try:
                            ts = datetime.fromisoformat(ts_str.replace("Z", "+00:00"))
                        except ValueError:
                            ts = datetime.fromisoformat(
                                re.sub(r"\.\d+", "", ts_str).replace("Z", "+00:00")
                            )

                        exec_count = int(row["execution_count"])

                        # Prefer the explicit asn1_type column; fall back to dir name
                        asn1_type = row.get("asn1_type", "").strip()
                        if not asn1_type:
                            asn1_type = fallback_type

                        events.append({
                            "timestamp": ts,
                            "execution_count": exec_count,
                            "asn1_type": asn1_type,
                            "tuple_name": tuple_name,
                        })
                    except (KeyError, ValueError) as e:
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
    Compute CDF data: for each ASN.1 type, a sorted list of (x_value, cumulative_count) pairs.
    """
    type_events = defaultdict(list)

    for event in events:
        x_val = event["timestamp"] if x_axis == "time" else event["execution_count"]
        type_events[event["asn1_type"]].append(x_val)

    cdf_data = {}
    for asn1_type, x_vals in type_events.items():
        x_vals.sort()
        cdf_points = [(x, i) for i, x in enumerate(x_vals, 1)]
        cdf_data[asn1_type] = cdf_points

    return cdf_data


def plot_cdf(cdf_data: dict, x_axis: str, output_path: str, top_n: int = None, title: str = None):
    """
    Plot CDF lines using matplotlib.

    If top_n is set, only the top N ASN.1 types (by total differential count)
    are plotted; the rest are omitted for readability.
    """
    try:
        import matplotlib
        matplotlib.use("Agg")
        import matplotlib.pyplot as plt
        import matplotlib.dates as mdates
        from matplotlib.ticker import FuncFormatter
    except ImportError:
        print("Error: matplotlib is required. Install with: pip install matplotlib", file=sys.stderr)
        sys.exit(1)

    # Sort types by total differential count (descending) and optionally trim
    sorted_types = sorted(cdf_data.keys(), key=lambda t: len(cdf_data[t]), reverse=True)
    if top_n and top_n < len(sorted_types):
        sorted_types = sorted_types[:top_n]

    # Use a colormap that gives distinct colours for many categories
    cmap = plt.cm.tab20
    color_list = [cmap(i / max(len(sorted_types) - 1, 1)) for i in range(len(sorted_types))]

    fig, ax = plt.subplots(figsize=(12, 7))

    for i, asn1_type in enumerate(sorted_types):
        points = cdf_data[asn1_type]
        x_vals = [p[0] for p in points]
        y_vals = [p[1] for p in points]
        ax.step(x_vals, y_vals, where="post", label=asn1_type, color=color_list[i], linewidth=2)

    if x_axis == "time":
        ax.set_xlabel("Time", fontsize=12)
        fig.autofmt_xdate()
        ax.xaxis.set_major_formatter(mdates.DateFormatter("%H:%M"))
    else:
        ax.set_xlabel("Execution Count", fontsize=12)
        def human_readable_count(x, pos):
            if x >= 1_000_000:
                return f"{x / 1_000_000:.0f}M" if x % 1_000_000 == 0 else f"{x / 1_000_000:.1f}M"
            elif x >= 1_000:
                return f"{x / 1_000:.0f}k" if x % 1_000 == 0 else f"{x / 1_000:.1f}k"
            else:
                return f"{x:.0f}"
        ax.xaxis.set_major_formatter(FuncFormatter(human_readable_count))

    ax.set_ylabel("Cumulative Differentials Found", fontsize=12)
    ax.legend(fontsize=9, loc="upper left", ncol=2)
    ax.grid(True, alpha=0.3)

    if title:
        ax.set_title(title, fontsize=14)
    else:
        label = f"Cumulative Differentials by ASN.1 Type (Top {top_n})" if top_n else "Cumulative Differentials by ASN.1 Type"
        ax.set_title(label, fontsize=14)

    plt.tight_layout()
    plt.savefig(output_path, dpi=150, bbox_inches="tight")
    print(f"Plot saved to: {output_path}", file=sys.stderr)


def main():
    parser = argparse.ArgumentParser(
        description="Generate CDF line plot of differentials per ASN.1 type"
    )
    parser.add_argument(
        "--crashes-dir",
        default="harness_automation/crashes",
        help="Directory containing crash subdirectories (default: harness_automation/crashes)",
    )
    parser.add_argument(
        "--filter",
        default=None,
        help="Glob pattern to filter tuples (e.g., '*_ber')",
    )
    parser.add_argument(
        "--x-axis",
        choices=["time", "executions"],
        default="executions",
        help="X-axis metric (default: executions)",
    )
    parser.add_argument(
        "--top",
        type=int,
        default=None,
        help="Only plot the top N ASN.1 types by differential count",
    )
    parser.add_argument(
        "--output",
        default="differential_cdf_by_type.png",
        help="Output image file path (default: differential_cdf_by_type.png)",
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

    print("\nASN.1 type differential counts:", file=sys.stderr)
    for asn1_type in sorted(cdf_data.keys(), key=lambda t: len(cdf_data[t]), reverse=True):
        count = len(cdf_data[asn1_type])
        print(f"  {asn1_type}: {count} differentials", file=sys.stderr)

    plot_cdf(cdf_data, args.x_axis, args.output, args.top, args.title)


if __name__ == "__main__":
    main()
