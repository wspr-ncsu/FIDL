"""Shared utilities for ablation-study eval scripts.

Conventions:
  - Job directories are discovered by walking for metrics.csv files.
  - Directory name encodes (type, encoding) as `TypeName_encoding`.
  - Pairing custom vs naive is by directory name.
"""

import csv
import sys
from collections import Counter
from pathlib import Path

# Large hex blobs live in crash_metadata.csv input_hex / decoded_outputs_json
csv.field_size_limit(sys.maxsize)


KNOWN_ENCODINGS = {"ber", "aper", "uper", "oer", "jer", "xer", "per"}

ENCODING_PALETTE = {
    "ber": "#e74c3c",
    "aper": "#3498db",
    "uper": "#2ecc71",
    "oer": "#f39c12",
    "jer": "#9b59b6",
    "xer": "#1abc9c",
    "per": "#e67e22",
    "unknown": "#95a5a6",
}

CATEGORY_PALETTE = {
    "decode_disagreement": "#3498db",
    "round_trip_mismatch": "#e74c3c",
    "content_mismatch": "#f39c12",
    "length_mismatch": "#9b59b6",
    "process_crash": "#1abc9c",
    "timeout": "#95a5a6",
}


def extract_type_encoding(tuple_name: str) -> tuple[str, str]:
    """Split a `TypeName_encoding` directory name into (type, encoding).

    Returns (tuple_name, "unknown") if the last component is not a known encoding.
    """
    parts = tuple_name.rsplit("_", 1)
    if len(parts) == 2 and parts[1].lower() in KNOWN_ENCODINGS:
        return parts[0], parts[1].lower()
    return tuple_name, "unknown"


def find_job_dirs(base_dir: Path) -> dict[str, Path]:
    """Find all job directories containing metrics.csv.

    Returns {job_id: job_dir} where job_id is the parent directory name
    (e.g., "ABSInformation_aper").
    """
    jobs: dict[str, Path] = {}
    for metrics_file in base_dir.rglob("metrics.csv"):
        job_dir = metrics_file.parent
        jobs[job_dir.name] = job_dir
    return jobs


def _strip(val: str) -> str:
    return val.strip("\x00")


def read_final_metrics(metrics_path: Path) -> dict | None:
    """Read the last well-formed row of metrics.csv."""
    rows: list[dict] = []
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
            "timestamp_secs": float(_strip(last["timestamp_secs"])),
            "executions": int(_strip(last["executions"])),
            "edge_coverage": int(_strip(last["edge_coverage"])),
            "corpus_size": int(_strip(last["corpus_size"])),
            "solutions": int(_strip(last["solutions"])),
        }
    except (ValueError, AttributeError):
        return None


def read_metrics_series(metrics_path: Path) -> dict | None:
    """Read all rows of metrics.csv as parallel lists.

    Returns dict with keys: timestamps, executions, coverage, corpus_size, solutions.
    Returns None on missing or unreadable file.
    """
    timestamps: list[float] = []
    executions: list[int] = []
    coverage: list[int] = []
    corpus_size: list[int] = []
    solutions: list[int] = []
    try:
        with open(metrics_path) as f:
            reader = csv.DictReader(f)
            for row in reader:
                try:
                    t = float(_strip(row["timestamp_secs"]))
                    e = int(_strip(row["executions"]))
                    cv = int(_strip(row["edge_coverage"]))
                    cs = int(_strip(row["corpus_size"]))
                    s = int(_strip(row["solutions"]))
                except (ValueError, KeyError, AttributeError, TypeError):
                    continue
                timestamps.append(t)
                executions.append(e)
                coverage.append(cv)
                corpus_size.append(cs)
                solutions.append(s)
    except FileNotFoundError:
        return None
    if not timestamps:
        return None
    return {
        "timestamps": timestamps,
        "executions": executions,
        "coverage": coverage,
        "corpus_size": corpus_size,
        "solutions": solutions,
    }


def read_crash_categories(crash_metadata_path: Path) -> Counter:
    """Return a Counter of crash_category values from a crash_metadata.csv file.

    Missing file returns an empty Counter.
    """
    counter: Counter = Counter()
    try:
        with open(crash_metadata_path) as f:
            reader = csv.DictReader(f)
            for row in reader:
                category = row.get("crash_category")
                if category:
                    counter[category.strip()] += 1
    except FileNotFoundError:
        return counter
    return counter
