"""Verify per-feature construct counts in generated Representative specs.

For every Group{N}Representative.proto, re-parse it, run detect_features +
extract_constructs, and compare the per-feature construct count against the
expected target = max(MIN_SAMPLES_PER_FEATURE, round(median)).

Because dep resolution may pull in additional constructs that happen to use
feature F, observed counts >= target is the correctness condition (with the
known exhaustion warning case where corpus has < target candidates).
"""
from __future__ import annotations

import statistics
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import generate_protobuf_specs as gps
from ProtobufStatCollector import ProtobufStats


def main() -> None:
    pkl = Path(__file__).resolve().parent / "pickles" / "protobuf_corpus.pkl"
    import pickle
    with open(pkl, "rb") as f:
        data = pickle.load(f)
    stats: ProtobufStats = data["stats"]

    # Recompute per-feature medians the same way _feature_medians does.
    medians = {
        feat: statistics.median(series)
        for feat, series in stats.feature_constructs_per_file.items()
        if series
    }

    gen = object.__new__(gps.ProtobufSpecGenerator)
    gen.proto_specs_dir = Path("simplified_specs")

    simplified = Path(__file__).resolve().parent / "simplified_specs"
    rep_files = sorted(simplified.glob("Group*Representative.proto"))
    if not rep_files:
        print("No representative specs found.")
        return

    # Pull group->features mapping by parsing compat CSV through the module.
    compat_csv = Path(__file__).resolve().parent / "protobuf_compatibility_matrix.csv"
    gen.compatibility_csv = compat_csv
    gen.feature_to_compilers = gen.parse_compatibility_data()
    groups = gen.group_compilers()
    group_features = {g.group_id: sorted(g.features.keys()) for g in groups}

    print("\n" + "=" * 72)
    print("Per-feature construct count verification")
    print("=" * 72)

    for rep in rep_files:
        group_id = int(rep.stem.replace("Group", "").replace("Representative", ""))
        feats = group_features.get(group_id, [])
        print(f"\n--- {rep.name} (Group {group_id}) ---")

        fd = gen.compile_proto_to_descriptor(rep, simplified)
        if fd is None:
            print("  Failed to parse.")
            continue

        file_features = gen.detect_features(fd)
        constructs = gen.extract_constructs(fd, str(rep), file_features)

        counts = {f: 0 for f in feats}
        for c in constructs:
            for f in c.features_used:
                if f in counts:
                    counts[f] += 1

        ok_count = 0
        under_count = 0
        for feat in feats:
            target = max(
                gps.MIN_SAMPLES_PER_FEATURE,
                round(medians.get(feat, 1)),
            )
            observed = counts[feat]
            corpus_series = stats.feature_constructs_per_file.get(feat, [])
            corpus_positives = sum(1 for n in corpus_series if n > 0)
            status = "OK " if observed >= target else "LOW"
            if observed >= target:
                ok_count += 1
            else:
                under_count += 1
            # If the corpus has <target files mentioning this feature, under is
            # explained by exhaustion (matches the runtime warning).
            note = ""
            if observed < target and corpus_positives < target:
                note = f" (corpus has only {corpus_positives} files w/ feature)"
            print(
                f"  {status}  {feat:<22} observed={observed:>4}  "
                f"target={target:>3}  median={medians.get(feat, 0):.2f}{note}"
            )
        print(
            f"  summary: {ok_count}/{len(feats)} features meet target, "
            f"{under_count} under."
        )


if __name__ == "__main__":
    main()
