#!/usr/bin/env python3
"""Scatter of (custom - naive) coverage delta vs structural complexity per type.

Complexity proxies parsed from asn1_types generated Rust source:
  - field_count: number of fields/variants in the struct/enum
  - nested_refs: number of fields whose type references another generated type
    (heuristic: capitalized Rust ident that is not a primitive/Option/Vec/String)

The mapping from ASN.1 type name (in crash directory) to Rust struct
uses the `identifier = "..."` attribute when present, otherwise the
Rust identifier directly.

Usage:
    python plot_complexity_vs_delta.py \
        --custom-dir ../crashes_all_mutators_april26th \
        --naive-dir ../crashes_naive \
        --asn1-types-src ../../asn1_types/src/generated
"""

import argparse
import re
import sys
from collections import defaultdict
from pathlib import Path

import matplotlib.pyplot as plt
import numpy as np
from scipy import stats

from _common import extract_type_encoding, find_job_dirs, read_final_metrics

DEFAULT_OUTPUT_PREFIX = Path(__file__).resolve().parents[2] / "output" / "eval" / "complexity_vs_delta"


PRIMITIVE_HINTS = {
    "u8", "u16", "u32", "u64", "u128", "usize",
    "i8", "i16", "i32", "i64", "i128", "isize",
    "f32", "f64", "bool", "char",
    "String", "OctetString", "Utf8String", "VisibleString", "PrintableString",
    "Ia5String", "BmpString", "GeneralString", "GraphicString", "TeletexString",
    "VideotexString", "NumericString", "ObjectIdentifier", "Oid",
    "BitString", "GeneralizedTime", "UtcTime", "Integer", "Any",
    "Option", "Vec", "SetOf", "SequenceOf", "Box",
}


IDENTIFIER_ATTR_RE = re.compile(r'identifier\s*=\s*"([^"]+)"')
STRUCT_RE = re.compile(r"\bpub\s+struct\s+([A-Za-z_][A-Za-z0-9_]*)")
ENUM_RE = re.compile(r"\bpub\s+enum\s+([A-Za-z_][A-Za-z0-9_]*)")
FIELD_TYPE_RE = re.compile(r"\b([A-Z][A-Za-z0-9_]*)")


def parse_types(src_dir: Path) -> dict[str, dict]:
    """Walk generated Rust source, return {asn1_or_rust_name: {field_count, nested_refs, kind}}.

    Indexes by both the `identifier = "..."` ASN.1 name (when present) and
    the Rust identifier so either form can resolve.
    """
    types: dict[str, dict] = {}
    for path in sorted(src_dir.glob("*.rs")):
        if path.name == "mod.rs":
            continue
        with open(path) as f:
            lines = f.readlines()
        pending_identifier: str | None = None
        i = 0
        while i < len(lines):
            line = lines[i]
            m = IDENTIFIER_ATTR_RE.search(line)
            if m:
                pending_identifier = m.group(1)
            s_match = STRUCT_RE.search(line)
            e_match = ENUM_RE.search(line)
            ident_match = s_match or e_match
            if ident_match:
                rust_name = ident_match.group(1)
                kind = "struct" if s_match else "enum"
                if line.rstrip().endswith("{"):
                    body_start = i + 1
                    depth = 1
                    body_lines: list[str] = []
                    j = body_start
                    while j < len(lines) and depth > 0:
                        line_j = lines[j]
                        for ch in line_j:
                            if ch == "{":
                                depth += 1
                            elif ch == "}":
                                depth -= 1
                                if depth == 0:
                                    break
                        if depth > 0:
                            body_lines.append(line_j)
                        j += 1
                    field_count, nested_refs = count_fields(body_lines, kind)
                    info = {"field_count": field_count, "nested_refs": nested_refs, "kind": kind}
                    types[rust_name] = info
                    if pending_identifier and pending_identifier not in types:
                        types[pending_identifier] = info
                    pending_identifier = None
                    i = j
                    continue
            i += 1
    return types


def count_fields(body_lines: list[str], kind: str) -> tuple[int, int]:
    """Count fields/variants and nested-type references in a struct/enum body."""
    field_count = 0
    nested = 0
    for raw in body_lines:
        line = raw.strip()
        if not line or line.startswith("//") or line.startswith("#["):
            continue
        if kind == "struct":
            if not line.startswith("pub "):
                continue
            if line.startswith(("pub fn ", "pub struct ", "pub enum ", "pub const ", "pub use ")):
                continue
            field_count += 1
            if ":" in line:
                type_str = line.split(":", 1)[1].strip().rstrip(",")
                tokens = set(FIELD_TYPE_RE.findall(type_str))
                tokens -= PRIMITIVE_HINTS
                if tokens:
                    nested += 1
        else:
            if line.startswith(("//", "#[", "}", "{", "fn ", "impl ", "pub fn ", "const ")):
                continue
            if re.match(r"^[A-Z][A-Za-z0-9_]*(\(|\{|,|$)", line):
                field_count += 1
                if "(" in line or "{" in line:
                    paren = line.split("(", 1)[1] if "(" in line else line.split("{", 1)[1]
                    tokens = set(FIELD_TYPE_RE.findall(paren))
                    tokens -= PRIMITIVE_HINTS
                    if tokens:
                        nested += 1
    return field_count, nested


def lookup_complexity(name: str, types: dict[str, dict]) -> dict | None:
    if name in types:
        return types[name]
    stripped = name.replace("-", "").replace("_", "")
    for key in (stripped, stripped.upper()):
        if key in types:
            return types[key]
    return None


