#!/usr/bin/env python3
"""Plot coverage-over-time comparison between custom mutator and havoc baseline.

Reads metrics.csv files from both run output directories and generates:
1. Per-job coverage-over-time plots (optional, with --per-job)
2. Aggregate median + IQR band plot across all jobs

Usage:
    python plot_coverage_comparison.py --custom-dir ./crashes_custom --havoc-dir ./crashes_havoc
"""

import argparse
import csv
from pathlib import Path

import matplotlib.pyplot as plt
import numpy as np


def read_metrics(metrics_path: Path) -> dict[str, list]:
    """Read a metrics.csv file and return columns as dict of lists."""
    data = {"timestamp_secs": [], "edge_coverage": [], "corpus_size": [],
            "executions": [], "solutions": []}
    with open(metrics_path) as f:
        reader = csv.DictReader(f)
        for row in reader:
            required = ["timestamp_secs", "edge_coverage", "corpus_size", "executions", "solutions"]
            if any(row.get(k) is None for k in required):
                continue
            try:
                data["timestamp_secs"].append(float(row["timestamp_secs"].strip("\x00")))
                data["edge_coverage"].append(int(row["edge_coverage"].strip("\x00")))
                data["corpus_size"].append(int(row["corpus_size"].strip("\x00")))
                data["executions"].append(int(row["executions"].strip("\x00")))
                data["solutions"].append(int(row["solutions"].strip("\x00")))
            except (ValueError, AttributeError):
                continue
    return data


def find_job_dirs(base_dir: Path) -> dict[str, Path]:
    """Find all job directories containing metrics.csv files."""
    jobs = {}
    for metrics_file in base_dir.rglob("metrics.csv"):
        job_dir = metrics_file.parent
        job_id = job_dir.name
        jobs[job_id] = job_dir
    return jobs


def interpolate_to_common_time(times: list[float], values: list[float],
                                common_times: np.ndarray) -> np.ndarray:
    """Interpolate a time series to common time points."""
    if not times:
        return np.zeros_like(common_times)
    return np.interp(common_times, times, values, left=0, right=values[-1])


def plot_aggregate(custom_jobs: dict, havoc_jobs: dict, paired_ids: list[str],
                   metric: str, output_path: Path, max_time: float = 7200):
    """Plot aggregate median + IQR bands across all jobs."""
    # Common time axis (every 15 seconds up to max_time)
    common_times = np.arange(0, max_time + 1, 15)

    # Normalize each job's metric to [0, 1] by its maximum, then aggregate
    custom_curves = []
    havoc_curves = []

    for job_id in paired_ids:
        custom_data = read_metrics(custom_jobs[job_id] / "metrics.csv")
        havoc_data = read_metrics(havoc_jobs[job_id] / "metrics.csv")

        c_interp = interpolate_to_common_time(
            custom_data["timestamp_secs"], custom_data[metric], common_times)
        h_interp = interpolate_to_common_time(
            havoc_data["timestamp_secs"], havoc_data[metric], common_times)

        # Normalize by max across both runs for this job
        max_val = max(c_interp.max(), h_interp.max(), 1)
        custom_curves.append(c_interp / max_val)
        havoc_curves.append(h_interp / max_val)

    custom_arr = np.array(custom_curves)
    havoc_arr = np.array(havoc_curves)

    # Compute median and IQR
    custom_median = np.median(custom_arr, axis=0)
    custom_q25 = np.percentile(custom_arr, 25, axis=0)
    custom_q75 = np.percentile(custom_arr, 75, axis=0)

    havoc_median = np.median(havoc_arr, axis=0)
    havoc_q25 = np.percentile(havoc_arr, 25, axis=0)
    havoc_q75 = np.percentile(havoc_arr, 75, axis=0)

    # Convert time to minutes for readability
    time_minutes = common_times / 60

    fig, ax = plt.subplots(figsize=(10, 6))

    ax.plot(time_minutes, custom_median, color="tab:blue", label="Custom (median)", linewidth=2)
    ax.fill_between(time_minutes, custom_q25, custom_q75, color="tab:blue", alpha=0.2, label="Custom (IQR)")

    ax.plot(time_minutes, havoc_median, color="tab:red", label="Havoc (median)", linewidth=2)
    ax.fill_between(time_minutes, havoc_q25, havoc_q75, color="tab:red", alpha=0.2, label="Havoc (IQR)")

    ax.set_xlabel("Time (minutes)")
    ax.set_ylabel(f"Normalized {metric.replace('_', ' ').title()}")
    ax.set_title(f"Coverage Over Time: Custom vs Havoc ({len(paired_ids)} jobs)")
    ax.legend()
    ax.grid(True, alpha=0.3)
    ax.set_xlim(0, max_time / 60)
    ax.set_ylim(0, 1.05)

    fig.tight_layout()
    fig.savefig(output_path, dpi=150)
    print(f"Saved aggregate plot to: {output_path}")
    plt.close(fig)


