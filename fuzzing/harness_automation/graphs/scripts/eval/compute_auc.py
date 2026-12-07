#!/usr/bin/env python3
"""Compute coverage AUC (Area Under Curve) for custom vs havoc fuzzer runs.

Reads metrics.csv files from both run output directories, computes per-job
AUC using trapezoidal integration, and performs statistical comparison.

Usage:
    python compute_auc.py --custom-dir ./crashes_custom --havoc-dir ./crashes_havoc
"""

import argparse
import csv
import sys
from pathlib import Path

import numpy as np
from scipy import stats

DEFAULT_OUTPUT_DIR = Path(__file__).resolve().parents[2] / "output" / "eval"


def read_metrics(metrics_path: Path) -> list[dict]:
    """Read a metrics.csv file and return rows as list of dicts.

    Rows with missing or unparseable fields are skipped (some campaign
    metrics.csv files contain truncated rows from interrupted writes).
    """
    rows = []
    with open(metrics_path) as f:
        reader = csv.DictReader(f)
        for row in reader:
            try:
                rows.append({
                    "timestamp_secs": float(row["timestamp_secs"]),
                    "executions": int(row["executions"]),
                    "corpus_size": int(row["corpus_size"]),
                    "edge_coverage": int(row["edge_coverage"]),
                    "solutions": int(row["solutions"]),
                })
            except (TypeError, ValueError, KeyError):
                continue
    return rows


def compute_auc(rows: list[dict], metric: str = "edge_coverage") -> float:
    """Compute AUC using trapezoidal integration for a given metric."""
    if len(rows) < 2:
        return 0.0
    times = [r["timestamp_secs"] for r in rows]
    values = [r[metric] for r in rows]
    return float(np.trapezoid(values, times))


def normalize_auc(auc_custom: float, auc_havoc: float,
                  max_time: float, max_coverage: int) -> tuple[float, float]:
    """Normalize AUC values to [0, 1] range."""
    normalizer = max_time * max_coverage if max_coverage > 0 else 1.0
    return auc_custom / normalizer, auc_havoc / normalizer


def find_job_dirs(base_dir: Path) -> dict[str, Path]:
    """Find all job directories containing metrics.csv files.

    Returns dict mapping job_id (e.g., 'TypeName_uper') to the directory path.
    """
    jobs = {}
    for metrics_file in base_dir.rglob("metrics.csv"):
        job_dir = metrics_file.parent
        job_id = job_dir.name
        jobs[job_id] = job_dir
    return jobs