def main():
    parser = argparse.ArgumentParser(description="Complexity vs coverage delta")
    parser.add_argument("--custom-dir", required=True, type=Path)
    parser.add_argument("--naive-dir", required=True, type=Path)
    parser.add_argument("--asn1-types-src", required=True, type=Path,
                        help="Path to asn1_types/src/generated")
    parser.add_argument("--output", type=Path, default=DEFAULT_OUTPUT_PREFIX)
    args = parser.parse_args()

    args.output.parent.mkdir(parents=True, exist_ok=True)

    print(f"Parsing types from {args.asn1_types_src}")
    types_meta = parse_types(args.asn1_types_src)
    print(f"  indexed {len(types_meta)} type name entries")

    custom_jobs = find_job_dirs(args.custom_dir)
    naive_jobs = find_job_dirs(args.naive_dir)
    paired = sorted(set(custom_jobs) & set(naive_jobs))
    if not paired:
        print("ERROR: no paired jobs", file=sys.stderr)
        sys.exit(1)

    delta_by_type: dict[str, int] = defaultdict(int)
    pairs_by_type: dict[str, int] = defaultdict(int)
    for job_id in paired:
        type_name, enc = extract_type_encoding(job_id)
        if enc == "unknown":
            continue
        c = read_final_metrics(custom_jobs[job_id] / "metrics.csv")
        n = read_final_metrics(naive_jobs[job_id] / "metrics.csv")
        if c is None or n is None:
            continue
        delta_by_type[type_name] += c["edge_coverage"] - n["edge_coverage"]
        pairs_by_type[type_name] += 1

    rows: list[tuple[str, int, int, int]] = []  # (name, field_count, nested_refs, delta)
    unmatched: list[str] = []
    for name, delta in delta_by_type.items():
        info = lookup_complexity(name, types_meta)
        if info is None:
            unmatched.append(name)
            continue
        rows.append((name, info["field_count"], info["nested_refs"], delta))

    print(f"Matched {len(rows)} types; unmatched {len(unmatched)} (e.g., {unmatched[:5]})")
    if not rows:
        print("ERROR: no matched types", file=sys.stderr)
        sys.exit(1)

    field_counts = np.array([r[1] for r in rows])
    nested_refs = np.array([r[2] for r in rows])
    deltas = np.array([r[3] for r in rows], dtype=float)

    print("\n--- Correlations (Spearman) ---")
    for label, x in [("field_count", field_counts), ("nested_refs", nested_refs)]:
        if len(x) >= 5:
            rho, p = stats.spearmanr(x, deltas)
            print(f"  {label:14s}  rho = {rho:+.3f}  p = {p:.4g}")

    bins = [(0, 1), (2, 3), (4, 6), (7, 10), (11, 999)]
    print("\n--- Median Δ coverage by field-count bin ---")
    print(f"  {'fields':<10}{'n':>6}{'median Δ':>12}{'mean Δ':>12}")
    for lo, hi in bins:
        mask = (field_counts >= lo) & (field_counts <= hi)
        n = int(mask.sum())
        if n == 0:
            continue
        label = f"{lo}-{hi}" if hi < 999 else f"{lo}+"
        print(f"  {label:<10}{n:>6}{np.median(deltas[mask]):>12.0f}{np.mean(deltas[mask]):>12.0f}")

    fig, (ax_fc, ax_box) = plt.subplots(1, 2, figsize=(13, 5))

    sizes = 8 + np.clip(np.abs(deltas) / max(1, np.percentile(np.abs(deltas), 95)) * 30, 0, 40)
    colors = ["#1f6f3d" if d > 0 else ("#922b21" if d < 0 else "#7f8c8d") for d in deltas]
    ax_fc.scatter(field_counts + np.random.default_rng(0).uniform(-0.15, 0.15, len(field_counts)),
                  deltas, s=sizes, c=colors, alpha=0.4, edgecolors="none")
    ax_fc.axhline(0, color="black", linewidth=0.8)
    ax_fc.set_xlabel("Field / variant count")
    ax_fc.set_ylabel("Δ edge_coverage (custom − naive)")
    rho_fc, p_fc = stats.spearmanr(field_counts, deltas)
    ax_fc.set_title(f"Coverage delta vs structural complexity\nSpearman ρ = {rho_fc:+.3f}, p = {p_fc:.3g}")
    ax_fc.grid(alpha=0.3)

    binned_data = []
    bin_labels = []
    bin_ns = []
    for lo, hi in bins:
        mask = (field_counts >= lo) & (field_counts <= hi)
        if mask.sum() == 0:
            continue
        binned_data.append(deltas[mask])
        label = f"{lo}-{hi}" if hi < 999 else f"{lo}+"
        bin_labels.append(label)
        bin_ns.append(int(mask.sum()))
    bp = ax_box.boxplot(binned_data, patch_artist=True, showfliers=False,
                        tick_labels=[f"{l}\n(n={n})" for l, n in zip(bin_labels, bin_ns)])
    for patch in bp["boxes"]:
        patch.set_facecolor("#3498db")
        patch.set_alpha(0.6)
    ax_box.axhline(0, color="black", linewidth=0.8)
    ax_box.set_xlabel("Field-count bin")
    ax_box.set_ylabel("Δ edge_coverage (custom − naive)")
    ax_box.set_title("Δ coverage by complexity bin")
    ax_box.grid(axis="y", alpha=0.3)

    fig.tight_layout()
    png_path = args.output.with_suffix(".png")
    pdf_path = args.output.with_suffix(".pdf")
    fig.savefig(png_path, dpi=150)
    fig.savefig(pdf_path)
    plt.close(fig)
    print(f"\nWrote {png_path}")
    print(f"Wrote {pdf_path}")


if __name__ == "__main__":
    main()
