#!/usr/bin/env python3
"""Generate evaluation summary: win/loss/tie, exec/sec overhead, differentials.

Reads metrics.csv and crash_metadata.csv from both run directories.

Usage:
    python eval_summary.py --custom-dir ./crashes_custom --havoc-dir ./crashes_havoc
"""

import argparse
import csv
import sys
from pathlib import Path

import numpy as np
from scipy import stats


def find_job_dirs(base_dir: Path) -> dict[str, Path]:
    """Find all job directories containing metrics.csv files."""
    jobs = {}
    for metrics_file in base_dir.rglob("metrics.csv"):
        job_dir = metrics_file.parent
        job_id = job_dir.name
        jobs[job_id] = job_dir
    return jobs


def read_final_metrics(metrics_path: Path) -> dict | None:
    """Read the last row of a metrics.csv file."""
    rows = []
    try:
        with open(metrics_path) as f:
            reader = csv.DictReader(f)
            for row in reader:
                rows.append(row)
    except FileNotFoundError:
        return None
    if not rows:
        return None
    last = rows[-1]
    required = ["timestamp_secs", "executions", "edge_coverage", "corpus_size", "solutions"]
    if any(last.get(k) is None for k in required):
        return None
    try:
        return {
            "timestamp_secs": float(last["timestamp_secs"].strip("\x00")),
            "executions": int(last["executions"].strip("\x00")),
            "edge_coverage": int(last["edge_coverage"].strip("\x00")),
            "corpus_size": int(last["corpus_size"].strip("\x00")),
            "solutions": int(last["solutions"].strip("\x00")),
        }
    except (ValueError, AttributeError):
        return None


def main():
    parser = argparse.ArgumentParser(description="Evaluation summary")
    parser.add_argument("--custom-dir", required=True, type=Path)
    parser.add_argument("--havoc-dir", required=True, type=Path)
    args = parser.parse_args()

    custom_jobs = find_job_dirs(args.custom_dir)
    havoc_jobs = find_job_dirs(args.havoc_dir)
    paired_ids = sorted(set(custom_jobs.keys()) & set(havoc_jobs.keys()))

    if not paired_ids:
        print("ERROR: No paired jobs found.", file=sys.stderr)
        sys.exit(1)

    print(f"=== Evaluation Summary ===")
    print(f"Paired jobs: {len(paired_ids)}")
    print(f"Custom-only jobs: {len(set(custom_jobs) - set(havoc_jobs))}")
    print(f"Havoc-only jobs: {len(set(havoc_jobs) - set(custom_jobs))}")
    print()

    # Collect per-job metrics
    coverage_wins = {"custom": 0, "havoc": 0, "tie": 0}
    differential_wins = {"custom": 0, "havoc": 0, "tie": 0}
    custom_exec_rates = []
    havoc_exec_rates = []
    custom_coverages = []
    havoc_coverages = []
    custom_differentials = []
    havoc_differentials = []

    for job_id in paired_ids:
        c_metrics = read_final_metrics(custom_jobs[job_id] / "metrics.csv")
        h_metrics = read_final_metrics(havoc_jobs[job_id] / "metrics.csv")

        if not c_metrics or not h_metrics:
            continue

        # Coverage comparison
        c_cov = c_metrics["edge_coverage"]
        h_cov = h_metrics["edge_coverage"]
        custom_coverages.append(c_cov)
        havoc_coverages.append(h_cov)
        if c_cov > h_cov:
            coverage_wins["custom"] += 1
        elif h_cov > c_cov:
            coverage_wins["havoc"] += 1
        else:
            coverage_wins["tie"] += 1

        # Exec/sec
        if c_metrics["timestamp_secs"] > 0:
            custom_exec_rates.append(c_metrics["executions"] / c_metrics["timestamp_secs"])
        if h_metrics["timestamp_secs"] > 0:
            havoc_exec_rates.append(h_metrics["executions"] / h_metrics["timestamp_secs"])

        # Differentials
        c_diffs = c_metrics["solutions"]
        h_diffs = h_metrics["solutions"]
        custom_differentials.append(c_diffs)
        havoc_differentials.append(h_diffs)
        if c_diffs > h_diffs:
            differential_wins["custom"] += 1
        elif h_diffs > c_diffs:
            differential_wins["havoc"] += 1
        else:
            differential_wins["tie"] += 1

    # Print results
    n = len(custom_coverages)
    print(f"--- Final Coverage (edge count at end of run) ---")
    print(f"  Win/Loss/Tie: {coverage_wins['custom']}/{coverage_wins['havoc']}/{coverage_wins['tie']}")
    print(f"  Custom mean: {np.mean(custom_coverages):.1f}, median: {np.median(custom_coverages):.1f}")
    print(f"  Havoc mean:  {np.mean(havoc_coverages):.1f}, median: {np.median(havoc_coverages):.1f}")
    if n >= 5:
        stat, p = stats.wilcoxon(custom_coverages, havoc_coverages, alternative="two-sided")
        print(f"  Wilcoxon p-value: {p:.6f} {'*' if p < 0.05 else ''}")
    print()

    print(f"--- Differential Discoveries (solutions found) ---")
    print(f"  Win/Loss/Tie: {differential_wins['custom']}/{differential_wins['havoc']}/{differential_wins['tie']}")
    print(f"  Custom mean: {np.mean(custom_differentials):.1f}, total: {sum(custom_differentials)}")
    print(f"  Havoc mean:  {np.mean(havoc_differentials):.1f}, total: {sum(havoc_differentials)}")
    print()

    print(f"--- Execution Speed (exec/sec) ---")
    if custom_exec_rates and havoc_exec_rates:
        print(f"  Custom mean: {np.mean(custom_exec_rates):.1f} exec/s")
        print(f"  Havoc mean:  {np.mean(havoc_exec_rates):.1f} exec/s")
        overhead = (1 - np.mean(custom_exec_rates) / np.mean(havoc_exec_rates)) * 100
        print(f"  Custom mutator overhead: {overhead:.1f}%")
    print()


if __name__ == "__main__":
    main()
