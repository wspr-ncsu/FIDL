#!/usr/bin/env python3
"""
Generate a bar chart and table showing which mutation strategies lead to differentials.

Parses mutation_strategy_names_json from crash_metadata.csv files and counts
how often each strategy appears in differential-producing inputs.

Usage:
  python3 plot_mutation_strategies.py --crashes-dir harness_automation/crashes
  python3 plot_mutation_strategies.py --crashes-dir harness_automation/crashes --top 20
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

csv.field_size_limit(sys.maxsize)


def parse_csv_files(crashes_dir: str, filter_pattern: str = None) -> list[list[str]]:
    """
    Find and parse all crash_metadata.csv files.
    Returns a list of strategy-name lists (one per differential event).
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

    all_strategies = []  # list of strategy-name lists
    parse_errors = 0

    for csv_path in csv_files:
        try:
            with open(csv_path, "r") as f:
                reader = csv.DictReader(f)
                for row in reader:
                    try:
                        names_json = row.get("mutation_strategy_names_json", "[]")
                        names = json.loads(names_json)
                        if names:
                            all_strategies.append(names)
                    except (json.JSONDecodeError, KeyError):
                        parse_errors += 1
                        continue
        except Exception as e:
            print(f"Error reading {csv_path}: {e}", file=sys.stderr)
            continue

    if parse_errors > 0:
        print(f"Warning: {parse_errors} rows had parse errors", file=sys.stderr)

    print(f"Parsed {len(all_strategies)} differential events with strategy data", file=sys.stderr)
    return all_strategies


def compute_strategy_counts(all_strategies: list[list[str]]) -> dict:
    """
    Count individual strategy occurrences and strategy-pair (pipeline) occurrences.
    Returns dict with 'individual' and 'pipelines' Counters.
    """
    individual = Counter()
    pipelines = Counter()

    for strategy_list in all_strategies:
        # Count each individual strategy
        for name in strategy_list:
            individual[name] += 1

        # Count the full pipeline as a tuple
        pipeline_key = " → ".join(strategy_list)
        pipelines[pipeline_key] += 1

    return {"individual": individual, "pipelines": pipelines}


def print_table(counts: dict, top_n: int):
    """Print a formatted table to stdout."""
    print("\n" + "=" * 70)
    print("INDIVIDUAL MUTATION STRATEGIES")
    print("=" * 70)
    print(f"{'Strategy':<50} {'Count':>8} {'%':>7}")
    print("-" * 70)

    total = sum(counts["individual"].values())
    for name, count in counts["individual"].most_common(top_n):
        pct = 100.0 * count / total if total > 0 else 0
        print(f"{name:<50} {count:>8} {pct:>6.1f}%")

    print(f"\n{'Total strategy uses:':<50} {total:>8}")

    print("\n" + "=" * 70)
    print("MUTATION PIPELINES (strategy combinations)")
    print("=" * 70)
    print(f"{'Pipeline':<50} {'Count':>8} {'%':>7}")
    print("-" * 70)

    total_pipelines = sum(counts["pipelines"].values())
    for name, count in counts["pipelines"].most_common(top_n):
        display = name if len(name) <= 50 else name[:47] + "..."
        pct = 100.0 * count / total_pipelines if total_pipelines > 0 else 0
        print(f"{display:<50} {count:>8} {pct:>6.1f}%")

    print(f"\n{'Total pipelines:':<50} {total_pipelines:>8}")
    print(f"{'Unique pipelines:':<50} {len(counts['pipelines']):>8}")


def plot_strategies(counts: dict, output_path: str, top_n: int, title: str = None):
    """Generate a horizontal bar chart of strategy counts."""
    try:
        import matplotlib
        matplotlib.use("Agg")
        import matplotlib.pyplot as plt
        from matplotlib.ticker import FuncFormatter
    except ImportError:
        print("Error: matplotlib is required. Install with: pip install matplotlib", file=sys.stderr)
        sys.exit(1)

    individual = counts["individual"]
    top_strategies = individual.most_common(top_n)
    # Reverse so highest is at top
    names = [s[0] for s in reversed(top_strategies)]
    values = [s[1] for s in reversed(top_strategies)]

    fig, ax = plt.subplots(figsize=(10, max(6, len(names) * 0.4)))

    colors = plt.cm.viridis([i / len(names) for i in range(len(names))])
    bars = ax.barh(range(len(names)), values, color=colors, edgecolor="white", linewidth=0.5)

    ax.set_yticks(range(len(names)))
    ax.set_yticklabels(names, fontsize=9)
    ax.set_xlabel("Number of Differentials", fontsize=12)

    def human_count(x, pos):
        if x >= 1000:
            return f"{x/1000:.0f}k" if x % 1000 == 0 else f"{x/1000:.1f}k"
        return f"{x:.0f}"
    ax.xaxis.set_major_formatter(FuncFormatter(human_count))

    # Add count labels on bars
    for bar, val in zip(bars, values):
        label = f"{val:,}"
        ax.text(bar.get_width() + max(values) * 0.01, bar.get_y() + bar.get_height() / 2,
                label, va="center", fontsize=8)

    if title:
        ax.set_title(title, fontsize=14)
    else:
        ax.set_title(f"Top {top_n} Mutation Strategies Leading to Differentials", fontsize=14)

    ax.grid(True, axis="x", alpha=0.3)
    plt.tight_layout()
    plt.savefig(output_path, dpi=150, bbox_inches="tight")
    print(f"\nPlot saved to: {output_path}", file=sys.stderr)


def main():
    parser = argparse.ArgumentParser(
        description="Analyze which mutation strategies lead to differentials"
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
        "--top",
        type=int,
        default=20,
        help="Number of top strategies to show (default: 20)",
    )
    parser.add_argument(
        "--output",
        default="mutation_strategies.png",
        help="Output image file path (default: mutation_strategies.png)",
    )
    parser.add_argument(
        "--title",
        default=None,
        help="Custom plot title",
    )

    args = parser.parse_args()

    all_strategies = parse_csv_files(args.crashes_dir, args.filter)
    if not all_strategies:
        print("No differential events with strategy data found.", file=sys.stderr)
        sys.exit(1)

    counts = compute_strategy_counts(all_strategies)
    print_table(counts, args.top)
    plot_strategies(counts, args.output, args.top, args.title)


if __name__ == "__main__":
    main()
