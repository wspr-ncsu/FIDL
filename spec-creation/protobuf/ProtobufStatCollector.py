from dataclasses import dataclass, field
from typing import ClassVar, Dict, List


@dataclass
class ProtobufStats:
    """Collects statistical data about protobuf specifications in a corpus.

    Each list field accumulates one value per instance (per file, per message, etc.)
    so that min/max/median/mean can be computed after corpus parsing completes.
    """

    # Bumped whenever ProtobufStats fields change; used to invalidate stale pickles.
    SCHEMA_VERSION: ClassVar[int] = 2

    # Per-file counts
    messages_per_file: List[int] = field(default_factory=list)
    enums_per_file: List[int] = field(default_factory=list)
    services_per_file: List[int] = field(default_factory=list)
    imports_per_file: List[int] = field(default_factory=list)

    # Per-message counts
    fields_per_message: List[int] = field(default_factory=list)
    nested_messages_per_message: List[int] = field(default_factory=list)
    nested_enums_per_message: List[int] = field(default_factory=list)
    oneof_groups_per_message: List[int] = field(default_factory=list)
    map_fields_per_message: List[int] = field(default_factory=list)
    repeated_fields_per_message: List[int] = field(default_factory=list)
    reserved_entries_per_message: List[int] = field(default_factory=list)

    # Per-enum counts
    values_per_enum: List[int] = field(default_factory=list)

    # Per-service counts
    rpcs_per_service: List[int] = field(default_factory=list)

    # Feature presence counts (how many files use each feature)
    feature_file_counts: Dict[str, int] = field(default_factory=dict)

    # Per-feature per-file construct counts. Each list has one entry per parsed
    # file (0 if no constructs in that file use the feature); aggregating over
    # the list yields min/max/median/mean for representative-spec sampling.
    feature_constructs_per_file: Dict[str, List[int]] = field(default_factory=dict)

    # Syntax version distribution
    syntax_counts: Dict[str, int] = field(default_factory=dict)
