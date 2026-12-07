#!/usr/bin/env python3
"""
Aggregate per-arm statistics from bandit_history.csv files emitted by the
differential fuzzer's MAB scheduler.

Each bandit_history.csv contains periodic cumulative snapshots:
  elapsed_secs,arm_id,strategy_name,selections,total_reward,average_reward

To aggregate across many campaigns we take the *last* snapshot per arm in each
file (final cumulative selections/reward for that run) and sum across files.

Usage:
  python3 plot_bandit_rewards.py --crashes-dir harness_automation/crashes
  python3 plot_bandit_rewards.py --crashes-dir harness_automation/crashes --top 30
  python3 plot_bandit_rewards.py --file path/to/bandit_history.csv --time-series
"""

import argparse
import csv
import glob
import os
import sys
from collections import defaultdict

csv.field_size_limit(sys.maxsize)


def parse_file(path: str) -> dict[int, tuple[str, int, float]]:
    """
    Return {arm_id: (strategy_name, final_selections, final_total_reward)} for
    the last snapshot in this file. Snapshots are appended in elapsed_secs
    order, so the last row per arm is the final cumulative value.
    """
    final: dict[int, tuple[str, int, float]] = {}
    with open(path, "r") as f:
        reader = csv.DictReader(f)
        for row in reader:
            try:
                arm_id = int(row["arm_id"])
                name = row["strategy_name"]
                selections = int(row["selections"])
                total_reward = float(row["total_reward"])
            except (KeyError, ValueError):
                continue
            final[arm_id] = (name, selections, total_reward)
    return final


def aggregate(crashes_dir: str, filter_pattern: str | None):
    if filter_pattern:
        pattern = os.path.join(crashes_dir, filter_pattern, "bandit_history.csv")
    else:
        pattern = os.path.join(crashes_dir, "*", "bandit_history.csv")

    paths = sorted(glob.glob(pattern))
    if not paths:
        print(f"No bandit_history.csv files matched: {pattern}", file=sys.stderr)
        sys.exit(1)
    print(f"Found {len(paths)} bandit_history.csv files", file=sys.stderr)

    # arm_id -> [name, total_selections, total_reward, runs_seen]
    agg: dict[int, list] = defaultdict(lambda: ["", 0, 0.0, 0])
    files_parsed = 0
    for p in paths:
        try:
            final = parse_file(p)
        except Exception as e:
            print(f"Skipping {p}: {e}", file=sys.stderr)
            continue
        if not final:
            continue
        files_parsed += 1
        for arm_id, (name, sel, rew) in final.items():
            row = agg[arm_id]
            if name and not row[0]:
                row[0] = name
            row[1] += sel
            row[2] += rew
            row[3] += 1

    print(f"Aggregated final snapshots from {files_parsed} files", file=sys.stderr)
    return agg


def print_table(agg: dict, top_n: int):
    rows = sorted(agg.items(), key=lambda kv: kv[1][1], reverse=True)
    total_sel = sum(v[1] for v in agg.values()) or 1
    total_rew = sum(v[2] for v in agg.values())

    print("\n" + "=" * 100)
    print("BANDIT ARMS (sorted by total selections across all campaigns)")
    print("=" * 100)
    print(f"{'Arm':>4} {'Strategy':<48} {'Selections':>12} {'Sel%':>6} "
          f"{'TotalReward':>14} {'AvgReward':>12} {'Runs':>6}")
    print("-" * 100)
    for arm_id, (name, sel, rew, runs) in rows[:top_n]:
        avg = rew / sel if sel else 0.0
        pct = 100.0 * sel / total_sel
        print(f"{arm_id:>4} {name[:48]:<48} {sel:>12,} {pct:>5.1f}% "
              f"{rew:>14,.0f} {avg:>12.4f} {runs:>6}")
    print("-" * 100)
    print(f"Total arms: {len(agg)}    Total selections: {total_sel:,}    "
          f"Total reward: {total_rew:,.0f}")


