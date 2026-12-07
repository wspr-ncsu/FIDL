#!/usr/bin/env python3
"""
Plot the number of (type, encoding) pairs that have produced at least one
inconsistency, as a function of per-job execution count, for two fuzzing
campaigns.

The y-value at execution count E is the cumulative count of distinct job
subdirectories whose first crash row occurred at execution_count <= E in
their own job.

Usage:
    python3 plot_inconsistent_pairs.py \
        --all-mutators-dir crashes_all_mutators_april26th \
        --naive-dir       crashes_naive_april21 \
        --output          inconsistent_pairs_over_executions.pdf
"""

import argparse
import csv
import sys
from pathlib import Path

import numpy as np

csv.field_size_limit(sys.maxsize)
DEFAULT_OUTPUT_DIR = Path(__file__).resolve().parents[1] / "output"


def first_crash_executions(job_dir: Path):
    """Return the execution_count of the earliest crash row in this job, or None."""
    crashes_path = job_dir / "crash_metadata.csv"
    if not crashes_path.exists():
        return None

    min_exec = None
    try:
        with open(crashes_path) as f:
            reader = csv.DictReader(f)
            for row in reader:
                try:
                    ec = int(row["execution_count"])
                except (KeyError, TypeError, ValueError):
                    continue
                if min_exec is None or ec < min_exec:
                    min_exec = ec
    except FileNotFoundError:
        return None

    return float(min_exec) if min_exec is not None else None


def collect_first_crashes(base_dir: Path) -> tuple[int, list[float]]:
    """Return (total_jobs_scanned, sorted_first_crash_executions_list)."""
    job_dirs = [p for p in base_dir.iterdir() if p.is_dir()]
    total = len(job_dirs)
    counts = []
    for jd in job_dirs:
        c = first_crash_executions(jd)
        if c is not None:
            counts.append(c)
    counts.sort()
    return total, counts


def step_curve(values: list[float], max_x: float):
    """
    Build x/y arrays for a step function: y(x) = count of values <= x.
    Returns numpy arrays suitable for ax.step(..., where='post').
    """
    if not values:
        return np.array([0.0, max_x]), np.array([0, 0])

    xs = [0.0]
    ys = [0]
    for i, v in enumerate(values, start=1):
        if v > max_x:
            break
        xs.append(v)
        ys.append(i)
    xs.append(max_x)
    ys.append(ys[-1])
    return np.array(xs), np.array(ys)


def plot_broken(all_counts, naive_counts, max_executions, output_path: Path):
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    from matplotlib.ticker import FuncFormatter

    all_x, all_y = step_curve(all_counts, max_executions)
    naive_x, naive_y = step_curve(naive_counts, max_executions)

    ymax = max(all_y.max(), naive_y.max())
    upper_floor = 1000 if ymax > 1200 else max(0, int(ymax * 0.6))
    upper_ceil = int(np.ceil((ymax + 20) / 50.0) * 50)

    # Two stacked axes sharing x, with a y-axis break.
    fig, (ax_top, ax_bot) = plt.subplots(
        2, 1, sharex=True,
        figsize=(8, 6),
        gridspec_kw={"height_ratios": [4, 1], "hspace": 0.05},
    )

    color_full = "#6c8cff"
    color_naive = "#ef7d57"

    for ax in (ax_top, ax_bot):
        ax.step(all_x, all_y, where="post",
                label="Full Setup (all mutators)", color=color_full, linewidth=2)
        ax.step(naive_x, naive_y, where="post",
                label="Byte Mutation Only (naive)", color=color_naive, linewidth=2)
        ax.grid(True, alpha=0.3, linestyle="--")

    ax_top.set_ylim(upper_floor, upper_ceil)
    ax_bot.set_ylim(0, upper_floor)

    ax_top.spines["bottom"].set_visible(False)
    ax_bot.spines["top"].set_visible(False)
    ax_top.tick_params(labeltop=False, bottom=False)
    ax_bot.xaxis.tick_bottom()

    # Diagonal break marks
    d = 0.012
    kwargs = dict(transform=ax_top.transAxes, color="k", clip_on=False, linewidth=1)
    ax_top.plot((-d, +d), (-d, +d), **kwargs)
    ax_top.plot((1 - d, 1 + d), (-d, +d), **kwargs)
    kwargs.update(transform=ax_bot.transAxes)
    dy = d * 4
    ax_bot.plot((-d, +d), (1 - dy, 1 + dy), **kwargs)
    ax_bot.plot((1 - d, 1 + d), (1 - dy, 1 + dy), **kwargs)

    def fmt_execs(x, pos):
        if x >= 1_000_000:
            return f"{x / 1_000_000:.1f}M".rstrip("0").rstrip(".") + "M" \
                if False else f"{x / 1_000_000:.1f}M"
        if x >= 1_000:
            return f"{x / 1_000:.0f}k"
        return f"{x:.0f}"

    ax_bot.set_xlim(0, max_executions)
    ax_bot.xaxis.set_major_formatter(FuncFormatter(fmt_execs))
    ax_bot.set_xlabel("Executions (per job)", fontsize=12)

    fig.supylabel("Inconsistent Pairs", fontsize=12, x=0.02)
    ax_top.set_title("Inconsistent parser pairs vs. per-job execution count", fontsize=13)
    ax_top.legend(loc="center right", fontsize=11)

    fig.tight_layout()
    fig.savefig(output_path, dpi=150, bbox_inches="tight")
    print(f"Saved plot to: {output_path.resolve()}", file=sys.stderr)


def main():
    p = argparse.ArgumentParser(description=__doc__.splitlines()[1])
    p.add_argument("--all-mutators-dir", required=True, type=Path)
    p.add_argument("--naive-dir", required=True, type=Path)
    p.add_argument("--output", type=Path,
                   default=DEFAULT_OUTPUT_DIR / "inconsistent_pairs_over_executions.pdf")
    p.add_argument("--max-executions", type=float, default=500_000.0,
                   help="Right edge of the x-axis in executions (default: 500000)")
    args = p.parse_args()
    args.output.parent.mkdir(parents=True, exist_ok=True)

    max_x = args.max_executions

    print(f"Scanning {args.all_mutators_dir} ...", file=sys.stderr)
    all_total, all_counts = collect_first_crashes(args.all_mutators_dir)
    print(f"  {all_total} job dirs scanned, {len(all_counts)} with crashes "
          f"({sum(1 for c in all_counts if c <= max_x)} within "
          f"{max_x:g} executions)", file=sys.stderr)

    print(f"Scanning {args.naive_dir} ...", file=sys.stderr)
    naive_total, naive_counts = collect_first_crashes(args.naive_dir)
    print(f"  {naive_total} job dirs scanned, {len(naive_counts)} with crashes "
          f"({sum(1 for c in naive_counts if c <= max_x)} within "
          f"{max_x:g} executions)", file=sys.stderr)

    plot_broken(all_counts, naive_counts, max_x, args.output)


if __name__ == "__main__":
    main()
