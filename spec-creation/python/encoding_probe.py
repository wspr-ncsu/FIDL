#!/usr/bin/env python3
"""Per-encoding support probing for ASN.1 compilers.

Support is measured, never declared.  For each (compiler, spec, encoding) the
compiler is asked to generate code for that encoding, and the harness source
that calls that encoding's entry point is compiled and linked against it.
"Supported" means both steps succeed.

This is a *build-level* signal.  It catches:

  - asn1c backends that were not generated (link error on the codec entry point)
  - asn1scc encodings with no CLI flag (the compiler rejects the invocation)
  - esnacc's BER-only generated API (no entry point for other encodings)

It does not catch codecs that build but fail at run time.  rasn and asn1tools
resolve their codec dynamically, so their cells report that the codec call
type-checks, not that it round trips.  Callers should surface that distinction;
see the Verified column written by generate_compatibility_report.py.

The encoding axis is the six encodings harness/template_creator.py can render.
DER is deliberately absent: it is not a separate backend, and template_creator
already maps `ber` onto a der_encode/ber_decode pair.
"""

import json
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any, Dict, List, Optional

HARNESS_DIR = Path(__file__).resolve().parent.parent / "harness"
sys.path.insert(0, str(HARNESS_DIR))

from template_creator import render_template_for_encoding  # noqa: E402

ENCODINGS = ("uper", "aper", "ber", "oer", "xer", "jer")

# How each compiler decides what "supported" can even mean.  "build" means the
# generated code physically lacks the entry point when unsupported; "codegen"
# means the codec is selected dynamically and the build only proves it
# type-checks.
VERIFICATION_LEVEL = {
    "asn1c": "build",
    "asn1scc": "build",
    "esnacc": "build",
    "rasn": "codegen",
    "asn1tools": "codegen",
}

# asn1c emits every backend by default and takes opt-out flags, so probing one
# encoding means disabling the other five.
ASN1C_BACKENDS = {
    "uper": "UPER",
    "aper": "APER",
    "ber": "BER",
    "oer": "OER",
    "xer": "XER",
    "jer": "JER",
}

# asn1scc selects the encoding at codegen time.  Encodings it has no backend for
# have no flag either; we still pass the flag we would expect so that the
# compiler's rejection is what records the failure.
ASN1SCC_FLAGS = {
    "uper": "-uPER",
    "aper": "-aPER",
    "ber": "-BER",
    "oer": "-OER",
    "xer": "-XER",
    "jer": "-JER",
}

# asn1tools names aligned PER just "per"; the rest match our names.  Our `ber`
# cell exercises the der_encode/ber_decode pair, matching template_creator.
ASN1TOOLS_CODECS = {
    "uper": "uper",
    "aper": "per",
    "ber": "ber",
    "oer": "oer",
    "xer": "xer",
    "jer": "jer",
}


# Some compilers emit the same harness source for every encoding, so building
# it proves nothing about which codec was generated.  For those, the generated
# API surface is what gets measured: the encoding is supported only if the
# generated code actually declares an entry point for it.  esnacc emits the
# BER-only BEnc*/BDec* pair; if it ever gained another backend, that backend's
# pattern would start matching here.
ENTRY_POINT_PATTERNS = {
    "esnacc": {
        "ber": r"\bB(Enc|Dec)\w+",
        "uper": r"\bUP(Enc|Dec)\w+",
        "aper": r"\bAP(Enc|Dec)\w+",
        "oer": r"\bO(Enc|Dec)\w+",
        "xer": r"\bX(Enc|Dec)\w+",
        "jer": r"\bJ(Enc|Dec)\w+",
    },
}


def has_entry_point(compiler: str, gen_dir: Path, encoding: str) -> Optional[bool]:
    """Whether the generated code declares an entry point for this encoding.

    Returns None when the compiler needs no such check, meaning the build step
    alone is a sufficient signal.
    """
    patterns = ENTRY_POINT_PATTERNS.get(compiler)
    if patterns is None:
        return None

    pattern = re.compile(patterns[encoding])
    for header in list(gen_dir.glob("*.h")) + list(gen_dir.glob("*.c")):
        try:
            if pattern.search(header.read_text(errors="replace")):
                return True
        except IOError:
            continue
    return False


def asn1c_codegen_flags(encoding: str) -> str:
    """Disable every asn1c backend except the one being probed."""
    return " ".join(
        f"-no-gen-{name}"
        for enc, name in ASN1C_BACKENDS.items()
        if enc != encoding
    )


def asn1scc_codegen_flag(encoding: str) -> str:
    return ASN1SCC_FLAGS[encoding]


def asn1tools_codec(encoding: str) -> str:
    return ASN1TOOLS_CODECS[encoding]


def analyze_spec(spec_file: Path, output_dir: Path) -> List[Dict[str, Any]]:
    """Run harness/spec_analyzer.py over a spec and return the structure JSON.

    spec_analyzer writes one file per (structure, encoding), but the encoding
    only appears in the filename and in a field template rendering overwrites,
    so a single encoding's files are enough to enumerate the structures.
    """
    output_dir.mkdir(parents=True, exist_ok=True)

    result = subprocess.run(
        [sys.executable, str(HARNESS_DIR / "spec_analyzer.py"),
         str(spec_file.resolve()), str(output_dir)],
        capture_output=True,
        text=True,
        cwd=str(HARNESS_DIR),
    )

    if result.returncode != 0:
        return []

    structures = []
    for path in sorted(output_dir.glob("*_uper.json")):
        try:
            with open(path) as f:
                structures.append(json.load(f))
        except (json.JSONDecodeError, IOError):
            continue

    return structures


def representative_structure(structures: List[Dict[str, Any]]) -> Optional[Dict[str, Any]]:
    """Pick the structure a spec is probed through.

    The compatibility matrix reports at spec granularity, so one structure per
    spec is the matching resolution.  Prefer the one with the most fields, which
    for the feature-*/combo-* corpus is the type the spec exists to exercise.
    """
    if not structures:
        return None
    return max(structures, key=lambda s: len(s.get("fields") or []))


def render_probe_source(compiler: str, structure: Dict[str, Any], encoding: str) -> str:
    """Render the harness source that calls this encoding's entry point.

    Reuses the harness templates so the codec call strings have exactly one
    definition in the repo.  The rendered program is a complete main(); we only
    ever build it, never run it, so its runtime IPC setup is irrelevant here.
    """
    template_name = "esnaccng" if compiler == "esnacc" else compiler
    template_path = HARNESS_DIR / "templates" / f"{template_name}.mustache"

    with open(template_path) as f:
        template_content = f.read()

    data = dict(structure)
    data["specification_file_name"] = Path(data["specification_full_path"]).stem

    return render_template_for_encoding(template_content, data, encoding)


def cleanup(path: Path) -> None:
    if path.exists():
        shutil.rmtree(path, ignore_errors=True)


def make_workdir(prefix: str = "idldiff-probe-") -> Path:
    return Path(tempfile.mkdtemp(prefix=prefix))
