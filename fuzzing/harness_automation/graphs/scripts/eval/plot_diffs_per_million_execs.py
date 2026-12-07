#!/usr/bin/env python3
"""Paired box plot of differentials-per-million-executions (custom vs naive).

Normalizes for the throughput overhead of structure-aware mutators: even if
custom is slower in wall-clock terms, this asks whether each execution is more
likely to surface a differential.

Usage:
    python plot_diffs_per_million_execs.py \
        --custom-dir ../crashes_all_mutators_april26th \
        --naive-dir ../crashes_naive
"""

import argparse
import sys
from pathlib import Path

import matplotlib.pyplot as plt
import numpy as np
from scipy import stats

from _common import find_job_dirs, read_final_metrics

DEFAULT_OUTPUT_PREFIX = Path(__file__).resolve().parents[2] / "output" / "eval" / "diffs_per_million_execs"


def diffs_per_million(metrics: dict) -> float | None:
    if metrics is None or metrics["executions"] <= 0:
        return None
    return metrics["solutions"] / metrics["executions"] * 1e6


def main():
    parser = argparse.ArgumentParser(description="Differentials per million executions")
    parser.add_argument("--custom-dir", required=True, type=Path)
    parser.add_argument("--naive-dir", required=True, type=Path)
    parser.add_argument("--output", type=Path, default=DEFAULT_OUTPUT_PREFIX,
                        help="Output path prefix (writes .png and .pdf)")
    args = parser.parse_args()

    args.output.parent.mkdir(parents=True, exist_ok=True)

    custom_jobs = find_job_dirs(args.custom_dir)
    naive_jobs = find_job_dirs(args.naive_dir)
    paired = sorted(set(custom_jobs) & set(naive_jobs))
    if not paired:
        print("ERROR: no paired jobs found", file=sys.stderr)
        sys.exit(1)

    custom_vals: list[float] = []
    naive_vals: list[float] = []
    for job_id in paired:
        c = diffs_per_million(read_final_metrics(custom_jobs[job_id] / "metrics.csv"))
        n = diffs_per_million(read_final_metrics(naive_jobs[job_id] / "metrics.csv"))
        if c is None or n is None:
            continue
        custom_vals.append(c)
        naive_vals.append(n)

    if not custom_vals:
        print("ERROR: no usable paired metrics", file=sys.stderr)
        sys.exit(1)

    print(f"Paired jobs with usable metrics: {len(custom_vals)}")
    print(f"  Custom median: {np.median(custom_vals):.3f} diffs/M-execs")
    print(f"  Naive  median: {np.median(naive_vals):.3f} diffs/M-execs")
    p_value = None
    if len(custom_vals) >= 5:
        try:
            _, p_value = stats.wilcoxon(custom_vals, naive_vals, alternative="two-sided")
            print(f"  Wilcoxon p-value: {p_value:.6f}")
        except ValueError as e:
            print(f"  Wilcoxon failed: {e}", file=sys.stderr)

    fig, ax = plt.subplots(figsize=(7, 6))

    positions = [1, 2]
    box = ax.boxplot([custom_vals, naive_vals], positions=positions, widths=0.5,
                     patch_artist=True, showfliers=False)
    for patch, color in zip(box["boxes"], ["#3498db", "#e74c3c"]):
        patch.set_facecolor(color)
        patch.set_alpha(0.6)

    rng = np.random.default_rng(42)
    jitter = rng.uniform(-0.06, 0.06, size=len(custom_vals))
    for i, (c, n) in enumerate(zip(custom_vals, naive_vals)):
        ax.plot([positions[0] + jitter[i], positions[1] + jitter[i]], [c, n],
                color="gray", alpha=0.25, linewidth=0.6, zorder=1)
        ax.scatter(positions[0] + jitter[i], c, color="#3498db", s=14, alpha=0.7, zorder=2)
        ax.scatter(positions[1] + jitter[i], n, color="#e74c3c", s=14, alpha=0.7, zorder=2)

    ax.set_xticks(positions)
    ax.set_xticklabels(["Custom mutators", "Naive bit-flip"])
    ax.set_ylabel("Differentials per million executions")
    title = "Throughput-normalized differential discovery"
    if p_value is not None:
        sig = " *" if p_value < 0.05 else ""
        title += f"\nWilcoxon p = {p_value:.4g}{sig}  (n = {len(custom_vals)})"
    ax.set_title(title)
    ax.grid(axis="y", alpha=0.3)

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
