#!/usr/bin/env python3
"""
Protobuf Spec Generator Pipeline

Replicates the ASN.1 automated pipeline (python/generate_specs.py) for Protocol Buffers:
  1. Parse existing compiler test results
  2. Group compilers by feature support pattern
  3. Parse protobuf corpus using protoc --descriptor_set_out
  4. Compute statistical feature usage (mean, median, etc.)
  5. Generate representative .proto specs per compiler group
"""

import argparse
import csv
import json
import os
import pickle
import random
import statistics
import subprocess
import tempfile
from collections import defaultdict
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Dict, List, Optional, Set, Tuple

from google.protobuf import descriptor_pb2
from google.protobuf.descriptor_pb2 import (
    FieldDescriptorProto,
    FileDescriptorProto,
    FileDescriptorSet,
)
from tqdm import tqdm

from ProtobufStatCollector import ProtobufStats

random.seed(1234)

# Per-feature sampling floor: even if the corpus median rounds to <10, we still
# pull at least this many compatible constructs for each feature so downstream
# differential testing has a usable amount of coverage.
MIN_SAMPLES_PER_FEATURE = 10

# --------------------------------------------------------------------------- #
# Field type constants from FieldDescriptorProto
# --------------------------------------------------------------------------- #
TYPE_DOUBLE = FieldDescriptorProto.TYPE_DOUBLE
TYPE_FLOAT = FieldDescriptorProto.TYPE_FLOAT
TYPE_INT64 = FieldDescriptorProto.TYPE_INT64
TYPE_UINT64 = FieldDescriptorProto.TYPE_UINT64
TYPE_INT32 = FieldDescriptorProto.TYPE_INT32
TYPE_FIXED64 = FieldDescriptorProto.TYPE_FIXED64
TYPE_FIXED32 = FieldDescriptorProto.TYPE_FIXED32
TYPE_BOOL = FieldDescriptorProto.TYPE_BOOL
TYPE_STRING = FieldDescriptorProto.TYPE_STRING
TYPE_GROUP = FieldDescriptorProto.TYPE_GROUP
TYPE_MESSAGE = FieldDescriptorProto.TYPE_MESSAGE
TYPE_BYTES = FieldDescriptorProto.TYPE_BYTES
TYPE_UINT32 = FieldDescriptorProto.TYPE_UINT32
TYPE_ENUM = FieldDescriptorProto.TYPE_ENUM
TYPE_SFIXED32 = FieldDescriptorProto.TYPE_SFIXED32
TYPE_SFIXED64 = FieldDescriptorProto.TYPE_SFIXED64
TYPE_SINT32 = FieldDescriptorProto.TYPE_SINT32
TYPE_SINT64 = FieldDescriptorProto.TYPE_SINT64

LABEL_OPTIONAL = FieldDescriptorProto.LABEL_OPTIONAL
LABEL_REQUIRED = FieldDescriptorProto.LABEL_REQUIRED
LABEL_REPEATED = FieldDescriptorProto.LABEL_REPEATED

VARINT_TYPES = {TYPE_INT32, TYPE_INT64, TYPE_UINT32, TYPE_UINT64, TYPE_SINT32, TYPE_SINT64}
FIXED_TYPES = {TYPE_FIXED32, TYPE_FIXED64, TYPE_SFIXED32, TYPE_SFIXED64}

# Map from FieldDescriptorProto type numbers to proto syntax keywords
FIELD_TYPE_TO_NAME = {
    TYPE_DOUBLE: "double",
    TYPE_FLOAT: "float",
    TYPE_INT64: "int64",
    TYPE_UINT64: "uint64",
    TYPE_INT32: "int32",
    TYPE_FIXED64: "fixed64",
    TYPE_FIXED32: "fixed32",
    TYPE_BOOL: "bool",
    TYPE_STRING: "string",
    TYPE_BYTES: "bytes",
    TYPE_UINT32: "uint32",
    TYPE_SFIXED32: "sfixed32",
    TYPE_SFIXED64: "sfixed64",
    TYPE_SINT32: "sint32",
    TYPE_SINT64: "sint64",
}

# Field names that collide with compiler-generated struct members.
# protobuf-c emits `ProtobufCMessage base;` as the first member of every
# message struct, so a user field named `base` causes a duplicate-member
# C compile error. We disqualify such messages entirely rather than rename.
RESERVED_FIELD_NAMES = {"base"}

# Rust keywords that prost-build renames by appending `_` (cannot use r# form).
# If a message has both keyword `kw` and field `kw_`, prost generates two
# identically-named struct fields → compile error.
PROST_SUFFIX_KEYWORDS = frozenset({"_", "super", "self", "Self", "extern", "crate"})

WKT_IMPORTS = {
    "wkt-any": "google/protobuf/any.proto",
    "wkt-empty": "google/protobuf/empty.proto",
    "wkt-fieldmask": "google/protobuf/field_mask.proto",
    "wkt-struct": "google/protobuf/struct.proto",
    "wkt-timestamp": "google/protobuf/timestamp.proto",
    "wkt-wrappers": "google/protobuf/wrappers.proto",
}

WKT_IMPORT_PATHS = set(WKT_IMPORTS.values())

# Directory containing one feature-<name>.proto example per supported feature.
# Used in provenance to map a sampled type to the feature files exercising its features.
EXAMPLES_DIR = Path(__file__).parent / "examples"

# All type names exported by well-known type protos that we can import.
# Types from google/protobuf/descriptor.proto (e.g. MethodDescriptorProto,
# ServiceOptions) are intentionally excluded — we can't easily import descriptor.proto
# without pulling in many transitive types, so constructs referencing them get pruned.
KNOWN_WKT_TYPES: Set[str] = {
    # any.proto
    ".google.protobuf.Any",
    # empty.proto
    ".google.protobuf.Empty",
    # field_mask.proto
    ".google.protobuf.FieldMask",
    # struct.proto
    ".google.protobuf.Struct",
    ".google.protobuf.Value",
    ".google.protobuf.ListValue",
    ".google.protobuf.NullValue",
    # timestamp.proto
    ".google.protobuf.Timestamp",
    # duration.proto
    ".google.protobuf.Duration",
    # wrappers.proto
    ".google.protobuf.DoubleValue",
    ".google.protobuf.FloatValue",
    ".google.protobuf.Int64Value",
    ".google.protobuf.UInt64Value",
    ".google.protobuf.Int32Value",
    ".google.protobuf.UInt32Value",
    ".google.protobuf.BoolValue",
    ".google.protobuf.StringValue",
    ".google.protobuf.BytesValue",
}

PROTO2_FEATURES = {"proto2-extensions", "proto2-group", "proto2-required"}


# --------------------------------------------------------------------------- #
# Statistics row builder (module-level so tests can call it directly)
# --------------------------------------------------------------------------- #
def _stat_row(category: str, proto_type: str, values: List) -> Dict[str, Any]:
    if not values:
        return {
            "Statistic_Category": category,
            "Protobuf_Type": proto_type,
            "Total_Count": 0,
            "Min": "",
            "Max": "",
            "Median": "",
            "Average": "",
        }
    return {
        "Statistic_Category": category,
        "Protobuf_Type": proto_type,
        "Total_Count": len(values),
        "Min": min(values),
        "Max": max(values),
        "Median": round(statistics.median(values), 2),
        "Average": round(statistics.mean(values), 2),
    }


def build_statistics_rows(stats: "ProtobufStats") -> List[Dict[str, Any]]:
    """Build the CSV row dicts for protobuf_global_summary.csv from a ProtobufStats."""
    rows: List[Dict[str, Any]] = []

    # File-level stats
    rows.append(_stat_row("File_Stats", "messages_per_file", stats.messages_per_file))
    rows.append(_stat_row("File_Stats", "enums_per_file", stats.enums_per_file))
    rows.append(_stat_row("File_Stats", "services_per_file", stats.services_per_file))
    rows.append(_stat_row("File_Stats", "imports_per_file", stats.imports_per_file))

    # Message-level stats
    rows.append(_stat_row("Message_Stats", "fields_per_message", stats.fields_per_message))
    rows.append(_stat_row("Message_Stats", "nested_messages_per_message", stats.nested_messages_per_message))
    rows.append(_stat_row("Message_Stats", "nested_enums_per_message", stats.nested_enums_per_message))
    rows.append(_stat_row("Message_Stats", "oneof_groups_per_message", stats.oneof_groups_per_message))
    rows.append(_stat_row("Message_Stats", "map_fields_per_message", stats.map_fields_per_message))
    rows.append(_stat_row("Message_Stats", "repeated_fields_per_message", stats.repeated_fields_per_message))
    rows.append(_stat_row("Message_Stats", "reserved_entries_per_message", stats.reserved_entries_per_message))

    # Enum-level stats
    rows.append(_stat_row("Enum_Stats", "values_per_enum", stats.values_per_enum))

    # Service-level stats
    rows.append(_stat_row("Service_Stats", "rpcs_per_service", stats.rpcs_per_service))

    # Per-feature distribution (min/max/median/mean over per-file construct counts).
    for feature, series in sorted(stats.feature_constructs_per_file.items()):
        rows.append(_stat_row("Feature_Usage", feature, series))

    # Syntax distribution (presence counts, no distribution)
    for syntax, count in sorted(stats.syntax_counts.items()):
        rows.append({
            "Statistic_Category": "Syntax_Distribution",
            "Protobuf_Type": syntax,
            "Total_Count": count,
            "Min": "",
            "Max": "",
            "Median": "",
            "Average": "",
        })

    return rows


