#!/usr/bin/env python3
"""Paired box plot of coverage-slope over the final 25% of each run.

Linear-fit slope of edge_coverage vs timestamp_secs over the tail of the run.
A near-zero slope means the run has plateaued; a positive slope means coverage
is still being discovered. Comparing custom vs naive tail slopes shows which
approach saturates sooner.

Usage:
    python plot_coverage_plateau_slope.py \
        --custom-dir ../crashes_all_mutators_april26th \
        --naive-dir ../crashes_naive
"""

import argparse
import sys
from pathlib import Path

import matplotlib.pyplot as plt
import numpy as np
from scipy import stats

from _common import find_job_dirs, read_metrics_series

DEFAULT_OUTPUT_PREFIX = Path(__file__).resolve().parents[2] / "output" / "eval" / "coverage_plateau_slope"


def tail_slope(series: dict, tail_fraction: float) -> float | None:
    """Linear-fit slope of edge_coverage vs timestamp_secs over the last fraction."""
    if series is None:
        return None
    ts = series["timestamps"]
    cov = series["coverage"]
    n = len(ts)
    if n < 4:
        return None
    start = max(1, int(n * (1.0 - tail_fraction)))
    x = np.asarray(ts[start:], dtype=float)
    y = np.asarray(cov[start:], dtype=float)
    if len(x) < 2 or x[-1] == x[0]:
        return None
    slope, _ = np.polyfit(x, y, 1)
    return float(slope)


def main():
    parser = argparse.ArgumentParser(description="Coverage plateau slope")
    parser.add_argument("--custom-dir", required=True, type=Path)
    parser.add_argument("--naive-dir", required=True, type=Path)
    parser.add_argument("--tail-fraction", type=float, default=0.25,
                        help="Fraction of run tail to fit (default 0.25)")
    parser.add_argument("--output", type=Path, default=DEFAULT_OUTPUT_PREFIX)
    args = parser.parse_args()

    args.output.parent.mkdir(parents=True, exist_ok=True)

    custom_jobs = find_job_dirs(args.custom_dir)
    naive_jobs = find_job_dirs(args.naive_dir)
    paired = sorted(set(custom_jobs) & set(naive_jobs))
    if not paired:
        print("ERROR: no paired jobs found", file=sys.stderr)
        sys.exit(1)

    custom_slopes: list[float] = []
    naive_slopes: list[float] = []
    for job_id in paired:
        c_series = read_metrics_series(custom_jobs[job_id] / "metrics.csv")
        n_series = read_metrics_series(naive_jobs[job_id] / "metrics.csv")
        c_slope = tail_slope(c_series, args.tail_fraction)
        n_slope = tail_slope(n_series, args.tail_fraction)
        if c_slope is None or n_slope is None:
            continue
        custom_slopes.append(c_slope)
        naive_slopes.append(n_slope)

    if not custom_slopes:
        print("ERROR: no usable paired series", file=sys.stderr)
        sys.exit(1)

    print(f"Paired jobs with usable series: {len(custom_slopes)}")
    print(f"  Custom median tail slope: {np.median(custom_slopes):.4f} edges/s")
    print(f"  Naive  median tail slope: {np.median(naive_slopes):.4f} edges/s")
    print(f"  Custom still-climbing (>0):  {sum(s > 0 for s in custom_slopes)}/{len(custom_slopes)}")
    print(f"  Naive  still-climbing (>0):  {sum(s > 0 for s in naive_slopes)}/{len(naive_slopes)}")

    p_value = None
    if len(custom_slopes) >= 5:
        try:
            _, p_value = stats.wilcoxon(custom_slopes, naive_slopes, alternative="two-sided")
            print(f"  Wilcoxon p-value: {p_value:.6f}")
        except ValueError as e:
            print(f"  Wilcoxon failed: {e}", file=sys.stderr)

    fig, ax = plt.subplots(figsize=(7, 6))
    positions = [1, 2]
    box = ax.boxplot([custom_slopes, naive_slopes], positions=positions, widths=0.5,
                     patch_artist=True, showfliers=False)
    for patch, color in zip(box["boxes"], ["#3498db", "#e74c3c"]):
        patch.set_facecolor(color)
        patch.set_alpha(0.6)

    rng = np.random.default_rng(42)
    jitter = rng.uniform(-0.06, 0.06, size=len(custom_slopes))
    for i, (c, n) in enumerate(zip(custom_slopes, naive_slopes)):
        ax.plot([positions[0] + jitter[i], positions[1] + jitter[i]], [c, n],
                color="gray", alpha=0.25, linewidth=0.6, zorder=1)
        ax.scatter(positions[0] + jitter[i], c, color="#3498db", s=14, alpha=0.7, zorder=2)
        ax.scatter(positions[1] + jitter[i], n, color="#e74c3c", s=14, alpha=0.7, zorder=2)

    ax.axhline(0, color="black", linewidth=0.8, alpha=0.6)
    ax.set_xticks(positions)
    ax.set_xticklabels(["Custom mutators", "Naive bit-flip"])
    ax.set_ylabel(f"Coverage slope over final {int(args.tail_fraction * 100)}% (edges/sec)")
    title = "Coverage plateau slope: still climbing or saturated?"
    if p_value is not None:
        sig = " *" if p_value < 0.05 else ""
        title += f"\nWilcoxon p = {p_value:.4g}{sig}  (n = {len(custom_slopes)})"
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
