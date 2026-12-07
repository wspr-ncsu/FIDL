#!/usr/bin/env python3
"""Stacked-bar comparison of crash_category composition (custom vs naive).

Aggregates crash_category counts across all paired (type, encoding) jobs.
Top panel: normalized percent composition. Bottom panel: raw counts.

Hypothesis: naive bit-flipping concentrates on shallow decode_disagreement,
while structure-aware mutators reach deeper semantic categories like
round_trip_mismatch and content_mismatch.

Usage:
    python plot_crash_category_composition.py \
        --custom-dir ../crashes_all_mutators_april26th \
        --naive-dir ../crashes_naive
"""

import argparse
import sys
from collections import Counter
from pathlib import Path

import matplotlib.pyplot as plt
import numpy as np

from _common import CATEGORY_PALETTE, find_job_dirs, read_crash_categories

DEFAULT_OUTPUT_PREFIX = Path(__file__).resolve().parents[2] / "output" / "eval" / "crash_category_composition"


def aggregate_categories(jobs: dict[str, Path], paired_ids: list[str]) -> Counter:
    total: Counter = Counter()
    for job_id in paired_ids:
        total.update(read_crash_categories(jobs[job_id] / "crash_metadata.csv"))
    return total


def main():
    parser = argparse.ArgumentParser(description="Crash-category composition")
    parser.add_argument("--custom-dir", required=True, type=Path)
    parser.add_argument("--naive-dir", required=True, type=Path)
    parser.add_argument("--output", type=Path, default=DEFAULT_OUTPUT_PREFIX)
    args = parser.parse_args()

    args.output.parent.mkdir(parents=True, exist_ok=True)

    custom_jobs = find_job_dirs(args.custom_dir)
    naive_jobs = find_job_dirs(args.naive_dir)
    paired = sorted(set(custom_jobs) & set(naive_jobs))
    if not paired:
        print("ERROR: no paired jobs found", file=sys.stderr)
        sys.exit(1)

    custom_counts = aggregate_categories(custom_jobs, paired)
    naive_counts = aggregate_categories(naive_jobs, paired)

    all_categories = sorted(set(custom_counts) | set(naive_counts),
                            key=lambda c: -(custom_counts[c] + naive_counts[c]))
    if not all_categories:
        print("ERROR: no crash categories observed in either campaign", file=sys.stderr)
        sys.exit(1)

    print(f"Paired jobs: {len(paired)}")
    print(f"Custom total differentials: {sum(custom_counts.values())}")
    print(f"Naive  total differentials: {sum(naive_counts.values())}")
    print("Categories (custom, naive):")
    for cat in all_categories:
        print(f"  {cat:24s}  {custom_counts[cat]:>8d}  {naive_counts[cat]:>8d}")

    custom_total = max(1, sum(custom_counts.values()))
    naive_total = max(1, sum(naive_counts.values()))

    fig, (ax_pct, ax_abs) = plt.subplots(2, 1, figsize=(10, 5), sharex=False)

    labels = ["Custom mutators", "Naive bit-flip"]
    y_pos = np.arange(2)

    pct_left = np.zeros(2)
    abs_left = np.zeros(2)
    for cat in all_categories:
        color = CATEGORY_PALETTE.get(cat, "#7f8c8d")
        pct_vals = np.array([custom_counts[cat] / custom_total * 100.0,
                             naive_counts[cat] / naive_total * 100.0])
        ax_pct.barh(y_pos, pct_vals, left=pct_left, color=color, label=cat,
                    edgecolor="white", linewidth=0.5)
        for i, v in enumerate(pct_vals):
            if v >= 4:
                ax_pct.text(pct_left[i] + v / 2, y_pos[i], f"{v:.0f}%",
                            ha="center", va="center", fontsize=8, color="white")
        pct_left += pct_vals

        abs_vals = np.array([custom_counts[cat], naive_counts[cat]], dtype=float)
        ax_abs.barh(y_pos, abs_vals, left=abs_left, color=color, edgecolor="white", linewidth=0.5)
        abs_left += abs_vals

    ax_pct.set_yticks(y_pos)
    ax_pct.set_yticklabels(labels)
    ax_pct.set_xlim(0, 100)
    ax_pct.set_xlabel("% of differentials")
    ax_pct.set_title("Crash-category composition (normalized)")
    ax_pct.legend(loc="upper center", bbox_to_anchor=(0.5, -0.25), ncol=min(len(all_categories), 4),
                  fontsize=8, frameon=False)

    ax_abs.set_yticks(y_pos)
    ax_abs.set_yticklabels(labels)
    ax_abs.set_xlabel("Differentials (raw count)")
    ax_abs.set_title("Crash-category composition (absolute)")

    fig.tight_layout()
    png_path = args.output.with_suffix(".png")
    pdf_path = args.output.with_suffix(".pdf")
    fig.savefig(png_path, dpi=150, bbox_inches="tight")
    fig.savefig(pdf_path, bbox_inches="tight")
    plt.close(fig)
    print(f"Wrote {png_path}")
    print(f"Wrote {pdf_path}")


if __name__ == "__main__":
    main()