# --------------------------------------------------------------------------- #
# Data structures
# --------------------------------------------------------------------------- #
@dataclass
class CompilerGroup:
    """A group of compilers that share the same feature support pattern."""
    compilers: Set[str]
    features: Dict[str, List["ProtobufConstruct"]]
    group_id: int

    def __hash__(self):
        return self.group_id


@dataclass
class ProtobufConstruct:
    """Represents a parsed protobuf construct (message, enum, or service)."""
    name: str
    construct_type: str  # "message", "enum", "service"
    features_used: Set[str]
    definition: str  # reconstructed proto text
    file_path: str
    package: str
    syntax: str  # "proto2" or "proto3"
    fields: List[Dict[str, Any]] = field(default_factory=list)
    nested_constructs: List["ProtobufConstruct"] = field(default_factory=list)
    dependencies: Set[str] = field(default_factory=set)  # fully-qualified type names
    is_self_contained: bool = True
    descriptor: Any = None

    def __hash__(self):
        return hash((self.name, self.file_path, self.construct_type))

    def __eq__(self, other):
        if not isinstance(other, ProtobufConstruct):
            return False
        return (self.name == other.name
                and self.file_path == other.file_path
                and self.construct_type == other.construct_type)


# --------------------------------------------------------------------------- #
# Main pipeline class
# --------------------------------------------------------------------------- #
class ProtobufSpecGenerator:

    def __init__(
        self,
        compatibility_csv: str,
        proto_specs_dir: str,
        output_dir: str = "output",
        simplified_specs_dir: str = "simplified_specs",
    ):
        self.compatibility_csv = Path(compatibility_csv)
        self.proto_specs_dir = Path(proto_specs_dir)
        self.output_dir = Path(output_dir)
        self.simplified_specs_dir = Path(simplified_specs_dir)

        if not self.compatibility_csv.exists():
            raise FileNotFoundError(f"Compatibility CSV not found: {self.compatibility_csv}")
        if not self.proto_specs_dir.exists():
            raise FileNotFoundError(f"Proto specs directory not found: {self.proto_specs_dir}")

        self.output_dir.mkdir(parents=True, exist_ok=True)
        self.simplified_specs_dir.mkdir(parents=True, exist_ok=True)

        # Step 1
        print("\n=== Step 1: Parsing compatibility data ===")
        self.feature_to_compilers = self.parse_compatibility_data()

        # Step 2
        print("\n=== Step 2: Grouping compilers by feature support ===")
        self.compiler_groups = self.group_compilers()

        # Step 3
        print("\n=== Step 3: Parsing protobuf corpus ===")
        self.constructs, self.stats = self.parse_corpus()

        # Step 4
        print("\n=== Step 4: Computing and writing statistics ===")
        self.write_statistics()

        # Step 5
        print("\n=== Step 5: Generating representative specs ===")
        self.generate_specs()

    # ------------------------------------------------------------------ #
    # Step 1: Parse existing test results
    # ------------------------------------------------------------------ #
    def parse_compatibility_data(self) -> Dict[str, Set[str]]:
        """Read the compatibility CSV and build feature -> compilers mapping."""
        feature_to_compilers: Dict[str, Set[str]] = defaultdict(set)

        with open(self.compatibility_csv, "r") as f:
            reader = csv.DictReader(f)
            for row in reader:
                if row["Supported"].strip().lower() == "true":
                    feature = row["Type of Feature"].strip()
                    compiler = row["Protobuf Library"].strip()
                    feature_to_compilers[feature].add(compiler)

        print(f"Parsed {len(feature_to_compilers)} features from {self.compatibility_csv}")
        for feature, compilers in sorted(feature_to_compilers.items()):
            print(f"  {feature}: {sorted(compilers)}")

        return dict(feature_to_compilers)

    # ------------------------------------------------------------------ #
    # Step 2: Compiler grouping
    # ------------------------------------------------------------------ #
    def group_compilers(self) -> List[CompilerGroup]:
        """Group features by compiler support pattern, create CompilerGroups."""
        pattern_to_features: Dict[Tuple[str, ...], List[str]] = defaultdict(list)

        for feature, compilers in self.feature_to_compilers.items():
            if len(compilers) >= 2:
                pattern = tuple(sorted(compilers))
                pattern_to_features[pattern].append(feature)

        groups = []
        for group_id, (pattern, features) in enumerate(sorted(
            pattern_to_features.items(), key=lambda x: (-len(x[0]), x[0])
        )):
            group = CompilerGroup(
                compilers=set(pattern),
                features={f: [] for f in sorted(features)},
                group_id=group_id,
            )
            groups.append(group)

        print(f"Created {len(groups)} compiler groups for differential testing:")
        for g in groups:
            print(f"  Group {g.group_id}: {sorted(g.compilers)} — {len(g.features)} features")
            print(f"    Features: {sorted(g.features.keys())}")

        return groups

    # ------------------------------------------------------------------ #
    # Step 3: Descriptor-based corpus parsing
    # ------------------------------------------------------------------ #
    def compile_proto_to_descriptor(
        self, proto_file: Path, proto_path: Path
    ) -> Optional[FileDescriptorProto]:
        """Compile a .proto file to a FileDescriptorProto using protoc."""
        with tempfile.NamedTemporaryFile(suffix=".pb", delete=False) as tmp:
            tmp_path = tmp.name

        try:
            result = subprocess.run(
                [
                    "protoc",
                    f"--descriptor_set_out={tmp_path}",
                    "--include_imports",
                    "--include_source_info",
                    f"--proto_path={proto_path}",
                    str(proto_file),
                ],
                capture_output=True,
                timeout=30,
            )

            if result.returncode != 0:
                return None

            fds = FileDescriptorSet()
            with open(tmp_path, "rb") as f:
                fds.ParseFromString(f.read())

            # Return the descriptor for the target file (last one, not imports)
            rel_path = str(proto_file.relative_to(proto_path))
            for fd in fds.file:
                if fd.name == rel_path:
                    return fd

            # Fallback: return the last file descriptor (usually the target)
            if fds.file:
                return fds.file[-1]

            return None
        except (subprocess.TimeoutExpired, Exception):
            return None
        finally:
            try:
                os.unlink(tmp_path)
            except OSError:
                pass

    def _has_map_entry(self, msg: descriptor_pb2.DescriptorProto) -> bool:
        """Check if a message has any map fields (nested types with map_entry)."""
        for nested in msg.nested_type:
            if nested.options and nested.options.map_entry:
                return True
        return False

    def _count_non_map_nested(self, msg: descriptor_pb2.DescriptorProto) -> int:
        """Count nested types excluding map entry types."""
        return sum(
            1 for n in msg.nested_type
            if not (n.options and n.options.map_entry)
        )

    def _count_map_fields(self, msg: descriptor_pb2.DescriptorProto) -> int:
        """Count map fields in a message."""
        map_entry_names = set()
        for n in msg.nested_type:
            if n.options and n.options.map_entry:
                map_entry_names.add(n.name)
        count = 0
        for fld in msg.field:
            if fld.type == TYPE_MESSAGE and fld.type_name:
                type_short = fld.type_name.rsplit(".", 1)[-1]
                if type_short in map_entry_names:
                    count += 1
        return count

    def _count_repeated_non_map(self, msg: descriptor_pb2.DescriptorProto) -> int:
        """Count repeated fields that are not map entries."""
        map_entry_names = set()
        for n in msg.nested_type:
            if n.options and n.options.map_entry:
                map_entry_names.add(n.name)
        count = 0
        for fld in msg.field:
            if fld.label == LABEL_REPEATED:
                if fld.type == TYPE_MESSAGE and fld.type_name:
                    type_short = fld.type_name.rsplit(".", 1)[-1]
                    if type_short in map_entry_names:
                        continue
                count += 1
        return count

    def detect_features(self, fd: FileDescriptorProto) -> Set[str]:
        """Detect which of the 35 tested features a file uses, from its descriptor."""
        features = set()
        syntax = fd.syntax or "proto2"

        # Dependencies / imports
        deps = set(fd.dependency)
        non_wkt_deps = deps - WKT_IMPORT_PATHS
        if deps:
            features.add("import-base")
        if non_wkt_deps:
            features.add("import")
        if fd.public_dependency:
            features.add("import-public")

        # WKT imports
        for feature_name, wkt_path in WKT_IMPORTS.items():
            if wkt_path in deps:
                features.add(feature_name)

        # Top-level enums
        if fd.enum_type:
            features.add("enum")
        for enum in fd.enum_type:
            self._detect_enum_features(enum, features)

        # Services
        if fd.service:
            features.add("service")

        # Multi-message
        if len(fd.message_type) > 1:
            features.add("multi-message")

        # Collect all type names defined in this file for recursive/mutual-recursive detection
        defined_messages = {}
        for msg in fd.message_type:
            fq_name = f".{fd.package}.{msg.name}" if fd.package else f".{msg.name}"
            defined_messages[fq_name] = msg

        # Analyze messages
        for msg in fd.message_type:
            self._detect_message_features(msg, fd, features, syntax, defined_messages)

        # Proto2 extensions at file level
        if fd.extension:
            features.add("proto2-extensions")

        return features

    def _detect_enum_features(
        self, enum: descriptor_pb2.EnumDescriptorProto, features: Set[str]
    ):
        """Detect enum-related features."""
        if enum.options and enum.options.allow_alias:
            features.add("enum-alias")
        for val in enum.value:
            if val.number < 0:
                features.add("enum-negative")
                break

    def _detect_message_features(
        self,
        msg: descriptor_pb2.DescriptorProto,
        fd: FileDescriptorProto,
        features: Set[str],
        syntax: str,
        defined_messages: Dict[str, descriptor_pb2.DescriptorProto],
    ):
        """Detect features used by a single message."""
        # Empty message
        if (not msg.field and not msg.nested_type and not msg.enum_type
                and not msg.oneof_decl):
            features.add("empty-message")

        # Nested types (excluding map entries)
        if self._count_non_map_nested(msg) > 0:
            features.add("nested")

        # Nested enums
        if msg.enum_type:
            features.add("nested-enum")
            for enum in msg.enum_type:
                self._detect_enum_features(enum, features)

        # Oneof
        if msg.oneof_decl:
            # proto3 optional generates synthetic oneofs; filter those out
            real_oneofs = []
            for i, od in enumerate(msg.oneof_decl):
                if not od.name.startswith("_"):
                    real_oneofs.append(i)
                else:
                    # Check if this is a synthetic oneof for proto3 optional
                    is_synthetic = False
                    for fld in msg.field:
                        if (fld.HasField("oneof_index") and fld.oneof_index == i
                                and fld.proto3_optional):
                            is_synthetic = True
                            break
                    if not is_synthetic:
                        real_oneofs.append(i)
            if real_oneofs:
                features.add("oneof")

        # Map fields
        if self._has_map_entry(msg):
            features.add("map")

        # Reserved
        if msg.reserved_range or msg.reserved_name:
            features.add("reserved")

        # Extension ranges (proto2)
        if msg.extension_range:
            features.add("proto2-extensions")

        # Analyze fields
        fq_msg_name = f".{fd.package}.{msg.name}" if fd.package else f".{msg.name}"
        for fld in msg.field:
            self._detect_field_features(fld, features, syntax, fq_msg_name, defined_messages)

        # Recurse into non-map nested messages
        for nested in msg.nested_type:
            if nested.options and nested.options.map_entry:
                continue
            self._detect_message_features(nested, fd, features, syntax, defined_messages)

    def _detect_field_features(
        self,
        fld: FieldDescriptorProto,
        features: Set[str],
        syntax: str,
        parent_fq_name: str,
        defined_messages: Dict[str, descriptor_pb2.DescriptorProto],
    ):
        """Detect features from a single field."""
        # Type-based features
        if fld.type == TYPE_BYTES:
            features.add("bytes")
        elif fld.type == TYPE_STRING:
            features.add("string")
        elif fld.type in VARINT_TYPES:
            features.add("varint")
        elif fld.type in FIXED_TYPES:
            features.add("fixed")
        elif fld.type == TYPE_GROUP:
            features.add("proto2-group")

        # Label-based features
        if fld.label == LABEL_REQUIRED:
            features.add("proto2-required")
        if fld.label == LABEL_REPEATED:
            features.add("repeated")

        # proto3 optional
        if fld.proto3_optional:
            features.add("optional")

        # Deprecated
        if fld.options and fld.options.deprecated:
            features.add("deprecated")

        # Packed
        if fld.options and fld.options.HasField("packed"):
            features.add("packed")

        # Large field number
        if fld.number > 10000:
            features.add("large-fieldnum")

        # json_name: protoc always populates json_name with camelCase default.
        # Detect explicit json_name by checking if it differs from the default camelCase.
        if fld.json_name:
            default_json = self._to_camel_case(fld.name)
            if fld.json_name != default_json:
                features.add("json-name")

        # Recursive / mutual-recursive detection
        if fld.type == TYPE_MESSAGE and fld.type_name:
            if fld.type_name == parent_fq_name:
                features.add("recursive")
            elif fld.type_name in defined_messages:
                # Check if the referenced message references back
                other_msg = defined_messages[fld.type_name]
                for other_fld in other_msg.field:
                    if other_fld.type == TYPE_MESSAGE and other_fld.type_name == parent_fq_name:
                        features.add("mutual-recursive")
                        break

    @staticmethod
    def _to_camel_case(name: str) -> str:
        """Convert snake_case to lowerCamelCase (protobuf's default json_name)."""
        parts = name.split("_")
        return parts[0] + "".join(p.capitalize() for p in parts[1:])

    def _get_proto_path_for_file(self, proto_file: Path) -> Optional[Path]:
        """Determine the proto_path for a file based on corpus structure.

        Corpus is structured as protobuf-specs/<org>/<project>/...
        We use <org>/<project>/ as --proto_path.
        """
        try:
            rel = proto_file.relative_to(self.proto_specs_dir)
            parts = rel.parts
            if len(parts) >= 3:
                # org/project/ is the proto_path
                return self.proto_specs_dir / parts[0] / parts[1]
            elif len(parts) >= 2:
                return self.proto_specs_dir / parts[0]
            else:
                return proto_file.parent
        except ValueError:
            return proto_file.parent

    def extract_constructs(
        self,
        fd: FileDescriptorProto,
        file_path: str,
        file_features: Set[str],
    ) -> List[ProtobufConstruct]:
        """Extract ProtobufConstruct objects from a FileDescriptorProto."""
        constructs = []
        syntax = fd.syntax or "proto2"
        package = fd.package

        # File-level features that should be inherited by all constructs in this file
        FILE_LEVEL_FEATURES = {
            "import", "import-base", "import-public", "multi-message",
            "wkt-any", "wkt-empty", "wkt-fieldmask", "wkt-struct",
            "wkt-timestamp", "wkt-wrappers",
        }
        inherited_features = file_features & FILE_LEVEL_FEATURES

        # Collect all type names defined in this file
        defined_types = set()
        for msg in fd.message_type:
            fq = f".{package}.{msg.name}" if package else f".{msg.name}"
            defined_types.add(fq)
            self._collect_nested_type_names(msg, fq, defined_types)
        for enum in fd.enum_type:
            fq = f".{package}.{enum.name}" if package else f".{enum.name}"
            defined_types.add(fq)

        # Extract messages
        for msg in fd.message_type:
            construct = self._extract_message_construct(
                msg, fd, file_path, file_features, syntax, package, defined_types
            )
            if construct:
                # Propagate file-level features to each construct
                construct.features_used |= inherited_features
                constructs.append(construct)

        # Extract top-level enums
        for enum in fd.enum_type:
            features = set()
            features.add("enum")
            self._detect_enum_features(enum, features)
            features |= inherited_features
            construct = ProtobufConstruct(
                name=enum.name,
                construct_type="enum",
                features_used=features & file_features,
                definition=self._reconstruct_enum(enum, indent=0),
                file_path=file_path,
                package=package,
                syntax=syntax,
                dependencies=set(),
                is_self_contained=True,
                descriptor=enum,
            )
            constructs.append(construct)

        # Extract services
        for svc in fd.service:
            deps = set()
            for method in svc.method:
                if method.input_type:
                    deps.add(method.input_type)
                if method.output_type:
                    deps.add(method.output_type)
            is_self_contained = all(
                d in defined_types or d.startswith(".google.protobuf.")
                for d in deps
            )
            construct = ProtobufConstruct(
                name=svc.name,
                construct_type="service",
                features_used=({"service"} | inherited_features) & file_features,
                definition=self._reconstruct_service(svc),
                file_path=file_path,
                package=package,
                syntax=syntax,
                dependencies=deps,
                is_self_contained=is_self_contained,
                descriptor=svc,
            )
            constructs.append(construct)

        return constructs

    def _collect_nested_type_names(
        self, msg: descriptor_pb2.DescriptorProto, prefix: str, result: Set[str]
    ):
        """Recursively collect fully-qualified names of nested types."""
        for nested in msg.nested_type:
            fq = f"{prefix}.{nested.name}"
            result.add(fq)
            self._collect_nested_type_names(nested, fq, result)
        for enum in msg.enum_type:
            result.add(f"{prefix}.{enum.name}")

    def _extract_message_construct(
        self,
        msg: descriptor_pb2.DescriptorProto,
        fd: FileDescriptorProto,
        file_path: str,
        file_features: Set[str],
        syntax: str,
        package: str,
        defined_types: Set[str],
    ) -> Optional[ProtobufConstruct]:
        """Extract a ProtobufConstruct from a DescriptorProto."""
        # Detect per-message features
        msg_features = set()
        fq_name = f".{package}.{msg.name}" if package else f".{msg.name}"
        defined_messages = {}
        for m in fd.message_type:
            fq = f".{package}.{m.name}" if package else f".{m.name}"
            defined_messages[fq] = m

        self._detect_message_features(msg, fd, msg_features, syntax, defined_messages)

        # Only keep features that were also detected at the file level
        msg_features &= file_features

        # Collect dependencies
        deps = set()
        self._collect_message_dependencies(msg, deps)

        # Filter out self-references, nested type refs, and map entries
        # Collect all types defined within this message (nested messages, enums)
        internal_types = set()
        internal_types.add(fq_name)  # self-reference
        self._collect_nested_type_names(msg, fq_name, internal_types)
        deps -= internal_types

        is_self_contained = all(
            d in defined_types or d.startswith(".google.protobuf.")
            for d in deps
        )

        # Parse fields for stats
        fields = []
        for fld in msg.field:
            fields.append({
                "name": fld.name,
                "type": fld.type,
                "type_name": fld.type_name,
                "number": fld.number,
                "label": fld.label,
            })

        # Nested constructs
        nested_constructs = []
        for nested in msg.nested_type:
            if nested.options and nested.options.map_entry:
                continue
            nc = self._extract_message_construct(
                nested, fd, file_path, file_features, syntax, package, defined_types
            )
            if nc:
                nested_constructs.append(nc)
        for enum in msg.enum_type:
            nc = ProtobufConstruct(
                name=enum.name,
                construct_type="enum",
                features_used=set(),
                definition=self._reconstruct_enum(enum, indent=2),
                file_path=file_path,
                package=package,
                syntax=syntax,
                dependencies=set(),
                is_self_contained=True,
                descriptor=enum,
            )
            nested_constructs.append(nc)

        return ProtobufConstruct(
            name=msg.name,
            construct_type="message",
            features_used=msg_features,
            definition=self._reconstruct_message(msg, syntax, indent=0),
            file_path=file_path,
            package=package,
            syntax=syntax,
            fields=fields,
            nested_constructs=nested_constructs,
            dependencies=deps,
            is_self_contained=is_self_contained,
            descriptor=msg,
        )

    def _collect_message_dependencies(
        self, msg: descriptor_pb2.DescriptorProto, deps: Set[str]
    ):
        """Collect all type_name references from message fields."""
        for fld in msg.field:
            if fld.type_name:
                deps.add(fld.type_name)
        # Recurse into nested messages
        for nested in msg.nested_type:
            if nested.options and nested.options.map_entry:
                # Map entries reference key/value types
                for fld in nested.field:
                    if fld.type_name:
                        deps.add(fld.type_name)
            else:
                self._collect_message_dependencies(nested, deps)

    def update_stats(
        self,
        stats: ProtobufStats,
        fd: FileDescriptorProto,
        file_features: Set[str],
        file_constructs: List["ProtobufConstruct"],
    ):
        """Update statistics from a parsed file descriptor.

        `file_constructs` are the top-level constructs extracted from this file;
        they drive the per-feature per-file distribution used by stratified
        sampling (every feature's list has one entry per parsed file).
        """
        syntax = fd.syntax or "proto2"
        stats.syntax_counts[syntax] = stats.syntax_counts.get(syntax, 0) + 1

        stats.messages_per_file.append(len(fd.message_type))
        stats.enums_per_file.append(len(fd.enum_type))
        stats.services_per_file.append(len(fd.service))
        stats.imports_per_file.append(len(fd.dependency))

        # Per-message stats
        for msg in fd.message_type:
            self._update_message_stats(stats, msg)

        # Per-enum stats
        for enum in fd.enum_type:
            stats.values_per_enum.append(len(enum.value))

        # Per-service stats
        for svc in fd.service:
            stats.rpcs_per_service.append(len(svc.method))

        # File-presence counts (kept for backwards compatibility / summary).
        for feature in file_features:
            stats.feature_file_counts[feature] = (
                stats.feature_file_counts.get(feature, 0) + 1
            )

        # Per-feature per-file construct counts. Keep all lists the same length
        # (one entry per parsed file) by padding newly-seen features with zeros
        # for previously-parsed files, so aggregate statistics are unbiased.
        prior_len = (
            max((len(v) for v in stats.feature_constructs_per_file.values()), default=0)
        )

        counts_this_file: Dict[str, int] = {}
        for c in file_constructs:
            for f in c.features_used:
                counts_this_file[f] = counts_this_file.get(f, 0) + 1

        for existing_feature, series in stats.feature_constructs_per_file.items():
            series.append(counts_this_file.get(existing_feature, 0))

        for new_feature, count in counts_this_file.items():
            if new_feature not in stats.feature_constructs_per_file:
                stats.feature_constructs_per_file[new_feature] = (
                    [0] * prior_len + [count]
                )

    def _update_message_stats(
        self, stats: ProtobufStats, msg: descriptor_pb2.DescriptorProto
    ):
        """Update per-message statistics."""
        stats.fields_per_message.append(len(msg.field))
        stats.nested_messages_per_message.append(self._count_non_map_nested(msg))
        stats.nested_enums_per_message.append(len(msg.enum_type))
        stats.map_fields_per_message.append(self._count_map_fields(msg))
        stats.repeated_fields_per_message.append(self._count_repeated_non_map(msg))
        stats.reserved_entries_per_message.append(
            len(msg.reserved_range) + len(msg.reserved_name)
        )

        # Count real oneofs (not synthetic proto3_optional)
        real_oneofs = 0
        synthetic_indices = set()
        for fld in msg.field:
            if fld.proto3_optional and fld.HasField("oneof_index"):
                synthetic_indices.add(fld.oneof_index)
        for i in range(len(msg.oneof_decl)):
            if i not in synthetic_indices:
                real_oneofs += 1
        stats.oneof_groups_per_message.append(real_oneofs)

        # Per-enum stats for nested enums
        for enum in msg.enum_type:
            stats.values_per_enum.append(len(enum.value))

        # Recurse into non-map nested messages
        for nested in msg.nested_type:
            if not (nested.options and nested.options.map_entry):
                self._update_message_stats(stats, nested)

    def parse_corpus(self) -> Tuple[List[ProtobufConstruct], ProtobufStats]:
        """Parse all .proto files in the corpus using protoc descriptors."""
        pickle_file = Path("pickles/protobuf_corpus.pkl")
        pickle_file.parent.mkdir(parents=True, exist_ok=True)

        if pickle_file.exists():
            print(f"Loading cached corpus from {pickle_file}...")
            try:
                with open(pickle_file, "rb") as f:
                    data = pickle.load(f)
                cached_version = data.get("schema_version")
                if cached_version != ProtobufStats.SCHEMA_VERSION:
                    print(
                        f"Cache schema version {cached_version!r} != current "
                        f"{ProtobufStats.SCHEMA_VERSION}; re-parsing corpus..."
                    )
                else:
                    print(f"Loaded {len(data['constructs'])} constructs from cache.")
                    return data["constructs"], data["stats"]
            except Exception as e:
                print(f"Error loading cache: {e}. Re-parsing corpus...")

        proto_files = sorted(self.proto_specs_dir.rglob("*.proto"))
        print(f"Found {len(proto_files)} .proto files in {self.proto_specs_dir}")

        stats = ProtobufStats()
        all_constructs = []
        success_count = 0
        fail_count = 0

        for proto_file in tqdm(proto_files, desc="Parsing corpus"):
            proto_path = self._get_proto_path_for_file(proto_file)
            if proto_path is None:
                fail_count += 1
                continue

            fd = self.compile_proto_to_descriptor(proto_file, proto_path)
            if fd is None:
                fail_count += 1
                continue

            success_count += 1
            file_features = self.detect_features(fd)
            constructs = self.extract_constructs(fd, str(proto_file), file_features)
            self.update_stats(stats, fd, file_features, constructs)
            all_constructs.extend(constructs)

        print(f"\nCorpus parsing complete:")
        print(f"  Successfully parsed: {success_count}")
        print(f"  Failed/skipped: {fail_count}")
        print(f"  Total constructs extracted: {len(all_constructs)}")

        # Cache results
        try:
            with open(pickle_file, "wb") as f:
                pickle.dump(
                    {
                        "constructs": all_constructs,
                        "stats": stats,
                        "schema_version": ProtobufStats.SCHEMA_VERSION,
                    },
                    f,
                )
            print(f"Cached results to {pickle_file}")
        except Exception as e:
            print(f"Warning: Could not cache results: {e}")

        return all_constructs, stats

    # ------------------------------------------------------------------ #
    # Step 4: Statistical extraction
    # ------------------------------------------------------------------ #
    def write_statistics(self):
        """Compute and write statistics to CSV."""
        stats = self.stats
        output_file = self.output_dir / "protobuf_global_summary.csv"

        rows = build_statistics_rows(stats)

        with open(output_file, "w", newline="") as f:
            writer = csv.DictWriter(
                f,
                fieldnames=["Statistic_Category", "Protobuf_Type", "Total_Count",
                            "Min", "Max", "Median", "Average"],
            )
            writer.writeheader()
            writer.writerows(rows)

        print(f"Statistics written to {output_file}")

        # Print summary
        total_files = len(stats.messages_per_file)
        total_msgs = sum(stats.messages_per_file)
        print(f"  Files parsed: {total_files}")
        print(f"  Total messages: {total_msgs}")
        if stats.fields_per_message:
            print(f"  Median fields/message: {statistics.median(stats.fields_per_message)}")
        if stats.messages_per_file:
            print(f"  Median messages/file: {statistics.median(stats.messages_per_file)}")

    # ------------------------------------------------------------------ #
    # Step 5: Spec generation
    # ------------------------------------------------------------------ #
    def generate_specs(self):
        """Generate representative .proto specs for each compiler group."""
        # Build a quick lookup: construct name -> construct (for dependency resolution)
        self.constructs_by_fq_name: Dict[str, List[ProtobufConstruct]] = defaultdict(list)
        for c in self.constructs:
            fq = f".{c.package}.{c.name}" if c.package else f".{c.name}"
            self.constructs_by_fq_name[fq].append(c)

        # Load stats for sampling sizes
        stat_medians = self._load_stat_medians()

        for group in self.compiler_groups:
            print(f"\nGenerating spec for Group {group.group_id}: {sorted(group.compilers)}")
            self._generate_spec_for_group(group, stat_medians)

    def _load_stat_medians(self) -> Dict[str, float]:
        """Load median values from stats for sampling."""
        medians = {}
        s = self.stats
        if s.messages_per_file:
            medians["messages_per_file"] = statistics.median(s.messages_per_file)
        if s.fields_per_message:
            medians["fields_per_message"] = statistics.median(s.fields_per_message)
        if s.enums_per_file:
            medians["enums_per_file"] = statistics.median(s.enums_per_file)
        if s.values_per_enum:
            medians["values_per_enum"] = statistics.median(s.values_per_enum)
        if s.services_per_file:
            medians["services_per_file"] = statistics.median(s.services_per_file)
        if s.rpcs_per_service:
            medians["rpcs_per_service"] = statistics.median(s.rpcs_per_service)
        return medians

    def _get_compilable_features(self, group: CompilerGroup) -> Set[str]:
        """Get all features that all compilers in this group can handle.

        his includes the group's own features PLUS features from any group
        whose compilers are a superset of this group's compilers.
        """
        compilable = set(group.features.keys())
        for other_group in self.compiler_groups:
            if other_group.group_id == group.group_id:
                continue
            # If the other group's compilers are a superset of this group's,
            # then this group's compilers can also handle those features.
            if group.compilers.issubset(other_group.compilers):
                compilable |= set(other_group.features.keys())
        return compilable

    @staticmethod
    def _stratify_by_file(
        candidates: List["ProtobufConstruct"],
    ) -> List["ProtobufConstruct"]:
        """Round-robin candidates across source files so we don't over-sample
        from any single corpus file (simple stratified sampling)."""
        by_file: Dict[str, List["ProtobufConstruct"]] = defaultdict(list)
        for c in candidates:
            by_file[c.file_path].append(c)
        # Shuffle within each bucket for randomness; random.seed is set at module load.
        for bucket in by_file.values():
            random.shuffle(bucket)
        # Shuffle the file ordering itself too so the same file doesn't always
        # get first pick across invocations.
        file_order = list(by_file.keys())
        random.shuffle(file_order)
        interleaved: List["ProtobufConstruct"] = []
        idx = 0
        while True:
            made_progress = False
            for fp in file_order:
                bucket = by_file[fp]
                if idx < len(bucket):
                    interleaved.append(bucket[idx])
                    made_progress = True
            if not made_progress:
                break
            idx += 1
        return interleaved

    def _feature_medians(self) -> Dict[str, float]:
        """Return per-feature median of construct-occurrences-per-file."""
        medians: Dict[str, float] = {}
        for feature, series in self.stats.feature_constructs_per_file.items():
            if series:
                medians[feature] = statistics.median(series)
        return medians

    def _sample_for_group(
        self,
        group: CompilerGroup,
        available: List["ProtobufConstruct"],
        self_contained: List["ProtobufConstruct"],
    ) -> Set["ProtobufConstruct"]:
        """Stratified per-feature sampling using the compatibility CSV.

        For each feature F in the group:
          target = max(MIN_SAMPLES_PER_FEATURE, round(median(per-file construct counts for F)))
          Stratify candidates by source file (round-robin across files) and
          pick the first `target` entries. Compatibility is taken from the
          compatibility CSV used to build `available` — constructs that reach
          this point have only features supported by every compiler in the
          group. Actual building is delegated to build-proto-specs.sh.
        """
        group_features = set(group.features.keys())
        feature_medians = self._feature_medians()

        sampled: Set["ProtobufConstruct"] = set()
        for feature in sorted(group_features):
            target = max(MIN_SAMPLES_PER_FEATURE, round(feature_medians.get(feature, 1)))

            candidates = [
                c for c in self_contained
                if feature in c.features_used and c not in sampled
            ]
            if not candidates:
                candidates = [
                    c for c in available
                    if feature in c.features_used and c not in sampled
                ]

            if not candidates:
                print(f"  Warning: No constructs found for feature '{feature}'")
                continue

            ordered = self._stratify_by_file(candidates)
            picked = ordered[:target]
            sampled.update(picked)

            if len(picked) < target:
                print(
                    f"  Warning: only {len(picked)}/{target} candidates "
                    f"for feature '{feature}' in Group {group.group_id}"
                )

        return sampled

    def _generate_spec_for_group(
        self, group: CompilerGroup, stat_medians: Dict[str, float]
    ):
        """Generate a single .proto spec for a compiler group."""
        group_features = set(group.features.keys())
        compilable_features = self._get_compilable_features(group)

        # Determine syntax
        use_proto2 = bool(group_features & PROTO2_FEATURES)
        syntax = "proto2" if use_proto2 else "proto3"

        # Filter constructs: features_used must be subset of compilable features
        # (all compilers in this group must support every feature the construct uses)
        available = [
            c for c in self.constructs
            if c.features_used and c.features_used.issubset(compilable_features)
            and c.syntax == syntax
        ]

        # Prefer self-contained constructs
        self_contained = [c for c in available if c.is_self_contained]

        sampled = self._sample_for_group(group, available, self_contained)

        print(f"  Sampled {len(sampled)} constructs")

        # Resolve dependencies — exclude constructs with unresolvable deps
        resolved = self._resolve_all_dependencies(sampled, group_features, syntax)

        print(f"  After dependency resolution: {len(resolved)} constructs")

        # Determine needed WKT imports by scanning all construct dependencies
        needed_wkt_imports = set()
        # Map from WKT package prefix to import path
        wkt_prefix_to_import = {
            ".google.protobuf.Any": "google/protobuf/any.proto",
            ".google.protobuf.Empty": "google/protobuf/empty.proto",
            ".google.protobuf.FieldMask": "google/protobuf/field_mask.proto",
            ".google.protobuf.Struct": "google/protobuf/struct.proto",
            ".google.protobuf.Value": "google/protobuf/struct.proto",
            ".google.protobuf.ListValue": "google/protobuf/struct.proto",
            ".google.protobuf.NullValue": "google/protobuf/struct.proto",
            ".google.protobuf.Timestamp": "google/protobuf/timestamp.proto",
            ".google.protobuf.Duration": "google/protobuf/duration.proto",
            ".google.protobuf.DoubleValue": "google/protobuf/wrappers.proto",
            ".google.protobuf.FloatValue": "google/protobuf/wrappers.proto",
            ".google.protobuf.Int64Value": "google/protobuf/wrappers.proto",
            ".google.protobuf.UInt64Value": "google/protobuf/wrappers.proto",
            ".google.protobuf.Int32Value": "google/protobuf/wrappers.proto",
            ".google.protobuf.UInt32Value": "google/protobuf/wrappers.proto",
            ".google.protobuf.BoolValue": "google/protobuf/wrappers.proto",
            ".google.protobuf.StringValue": "google/protobuf/wrappers.proto",
            ".google.protobuf.BytesValue": "google/protobuf/wrappers.proto",
        }
        for c in resolved:
            for dep in c.dependencies:
                if dep.startswith(".google.protobuf."):
                    for prefix, imp_path in wkt_prefix_to_import.items():
                        if dep.startswith(prefix):
                            needed_wkt_imports.add(imp_path)
                            break

        # Remove constructs that would cause name collisions.
        # Top-level enum values are package-scoped in both proto2 and proto3,
        # so enum value deduplication applies to both syntaxes.
        resolved = self._deduplicate_enum_values(resolved)

        # Re-prune: deduplication may have removed types that other constructs
        # depend on. Run the validation pass again to drop any newly dangling refs.
        resolved = list(self._prune_unresolved(set(resolved)))
        resolved.sort(key=lambda c: (c.construct_type, c.name))

        # Render the .proto file
        proto_content = self._render_proto_file(group, resolved, syntax, needed_wkt_imports)

        output_file = self.simplified_specs_dir / f"Group{group.group_id}Representative.proto"
        with open(output_file, "w") as f:
            f.write(proto_content)
        print(f"  Written to {output_file}")

        provenance_file = (
            self.simplified_specs_dir / f"Group{group.group_id}Representative.sources.json"
        )
        self._write_sample_provenance(resolved, provenance_file)
        print(f"  Source provenance written to {provenance_file}")

    def _source_repo_and_file(self, file_path: str) -> Tuple[str, str]:
        """Return (<org>/<repo>/, path/within/repo.proto) for a corpus file."""
        path = Path(file_path)
        try:
            rel = path.relative_to(self.proto_specs_dir)
        except ValueError:
            try:
                rel = path.resolve().relative_to(self.proto_specs_dir.resolve())
            except ValueError:
                return "unknown/", str(path)

        parts = rel.parts
        if len(parts) >= 3:
            repo = f"{parts[0]}/{parts[1]}/"
            proto_file = "/".join(parts[2:])
        else:
            repo = "unknown/"
            proto_file = "/".join(parts) if parts else path.name

        return repo, proto_file

    def _feature_files_for(self, construct: ProtobufConstruct) -> List[str]:
        """Return the feature-<name>.proto example files exercising this construct's features."""
        files = []
        for feature in construct.features_used:
            candidate = f"feature-{feature}.proto"
            if (EXAMPLES_DIR / candidate).exists():
                files.append(candidate)
        return sorted(files)

    def _write_sample_provenance(
        self,
        constructs: List[ProtobufConstruct],
        output_file: Path,
    ):
        """Write repo -> proto file -> {type name: [feature files]} for generated constructs."""
        provenance: Dict[str, Dict[str, Dict[str, List[str]]]] = defaultdict(
            lambda: defaultdict(dict)
        )

        for construct in constructs:
            repo, proto_file = self._source_repo_and_file(construct.file_path)
            types = provenance[repo][proto_file]
            if construct.name not in types:
                types[construct.name] = self._feature_files_for(construct)

        ordered = {
            repo: {
                proto_file: dict(sorted(types.items()))
                for proto_file, types in sorted(files.items())
            }
            for repo, files in sorted(provenance.items())
        }

        with open(output_file, "w") as f:
            json.dump(ordered, f, indent=2)
            f.write("\n")

    def _resolve_all_dependencies(
        self,
        sampled: Set[ProtobufConstruct],
        group_features: Set[str],
        syntax: str,
    ) -> List[ProtobufConstruct]:
        """Resolve dependencies for all sampled constructs.

        If any dependency in the transitive closure cannot be resolved,
        the original construct is excluded entirely.
        """
        resolved = set()
        resolved_names = set()  # track names to avoid duplicates

        for construct in list(sampled):
            if not construct.dependencies:
                if construct.name not in resolved_names:
                    resolved.add(construct)
                    resolved_names.add(construct.name)
                continue

            # Try to resolve all dependencies
            dep_constructs, success = self._resolve_deps_recursive(
                construct, group_features, syntax, set()
            )
            if success:
                if construct.name not in resolved_names:
                    resolved.add(construct)
                    resolved_names.add(construct.name)
                for dc in dep_constructs:
                    if dc.name not in resolved_names:
                        resolved.add(dc)
                        resolved_names.add(dc.name)
            else:
                print(f"    Excluding '{construct.name}': unresolvable dependencies")

        # Post-resolution validation: ensure all dependencies within the resolved
        # set are actually satisfied. Remove constructs that reference undefined types.
        resolved = self._prune_unresolved(resolved)

        return sorted(resolved, key=lambda c: (c.construct_type, c.name))

    def _prune_unresolved(self, resolved: Set[ProtobufConstruct]) -> Set[ProtobufConstruct]:
        """Iteratively remove constructs whose type references aren't satisfied.

        Scans the descriptor for ALL type references (including types that were
        internal to the original file) and ensures they exist in the resolved set
        or are well-known types.
        """
        changed = True
        while changed:
            changed = False
            available_names = {c.name for c in resolved}
            # Also collect nested type names
            for c in resolved:
                for nc in c.nested_constructs:
                    available_names.add(nc.name)
            to_remove = set()
            for c in resolved:
                if c.construct_type != "message" or c.descriptor is None:
                    continue
                refs = self._collect_all_type_refs(c.descriptor)
                for ref in refs:
                    # Only skip refs to well-known types that we can import.
                    # Refs to descriptor.proto types (MethodDescriptorProto, etc.)
                    # are NOT in KNOWN_WKT_TYPES and will cause removal.
                    if ref in KNOWN_WKT_TYPES:
                        continue
                    if ref.startswith(".google.protobuf."):
                        # Unknown google.protobuf type — unresolvable, prune
                        to_remove.add(c)
                        break
                    short_name = ref.rsplit(".", 1)[-1] if "." in ref else ref
                    if short_name not in available_names:
                        to_remove.add(c)
                        break
            if to_remove:
                changed = True
                for c in to_remove:
                    resolved.discard(c)
        return resolved

    def _collect_all_type_refs(self, msg: descriptor_pb2.DescriptorProto) -> Set[str]:
        """Collect all type_name references from a message descriptor, including nested."""
        refs = set()
        # Collect internal nested type names to exclude
        internal = set()
        for nested in msg.nested_type:
            internal.add(nested.name)
        for enum in msg.enum_type:
            internal.add(enum.name)

        for fld in msg.field:
            if fld.type_name:
                short = fld.type_name.rsplit(".", 1)[-1]
                if short not in internal:
                    refs.add(fld.type_name)
        # Recurse into non-map nested types
        for nested in msg.nested_type:
            if not (nested.options and nested.options.map_entry):
                refs |= self._collect_all_type_refs(nested)
        return refs

    def _deduplicate_enum_values(
        self, constructs: List[ProtobufConstruct]
    ) -> List[ProtobufConstruct]:
        """Remove constructs that would cause enum value name collisions.

        In proto3, enum values use C++ scoping (siblings, not children),
        so all enum value names must be unique within the package.
        Also checks for duplicate message/enum names.
        """
        used_enum_values = set()
        used_names = set()
        result = []

        for c in constructs:
            # Check for duplicate construct names
            if c.name in used_names:
                continue

            # Drop messages that are known to break generated compiler wrappers.
            if (c.construct_type == "message" and c.descriptor
                    and (self._has_reserved_field_name(c.descriptor)
                         or self._has_protobuf_c_incompatible_message_name(c.descriptor)
                         or self._has_cpp_incompatible_shadowed_message_name(c.descriptor))):
                continue

            # Collect all enum values this construct would introduce
            new_values = set()
            collision = False

            if c.construct_type == "enum" and c.descriptor:
                for val in c.descriptor.value:
                    if val.name in used_enum_values:
                        collision = True
                        break
                    new_values.add(val.name)
            elif c.construct_type == "message" and c.descriptor:
                collision = self._collect_enum_values_from_msg(
                    c.descriptor, used_enum_values, new_values
                )

            if collision:
                continue

            used_enum_values |= new_values
            used_names.add(c.name)
            result.append(c)

        return result

    def _has_reserved_field_name(
        self, msg: descriptor_pb2.DescriptorProto
    ) -> bool:
        """True if this message (or any non-map nested message) has a field
        whose name collides with a compiler reserved identifier, or where two
        fields would produce the same prost-generated Rust field name."""
        field_names = {fld.name for fld in msg.field}
        for fld in msg.field:
            if fld.name in RESERVED_FIELD_NAMES:
                return True
            # prost renames keyword fields by appending '_'; if a field named
            # `kw_` also exists, both map to `kw_` → duplicate struct field.
            if fld.name in PROST_SUFFIX_KEYWORDS and (fld.name + "_") in field_names:
                return True
        for nested in msg.nested_type:
            if nested.options and nested.options.map_entry:
                continue
            if self._has_reserved_field_name(nested):
                return True
        return False

    def _has_protobuf_c_incompatible_message_name(
        self, msg: descriptor_pb2.DescriptorProto
    ) -> bool:
        """True if this message (or any non-map nested message) has a name that
        protobuf_template_creator's protobuf-c symbol derivation cannot map to the
        protoc-c generated identifiers.

        Specifically, names with lowercase-leading segments (either at the start
        of the message name or after an underscore) can produce typedef/function
        symbol mismatches in generated protobuf-c wrappers.
        """
        if msg.name:
            if msg.name[0].islower():
                return True
            for idx in range(len(msg.name) - 1):
                if msg.name[idx] == "_" and msg.name[idx + 1].islower():
                    return True

        for nested in msg.nested_type:
            if nested.options and nested.options.map_entry:
                continue
            if self._has_protobuf_c_incompatible_message_name(nested):
                return True
        return False

    def _has_cpp_incompatible_shadowed_message_name(
        self,
        msg: descriptor_pb2.DescriptorProto,
        ancestor_names: Optional[Set[str]] = None,
    ) -> bool:
        """True if any nested message shadows an ancestor message name.

        Protoc C++ can emit ambiguous symbols for patterns like:
            message M { message M { ... } }
        so these constructs are excluded from generated representative specs.
        """
        if ancestor_names is None:
            ancestor_names = set()

        if msg.name in ancestor_names:
            return True

        next_ancestors = set(ancestor_names)
        next_ancestors.add(msg.name)
        for nested in msg.nested_type:
            if nested.options and nested.options.map_entry:
                continue
            if self._has_cpp_incompatible_shadowed_message_name(nested, next_ancestors):
                return True
        return False

    def _collect_enum_values_from_msg(
        self,
        msg: descriptor_pb2.DescriptorProto,
        existing: Set[str],
        new_values: Set[str],
    ) -> bool:
        """Collect enum values from a message. Returns True if collision detected."""
        for enum in msg.enum_type:
            for val in enum.value:
                if val.name in existing or val.name in new_values:
                    return True
                new_values.add(val.name)
        for nested in msg.nested_type:
            if nested.options and nested.options.map_entry:
                continue
            if self._collect_enum_values_from_msg(nested, existing, new_values):
                return True
        return False

    def _deduplicate_names(
        self, constructs: List[ProtobufConstruct]
    ) -> List[ProtobufConstruct]:
        """Remove constructs that would cause top-level name collisions (proto2).

        In proto2, enum values are scoped to the enum (not C++ siblings), so we
        only need to deduplicate message/enum/service names at the top level.
        """
        used_names: Set[str] = set()
        result = []
        for c in constructs:
            if c.name in used_names:
                continue
            used_names.add(c.name)
            result.append(c)
        return result

    def _resolve_deps_recursive(
        self,
        construct: ProtobufConstruct,
        group_features: Set[str],
        syntax: str,
        visited: Set[str],
    ) -> Tuple[List[ProtobufConstruct], bool]:
        """Recursively resolve dependencies. Returns (deps, success)."""
        result = []
        for dep_fq_name in construct.dependencies:
            if dep_fq_name in visited:
                continue
            visited.add(dep_fq_name)

            # Skip known WKT types — they come from imports, not inline definitions.
            # Unknown google.protobuf.* types (e.g. descriptor.proto types) are
            # unresolvable; returning False will exclude the whole construct.
            if dep_fq_name in KNOWN_WKT_TYPES:
                continue
            if dep_fq_name.startswith(".google.protobuf."):
                return [], False

            # Find a matching construct in the corpus
            candidates = self.constructs_by_fq_name.get(dep_fq_name, [])
            if not candidates:
                # Try without leading dot
                candidates = self.constructs_by_fq_name.get(dep_fq_name.lstrip("."), [])

            # Filter for same syntax
            matching = [c for c in candidates if c.syntax == syntax]
            if not matching:
                matching = candidates

            if not matching:
                return [], False

            dep_construct = matching[0]

            # Recursively resolve its dependencies
            sub_deps, sub_success = self._resolve_deps_recursive(
                dep_construct, group_features, syntax, visited
            )
            if not sub_success:
                return [], False

            result.append(dep_construct)
            result.extend(sub_deps)

        return result, True

    def _render_proto_file(
        self,
        group: CompilerGroup,
        constructs: List[ProtobufConstruct],
        syntax: str,
        wkt_imports: Set[str],
    ) -> str:
        """Render a complete .proto file from constructs."""
        lines = []
        lines.append(f'syntax = "{syntax}";')
        lines.append("")
        lines.append(f"package group{group.group_id}_representative;")
        lines.append("")
        lines.append(f"// Generated representative protobuf specification")
        lines.append(f"// Compatible compilers: {', '.join(sorted(group.compilers))}")
        lines.append(f"// Features: {', '.join(sorted(group.features.keys()))}")
        lines.append("")

        # WKT imports
        for imp in sorted(wkt_imports):
            lines.append(f'import "{imp}";')
        if wkt_imports:
            lines.append("")

        # Emit constructs grouped by type
        messages = [c for c in constructs if c.construct_type == "message"]
        enums = [c for c in constructs if c.construct_type == "enum"]
        services = [c for c in constructs if c.construct_type == "service"]

        for enum in enums:
            if enum.descriptor is not None and hasattr(enum.descriptor, 'value'):
                lines.append(self._reconstruct_enum(enum.descriptor, indent=0))
            else:
                lines.append(enum.definition)
            lines.append("")

        for msg in messages:
            if msg.descriptor is not None and hasattr(msg.descriptor, 'field'):
                lines.append(self._reconstruct_message(msg.descriptor, syntax, indent=0))
            else:
                lines.append(msg.definition)
            lines.append("")

        for svc in services:
            if svc.descriptor is not None and hasattr(svc.descriptor, 'method'):
                lines.append(self._reconstruct_service(svc.descriptor))
            else:
                lines.append(svc.definition)
            lines.append("")

        return "\n".join(lines)

    # ------------------------------------------------------------------ #
    # Proto text reconstruction from descriptors
    # ------------------------------------------------------------------ #
    def _reconstruct_message(
        self,
        msg: descriptor_pb2.DescriptorProto,
        syntax: str,
        indent: int = 0,
    ) -> str:
        """Reconstruct proto text for a message from its descriptor."""
        pad = "  " * indent
        lines = [f"{pad}message {msg.name} {{"]

        # Nested enums
        for enum in msg.enum_type:
            lines.append(self._reconstruct_enum(enum, indent + 1))

        # Collect names of nested types that are group message bodies.
        # Group fields have type=TYPE_GROUP; their implicit nested type must NOT
        # be emitted as a standalone "message" block — the "group X = N {}" field
        # declaration itself defines the type.
        group_type_names = {
            fld.type_name.rsplit(".", 1)[-1]
            for fld in msg.field
            if fld.type == TYPE_GROUP and fld.type_name
        }

        # Nested messages (excluding map entries and group bodies)
        for nested in msg.nested_type:
            if nested.options and nested.options.map_entry:
                continue
            if nested.name in group_type_names:
                continue
            lines.append(self._reconstruct_message(nested, syntax, indent + 1))

        # Build map of oneof index -> oneof decl for grouping fields
        oneof_fields: Dict[int, List[FieldDescriptorProto]] = defaultdict(list)
        regular_fields = []
        synthetic_oneof_indices = set()

        for fld in msg.field:
            if fld.proto3_optional and fld.HasField("oneof_index"):
                synthetic_oneof_indices.add(fld.oneof_index)

        for fld in msg.field:
            if (fld.HasField("oneof_index")
                    and fld.oneof_index not in synthetic_oneof_indices):
                oneof_fields[fld.oneof_index].append(fld)
            else:
                regular_fields.append(fld)

        # Reserved ranges
        for rr in msg.reserved_range:
            end = rr.end - 1  # protobuf reserved_range.end is exclusive
            if rr.start == end:
                lines.append(f"{pad}  reserved {rr.start};")
            else:
                lines.append(f"{pad}  reserved {rr.start} to {end};")
        if msg.reserved_name:
            names = ", ".join(f'"{n}"' for n in msg.reserved_name)
            lines.append(f"{pad}  reserved {names};")

        # Extension ranges (proto2)
        for ext_range in msg.extension_range:
            end = ext_range.end - 1
            if end >= 536870911:  # max field number
                lines.append(f"{pad}  extensions {ext_range.start} to max;")
            elif ext_range.start == end:
                lines.append(f"{pad}  extensions {ext_range.start};")
            else:
                lines.append(f"{pad}  extensions {ext_range.start} to {end};")

        # Map entry tracking
        map_entries = {}
        for nested in msg.nested_type:
            if nested.options and nested.options.map_entry:
                map_entries[nested.name] = nested

        # Regular fields
        for fld in regular_fields:
            lines.append(self._reconstruct_field(fld, syntax, indent + 1, map_entries, msg))

        # Oneof blocks
        emitted_oneofs = set()
        for oneof_idx, fields in sorted(oneof_fields.items()):
            if oneof_idx in emitted_oneofs:
                continue
            emitted_oneofs.add(oneof_idx)
            oneof_name = msg.oneof_decl[oneof_idx].name
            lines.append(f"{pad}  oneof {oneof_name} {{")
            for fld in fields:
                lines.append(self._reconstruct_field(fld, syntax, indent + 2, map_entries, msg, in_oneof=True))
            lines.append(f"{pad}  }}")

        lines.append(f"{pad}}}")
        return "\n".join(lines)

    def _reconstruct_field(
        self,
        fld: FieldDescriptorProto,
        syntax: str,
        indent: int,
        map_entries: Dict[str, descriptor_pb2.DescriptorProto],
        parent_msg: descriptor_pb2.DescriptorProto,
        in_oneof: bool = False,
    ) -> str:
        """Reconstruct a single field declaration."""
        pad = "  " * indent

        # Check if this is a map field
        if fld.type == TYPE_MESSAGE and fld.label == LABEL_REPEATED and fld.type_name:
            type_short = fld.type_name.rsplit(".", 1)[-1]
            if type_short in map_entries:
                entry = map_entries[type_short]
                key_fld = None
                val_fld = None
                for ef in entry.field:
                    if ef.name == "key":
                        key_fld = ef
                    elif ef.name == "value":
                        val_fld = ef
                if key_fld and val_fld:
                    key_type = self._field_type_name(key_fld)
                    val_type = self._field_type_name(val_fld)
                    options_str = self._field_options_str(fld)
                    return f"{pad}map<{key_type}, {val_type}> {fld.name} = {fld.number}{options_str};"

        # Check if this is a group (proto2)
        if fld.type == TYPE_GROUP:
            # Groups are rendered as "group Name = N { ... }"
            # The group message is in nested_type
            group_msg = None
            for nested in parent_msg.nested_type:
                if nested.name == fld.type_name.rsplit(".", 1)[-1]:
                    group_msg = nested
                    break
            if group_msg:
                label = self._label_str(fld, syntax, in_oneof)
                label_prefix = f"{label} " if label else ""
                return f"{pad}{label_prefix}group {group_msg.name} = {fld.number} {{\n{pad}  // group fields omitted for brevity\n{pad}}}"

        # Normal field
        label = self._label_str(fld, syntax, in_oneof)
        type_name = self._field_type_name(fld)
        options_str = self._field_options_str(fld)

        parts = []
        if label:
            parts.append(label)
        parts.append(type_name)
        parts.append(f"{fld.name} = {fld.number}{options_str};")

        return f"{pad}{' '.join(parts)}"

    def _label_str(self, fld: FieldDescriptorProto, syntax: str, in_oneof: bool) -> str:
        """Return the label keyword for a field."""
        if in_oneof:
            return ""
        if fld.label == LABEL_REPEATED:
            return "repeated"
        if fld.label == LABEL_REQUIRED:
            return "required"
        if fld.proto3_optional:
            return "optional"
        if syntax == "proto2" and fld.label == LABEL_OPTIONAL:
            return "optional"
        return ""

    def _field_type_name(self, fld: FieldDescriptorProto) -> str:
        """Get the type name for a field."""
        if fld.type_name:
            name = fld.type_name
            # For WKT types, keep fully qualified (without leading dot)
            if name.startswith(".google.protobuf."):
                return name[1:]  # "google.protobuf.Timestamp"
            # For local types, use just the simple name
            if name.startswith("."):
                name = name[1:]
            parts = name.split(".")
            return parts[-1]
        return FIELD_TYPE_TO_NAME.get(fld.type, "bytes")

    def _field_options_str(self, fld: FieldDescriptorProto) -> str:
        """Build field options string like [deprecated = true, packed = true]."""
        opts = []
        if fld.options:
            if fld.options.deprecated:
                opts.append("deprecated = true")
            if fld.options.HasField("packed"):
                opts.append(f"packed = {'true' if fld.options.packed else 'false'}")
        if fld.json_name:
            default_json = self._to_camel_case(fld.name)
            if fld.json_name != default_json:
                opts.append(f'json_name = "{fld.json_name}"')
        if opts:
            return " [" + ", ".join(opts) + "]"
        return ""

    def _reconstruct_enum(
        self, enum: descriptor_pb2.EnumDescriptorProto, indent: int = 0
    ) -> str:
        """Reconstruct proto text for an enum."""
        pad = "  " * indent
        lines = [f"{pad}enum {enum.name} {{"]
        if enum.options and enum.options.allow_alias:
            lines.append(f"{pad}  option allow_alias = true;")
        for val in enum.value:
            lines.append(f"{pad}  {val.name} = {val.number};")
        lines.append(f"{pad}}}")
        return "\n".join(lines)

    def _reconstruct_service(self, svc: descriptor_pb2.ServiceDescriptorProto) -> str:
        """Reconstruct proto text for a service."""
        lines = [f"service {svc.name} {{"]
        for method in svc.method:
            in_type = method.input_type.rsplit(".", 1)[-1] if method.input_type else "Empty"
            out_type = method.output_type.rsplit(".", 1)[-1] if method.output_type else "Empty"
            client_stream = "stream " if method.client_streaming else ""
            server_stream = "stream " if method.server_streaming else ""
            lines.append(f"  rpc {method.name}({client_stream}{in_type}) returns ({server_stream}{out_type});")
        lines.append("}")
        return "\n".join(lines)


# --------------------------------------------------------------------------- #
# CLI entry point
# --------------------------------------------------------------------------- #
def main():
    parser = argparse.ArgumentParser(
        description="Generate representative protobuf specs from corpus and compatibility data"
    )
    parser.add_argument(
        "--compatibility-csv",
        type=str,
        default="protobuf_compatibility_matrix.csv",
        help="Path to the protobuf compatibility matrix CSV",
    )
    parser.add_argument(
        "--proto-specs-dir",
        type=str,
        default="../protobuf-specs",
        help="Path to the protobuf specifications corpus directory",
    )
    parser.add_argument(
        "--output-dir",
        type=str,
        default="output",
        help="Output directory for statistics CSV",
    )
    parser.add_argument(
        "--simplified-specs-dir",
        type=str,
        default="simplified_specs",
        help="Output directory for generated representative specs",
    )

    args = parser.parse_args()

    ProtobufSpecGenerator(
        compatibility_csv=args.compatibility_csv,
        proto_specs_dir=args.proto_specs_dir,
        output_dir=args.output_dir,
        simplified_specs_dir=args.simplified_specs_dir,
    )


if __name__ == "__main__":
    main()
