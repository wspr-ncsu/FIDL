from dataclasses import dataclass, field
from typing import Dict, Set, List

@dataclass
class Stats():
	FieldCounts: Dict[str, int] = field(default_factory=dict) # Number of variables that map to a single type
	IndentLevels: Dict[str, List[int]] = field(default_factory=dict)
	dependencies: Dict[str, Dict] = field(default_factory=dict) # Type dependency graph
	FieldsPerInstance: Dict[str, List[int]] = field(default_factory=dict) # Number of fields per instance of each type
	OptionalFieldsPerInstance: Dict[str, List[int]] = field(default_factory=dict) # Number of optional fields per instance of SEQUENCE/SET types
	OptionalFieldRatios: Dict[str, List[float]] = field(default_factory=dict) # Ratio of optional to total fields per instance of SEQUENCE/SET types
	ConstraintCounts: Dict[str, int] = field(default_factory=dict) # Count of each constraint type
	ConstraintsPerField: Dict[str, List[int]] = field(default_factory=dict) # Number of constraints per field for each type
	ConstraintsPerType: Dict[str, Dict[str, int]] = field(default_factory=dict) # Constraint type counts per ASN.1 type

	# Extension tracking fields
	ExtensionCounts: Dict[str, int] = field(default_factory=dict) # Count of types that have extensions by ASN.1 type
	ExtensionValues: Dict[str, List] = field(default_factory=dict) # List of extension values for each type
	ExtensionGroups: Dict[str, List] = field(default_factory=dict) # List of extension groups for each type
	ExtensionIdents: Dict[str, List] = field(default_factory=dict) # List of extension identifiers for each type
	TypesWithExtensions: Dict[str, List[str]] = field(default_factory=dict) # List of type names that have extensions by ASN.1 type

	# Tag tracking fields (for both structures and fields)
	TagCounts: Dict[str, int] = field(default_factory=dict) # Count of items that have tags by ASN.1 type
	ImplicitTagCounts: Dict[str, int] = field(default_factory=dict) # Count of items that have implicit tags by ASN.1 type
	ExplicitTagCounts: Dict[str, int] = field(default_factory=dict) # Count of items that have explicit tags by ASN.1 type
	ItemsWithTags: Dict[str, List[str]] = field(default_factory=dict) # List of item names that have tags by ASN.1 type
	ItemsWithImplicitTags: Dict[str, List[str]] = field(default_factory=dict) # List of item names that have implicit tags by ASN.1 type
	ItemsWithExplicitTags: Dict[str, List[str]] = field(default_factory=dict) # List of item names that have explicit tags by ASN.1 type
	TagValues: Dict[str, List] = field(default_factory=dict) # List of tag values by ASN.1 type
