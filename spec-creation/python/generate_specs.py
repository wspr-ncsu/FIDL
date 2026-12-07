import csv
import json
import math
import pickle
import random
import re
import sys
from collections import Counter, defaultdict
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Dict, List, Optional, Set, Tuple

import click
from pycrate_asn1c.asnproc import *
from tqdm import tqdm

random.seed(1234)


@dataclass
class CompilerGroup:
    """Represents a group of compilers with identical feature support"""

    compilers: Set[str]
    features: Dict[str, List["ASN1Construct"]]
    group_id: int

    def __hash__(self):
        return self.group_id


@dataclass
class ASN1Construct:
    """Represents any ASN.1 construct from the corpus

    Supports different categories of ASN.1 constructs:
    - TYPE: Standard ASN.1 types (INTEGER, SEQUENCE, etc.)
    - INFORMATION_OBJECT_SET: Information object sets
    - OBJECT_CLASS: Object class definitions
    - VALUE: Value assignments
    - PARAMETERIZED_TYPE: Parameterized type assignments
    """

    name: str
    construct_category: (
        str  # "TYPE", "INFORMATION_OBJECT_SET", "VALUE", "OBJECT_CLASS", etc.
    )
    asn1_type: str  # The specific ASN.1 type (for TYPE category) or construct details
    definition: str
    module: str
    compatible_compilers: List[str] = field(default_factory=list)
    is_self_contained: bool = True
    pycrate_obj: Any = None  # Store pycrate object for analysis
    flagged: bool = False
    group_used: int = -1
    fields: Set["ASN1Construct"] = field(default_factory=set)

    def __hash__(self):
        return hash((self.name, self.module))
        # return hash(self.pycrate_obj._text_def)

    def __eq__(self, other):
        if not isinstance(other, ASN1Construct):
            return False
        # return (self.name == other.name and
        # 		self.module == other.module and
        # 		self.definition == other.definition) or (self.pycrate_obj and other.pycrate_obj and
        return self.pycrate_obj._text_def == other.pycrate_obj._text_def