def plot_per_job(custom_jobs: dict, havoc_jobs: dict, job_id: str,
                 metric: str, output_dir: Path):
    """Plot a single job's coverage-over-time comparison."""
    custom_data = read_metrics(custom_jobs[job_id] / "metrics.csv")
    havoc_data = read_metrics(havoc_jobs[job_id] / "metrics.csv")

    fig, ax = plt.subplots(figsize=(8, 5))

    c_time_min = [t / 60 for t in custom_data["timestamp_secs"]]
    h_time_min = [t / 60 for t in havoc_data["timestamp_secs"]]

    ax.plot(c_time_min, custom_data[metric], color="tab:blue", label="Custom", linewidth=1.5)
    ax.plot(h_time_min, havoc_data[metric], color="tab:red", label="Havoc", linewidth=1.5)

    ax.set_xlabel("Time (minutes)")
    ax.set_ylabel(metric.replace("_", " ").title())
    ax.set_title(f"{job_id}: {metric.replace('_', ' ').title()} Over Time")
    ax.legend()
    ax.grid(True, alpha=0.3)

    fig.tight_layout()
    out_path = output_dir / f"{job_id}_{metric}.png"
    fig.savefig(out_path, dpi=100)
    plt.close(fig)


def main():
    parser = argparse.ArgumentParser(description="Plot coverage comparison")
    parser.add_argument("--custom-dir", required=True, type=Path)
    parser.add_argument("--havoc-dir", required=True, type=Path)
    parser.add_argument("--output-dir", type=Path, default=Path("eval_plots"),
                        help="Output directory for plots (default: eval_plots)")
    parser.add_argument("--metric", default="edge_coverage",
                        choices=["edge_coverage", "corpus_size", "solutions"])
    parser.add_argument("--max-time", type=float, default=7200,
                        help="Max time in seconds for x-axis (default: 7200)")
    parser.add_argument("--per-job", action="store_true",
                        help="Also generate per-job plots")
    args = parser.parse_args()

    args.output_dir.mkdir(parents=True, exist_ok=True)

    custom_jobs = find_job_dirs(args.custom_dir)
    havoc_jobs = find_job_dirs(args.havoc_dir)
    paired_ids = sorted(set(custom_jobs.keys()) & set(havoc_jobs.keys()))

    if not paired_ids:
        print("ERROR: No paired jobs found.", file=__import__("sys").stderr)
        __import__("sys").exit(1)

    print(f"Found {len(paired_ids)} paired jobs")

    # Aggregate plot
    plot_aggregate(custom_jobs, havoc_jobs, paired_ids, args.metric,
                   args.output_dir / f"aggregate_{args.metric}.png", args.max_time)

    # Per-job plots
    if args.per_job:
        per_job_dir = args.output_dir / "per_job"
        per_job_dir.mkdir(exist_ok=True)
        for job_id in paired_ids:
            plot_per_job(custom_jobs, havoc_jobs, job_id, args.metric, per_job_dir)
        print(f"Saved {len(paired_ids)} per-job plots to: {per_job_dir}")


if __name__ == "__main__":
    main()
