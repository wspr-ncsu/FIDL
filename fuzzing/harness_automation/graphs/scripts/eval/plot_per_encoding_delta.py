#!/usr/bin/env python3
"""Per-encoding (custom - naive) delta bar chart.

Groups paired jobs by encoding and shows the gap between custom mutators
and naive bit-flipping for both:
  - total differentials found (summed across types in that encoding)
  - total final edge_coverage (summed across types in that encoding)

Hypothesis: binary encodings (UPER/APER/OER/BER) benefit more from
schema-aware mutation than textual encodings (XER/JER).

Usage:
    python plot_per_encoding_delta.py \
        --custom-dir ../crashes_all_mutators_april26th \
        --naive-dir ../crashes_naive
"""

import argparse
import sys
from collections import defaultdict
from pathlib import Path

import matplotlib.pyplot as plt
import numpy as np

from _common import ENCODING_PALETTE, extract_type_encoding, find_job_dirs, read_final_metrics

DEFAULT_OUTPUT_PREFIX = Path(__file__).resolve().parents[2] / "output" / "eval" / "per_encoding_delta"


def main():
    parser = argparse.ArgumentParser(description="Per-encoding delta")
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

    diff_sum: dict[str, dict[str, int]] = defaultdict(lambda: {"custom": 0, "naive": 0})
    cov_sum: dict[str, dict[str, int]] = defaultdict(lambda: {"custom": 0, "naive": 0})
    counts_by_enc: dict[str, int] = defaultdict(int)

    for job_id in paired:
        _, enc = extract_type_encoding(job_id)
        if enc == "unknown":
            continue
        c = read_final_metrics(custom_jobs[job_id] / "metrics.csv")
        n = read_final_metrics(naive_jobs[job_id] / "metrics.csv")
        if c is None or n is None:
            continue
        diff_sum[enc]["custom"] += c["solutions"]
        diff_sum[enc]["naive"] += n["solutions"]
        cov_sum[enc]["custom"] += c["edge_coverage"]
        cov_sum[enc]["naive"] += n["edge_coverage"]
        counts_by_enc[enc] += 1

    encodings = sorted(diff_sum)
    if not encodings:
        print("ERROR: no encodings found in paired jobs", file=sys.stderr)
        sys.exit(1)

    diff_delta = [diff_sum[e]["custom"] - diff_sum[e]["naive"] for e in encodings]
    cov_delta = [cov_sum[e]["custom"] - cov_sum[e]["naive"] for e in encodings]

    print("Per-encoding delta (custom - naive):")
    print(f"  {'encoding':<10}{'n_pairs':>10}{'Δ diffs':>12}{'Δ coverage':>14}")
    for e, d, c in zip(encodings, diff_delta, cov_delta):
        print(f"  {e:<10}{counts_by_enc[e]:>10}{d:>12}{c:>14}")

    fig, (ax_diff, ax_cov) = plt.subplots(1, 2, figsize=(12, 5))
    x = np.arange(len(encodings))
    colors = [ENCODING_PALETTE.get(e, "#7f8c8d") for e in encodings]

    ax_diff.bar(x, diff_delta, color=colors, edgecolor="black", linewidth=0.5)
    ax_diff.axhline(0, color="black", linewidth=0.8)
    ax_diff.set_xticks(x)
    ax_diff.set_xticklabels([e.upper() for e in encodings])
    ax_diff.set_ylabel("Δ differentials (custom − naive)")
    ax_diff.set_title("Differentials gap per encoding")
    ax_diff.grid(axis="y", alpha=0.3)
    for xi, v in zip(x, diff_delta):
        ax_diff.text(xi, v, f"{v:+d}", ha="center",
                     va="bottom" if v >= 0 else "top", fontsize=8)

    ax_cov.bar(x, cov_delta, color=colors, edgecolor="black", linewidth=0.5)
    ax_cov.axhline(0, color="black", linewidth=0.8)
    ax_cov.set_xticks(x)
    ax_cov.set_xticklabels([e.upper() for e in encodings])
    ax_cov.set_ylabel("Δ edge_coverage (custom − naive)")
    ax_cov.set_title("Coverage gap per encoding")
    ax_cov.grid(axis="y", alpha=0.3)
    for xi, v in zip(x, cov_delta):
        ax_cov.text(xi, v, f"{v:+d}", ha="center",
                    va="bottom" if v >= 0 else "top", fontsize=8)

    fig.suptitle("Where structure-aware mutators help most: per-encoding ablation gap")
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