class ASN1SpecGenerator:
    """Generates ASN.1 specifications from a compatibility file and ASN.1 specs directory."""

    def __init__(
        self,
        compatibility_file: str = "output.csv",
        real_asn1_specs_dir: str = "../asn1-specs",
        test_asn1_specs_dir: str = "asn1-specs",
        output_dir: str = "simplified_specs",
    ):
        self.compatibility_file = compatibility_file
        self.real_asn1_specs_dir = Path(real_asn1_specs_dir)
        self.test_asn1_specs_dir = Path(test_asn1_specs_dir)
        self.output_dir = Path(output_dir)

        # Validate inputs
        if not Path(compatibility_file).exists():
            raise FileNotFoundError(
                f"Compatibility file not found: {compatibility_file}"
            )
        if not self.real_asn1_specs_dir.exists():
            raise FileNotFoundError(
                f"ASN.1 specs directory not found: {real_asn1_specs_dir}"
            )
        if not self.test_asn1_specs_dir.exists():
            raise FileNotFoundError(
                f"Test ASN.1 specs directory not found: {test_asn1_specs_dir}"
            )

        # Results storage - updated for different construct categories
        self.compiler_groups: List[CompilerGroup] = []
        self.constructs: List[ASN1Construct] = []
        self.constructs_by_category: Dict[str, Set[ASN1Construct]] = defaultdict(set)
        self.constructs_by_type: Dict[str, Set[ASN1Construct]] = defaultdict(set)
        self.feature_to_compilers: Dict[str, Set[str]] = defaultdict(set)
        # (feature, encoding) -> compilers that built that cell.  Carried
        # alongside feature_to_compilers purely for annotation; grouping stays
        # keyed on the compiler set.
        self.feature_encoding_to_compilers: Dict[Tuple[str, str], Set[str]] = defaultdict(set)
        self.encodings_seen: List[str] = []
        self.discovered_asn1_types: Set[str] = set()
        self.discovered_construct_categories: Set[str] = set()
        self.dependencies: Dict[ASN1Construct, Set[ASN1Construct]] = defaultdict(set)
        self.features_by_construct: Dict[ASN1Construct, Set[str]] = defaultdict(set)
        self.adjusted: Set[ASN1Construct] = set()
        self.construct_fields: Dict[ASN1Construct, Set[ASN1Construct]] = defaultdict(
            set
        )
        self.forbidden_modules = [
            "PKIX1-PSS-OAEP-Algorithms-2009",
            "PKIXAlgs-2009",
        ]  # Modules with incompatible ASN.1 defs, but still needed to parse some defs.
        self.forbidden_types = [
            "PKIX-CommonTypes-2009.EXTENSION",  # Invalid ASN.1, only asn1c can compile this
            "SBC-AP-PDU-Contents.Stop-Warning-Response-IEs",
            "PKIX-X400Address-2009.ea-teletexDomainDefinedAttributes",
            "PKIX-CommonTypes-2009.MATCHING-RULE",  # Causes errors in asn1tools parsing
            "PKIX-X400Address-2009.EXTENSION-ATTRIBUTE",  # Causes errors in asn1tools parsing
            #'NGAP-PDU-Descriptions.ProtocolExtensionField', # Causes errors in asn1tools parsing
            #'NGAP-Containers.ProtocolExtensionField', # Causes errors in asn1tools parsing
            #'NGAP-PDU-Descriptions.PDUSessionResourceItemCxtRelCpl-ExtIEs',
            "NGAP-IEs.Cause",  # Causes circular includes in asn1c generated code
            "NR-RRC-Definitions.RepetitionSchemeConfig-r16",  # Nested SetupRelease causes circular includes
            "NR-RRC-Definitions.RepetitionSchemeConfig-v1630",  # Nested SetupRelease causes circular includes
            "NR-RRC-Definitions.SetupRelease",  # Nested SetupRelease causes circular includes
        ]

        # Create output directory
        self.output_dir.mkdir(parents=True, exist_ok=True)

        self.analyze_compiler_compatibility()
        self.stats = self._load_statistical_data()

        self.get_constructs_from_specs()

        self.resolve_dependencies()

        self.generate_new_specs()

    def resolve_dependencies(self):
        """Resolve dependencies among constructs"""
        print("\nResolving dependencies among constructs...")

        # Check if pickle file exists
        pickle_file = Path("pickles/dependencies.pkl")
        if pickle_file.exists():
            print("Loading dependencies from pickle file...")
            try:
                with open(pickle_file, "rb") as f:
                    self.dependencies = pickle.load(f)
                print(
                    f"Loaded dependencies for {len(self.dependencies)} constructs from pickle."
                )
                return
            except Exception as e:
                print(f"Error loading pickle file: {e}")
                print("Regenerating dependencies...")

        total = len(self.constructs)
        current = 0

        for construct in tqdm(self.constructs, desc="Processing constructs"):
            deps = self._find_dependencies(construct)
            if deps:
                self.dependencies[construct] = deps

        print(f"Resolved dependencies for {len(self.dependencies)} constructs.")

        # Save dependencies to pickle file
        try:
            with open(pickle_file, "wb") as f:
                pickle.dump(self.dependencies, f)
            print("Dependencies saved to pickle file.")
        except Exception as e:
            print(f"Error saving pickle file: {e}")

    def _load_statistical_data(self):
        """Load statistical data from CSV files to guide representative selection"""
        stats = {}

        # Load global type statistics
        global_stats_file = Path("output/asn1_global_summary.csv")
        if global_stats_file.exists():
            with open(global_stats_file, "r") as f:
                reader = csv.DictReader(f)
                for row in reader:
                    if row["Statistic_Category"] == "Type_Usage":
                        asn1_type = row["ASN1_Type"]
                        stats[asn1_type] = {
                            "total_count": int(row["Total_Count"]),
                            "median": float(row["Median"]),
                            "average": float(row["Average"]),
                        }

        # # Load field count statistics for complex types
        # field_stats_file = Path("output/asn1_field_stats.csv")
        # if field_stats_file.exists():
        # 	with open(field_stats_file, 'r') as f:
        # 		reader = csv.DictReader(f)
        # 		for row in reader:
        # 			asn1_type = row['Type']
        # 			if asn1_type not in stats:
        # 				stats[asn1_type] = {}
        # 			stats[asn1_type].update({
        # 				'min_fields': int(row['Min_Fields']),
        # 				'max_fields': int(row['Max_Fields']),
        # 				'median_fields': float(row['Median_Fields']),
        # 				'avg_fields': float(row['Avg_Fields']),
        # 				'total_instances': int(row['Total_Instances'])
        # 			})

        return stats

    def _longest_common_subsequence_length(self, s1: str, s2: str) -> int:
        """Return length of the Longest Common Subsequence between two strings.

        Classic O(n*m) DP. Strings may be short (module names), so performance impact is negligible.
        """
        if not s1 or not s2:
            return 0
        # Ensure smaller dimension drives inner loop for marginal cache friendliness
        if len(s2) > len(s1):
            s1, s2 = s2, s1
        m, n = len(s1), len(s2)
        # Use two rolling rows to reduce memory
        prev = [0] * (n + 1)
        curr = [0] * (n + 1)
        for i in range(1, m + 1):
            c1 = s1[i - 1]
            for j in range(1, n + 1):
                if c1 == s2[j - 1]:
                    curr[j] = prev[j - 1] + 1
                else:
                    curr[j] = prev[j] if prev[j] >= curr[j - 1] else curr[j - 1]
            prev, curr = curr, prev
        return prev[n]

    def get_structure_obj(self, construct: ASN1Construct):
        structure_obj = construct.pycrate_obj

        while structure_obj.TYPE == "SEQUENCE OF" or structure_obj.TYPE == "SET OF":
            if structure_obj.TYPE == "SEQUENCE OF":
                structure_obj = structure_obj.get_cont()
            elif type(structure_obj._cont) != NoneType:
                structure_obj = structure_obj._cont
            else:
                structure_obj = structure_obj._cache["cont"]

        return structure_obj

    def _find_dependencies(
        self,
        construct: ASN1Construct,
        finish_early: bool = False,
        visited_types: Set[ASN1Construct] = set(),
    ) -> Set[ASN1Construct]:
        """Find all dependencies of a construct"""

        if construct in self.dependencies:
            return self.dependencies[construct]

        structure_obj = self.get_structure_obj(construct)

        if type(structure_obj) == int:
            return []

        dependencies = set()

        if construct.pycrate_obj._ref != structure_obj._ref:
            for ref in construct.pycrate_obj._ref:
                found = False
                for ref2 in structure_obj._ref:
                    if ref.called == ref2.called:
                        found = True
                        break
                if not found:
                    name_matches = set()
                    for c in self.constructs:
                        if c.name == ref.called[1]:
                            name_matches.add(c)
                            if c.module == ref.called[0]:
                                dependencies.add(c)
                                found = True
                                break
                    if not found and len(name_matches) > 0:
                        # Find the construct with the longest common subsequence to ref.called[0]
                        best_match = None
                        best_lcs_length = 0

                        for c in name_matches:
                            if c.name == ref.called[1]:
                                lcs_length = self._longest_common_subsequence_length(
                                    c.module, ref.called[0]
                                )
                                if lcs_length > best_lcs_length:
                                    best_lcs_length = lcs_length
                                    best_match = c

                        if best_match:
                            dependencies.add(best_match)
                            found = True

        if (
            hasattr(construct.pycrate_obj, "_val")
            and construct.pycrate_obj._val != None
            and type(construct.pycrate_obj._val) == dict
        ):
            if (
                "root" in construct.pycrate_obj._val
                and construct.pycrate_obj._val["root"] != None
                and len(construct.pycrate_obj._val["root"]) > 0
            ):
                if (
                    type(construct.pycrate_obj._val["root"]) == list
                ):  # This is an information object set
                    for item in construct.pycrate_obj._val["root"]:
                        if type(item) == ASN1Dict:
                            for key, value in item._dict.items():
                                for f in construct.fields:
                                    if f.pycrate_obj._name == key:
                                        # We've matched the field variable to the "value" for each construct. Now, we have to find the actual construct that this field refers to
                                        found = 0
                                        for c in self.constructs:
                                            if (
                                                "typeref" in f.pycrate_obj._cache
                                                and c.name
                                                == f.pycrate_obj._cache["typeref"]._name
                                                and c.module
                                                == f.pycrate_obj._cache["typeref"]._mod
                                            ):
                                                dependencies.add(c)
                                                found += 1
                                            if c.pycrate_obj._text_def == str(value):
                                                for v in c.pycrate_obj._ref:
                                                    if (
                                                        "typeref"
                                                        in f.pycrate_obj._cache
                                                        and v.called[0]
                                                        == f.pycrate_obj._cache[
                                                            "typeref"
                                                        ]._mod
                                                        and v.called[1]
                                                        == f.pycrate_obj._cache[
                                                            "typeref"
                                                        ]._name
                                                    ) or (
                                                        c.name
                                                        in construct.pycrate_obj._text_def
                                                        and len(c.name) > 5
                                                    ):
                                                        dependencies.add(c)
                                                        found += 1
                                                        break
                                                if (
                                                    len(c.pycrate_obj._ref) == 0
                                                    and c.name
                                                    in construct.pycrate_obj._text_def
                                                    and len(c.name) > 5
                                                ):
                                                    dependencies.add(c)
                                                    found += 1
                                                    break
                                            if found == 2:
                                                break

                elif (
                    type(construct.pycrate_obj._val["root"]._dict) == dict
                ):  # This is an information object, but not a set.
                    for key, value in construct.pycrate_obj._val["root"]._dict.items():
                        for f in construct.fields:
                            if field.pycrate_obj._name == key:
                                # We've matched the field variable to the "value" for each construct. Now, we have to find the actual construct that this field refers to
                                for c in self.constructs:
                                    if (
                                        c.name == field.pycrate_obj._name
                                        and c.module == field.pycrate_obj._mod
                                    ):
                                        print(field["typeref"]._text_def)

        # if hasattr(structure_obj, '_const') and structure_obj._const:
        # for item in structure_obj._const and structure_obj._name == 'DirectoryString':
        # if 'root' in item and 'type' in item and (item['type'] == 'VAL' or item['type'] == 'SIZE'):
        # 	for item2 in item['root']:
        # 		# if type(item2) == ASN1RangeInt:
        # 		# 	continue
        # 		if type(item2.lb) == ASN1RefValue:
        # 			dependencies.append(self.constructs[item2.lb.called.name])
        # 		if type(item2.ub) == ASN1RefValue:
        # 			dependencies.append(self.constructs[item2.ub.called.name])

        # Check for dependent IDs in information object sets
        # for c in self.constructs:
        # 	normalized_name = construct.name[:-3] if construct.name.endswith("IEs") else construct.name
        # 	if f"id-{normalized_name}" == c.name:
        # 		dependencies.add(c)

        if hasattr(structure_obj, "_ref") and structure_obj._ref:
            if finish_early:
                return [structure_obj._ref]

            for ref_type in structure_obj._ref:
                name_matches = set()
                for c in self.constructs:
                    found = False
                    if c.name == ref_type.called[1]:
                        name_matches.add(c)
                        if c.module == ref_type.called[0]:
                            if c not in dependencies:
                                dependencies.add(c)
                            if c not in visited_types:
                                visited_types.add(c)
                                dependencies.update(
                                    self._find_dependencies(
                                        c, finish_early, visited_types
                                    )
                                )
                            # dependencies.update(self._find_dependencies(c, finish_early, visited_types))
                            found = True
                            break
                if not found and len(name_matches) > 0:
                    best_match = None
                    best_lcs_length = 0

                    for c in name_matches:
                        if c.name == ref_type.called[1]:
                            lcs_length = self._longest_common_subsequence_length(
                                c.module, ref_type.called[0]
                            )
                            if lcs_length > best_lcs_length:
                                best_lcs_length = lcs_length
                                best_match = c

                    if best_match:
                        for c in name_matches:
                            print(f"  - {c.module}.{c.name}")
                        dependencies.add(best_match)
                        dependencies.update(
                            self._find_dependencies(
                                best_match, finish_early, visited_types
                            )
                        )
                        found = True
                        break

                if not found:
                    print(
                        f"Warning: Could not find referenced type {ref_type.called} for {construct.name}"
                    )
                    dependencies.add(None)
                    return dependencies
            # return dependencies

        if (
            hasattr(structure_obj, "_ref")
            and hasattr(construct.pycrate_obj, "_ref")
            and len(structure_obj._ref) == len(construct.pycrate_obj._ref)
            and len(structure_obj._ref) == 0
            and hasattr(construct.pycrate_obj, "_typeref")
            and construct.pycrate_obj._typeref != None
        ):
            # invalid ASN.1?
            dependencies.add(None)
            return dependencies

        # for constraint in structure_obj._const:
        # 	constraint_type = constraint['type']
        # 	if constraint_type == 'VAL':
        # 		print(f"    Field {structure_obj._name} has value constraint {constraint['root']} the text_def is {structure_obj._text_def}")
        # 	elif constraint_type == 'SIZE':
        # 		print(f"    Field {structure_obj._name} has size constraint {constraint['root']} the text_def is {structure_obj._text_def}")
        # 	# elif constraint_type == 'TABLE':
        # 	# 	print(f"    Field {field_name} has table constraint")
        # 	# elif constraint_type == 'CONTAINING':
        # 	# 	print(f"    Field {field_name} has containing constraint {c['obj']}")
        # 	# elif constraint_type == 'ALPHABET':
        # 	# 	print(f"    Field {field_name} has alphabet constraint {c['root']}")
        # 	# else:
        # 	# 	print(f"    Field {field_name} has unknown constraint {constraint_type}")

        # 	# Check for fields that reference other types

        if "IDENTIFIED BY " in structure_obj._text_def:
            for c in self.constructs:
                if (
                    "IDENTIFIED BY " + c.name + " " in structure_obj._text_def
                    and c not in dependencies
                ):
                    dependencies.add(c)
                    break

        if (
            construct.asn1_type == "CLASS"
            and hasattr(structure_obj, "_cache")
            and structure_obj._cache != None
            and "syntax" in structure_obj._cache
        ):
            for s in structure_obj._cache["syntax"]:
                if type(s) == str and s[0] != "&":
                    for c in self.constructs:
                        if (
                            s + " " + c.name + " " in construct.pycrate_obj._text_def
                            and c not in dependencies
                        ):
                            # Make sure there isn't a dependency where the name matches this one already. We should rely on previous dependency resolution methods.
                            # This one is kind of a heuristic and the others are more reliable.
                            found = False
                            for d in dependencies:
                                if d != None and d.name == c.name:
                                    found = True
                                    break
                            if not found:
                                for r in construct.pycrate_obj._ref:
                                    if (
                                        r.called[0][:5] == c.module[:5]
                                    ):  # Heuristic to handle S1AP- NGAP- X2AP- protocol information objects
                                        dependencies.add(c)
                                        break
                            else:
                                break

        return dependencies

    def _has_dependencies(self, construct: ASN1Construct) -> bool:
        """Check if a construct has dependencies on other types"""

        return len(self._find_dependencies(construct, finish_early=True)) > 0

    def _get_all_dependencies_recursive(
        self, construct: ASN1Construct, visited: set = None
    ) -> Set[ASN1Construct]:
        """Get all dependencies recursively, avoiding circular dependencies"""
        if visited is None:
            visited = set()

        if construct in visited:
            return set()

        visited.add(construct)
        all_deps = set()

        # Add direct dependencies
        direct_deps = self.dependencies[construct]
        all_deps.update(direct_deps)

        # Recursively add dependencies of dependencies
        for dep in direct_deps:
            if dep is not None and dep not in visited:
                recursive_deps = self._get_all_dependencies_recursive(
                    dep, visited.copy()
                )
                for d in recursive_deps:
                    if d is not None:
                        all_deps.add(d)
        return all_deps

    def _find_types_using_class(self, class_name: str) -> List[ASN1Construct]:
        """Find all types that use a specific class"""
        types_using_class = []

        for construct in self.constructs:
            if construct.construct_category == "TYPE" and construct.pycrate_obj:
                # Check if this type uses the specified class
                if self._type_uses_class(construct.pycrate_obj, class_name):
                    types_using_class.append(construct)

        return types_using_class

    def _type_uses_class(self, pycrate_obj, class_name: str) -> bool:
        """Check if a type uses a specific class"""
        try:
            # Check if the type has a reference to the class
            if hasattr(pycrate_obj, "_ref") and pycrate_obj._ref:
                for ref_type in pycrate_obj._ref:
                    if hasattr(ref_type, "called") and len(ref_type.called) > 1:
                        if ref_type.called[1] == class_name:
                            return True

            # Check fields in SEQUENCE/SET types
            if hasattr(pycrate_obj, "_cont") and pycrate_obj._cont:
                try:
                    if hasattr(pycrate_obj._cont, "items"):
                        for field_name, field_obj in pycrate_obj._cont.items():
                            if type(field_obj) == int:
                                continue
                            if self._type_uses_class(field_obj, class_name):
                                return True
                except:
                    pass

            # Check constraints that might reference the class
            if hasattr(pycrate_obj, "_const") and pycrate_obj._const:
                for constraint in pycrate_obj._const:
                    if constraint.get("type") == "TABLE":
                        # Table constraints often reference information object classes
                        if (
                            hasattr(constraint.get("obj"), "_name")
                            and constraint.get("obj")._name == class_name
                        ):
                            return True

        except Exception:
            # Ignore errors in checking type usage
            pass

        return False

    def get_class_information_objects(
        self, construct
    ):  # given a class, get all information objects
        info_objs = set()
        for c in self.constructs:
            if c.pycrate_obj and hasattr(c.pycrate_obj, "_ref"):
                for obj in c.pycrate_obj._ref:
                    # Figure out if this type ref is an information object set.
                    if (
                        construct.module == obj.called[0]
                        and construct.name == obj.called[1]
                    ):
                        info_objs.add(c)
        return info_objs

    def get_information_object_class(
        self, construct
    ):  # get the information object's class from an information object.
        if construct.pycrate_obj and hasattr(construct.pycrate_obj, "_ref"):
            for obj in construct.pycrate_obj._ref:
                # Figure out if this type ref is an information object set.
                for info_obj in self.constructs_by_category["INFORMATION_OBJECT_CLASS"]:
                    if (
                        info_obj.module == obj.called[0]
                        and info_obj.name == obj.called[1]
                    ):
                        return info_obj
        return None

    def filter_constructs_by_compatibility(
        self, constructs: List[ASN1Construct], construct: ASN1Construct
    ) -> Set[ASN1Construct]:
        """Filter constructs based on compatibility with another given construct (version 2)"""
        compatible_constructs = set()

        if construct.construct_category in ["INFORMATION_OBJECT_CLASS"]:
            for field in construct.fields:
                if field.construct_category in [
                    "INFORMATION_OBJECT_CLASS",
                    "INFORMATION_OBJECT_SET",
                ]:
                    # esnacc and asn1tools don't support this, but it works in asn1c.
                    # When filtering for information objects, just make sure we select ones that aren't recursive like this.
                    return set()
            if "IDENTIFIED BY" in construct.pycrate_obj._text_def:
                return set()

        # if "} | {" in construct.pycrate_obj._text_def:
        # 	print("test " + construct.name + " " + construct.pycrate_obj._text_def)

        for c in constructs:
            if (
                c.group_used != -1
                or c.module in self.forbidden_modules
                or c.module + "." + c.name in self.forbidden_types
            ):
                # This module above has a bunch of invalid ASN.1. I cannot get any compiler to work with it...
                continue

            any_in_def = (
                " ANY " in c.pycrate_obj._text_def
                or " ANY " in construct.pycrate_obj._text_def
            )

            if any_in_def:
                c_has_any_defined_by = "ANY DEFINED BY" in c.pycrate_obj._text_def
                construct_has_any_defined_by = (
                    "ANY DEFINED BY" in construct.pycrate_obj._text_def
                )
                c_has_any = " ANY " in c.pycrate_obj._text_def
                construct_has_any = " ANY " in construct.pycrate_obj._text_def

                # Check for ANY DEFINED BY compatibility first (more specific case)
                if c_has_any_defined_by or construct_has_any_defined_by:
                    if c_has_any_defined_by and construct_has_any_defined_by:
                        compatible_constructs.add(c)
                        continue
                # Check for ANY compatibility (less specific case, but exclude ANY DEFINED BY)
                elif c_has_any and construct_has_any:
                    compatible_constructs.add(c)
                    continue

            elif c.construct_category == construct.construct_category:
                type_matches = c.asn1_type == construct.asn1_type
                # Some types need additional checks. e.g: for constraints or parameters before knowing if they're compatible.
                # However, even if the types don't match, that doesn't mean they are "incompatible". For e.g: application tags can be on any type.

                constraints_compatible = self.check_constraint_compatibility(
                    c, construct
                )
                extensions_compatible = self.check_extension_compatibility(
                    c, construct
                ) or (
                    "..." not in construct.pycrate_obj._text_def
                    and "..." not in c.pycrate_obj._text_def
                )
                tags_compatible = self.check_tags_compatibility(c, construct)
                params_compatible = self.check_params_compatibility(c, construct)
                # flags_compatible = self.check_flags_compatibility(c, construct)

                if (
                    constraints_compatible
                    and extensions_compatible
                    and tags_compatible
                    and params_compatible
                ):
                    if type_matches:
                        compatible_constructs.add(c)
                    else:
                        for f in construct.fields:
                            if f.asn1_type == c.asn1_type:
                                compatible_constructs.add(c)
                                break
                        if len(construct.fields) == 0 and len(c.fields) > 0:
                            for f in c.fields:
                                if f.asn1_type == construct.asn1_type:
                                    compatible_constructs.add(c)
                                    break

                # Everything but constraints
                elif (
                    construct.construct_category == "INFORMATION_OBJECT_CLASS"
                    and type_matches
                    and extensions_compatible
                    and tags_compatible
                    and params_compatible
                ):
                    compatible_constructs.add(c)
                    continue
                # SEQUENCEs with an extension and nothing after that will have an empty _ext object, but it != None.
                elif c.pycrate_obj._ext != None and construct.pycrate_obj._ext == None:
                    continue

        return compatible_constructs

    def check_params_compatibility(self, c, construct) -> bool:
        comp_has_param = (
            hasattr(construct.pycrate_obj, "_param")
            and construct.pycrate_obj._param is not None
            and len(construct.pycrate_obj._param) > 0
        )
        c_has_param = (
            hasattr(c.pycrate_obj, "_param")
            and c.pycrate_obj._param is not None
            and len(c.pycrate_obj._param) > 0
        )

        if c_has_param == comp_has_param and c_has_param == True:
            # Make sure they have the same number of params?
            if len(c.pycrate_obj._param) == len(construct.pycrate_obj._param):
                return True
            else:
                return False
        elif c_has_param == comp_has_param:
            return True

        return False

    def check_flags_compatibility(self, c, construct) -> bool:
        comp_has_flags = (
            hasattr(construct.pycrate_obj, "_flag")
            and construct.pycrate_obj._flag is not None
            and len(construct.pycrate_obj._flag) > 0
        )
        c_has_flags = (
            hasattr(c.pycrate_obj, "_flag")
            and c.pycrate_obj._flag is not None
            and len(c.pycrate_obj._flag) > 0
        )

        if c_has_flags == comp_has_flags and c_has_flags == True:
            for k in construct.pycrate_obj._flag.keys():
                found = False
                if k not in c.pycrate_obj._flag.keys():
                    for f in construct.fields:
                        if k in f.pycrate_obj._flag.keys():
                            found = True
                            break
                    if not found:
                        return False

        elif c_has_flags != comp_has_flags:
            return False
        elif c_has_flags == comp_has_flags:
            # Check fields for flags
            for f in construct.fields:
                if (
                    hasattr(f.pycrate_obj, "_flag")
                    and f.pycrate_obj._flag is not None
                    and len(f.pycrate_obj._flag) > 0
                ):
                    found = False
                    for field in getattr(c, "fields", []):
                        if (
                            hasattr(field.pycrate_obj, "_flag")
                            and field.pycrate_obj._flag is not None
                            and len(field.pycrate_obj._flag) > 0
                        ):
                            for k in f.pycrate_obj._flag.keys():
                                if k in field.pycrate_obj._flag.keys():
                                    found = True
                                    break
                        if found:
                            break
                    if len(c.fields) == 0 and not found:
                        if len(f.pycrate_obj._flag) > 0:
                            return False

                    if not found:
                        return False

        return True

    def check_tags_compatibility(self, c, construct) -> bool:
        # Determine if the comparison construct has explicit tags; if not, tags are not a constraint.
        comp_has_tags = (
            hasattr(construct.pycrate_obj, "_tag")
            and construct.pycrate_obj._tag is not None
            and len(construct.pycrate_obj._tag) > 0
        )

        def matches_tags(c, construct) -> bool:
            # Returns True if obj has tags compatible with construct.pycrate_obj
            if (
                not hasattr(c.pycrate_obj, "_tag")
                or c.pycrate_obj._tag is None
                or len(c.pycrate_obj._tag) == 0
            ):
                return False

            found = False
            for t1, t2 in zip(construct.pycrate_obj._tag[1:], c.pycrate_obj._tag[1:]):
                if type(t1) == str and type(t2) == str and t1 != t2:
                    found = True
                    break

            # Heuristic to get rid of automatic tags (when the tag class is not explicitly present in the text definition)
            text_def = getattr(c.pycrate_obj, "_text_def", "")
            if (
                " " + construct.pycrate_obj._tag[2].lower() + " "
                not in text_def.lower()
                and "[" not in text_def
                and "]" not in text_def
            ):
                found = True

            return not found

        if comp_has_tags:
            # First, check tags on the main construct 'c'
            if matches_tags(c, construct):
                return True

            # Then, check any field within 'c'
            for field in getattr(c, "fields", []):
                pycrate_obj = getattr(field, "pycrate_obj", None)
                if pycrate_obj is None:
                    continue
                if matches_tags(field, construct):
                    return True

            # No compatible tags found in c or its fields
            return False

        # If the comparison construct has no explicit tags, consider tags compatible by default
        return True

    def _has_field_with_extension(self, construct: ASN1Construct) -> bool:
        """Check if any field in the construct has an extension"""
        if len(construct.fields) > 0:
            for field in construct.fields:
                pycrate_obj = field.pycrate_obj
                if hasattr(pycrate_obj, "_ext") and pycrate_obj._ext != None:
                    return True
        return False

    def check_extension_compatibility(
        self, c: ASN1Construct, construct: ASN1Construct
    ) -> bool:
        if construct.pycrate_obj._ext == c.pycrate_obj._ext:
            return True
        # Check if comparison construct has extension
        elif (
            hasattr(construct.pycrate_obj, "_ext")
            and construct.pycrate_obj._ext != None
            and "..." in construct.pycrate_obj._text_def
        ) or self._has_field_with_extension(construct):
            # ok the comparison object has an extension. then either the construct we're comparing against needs an extension or one of its fields do.
            if not hasattr(c.pycrate_obj, "_ext") or c.pycrate_obj._ext == None:
                # Main construct has no extensions, check if any field has extension
                return self._has_field_with_extension(c)
            else:
                # Construct we're comparing against has an extension, then we're done and the extensions are compatible.
                return True
        # Comparison object has no extension.
        # Check if the construct we're comparing against has an extension or field extensions
        elif not hasattr(c.pycrate_obj, "_ext") or c.pycrate_obj._ext == None:
            # Main construct has no extension, check if any field has extension (would be incompatible)
            return not self._has_field_with_extension(c)

        return False

    def check_constraint_compatibility(
        self, c: ASN1Construct, construct: ASN1Construct
    ) -> bool:
        def matches_constraints(obj, construct) -> bool:
            """Check if obj has constraints compatible with construct.pycrate_obj"""
            if (
                len(construct.pycrate_obj._const) == 0
                and len(obj.pycrate_obj._const) == 0
            ):  # The types both have no constraints.
                return True
            elif len(construct.pycrate_obj._const) != len(obj.pycrate_obj._const):
                return False

            if (
                hasattr(construct.pycrate_obj, "_const")
                and hasattr(obj.pycrate_obj, "_const")
                and len(construct.pycrate_obj._const) > 0
            ):  # Check that both types have constraints
                construct_constraint_types = set(
                    constraint.get("type")
                    for constraint in construct.pycrate_obj._const
                    if "type" in constraint
                )
                c_constraint_types = set(
                    constraint.get("type")
                    for constraint in obj.pycrate_obj._const
                    if "type" in constraint
                )

                constraint_ranges = (
                    construct.pycrate_obj._const["root"]
                    if "root" in construct.pycrate_obj._const
                    else []
                )
                other = (
                    obj.pycrate_obj._const["root"]
                    if "root" in obj.pycrate_obj._const
                    else []
                )

                if (
                    constraint_ranges != other and constraint_ranges > 1 and other == 1
                ):  # This is the multi-range case, which is a different compatibility case.
                    return False

                if len(construct_constraint_types & c_constraint_types) == len(
                    construct_constraint_types
                ):  # that they have the same number of constraints
                    # Check if all constraint types in construct have corresponding types in c

                    # Find matching constraint for Visible string with value. It doesn't look like it's ever getting to this point with a visible string value constraint? Maybe because the len's don't match. In some of the constraints implemented they have a size + value constraint.
                    # 08/06/2025
                    found = False
                    if c_constraint_types == {"CONTAINING"}:
                        return True

                    for c1, c2 in zip(
                        construct.pycrate_obj._const, obj.pycrate_obj._const
                    ):
                        # if ('root' in c1) == ('root' in c2):
                        # 	if 'root' in c1:
                        # 		for r1, r2 in zip(c1['root'], c2['root']):
                        # 			if type(r1) != type(r2):
                        # 				found = True

                        # else:
                        # 	found = True

                        if "ext" in c1 and "ext" in c2:
                            if c1["ext"] == c2["ext"]:
                                return True
                            elif (
                                c1["ext"] is not None
                                and c2["ext"] is not None
                                and len(c1["ext"]) == len(c2["ext"])
                            ):
                                return True
                            elif (
                                c1["ext"] is not None or c2["ext"] is not None
                            ):  # One of them has an ext, but the other doesn't.
                                return False
                return False
            return True

        # Check if comparison construct has constraints
        comp_has_constraints = (
            hasattr(construct.pycrate_obj, "_const")
            and len(construct.pycrate_obj._const) > 0
        )
        main_construct_has_constraint = (
            hasattr(c.pycrate_obj, "_const") and len(c.pycrate_obj._const) > 0
        )

        if comp_has_constraints:
            # First, check constraints on the main construct 'c'
            if matches_constraints(c, construct):
                return True

            # Then, check any field within 'c'
            for field in getattr(c, "fields", []):
                pycrate_obj = getattr(field, "pycrate_obj", None)
                if pycrate_obj is None:
                    continue
                if matches_constraints(field, construct):
                    return True

            # No compatible constraints found in c or its fields
            return False

        if main_construct_has_constraint:
            # The comparison construct has no constraints, but the main construct does. Check if any field has constraints
            for field in getattr(construct, "fields", []):
                pycrate_obj = getattr(field, "pycrate_obj", None)
                if pycrate_obj is None:
                    continue
                if matches_constraints(field, c):
                    return True
            return False

        if main_construct_has_constraint != comp_has_constraints:
            # Both must have a constraint or neither. We've already handled if one has a field with a constraint above.
            return False

        if (
            main_construct_has_constraint == comp_has_constraints
            and main_construct_has_constraint == False
        ):
            # Need to look in the fields for both types to determine if any of the fields have constraints:
            for field in getattr(construct, "fields", []):
                found = False
                for field2 in getattr(c, "fields", []):
                    if field.pycrate_obj is None or field2.pycrate_obj is None:
                        continue
                    if matches_constraints(field, field2):
                        found = True
                        break
                if len(c.fields) == 0 and len(construct.fields) != 0:
                    # Since the main object has no constraint, we can compare the field to the main obj.
                    if matches_constraints(field, c):
                        found = True
                        break
                if not found:
                    return False
            return True

        # If the comparison construct has no constraints, consider constraints compatible by default
        return True

    def get_constructs_for_feature(
        self, feature_name: str
    ) -> Optional[Set[ASN1Construct]]:
        """Get the constructs associated with a feature name"""
        constructs = set()
        for construct, feature in self.features_by_construct.items():
            for fname, group in feature:
                if fname == feature_name:
                    constructs.add(construct)

        return constructs

    def get_feature_for_construct(
        self, construct: ASN1Construct
    ) -> Optional[List[Any]]:
        """Get the feature name associated with a construct"""
        if construct in self.features_by_construct:
            return self.features_by_construct[construct]

        for group in self.compiler_groups:
            for feature_name, constructs in group.features.items():
                constructs_of_feature = [
                    c
                    for c in self.filter_constructs_by_compatibility(
                        constructs, construct
                    )
                ]
                if len(constructs_of_feature) > 0:
                    self.features_by_construct[construct].add((feature_name, group))
                    # return [feature_name, group]
        if len(self.features_by_construct[construct]) == 0:
            self.features_by_construct[construct] = set()

        return self.features_by_construct[construct]

    def encoding_annotation(
        self, feature_names: Set[str], compilers: Set[str], indent: str = "--   "
    ) -> List[str]:
        """Per-encoding support lines for a set of features.

        Restricted to `compilers` so a group's annotation describes only the
        compilers that group is about.  Returns [] when the compatibility file
        predates the Encoding column.
        """
        if not self.encodings_seen:
            return []

        # Encodings that agree are listed together; a construct supported
        # everywhere collapses to a single line instead of one per encoding.
        by_support: Dict[Tuple[str, ...], List[str]] = {}
        for encoding in self.encodings_seen:
            supported = set()
            for feature_name in feature_names:
                supported |= self.feature_encoding_to_compilers.get(
                    (feature_name, encoding), set()
                )
            supported &= compilers
            by_support.setdefault(tuple(sorted(supported)), []).append(encoding)

        lines = []
        for support, encs in by_support.items():
            listed = ", ".join(support) if support else "none"
            lines.append(f"{indent}{', '.join(encs)}: {listed}")
        return lines

    def generate_new_specs(self):
        for g in self.compiler_groups:
            print(
                f"Generating specs for compiler group {g.group_id} with {len(g.compilers)} compilers"
            )

            # Create a new ASN.1 module for this group
            module_name = f"Group{g.group_id}Representative"
            module_content = f"{module_name} DEFINITIONS AUTOMATIC TAGS ::= BEGIN\n\n"
            module_content += f"-- Generated representative ASN.1 specification\n"
            module_content += (
                f"-- Compatible compilers: {', '.join(sorted(g.compilers))}\n"
            )
            module_content += f"-- Total features: {list(g.features.keys())}\n"

            header_annotation = self.encoding_annotation(
                set(g.features.keys()), g.compilers, indent="--   "
            )
            if header_annotation:
                module_content += "-- Per-encoding support across this group:\n"
                module_content += "\n".join(header_annotation) + "\n"
            module_content += "\n"

            modules_to_add = set()

            constructs_added_for_feature = {}

            used_classes = {}

            # Add constructs for this group
            for feature_name, f in g.features.items():
                for construct in f:
                    if construct.construct_category not in self.constructs_by_category:
                        print(
                            f"Warning: Feature {feature_name} not found in any ASN.1 file in {self.test_asn1_specs_dir}"
                        )
                        continue

                    # # determine if we've already added a construct like this in a previous iteration
                    # if feature_name not in constructs_added_for_feature:
                    # 	constructs_added_for_feature[feature_name] = set()

                    # if construct.construct_category in constructs_added_for_feature[feature_name]:
                    # 	continue
                    # else:
                    # 	constructs_added_for_feature[feature_name].add(construct.construct_category)

                    # if construct.construct_category == "TYPE":
                    # 	available_constructs = self.constructs_by_type[construct.asn1_type]
                    # else:
                    # 	available_constructs = self.constructs_by_category[construct.construct_category]

                    available_constructs = self.filter_constructs_by_compatibility(
                        self.constructs, construct
                    )
                    remove_constructs = set()

                    # Additionally filter the available constructs if it is a SEQUENCE or CHOICE or something that has fields. We need to check that all fields are compatible.
                    # for c in available_constructs:
                    # 	if c.pycrate_obj.get_cont() and isinstance(c.pycrate_obj.get_cont(), ASN1Dict):
                    # 		for field_name, field_obj in c.pycrate_obj.get_cont().items():
                    # 			if type(field_obj) == int:
                    # 				continue

                    # 			field_construct_category = self._determine_construct_category(field_obj)
                    # 			field = ASN1Construct(
                    # 				name=field_name,
                    # 				construct_category=field_construct_category,
                    # 				asn1_type=field_obj._type,
                    # 				definition=str(field_obj),
                    # 				module="N/A",
                    # 				pycrate_obj=field_obj
                    # 			)

                    # 			feature = self.get_feature_for_construct(field)
                    # 			for feature_name, group in feature:
                    # 				if feature_name and feature_name not in g.features.keys():
                    # 					# Maybe this feature is in another compiler group where the compilers in that group all exist in this group. Check for that.
                    # 					found = False
                    # 					for other_group in self.compiler_groups:
                    # 						if other_group == g:
                    # 							continue
                    # 						if feature_name in other_group.features.keys() and len(other_group.compilers.intersection(g.compilers)) == len(g.compilers):
                    # 							found = True
                    # 							break
                    # 					if not found:
                    # 						remove_constructs.add(c)
                    # 						break

                    # available_constructs = available_constructs.difference(remove_constructs)

                    # Filter out constructs with dependencies before sampling
                    # Track rust_title_case occurrences to identify and exclude duplicates
                    rust_title_case_counts = {}
                    filtered_constructs = []

                    for c in available_constructs:
                        if not self._has_dependencies(c) or c.construct_category in [
                            "INFORMATION_OBJECT_CLASS",
                            "OBJECT_VALUE",
                        ]:
                            rust_type_name = to_rust_title_case(c.name)
                            if rust_type_name in rust_title_case_counts:
                                rust_title_case_counts[rust_type_name].append(c)
                            else:
                                rust_title_case_counts[rust_type_name] = [c]
                            filtered_constructs.append(c)

                    # Build self_contained_constructs only from constructs with unique rust_title_case
                    self_contained_constructs = set(
                        c
                        for c in filtered_constructs
                        if len(rust_title_case_counts[to_rust_title_case(c.name)]) == 1
                    )
                    remove_constructs = set()

                    if construct.asn1_type in self.stats:
                        number_of_fields = round(
                            self.stats[construct.asn1_type]["median"]
                        )

                        dependencies_to_add: Dict[ASN1Construct, Set[ASN1Construct]] = (
                            defaultdict(set)
                        )

                        # while len(self_contained_constructs) < number_of_fields and len(self_contained_constructs) < len(available_constructs):
                        for a_construct in available_constructs:
                            # Only add if not already in self_contained_constructs
                            feature = self.get_feature_for_construct(a_construct)
                            if (
                                feature is not None
                                and len(feature) == 0
                                and a_construct.construct_category
                                == "INFORMATION_OBJECT_CLASS"
                            ):
                                remove_constructs.add(a_construct)
                                continue

                            if feature:
                                for f, group in feature:
                                    found = False
                                    for other_group in self.compiler_groups:
                                        if other_group == g:
                                            continue
                                        if f in other_group.features.keys() and len(
                                            other_group.compilers.intersection(
                                                g.compilers
                                            )
                                        ) < len(g.compilers):
                                            remove_constructs.add(a_construct)
                                            break
                            if (
                                a_construct.construct_category == "OBJECT_VALUE"
                                or a_construct.construct_category
                                == "INFORMATION_OBJECT_SET"
                            ) and a_construct.pycrate_obj._text_def.startswith("{"):
                                class_obj = self.get_information_object_class(
                                    s_construct
                                )
                                if class_obj is not None:
                                    feature = self.get_feature_for_construct(class_obj)
                                    if len(feature) == 0:
                                        remove_constructs.add(a_construct)
                                        incompatible_deps = True

                            if (
                                a_construct not in self_contained_constructs
                                and a_construct.name not in dependencies_to_add
                            ):
                                if a_construct.group_used != -1:
                                    continue

                                # Get all dependencies recursively
                                all_deps = self._get_all_dependencies_recursive(
                                    a_construct
                                )
                                # all_deps = self.dependencies[a_construct]

                                # Skip if any dependency is None (unresolvable)
                                if None in all_deps:
                                    remove_constructs.add(a_construct)
                                    continue

                                incompatible_deps = False

                                if feature is not None:
                                    for feature_name2, group in feature:
                                        if (
                                            a_construct.module + "." + a_construct.name
                                            in self.forbidden_types
                                            or (
                                                feature is not None
                                                and len(feature) == 0
                                            )
                                        ):
                                            incompatible_deps = True
                                            break
                                        if (
                                            feature_name2
                                            and feature_name2 not in g.features.keys()
                                            or a_construct.module
                                            in self.forbidden_modules
                                        ):
                                            # Maybe this feature is in another compiler group where the compilers in that group all exist in this group. Check for that.
                                            found = False
                                            for other_group in self.compiler_groups:
                                                if other_group == g:
                                                    continue
                                                if (
                                                    feature_name2
                                                    in other_group.features.keys()
                                                    and len(
                                                        other_group.compilers.intersection(
                                                            g.compilers
                                                        )
                                                    )
                                                    == len(g.compilers)
                                                ):
                                                    found = True
                                                    break
                                            if not found:
                                                incompatible_deps = True
                                                break
                                else:
                                    incompatible_deps = True
                                    continue

                                if not incompatible_deps:
                                    # Check if all dependencies (recursive) are compatible with this group
                                    for d in all_deps:
                                        feature2 = self.get_feature_for_construct(d)

                                        if (
                                            d.module + "." + d.name
                                            in self.forbidden_types
                                            or (
                                                feature2 is not None
                                                and len(feature2) == 0
                                            )
                                        ):
                                            incompatible_deps = True
                                            break
                                        if feature2:
                                            for feature_name2, group in feature2:
                                                if (
                                                    feature_name2
                                                    and feature_name2
                                                    not in g.features.keys()
                                                    or d.module
                                                    in self.forbidden_modules
                                                ):
                                                    # Maybe this feature is in another compiler group where the compilers in that group all exist in this group. Check for that.
                                                    found = False
                                                    for (
                                                        other_group
                                                    ) in self.compiler_groups:
                                                        if other_group == g:
                                                            continue
                                                        if (
                                                            feature_name2
                                                            in other_group.features.keys()
                                                            and len(
                                                                other_group.compilers.intersection(
                                                                    g.compilers
                                                                )
                                                            )
                                                            == len(g.compilers)
                                                        ):
                                                            found = True
                                                            break
                                                    if not found:
                                                        incompatible_deps = True
                                                        break
                                        else:
                                            incompatible_deps = True
                                            continue

                                if not incompatible_deps:
                                    # Add dependency comment only once, outside the loop
                                    if " --" not in a_construct.pycrate_obj._text_def:
                                        dep_items = [
                                            d for d in all_deps if d is not None
                                        ]
                                        for d in dep_items:
                                            feature = self.get_feature_for_construct(d)
                                            print(f"  - {d.module}.{d.name}")
                                        if dep_items:
                                            dep_labels = [
                                                f"{d.module}.{d.name}"
                                                for d in sorted(
                                                    dep_items,
                                                    key=lambda x: (x.module, x.name),
                                                )
                                            ]
                                            a_construct.pycrate_obj._text_def += (
                                                " -- From ASN.1 module "
                                                + a_construct.module
                                                + ", feature "
                                                + feature_name
                                                + " depends on "
                                                + ", ".join(dep_labels)
                                            )

                                    dependencies_to_add[a_construct] = all_deps
                                    self_contained_constructs.add(a_construct)
                                else:
                                    remove_constructs.add(a_construct)

                        if remove_constructs:
                            self_contained_constructs = (
                                self_contained_constructs.difference(remove_constructs)
                            )
                            available_constructs = available_constructs.difference(
                                remove_constructs
                            )

                        if len(self_contained_constructs) < number_of_fields:
                            print(
                                "Warning: Could not find enough constructs for feature",
                                feature_name,
                            )

                        # if len(dependencies) > 0:
                        # 	for name, d_construct in dependencies.items():
                        # 		for item in d_construct:
                        # 			#module_content += f"{item.name} ::= {item.pycrate_obj._text_def}\n"
                        # 			if item not in modules_to_add:
                        # 				modules_to_add.add(item)

                        # for sampled_construct in self_contained_constructs:
                        # 	if construct.construct_category == "INFORMATION_OBJECT_CLASS" and construct.pycrate_obj._mode == "TYPE":
                        # 		if feature_name not in used_classes:
                        # 			used_classes[feature_name] = set()
                        # 		used_classes[feature_name].add(sampled_construct)
                        # 	elif construct.construct_category == "OBJECT_VALUE":
                        # 		if hasattr(sampled_construct.pycrate_obj, '_ref') and sampled_construct.pycrate_obj._ref:
                        # 			found = False
                        # 			for ref_type in sampled_construct.pycrate_obj._ref:
                        # 				if hasattr(ref_type, 'called') and len(ref_type.called) > 1:
                        # 					# Find if this class exists in the used_classes:
                        # 					module = ref_type.called[0]
                        # 					class_name = ref_type.called[1]
                        # 					for item in used_classes[feature_name]:
                        # 						if item.module == module and item.name == class_name:
                        # 							found = True
                        # 							break

                        # 			if not found:
                        # 				self_contained_constructs.remove(sampled_construct)

                        sample_size = min(
                            number_of_fields, len(self_contained_constructs)
                        )

                        sampled_constructs = set(
                            random.sample(list(self_contained_constructs), sample_size)
                        )
                        dependents = set()

                        for s_construct in sampled_constructs:
                            if (
                                s_construct.construct_category == "OBJECT_VALUE"
                                or s_construct.construct_category
                                == "INFORMATION_OBJECT_SET"
                            ) and s_construct.pycrate_obj._text_def.startswith("{"):
                                class_obj = self.get_information_object_class(
                                    s_construct
                                )
                                feature = self.get_feature_for_construct(class_obj)
                                if len(feature) == 0:
                                    print(
                                        "error! " + class_obj.name + " has no feature!"
                                    )
                                    for a in available_constructs:
                                        if a == s_construct:
                                            class_obj2 = (
                                                self.get_information_object_class(a)
                                            )
                                            feature2 = self.get_feature_for_construct(
                                                class_obj2
                                            )
                                            print(feature2)
                                            print(class_obj2)
                                if (
                                    class_obj != None
                                    and "::=" not in s_construct.pycrate_obj._text_def
                                ):
                                    s_construct.pycrate_obj._text_def = (
                                        class_obj.name
                                        + " ::= "
                                        + s_construct.pycrate_obj._text_def
                                    )
                                    s_construct.flagged = True

                            if (
                                s_construct.construct_category
                                == "INFORMATION_OBJECT_CLASS"
                                or s_construct.construct_category
                                == "INFORMATION_OBJECT_SET"
                            ):
                                objs = self.get_class_information_objects(s_construct)

                                for i in range(0, min(number_of_fields, len(objs))):
                                    o = objs.pop()
                                    if (
                                        o.pycrate_obj._text_def.startswith("{")
                                        and "::=" not in o.pycrate_obj._text_def
                                    ):
                                        o.pycrate_obj._text_def = (
                                            s_construct.name
                                            + " ::= "
                                            + o.pycrate_obj._text_def
                                        )
                                        o.flagged = True

                                    marker = " -- Dependent of "
                                    text = o.pycrate_obj._text_def
                                    if marker in text:
                                        prefix, existing = text.split(marker, 1)
                                        parents = [
                                            p.strip()
                                            for p in existing.split(",")
                                            if p.strip()
                                        ]
                                        if s_construct.name not in parents:
                                            o.pycrate_obj._text_def = (
                                                prefix
                                                + marker
                                                + ", ".join(
                                                    parents
                                                    + [
                                                        s_construct.module
                                                        + "."
                                                        + s_construct.name
                                                    ]
                                                )
                                            )
                                        else:
                                            o.pycrate_obj._text_def = text
                                    else:
                                        # If another comment already exists, don't duplicate '--'
                                        if " --" in text:
                                            o.pycrate_obj._text_def = (
                                                text
                                                + "; Dependent of "
                                                + s_construct.module
                                                + "."
                                                + s_construct.name
                                            )
                                        else:
                                            o.pycrate_obj._text_def = (
                                                text
                                                + marker
                                                + s_construct.module
                                                + "."
                                                + s_construct.name
                                            )
                                    dependents.add(o)

                        sampled_constructs.update(dependents)

                        for c in sampled_constructs:
                            if c not in modules_to_add and c is not None:
                                # Add all dependencies recursively
                                found = False
                                all_deps = self._get_all_dependencies_recursive(c)
                                # all_deps = self.dependencies[c]
                                for dep in all_deps:
                                    if (
                                        dep == None
                                        or dep.module in self.forbidden_modules
                                        or dep.module + "." + dep.name
                                        in self.forbidden_types
                                    ):
                                        found = True
                                        continue
                                        # break
                                    elif dep.pycrate_obj._text_def.startswith("{"):
                                        class_obj = self.get_information_object_class(
                                            dep
                                        )
                                        if (
                                            class_obj != None
                                            and "::=" not in dep.pycrate_obj._text_def
                                            and not dep.flagged
                                        ):
                                            dep.pycrate_obj._text_def = (
                                                class_obj.name
                                                + " ::= "
                                                + dep.pycrate_obj._text_def
                                            )
                                            dep.flagged = True

                                    marker = " -- Dependent of "
                                    text = dep.pycrate_obj._text_def
                                    if marker in text:
                                        prefix, existing = text.split(marker, 1)
                                        parents = [
                                            p.strip()
                                            for p in existing.split(",")
                                            if p.strip()
                                        ]
                                        if c.name not in parents:
                                            dep.pycrate_obj._text_def = (
                                                prefix
                                                + marker
                                                + ", ".join(parents + [c.name])
                                            )
                                        else:
                                            dep.pycrate_obj._text_def = text
                                    else:
                                        # If another comment already exists, don't duplicate '--'
                                        if " --" in text:
                                            dep.pycrate_obj._text_def = (
                                                text + "; Dependent of " + c.name
                                            )
                                        else:
                                            dep.pycrate_obj._text_def = (
                                                text + marker + c.name
                                            )
                                if not found:
                                    modules_to_add.update(all_deps)

                                    if "--" not in c.pycrate_obj._text_def:
                                        c.pycrate_obj._text_def += (
                                            " -- from ASN.1 module "
                                            + c.module
                                            + " feature "
                                            + feature_name
                                        )
                                    modules_to_add.add(c)

                            # module_content += f"{construct.name} ::= {construct.pycrate_obj._text_def}\n"

                        # if len(dependencies) > 0:
                        # 	for construct in dependencies:
                        # 		module_content += f"{construct.name} ::= {construct.pycrate_obj._text_def}\n"

                    else:
                        print(
                            f"No stats available for {construct.asn1_type} in category {construct.construct_category}"
                        )

            # Remove duplicates from modules_to_add based on name and definition
            unique_modules = []
            seen_modules = set()

            for mod in modules_to_add:
                # Name collisions will cause the ASN.1 spec to not compile.
                module_key = mod.name
                if module_key not in seen_modules:
                    seen_modules.add(module_key)
                    mod.group_used = g.group_id
                    unique_modules.append(mod)

            # Add unique modules to content
            for mod in unique_modules:
                # Emitted as its own comment lines rather than appended to
                # _text_def, which other passes mutate and parse.  The lookup
                # memoizes into features_by_construct, which later groups read,
                # so anything it adds is rolled back afterwards.
                cached_before = set(self.features_by_construct.keys())
                mod_features = {
                    fname for fname, _ in (self.get_feature_for_construct(mod) or set())
                }
                for key in set(self.features_by_construct.keys()) - cached_before:
                    del self.features_by_construct[key]

                if mod_features:
                    annotation = self.encoding_annotation(mod_features, g.compilers)
                    if annotation:
                        module_content += f"-- {mod.name}\n"
                        module_content += "\n".join(annotation) + "\n"

                text_def = mod.pycrate_obj._text_def

                text_def_nocomment = text_def.split(" --", 1)[0].rstrip()

                if text_def_nocomment.strip("{}").strip().isdigit():
                    module_content += f"{mod.name} INTEGER ::= {text_def}\n"
                elif (
                    text_def_nocomment == "NULL" and mod.name[0].lower() == mod.name[0]
                ):
                    module_content += f"{mod.name} NULL ::= {text_def}\n"
                elif (
                    mod.asn1_type == "OBJECT IDENTIFIER"
                    and text_def[0] == "{"
                    and "::=" not in text_def
                ):
                    module_content += f"{mod.name} OBJECT IDENTIFIER ::= {text_def}\n"
                elif mod.flagged or "::=" in text_def:
                    module_content += f"{mod.name} {text_def}\n"
                else:
                    module_content += f"{mod.name} ::= {text_def}\n"

            # Write to file
            if len(unique_modules) == 0:
                continue

            output_file = self.output_dir / f"{module_name}.asn1"
            with open(output_file, "w") as f:
                f.write(module_content + "END\n")
            print(f"Generated: {output_file}")

    def adjust_construct_def(self, construct: ASN1Construct):
        if construct in self.adjusted:
            return

        structure_obj = self.get_structure_obj(construct)
        if type(structure_obj) == int:
            return

        # ORdering is important so use a list first, convert to a ordered dict later where duplicates will be removed.
        param_reprs = []

        if hasattr(structure_obj, "_param") and structure_obj._param:
            # Collect parameter representations first so we can output a single consolidated list
            for key, item in structure_obj._param._dict.items():
                if item is None:
                    continue
                gov = item["gov"]  # Governor object
                param_name = getattr(gov, "_name", None)
                if param_name is None:
                    continue
                # Build representation according to ASN.1 parameterized type syntax
                # Examples:
                #   ALGORITHM-TYPE                       -> "ALGORITHM-TYPE"
                #   ALGORITHM-TYPE:AlgorithmSet          -> "ALGORITHM-TYPE:AlgorithmSet"
                if getattr(gov, "_typeref", None) is None:
                    if gov.TYPE == "OPEN_TYPE" or gov.TYPE == "CLASS":
                        param_reprs.append(param_name)
                    else:
                        param_reprs.append(f"{gov.TYPE}:{param_name}")
                elif hasattr(gov._typeref, "called"):
                    called = gov._typeref.called
                    # When called is a tuple, index 1 usually holds the type name
                    if isinstance(called, tuple) and len(called) > 1:
                        param_reprs.append(f"{called[1]}:{param_name}")
                    elif isinstance(called, ASN1RefParam):
                        param_reprs.append(f"{called.name}:{param_name}")
                    else:
                        # Fallback: attempt generic string form
                        param_reprs.append(param_name)
                else:
                    param_reprs.append(param_name)

        if hasattr(construct.pycrate_obj, "_param") and construct.pycrate_obj._param:
            for key, item in construct.pycrate_obj._param._dict.items():
                if item is None:
                    continue
                gov = item["gov"]  # Governor object
                param_name = getattr(gov, "_name", None)
                if param_name is None:
                    continue
                if getattr(gov, "_typeref", None) is None:
                    if gov.TYPE == "OPEN_TYPE" or gov.TYPE == "CLASS":
                        param_reprs.append(param_name)
                    else:
                        param_reprs.append(f"{gov.TYPE}:{param_name}")
                elif hasattr(gov._typeref, "called"):
                    called = gov._typeref.called
                    # When called is a tuple, index 1 usually holds the type name
                    if isinstance(called, tuple) and len(called) > 1:
                        param_reprs.append(f"{called[1]}:{param_name}")
                    elif isinstance(called, ASN1RefParam):
                        param_reprs.append(f"{called.name}:{param_name}")
                    else:
                        # Fallback: attempt generic string form
                        param_reprs.append(param_name)
                else:
                    param_reprs.append(param_name)

        # If we gathered parameters, ensure _text_def has a single consolidated leading parameter list.
        if param_reprs:
            remove_duplicates = list(dict.fromkeys(param_reprs))
            # Remove any existing leading parameter list to avoid duplication / nesting
            original_def = construct.pycrate_obj._text_def
            m = re.match(r"^\{[^}]+\}\s*::=\s*(.*)$", original_def, flags=re.DOTALL)
            if m:
                body = m.group(1).strip()
            else:
                body = original_def
            new_param_list = "{" + ", ".join(remove_duplicates) + "}"
            construct.pycrate_obj._text_def = f"{new_param_list} ::= {body}"
            construct.flagged = True

        self.adjusted.add(construct)

    def get_constructs_from_specs(self):
        pickle_file = Path("pickles/constructs_data.pkl")

        if pickle_file.exists():
            print("Loading constructs data from pickle file...")
            try:
                with open(pickle_file, "rb") as f:
                    data = pickle.load(f)

                self.constructs = data["constructs"]
                self.constructs_by_category = data["constructs_by_category"]
                self.constructs_by_type = data["constructs_by_type"]
                self.discovered_asn1_types = data["discovered_asn1_types"]
                self.discovered_construct_categories = data[
                    "discovered_construct_categories"
                ]
                self.features_by_construct = data["features"]

                print(f"Loaded {len(self.constructs)} constructs from pickle file.")
                return
            except Exception as e:
                print(f"Error loading pickle file: {e}")
                print("Regenerating constructs data...")

        asn1_files = list(self.real_asn1_specs_dir.glob("*.asn1")) + list(
            self.real_asn1_specs_dir.glob("*.asn")
        )

        print(f"Found {len(asn1_files)} ASN.1 files in {self.real_asn1_specs_dir}")

        spec_content = []
        for asn1_file in asn1_files:
            for encoding in ["utf-8", "latin-1", "cp1252", "iso-8859-1"]:
                try:
                    with open(asn1_file, "r", encoding=encoding) as f:
                        content = f.read()
                    spec_content.append(content)
                    print(f"Successfully read {asn1_file}")
                    break
                except UnicodeDecodeError:
                    continue

        # Parse ASN.1 constructs from the file
        constructs = self.parse_asn1_constructs(spec_content)

        for construct in constructs:
            self.adjust_construct_def(construct)

            self.constructs.append(construct)
            self.constructs_by_category[construct.construct_category].add(construct)
            self.constructs_by_type[construct.asn1_type].add(construct)
            self.discovered_asn1_types.add(construct.asn1_type)
            self.discovered_construct_categories.add(construct.construct_category)
            self.get_feature_for_construct(construct)

        # Save constructs data to pickle file
        try:
            data = {
                "constructs": self.constructs,
                "constructs_by_category": self.constructs_by_category,
                "constructs_by_type": self.constructs_by_type,
                "discovered_asn1_types": self.discovered_asn1_types,
                "discovered_construct_categories": self.discovered_construct_categories,
                "features": self.features_by_construct,
            }
            with open(pickle_file, "wb") as f:
                pickle.dump(data, f)
            print("Constructs data saved to pickle file.")
        except Exception as e:
            print(f"Error saving pickle file: {e}")

        GLOBAL.clear()

    def parse_asn1_constructs(self, content: List[str]) -> Set[ASN1Construct]:
        # GLOBAL.clear()
        combined_spec_content = "\n".join(content)
        spec_obj = compile_text(combined_spec_content)

        constructs = set()
        for mod_name in GLOBAL.MOD:
            if mod_name in ["_IMPL_", "_USER_"]:
                continue

            module = GLOBAL.MOD[mod_name]

            for type_name, type_obj in module._dict.items():
                if hasattr(type_obj, "_text_def"):
                    # Determine construct category based on the object type
                    construct_category = self._determine_construct_category(type_obj)

                    construct = ASN1Construct(
                        name=type_name,
                        construct_category=construct_category,
                        asn1_type=type_obj._type,
                        definition=str(type_obj),
                        module=mod_name,
                        pycrate_obj=type_obj,
                    )

                    field_constructs = set()

                    if (
                        type_obj._type != "BIT STRING"
                        and type_obj.get_cont()
                        and isinstance(type_obj.get_cont(), ASN1Dict)
                    ):
                        for field_name, field_obj in type_obj.get_cont().items():
                            if type(field_obj) == int:
                                continue

                            field_construct_category = (
                                self._determine_construct_category(field_obj)
                            )
                            field_constructs.add(
                                ASN1Construct(
                                    name=field_name,
                                    construct_category=field_construct_category,
                                    asn1_type=field_obj._type,
                                    definition=str(field_obj),
                                    module=mod_name,
                                    pycrate_obj=field_obj,
                                )
                            )
                    if len(field_constructs) > 0:
                        construct.fields = field_constructs

                    constructs.add(construct)

                    # break

        return constructs

    def _determine_construct_category(self, pycrate_obj) -> str:
        """Determine the category of an ASN.1 construct based on its pycrate object"""

        # Check for information object sets
        if (
            hasattr(pycrate_obj, "_type")
            and pycrate_obj._type == "CLASS"
            and hasattr(pycrate_obj, "_mode")
            and pycrate_obj._mode == "TYPE"
        ):
            return "INFORMATION_OBJECT_CLASS"

        # Check for object classes
        elif (
            hasattr(pycrate_obj, "_type")
            and pycrate_obj._type == "CLASS"
            and hasattr(pycrate_obj, "_mode")
            and pycrate_obj._mode == "VALUE"
        ):
            return "OBJECT_VALUE"

        elif (
            hasattr(pycrate_obj, "_type")
            and pycrate_obj._type == "CLASS"
            and hasattr(pycrate_obj, "_mode")
            and pycrate_obj._mode == "SET"
        ):
            return "INFORMATION_OBJECT_SET"

        # elif hasattr(pycrate_obj, '_mode') and pycrate_obj._mode == "TYPE":
        # 	return "TYPE"

        # elif hasattr(pycrate_obj, '_mode') and pycrate_obj._mode == "VALUE":
        # 	return "VALUE"

        # TODO: Implement tags and parameterized types

        else:
            return "TYPE"

    def analyze_compiler_compatibility(self):
        """Step 1: Parse compatibility data and group features by compiler support"""
        print("\nStep 1: Analyzing compiler compatibility...")

        with open(self.compatibility_file, "r") as f:
            reader = csv.DictReader(f)
            for row in reader:
                if row["Supported"].lower() != "true":
                    continue

                feature_name = row["ASN.1 Specification File"]
                compiler = row["ASN.1 Library"]

                # The matrix now carries one row per (compiler, spec, encoding).
                # Grouping is unchanged, so a compiler counts as supporting a
                # spec when any encoding built; the per-encoding detail is kept
                # separately and only used for annotation.
                self.feature_to_compilers[feature_name].add(compiler)

                encoding = (row.get("Encoding") or "").strip()
                if encoding:
                    self.feature_encoding_to_compilers[(feature_name, encoding)].add(compiler)
                    if encoding not in self.encodings_seen:
                        self.encodings_seen.append(encoding)

        # Group features by compiler support patterns
        compiler_pattern_to_features = {}
        for feature, compilers in self.feature_to_compilers.items():
            if (
                len(compilers) >= 2
            ):  # Only features with ≥2 compilers for differential fuzzing
                pattern = tuple(sorted(compilers))

                asn1_files = list(self.test_asn1_specs_dir.glob("*.asn1")) + list(
                    self.test_asn1_specs_dir.glob("*.asn")
                )
                found = False
                result = set()
                for asn1_file in asn1_files:
                    if feature == asn1_file.name:
                        print(f"Found feature {feature} in ASN.1 file {asn1_file.name}")
                        found = True

                        for encoding in ["utf-8", "latin-1", "cp1252", "iso-8859-1"]:
                            try:
                                with open(asn1_file, "r", encoding=encoding) as f:
                                    content = f.read()
                                try:
                                    spec_obj = compile_text(content)
                                except Exception as e:
                                    print(
                                        f"Error compiling ASN.1 file {asn1_file.name}: {e}"
                                    )
                                    # TODO: Pycrate fails for some of our string values that have alphabet constraints. Handle this correctly.
                                for mod_name in GLOBAL.MOD:
                                    if mod_name in ["_IMPL_", "_USER_"]:
                                        continue

                                    module = GLOBAL.MOD[mod_name]

                                    for type_name, type_obj in module._dict.items():
                                        if hasattr(type_obj, "_text_def"):
                                            construct_category = (
                                                self._determine_construct_category(
                                                    type_obj
                                                )
                                            )
                                            construct = ASN1Construct(
                                                name=type_name,
                                                construct_category=construct_category,
                                                asn1_type=type_obj._type,
                                                definition=str(type_obj),
                                                module=mod_name,
                                                pycrate_obj=type_obj,
                                            )

                                            field_constructs = set()

                                            if (
                                                type_obj._type != "BIT STRING"
                                                and type_obj._type != "REAL"
                                                and type_obj.get_cont()
                                                and isinstance(
                                                    type_obj.get_cont(), ASN1Dict
                                                )
                                            ):
                                                for (
                                                    field_name,
                                                    field_obj,
                                                ) in type_obj.get_cont().items():
                                                    if type(field_obj) == int:
                                                        continue

                                                    field_construct_category = self._determine_construct_category(
                                                        field_obj
                                                    )
                                                    field_constructs.add(
                                                        ASN1Construct(
                                                            name=field_name,
                                                            construct_category=field_construct_category,
                                                            asn1_type=field_obj._type,
                                                            definition=str(field_obj),
                                                            module=mod_name,
                                                            pycrate_obj=field_obj,
                                                        )
                                                    )
                                            if len(field_constructs) > 0:
                                                construct.fields = field_constructs

                                            result.add(construct)
                                    GLOBAL.clear()

                                break
                            except UnicodeDecodeError:
                                continue
                        break

                if not found:
                    print(
                        f"Warning: Feature {feature} not found in any ASN.1 file in {self.test_asn1_specs_dir}"
                    )
                    continue

                if pattern not in compiler_pattern_to_features:
                    compiler_pattern_to_features[pattern] = {}
                compiler_pattern_to_features[pattern][feature] = result
        # Create compiler groups

        group_id = 0
        for pattern, features in compiler_pattern_to_features.items():
            compilers = set(pattern)
            num_features = len(features)

            # group_id = f"group_{}_compilers"
            group = CompilerGroup(
                compilers=compilers, features=features, group_id=group_id
            )
            self.compiler_groups.append(group)
            group_id += 1

        print(
            f"Found {len(self.compiler_groups)} compiler groups for differential fuzzing"
        )
        for i, group in enumerate(self.compiler_groups):
            print(
                f"  Group {i + 1}: {sorted(group.compilers)} - {len(group.features)} features"
            )
            print(f"    Features: {sorted(group.features)}")