def main():
    parser = argparse.ArgumentParser(description="Compute coverage AUC comparison")
    parser.add_argument("--custom-dir", required=True, type=Path,
                        help="Directory containing custom mutator crash/metrics dirs")
    parser.add_argument("--havoc-dir", required=True, type=Path,
                        help="Directory containing havoc baseline crash/metrics dirs")
    parser.add_argument("--metric", default="edge_coverage",
                        choices=["edge_coverage", "corpus_size", "executions", "solutions"],
                        help="Metric to compute AUC for (default: edge_coverage)")
    parser.add_argument("--csv-output", type=Path, default=None,
                        help="Optional path to write per-job AUC CSV")
    parser.add_argument("--output", type=Path, default=DEFAULT_OUTPUT_DIR / "eval_auc_comparison.pdf",
                        help="Output graph file path; format inferred from extension (default: eval_auc_comparison.pdf)")
    parser.add_argument("--label-a", default="Custom mutator",
                        help="Label for the --custom-dir run (default: 'Custom mutator')")
    parser.add_argument("--label-b", default="Havoc baseline",
                        help="Label for the --havoc-dir run (default: 'Havoc baseline')")
    args = parser.parse_args()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    if args.csv_output:
        args.csv_output.parent.mkdir(parents=True, exist_ok=True)

    custom_jobs = find_job_dirs(args.custom_dir)
    havoc_jobs = find_job_dirs(args.havoc_dir)

    # Find paired jobs (present in both runs)
    paired_ids = sorted(set(custom_jobs.keys()) & set(havoc_jobs.keys()))

    if not paired_ids:
        print("ERROR: No paired jobs found between custom and havoc directories.", file=sys.stderr)
        print(f"  Custom jobs: {len(custom_jobs)}", file=sys.stderr)
        print(f"  Havoc jobs: {len(havoc_jobs)}", file=sys.stderr)
        sys.exit(1)

    print(f"Found {len(paired_ids)} paired jobs for comparison")
    print(f"Metric: {args.metric}")
    print()

    custom_aucs = []
    havoc_aucs = []
    results = []

    for job_id in paired_ids:
        custom_rows = read_metrics(custom_jobs[job_id] / "metrics.csv")
        havoc_rows = read_metrics(havoc_jobs[job_id] / "metrics.csv")

        auc_c = compute_auc(custom_rows, args.metric)
        auc_h = compute_auc(havoc_rows, args.metric)

        # Get max coverage for normalization
        max_cov = max(
            max((r[args.metric] for r in custom_rows), default=0),
            max((r[args.metric] for r in havoc_rows), default=0),
        )
        max_time = max(
            max((r["timestamp_secs"] for r in custom_rows), default=0),
            max((r["timestamp_secs"] for r in havoc_rows), default=0),
        )

        norm_c, norm_h = normalize_auc(auc_c, auc_h, max_time, max_cov)

        custom_aucs.append(norm_c)
        havoc_aucs.append(norm_h)
        results.append({
            "job_id": job_id,
            "custom_auc": norm_c,
            "havoc_auc": norm_h,
            "winner": args.label_a if norm_c > norm_h else (args.label_b if norm_h > norm_c else "tie"),
        })

    # Win/loss/tie counts
    wins = sum(1 for r in results if r["winner"] == args.label_a)
    losses = sum(1 for r in results if r["winner"] == args.label_b)
    ties = sum(1 for r in results if r["winner"] == "tie")

    print(f"Win/Loss/Tie: {wins}/{losses}/{ties}")
    print(f"  {args.label_a} wins: {wins} ({100*wins/len(results):.1f}%)")
    print(f"  {args.label_b} wins: {losses} ({100*losses/len(results):.1f}%)")
    print(f"  Ties:        {ties} ({100*ties/len(results):.1f}%)")
    print()

    # Statistical test
    custom_arr = np.array(custom_aucs)
    havoc_arr = np.array(havoc_aucs)

    print(f"Mean normalized AUC - {args.label_a}: {custom_arr.mean():.4f}, {args.label_b}: {havoc_arr.mean():.4f}")
    print(f"Median normalized AUC - {args.label_a}: {np.median(custom_arr):.4f}, {args.label_b}: {np.median(havoc_arr):.4f}")

    p_value = None
    if len(paired_ids) >= 5:
        stat, p_value = stats.wilcoxon(custom_arr, havoc_arr, alternative="two-sided")
        print(f"\nWilcoxon signed-rank test: statistic={stat:.4f}, p-value={p_value:.6f}")
        if p_value < 0.05:
            better = args.label_a if np.median(custom_arr) > np.median(havoc_arr) else args.label_b
            print(f"  Result: Statistically significant (p < 0.05), {better} is better")
        else:
            print("  Result: No statistically significant difference (p >= 0.05)")
    else:
        print(f"\nSkipping Wilcoxon test: need >= 5 paired jobs, got {len(paired_ids)}")

    # Effect size (rank-biserial correlation)
    diffs = custom_arr - havoc_arr
    nonzero_diffs = diffs[diffs != 0]
    if len(nonzero_diffs) > 0:
        r_effect = (np.sum(nonzero_diffs > 0) - np.sum(nonzero_diffs < 0)) / len(nonzero_diffs)
        print(f"  Effect size (rank-biserial r): {r_effect:.4f}")

    # Write per-job CSV if requested
    if args.csv_output:
        with open(args.csv_output, "w", newline="") as f:
            writer = csv.DictWriter(f, fieldnames=["job_id", "custom_auc", "havoc_auc", "winner"])
            writer.writeheader()
            writer.writerows(results)
        print(f"\nPer-job results written to: {args.csv_output}")

    # --- Publication-quality aggregate comparison graph ---
    try:
        import matplotlib
        matplotlib.use("Agg")
        import matplotlib.pyplot as plt
    except ImportError:
        print("\nWarning: matplotlib not available — skipping graph generation.")
        print("  Install with: pip install matplotlib")
        return

    fig, (ax_scatter, ax_box) = plt.subplots(1, 2, figsize=(10, 5))

    # Left panel: Paired scatter plot (one point per job)
    ax_scatter.scatter(
        havoc_aucs, custom_aucs,
        alpha=0.75, edgecolors="k", linewidths=0.5, s=60, zorder=3,
    )
    ax_scatter.plot([0, 1], [0, 1], "k--", linewidth=1, label="y = x (tie)")
    ax_scatter.set_xlim(0, 1)
    ax_scatter.set_ylim(0, 1)
    ax_scatter.set_xlabel(f"{args.label_b} — normalized AUC")
    ax_scatter.set_ylabel(f"{args.label_a} — normalized AUC")
    ax_scatter.set_title(f"Per-job {args.metric} AUC")
    ax_scatter.legend(fontsize=9, loc="lower right")
    ax_scatter.text(
        0.03, 0.97, f"{args.label_a} wins: {wins}/{len(results)}",
        transform=ax_scatter.transAxes, fontsize=9, va="top",
    )

    # Right panel: Box plot of AUC distributions
    label_a_wrapped = args.label_a.replace(" ", "\n")
    label_b_wrapped = args.label_b.replace(" ", "\n")
    bp = ax_box.boxplot(
        [custom_aucs, havoc_aucs],
        tick_labels=[label_a_wrapped, label_b_wrapped],
        patch_artist=True,
        widths=0.5,
    )
    bp["boxes"][0].set_facecolor("steelblue")
    bp["boxes"][0].set_alpha(0.7)
    bp["boxes"][1].set_facecolor("coral")
    bp["boxes"][1].set_alpha(0.7)
    for median in bp["medians"]:
        median.set_color("navy")
        median.set_linewidth(2)
    ax_box.set_ylabel("Normalized AUC")
    ax_box.set_title("AUC distribution across all jobs")
    ax_box.set_ylim(0, 1)

    # Figure title with job count and Wilcoxon p-value
    n = len(paired_ids)
    if p_value is not None:
        sig_marker = "  *" if p_value < 0.05 else ""
        sup_title = (
            f"{args.label_a} vs {args.label_b}  —  {n} ASN.1 type × encoding jobs\n"
            f"Wilcoxon signed-rank  p = {p_value:.4f}{sig_marker}"
        )
    else:
        sup_title = f"{args.label_a} vs {args.label_b}  —  {n} ASN.1 type × encoding jobs"
    fig.suptitle(sup_title, fontsize=12)

    fig.tight_layout()

    out_path = args.output
    fig.savefig(out_path, dpi=150, bbox_inches="tight")
    plt.close(fig)
    print(f"\nPublication graph saved to: {out_path.resolve()}")


if __name__ == "__main__":
    main()
