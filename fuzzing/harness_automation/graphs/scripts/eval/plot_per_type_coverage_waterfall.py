#!/usr/bin/env python3
"""Per-type coverage waterfall: (custom - naive) edge_coverage per ASN.1 type.

For each ASN.1 type, sums final edge_coverage across paired (type, encoding)
jobs in both campaigns, then plots a sorted horizontal bar of the delta.
Top-of-chart entries are where structure-aware mutators contribute the most
absolute coverage; bottom entries are regressions (if any).

Usage:
    python plot_per_type_coverage_waterfall.py \
        --custom-dir ../crashes_all_mutators_april26th \
        --naive-dir ../crashes_naive
"""

import argparse
import sys
from collections import defaultdict
from pathlib import Path

import matplotlib.pyplot as plt
import numpy as np

from _common import extract_type_encoding, find_job_dirs, read_final_metrics

DEFAULT_OUTPUT_PREFIX = Path(__file__).resolve().parents[2] / "output" / "eval" / "per_type_coverage_waterfall"


def main():
    parser = argparse.ArgumentParser(description="Per-type coverage waterfall")
    parser.add_argument("--custom-dir", required=True, type=Path)
    parser.add_argument("--naive-dir", required=True, type=Path)
    parser.add_argument("--top-n", type=int, default=10,
                        help="Top-N entries to highlight (default 10)")
    parser.add_argument("--bottom-n", type=int, default=5,
                        help="Bottom-N entries to highlight (default 5)")
    parser.add_argument("--output", type=Path, default=DEFAULT_OUTPUT_PREFIX)
    args = parser.parse_args()

    args.output.parent.mkdir(parents=True, exist_ok=True)

    custom_jobs = find_job_dirs(args.custom_dir)
    naive_jobs = find_job_dirs(args.naive_dir)
    paired = sorted(set(custom_jobs) & set(naive_jobs))
    if not paired:
        print("ERROR: no paired jobs found", file=sys.stderr)
        sys.exit(1)

    cov_by_type: dict[str, dict[str, int]] = defaultdict(lambda: {"custom": 0, "naive": 0, "pairs": 0})
    for job_id in paired:
        type_name, enc = extract_type_encoding(job_id)
        if enc == "unknown":
            continue
        c = read_final_metrics(custom_jobs[job_id] / "metrics.csv")
        n = read_final_metrics(naive_jobs[job_id] / "metrics.csv")
        if c is None or n is None:
            continue
        cov_by_type[type_name]["custom"] += c["edge_coverage"]
        cov_by_type[type_name]["naive"] += n["edge_coverage"]
        cov_by_type[type_name]["pairs"] += 1

    if not cov_by_type:
        print("ERROR: no usable type-level data", file=sys.stderr)
        sys.exit(1)

    deltas = sorted(
        [(t, v["custom"] - v["naive"], v["pairs"]) for t, v in cov_by_type.items()],
        key=lambda x: x[1],
        reverse=True,
    )

    print(f"Types with paired data: {len(deltas)}")
    print(f"Net positive deltas:    {sum(1 for _, d, _ in deltas if d > 0)}")
    print(f"Net negative deltas:    {sum(1 for _, d, _ in deltas if d < 0)}")
    print(f"Sum of deltas:          {sum(d for _, d, _ in deltas):+d} edges")
    print("Top 5 wins:")
    for t, d, n in deltas[:5]:
        print(f"  {t:<40s}  Δ={d:+d}  (n_pairs={n})")
    print("Bottom 5:")
    for t, d, n in deltas[-5:]:
        print(f"  {t:<40s}  Δ={d:+d}  (n_pairs={n})")

    types = [t for t, _, _ in deltas]
    values = [d for _, d, _ in deltas]
    n = len(types)
    top_n = min(args.top_n, n)
    bottom_n = min(args.bottom_n, max(0, n - top_n))

    colors: list[str] = []
    for i, v in enumerate(values):
        if i < top_n:
            colors.append("#1f6f3d" if v >= 0 else "#7f8c8d")
        elif i >= n - bottom_n:
            colors.append("#922b21" if v <= 0 else "#7f8c8d")
        else:
            colors.append("#bdc3c7")

    height = max(6.0, 0.18 * n)
    fig, ax = plt.subplots(figsize=(10, height))
    y_pos = np.arange(n)[::-1]
    ax.barh(y_pos, values, color=colors, edgecolor="white", linewidth=0.3)
    ax.axvline(0, color="black", linewidth=0.8)
    ax.set_yticks(y_pos)
    ax.set_yticklabels(types, fontsize=6)
    ax.set_xlabel("Δ edge_coverage (custom − naive), summed across encodings")
    ax.set_title(
        f"Per-type coverage gap (n_types = {n}). "
        f"Top {top_n} green, bottom {bottom_n} red."
    )
    ax.grid(axis="x", alpha=0.3)

    fig.tight_layout()
    png_path = args.output.with_suffix(".png")
    pdf_path = args.output.with_suffix(".pdf")
    fig.savefig(png_path, dpi=150)
    fig.savefig(pdf_path)
    plt.close(fig)
    print(f"Wrote {png_path}")
    print(f"Wrote {pdf_path}")


if __name__ == "__main__":
    main()