def plot_summary(agg: dict, output_path: str, top_n: int, title: str | None):
    try:
        import matplotlib
        matplotlib.use("Agg")
        import matplotlib.pyplot as plt
        from matplotlib.ticker import FuncFormatter
    except ImportError:
        print("Error: matplotlib required (pip install matplotlib)", file=sys.stderr)
        sys.exit(1)

    rows = sorted(agg.items(), key=lambda kv: kv[1][1], reverse=True)[:top_n]
    rows.reverse()  # highest at top in horizontal bar
    names = [f"[{aid}] {v[0]}" for aid, v in rows]
    selections = [v[1] for _, v in rows]
    avg_rewards = [v[2] / v[1] if v[1] else 0.0 for _, v in rows]

    fig, (ax1, ax2) = plt.subplots(
        1, 2, figsize=(16, max(6, len(names) * 0.4)),
        gridspec_kw={"width_ratios": [2, 1]},
    )

    colors = plt.cm.viridis([i / max(1, len(names)) for i in range(len(names))])
    bars = ax1.barh(range(len(names)), selections, color=colors, edgecolor="white", linewidth=0.5)
    ax1.set_yticks(range(len(names)))
    ax1.set_yticklabels(names, fontsize=8)
    ax1.set_xlabel("Total Selections (across all runs)", fontsize=11)
    ax1.set_title(title or f"Top {top_n} Bandit Arms by Selection Count", fontsize=13)

    def human(x, _):
        if x >= 1_000_000:
            return f"{x/1_000_000:.1f}M"
        if x >= 1_000:
            return f"{x/1_000:.1f}k"
        return f"{x:.0f}"
    ax1.xaxis.set_major_formatter(FuncFormatter(human))
    for bar, v in zip(bars, selections):
        ax1.text(bar.get_width() + max(selections) * 0.01,
                 bar.get_y() + bar.get_height() / 2,
                 f"{v:,}", va="center", fontsize=7)
    ax1.grid(True, axis="x", alpha=0.3)

    # Avg-reward panel: diverging bars around 0
    pos_color = "#2a9d8f"
    neg_color = "#e76f51"
    bar_colors = [pos_color if r >= 0 else neg_color for r in avg_rewards]
    ax2.barh(range(len(names)), avg_rewards, color=bar_colors, edgecolor="white", linewidth=0.5)
    ax2.set_yticks(range(len(names)))
    ax2.set_yticklabels([])
    ax2.axvline(0, color="black", linewidth=0.7)
    ax2.set_xlabel("Average Reward", fontsize=11)
    ax2.set_title("Avg Reward per Arm", fontsize=13)
    for i, r in enumerate(avg_rewards):
        ax2.text(r, i, f" {r:.3f}", va="center",
                 ha="left" if r >= 0 else "right", fontsize=7)
    ax2.grid(True, axis="x", alpha=0.3)

    plt.tight_layout()
    plt.savefig(output_path, dpi=150, bbox_inches="tight")
    print(f"\nPlot saved to: {output_path}", file=sys.stderr)


def plot_time_series(path: str, output_path: str, top_n: int):
    """Per-arm cumulative selections over time for a single bandit_history.csv."""
    try:
        import matplotlib
        matplotlib.use("Agg")
        import matplotlib.pyplot as plt
    except ImportError:
        print("Error: matplotlib required", file=sys.stderr)
        sys.exit(1)

    # arm_id -> (name, [(t, selections, total_reward)])
    series: dict[int, tuple[str, list]] = {}
    with open(path, "r") as f:
        reader = csv.DictReader(f)
        for row in reader:
            try:
                aid = int(row["arm_id"])
                t = int(row["elapsed_secs"])
                s = int(row["selections"])
                r = float(row["total_reward"])
                name = row["strategy_name"]
            except (KeyError, ValueError):
                continue
            if aid not in series:
                series[aid] = (name, [])
            series[aid][1].append((t, s, r))

    if not series:
        print(f"No data parsed from {path}", file=sys.stderr)
        sys.exit(1)

    # Pick the top_n arms by final selections
    finals = [(aid, name, pts[-1][1]) for aid, (name, pts) in series.items() if pts]
    finals.sort(key=lambda x: x[2], reverse=True)
    top_ids = [aid for aid, _, _ in finals[:top_n]]

    fig, (ax1, ax2) = plt.subplots(2, 1, figsize=(12, 10), sharex=True)
    cmap = plt.cm.tab20
    for i, aid in enumerate(top_ids):
        name, pts = series[aid]
        ts = [p[0] for p in pts]
        sels = [p[1] for p in pts]
        rews = [p[2] for p in pts]
        avgs = [r / s if s else 0.0 for r, s in zip(rews, sels)]
        color = cmap(i % 20)
        label = f"[{aid}] {name[:40]}"
        ax1.plot(ts, sels, label=label, color=color, linewidth=1.2)
        ax2.plot(ts, avgs, color=color, linewidth=1.2)

    ax1.set_ylabel("Cumulative Selections")
    ax1.set_title(f"Bandit arm activity — {os.path.basename(os.path.dirname(path))}")
    ax1.grid(alpha=0.3)
    ax1.legend(fontsize=7, loc="upper left", ncol=2)
    ax2.set_ylabel("Average Reward")
    ax2.set_xlabel("Elapsed seconds")
    ax2.axhline(0, color="black", linewidth=0.6)
    ax2.grid(alpha=0.3)
    plt.tight_layout()
    plt.savefig(output_path, dpi=150, bbox_inches="tight")
    print(f"Time-series plot saved to: {output_path}", file=sys.stderr)


def main():
    p = argparse.ArgumentParser(description="Aggregate/plot bandit_history.csv stats")
    p.add_argument("--crashes-dir", default="harness_automation/crashes",
                   help="Dir containing per-tuple subdirs with bandit_history.csv")
    p.add_argument("--filter", default=None,
                   help="Glob pattern under crashes-dir (e.g. '*_uper')")
    p.add_argument("--file", default=None,
                   help="Single bandit_history.csv (enables --time-series)")
    p.add_argument("--time-series", action="store_true",
                   help="Plot per-arm time series for the single file")
    p.add_argument("--top", type=int, default=25)
    p.add_argument("--output", default="bandit_rewards.png")
    p.add_argument("--title", default=None)
    args = p.parse_args()

    if args.file:
        if args.time_series:
            plot_time_series(args.file, args.output, args.top)
        else:
            agg = defaultdict(lambda: ["", 0, 0.0, 0])
            for aid, (name, sel, rew) in parse_file(args.file).items():
                agg[aid] = [name, sel, rew, 1]
            print_table(agg, args.top)
            plot_summary(agg, args.output, args.top, args.title)
        return

    agg = aggregate(args.crashes_dir, args.filter)
    print_table(agg, args.top)
    plot_summary(agg, args.output, args.top, args.title)


if __name__ == "__main__":
    main()