RUST_KEYWORDS = {
    "as",
    "break",
    "const",
    "continue",
    "crate",
    "else",
    "enum",
    "extern",
    "false",
    "fn",
    "for",
    "if",
    "impl",
    "in",
    "let",
    "loop",
    "match",
    "mod",
    "move",
    "mut",
    "pub",
    "ref",
    "return",
    "self",
    "Self",
    "static",
    "struct",
    "super",
    "trait",
    "true",
    "type",
    "unsafe",
    "use",
    "where",
    "while",
    "async",
    "await",
    "dyn",
    "abstract",
    "become",
    "box",
    "do",
    "final",
    "macro",
    "override",
    "priv",
    "typeof",
    "unsized",
    "virtual",
    "yield",
    "try",
    "union",
    "macro_rules",
}


def to_rust_title_case(input: str) -> str:
    input = input.replace("-", "_")

    result = []
    for c in input:
        if len(result) == 0 and c.islower():
            result.append(c.upper())
        elif len(result) > 0 and result[-1] == "_":
            result.pop()
            result.append(c.upper())
        else:
            result.append(c)

    input = "".join(result)

    if input in RUST_KEYWORDS:
        name = "R_" + input
    else:
        name = input

    return name


@click.command()
@click.option(
    "--compatibility_file",
    default="compiler_compatibility_matrix.csv",
    help="Path to the statistics CSV file for the ASN.1 corpus",
)
@click.option(
    "--asn1_specs_dir",
    default="../asn1-specs",
    help="Directory containing ASN.1 specifications",
)
@click.option(
    "--test_asn1_specs_dir",
    default="asn1-specs",
    help="Directory containing ASN.1 specifications",
)
@click.option(
    "--output_dir",
    default="simplified_specs",
    help="Output directory for simplified ASN.1 specs",
)
def main(compatibility_file, asn1_specs_dir, test_asn1_specs_dir, output_dir):
    generator = ASN1SpecGenerator(
        compatibility_file, asn1_specs_dir, test_asn1_specs_dir, output_dir
    )
    print("ASN.1 specification generation completed successfully.")


if __name__ == "__main__":
    main()
