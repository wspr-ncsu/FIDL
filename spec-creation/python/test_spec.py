#!/usr/bin/env python3
"""Simple test to verify nesting level calculation logic."""

import sys
import statistics
from StatCollector import Stats

# Mock the expected data structure
class MockType:
    def __init__(self, name, type_name, dependencies=None):
        self.name = name
        self.TYPE = type_name
        self.dependencies = dependencies or []

def test_nesting_calculation():
    """Test the nesting level calculation logic."""

    # Mock stats
    stats = {'ProtocolModule': Stats()}
    mod = 'ProtocolModule'

    # Set up dependencies as they would be discovered
    stats[mod].dependencies = {
        'BBHwndMsg': {
            'type': 'SEQUENCE',
            'depends_on': set()  # No dependencies on other complex types
        },
        'BBCmd': {
            'type': 'SEQUENCE',
            'depends_on': set()  # No dependencies on other complex types
        },
        'Command': {
            'type': 'CHOICE',
            'depends_on': {'BBHwndMsg', 'BBCmd'}  # Depends on both sequences
        }
    }

    # Calculate nesting levels
    nesting_levels = {}
    dependencies = stats[mod].dependencies

    def get_nesting_level(type_name, visited=None):
        if visited is None:
            visited = set()

        if type_name in visited:
            return 1  # Circular dependency, assign base level

        if type_name in nesting_levels:
            return nesting_levels[type_name]

        visited.add(type_name)

        max_dependency_level = 0
        if type_name in dependencies:
            for dep in dependencies[type_name]['depends_on']:
                dep_level = get_nesting_level(dep, visited.copy())
                max_dependency_level = max(max_dependency_level, dep_level)

        # This type's nesting level is one more than its deepest dependency
        level = max_dependency_level + 1
        nesting_levels[type_name] = level

        return level

    # Calculate levels for all types
    for type_name in dependencies:
        get_nesting_level(type_name)

    # Store in stats
    for type_name, type_info in dependencies.items():
        type_type = type_info['type']
        level = nesting_levels.get(type_name, 1)

        if type_type not in stats[mod].IndentLevels:
            stats[mod].IndentLevels[type_type] = []
        stats[mod].IndentLevels[type_type].append(level)

        print(f"Type {type_name} ({type_type}) assigned nesting level {level}")

    # Display results
    print("\nNesting Level Statistics:")
    target_types = {"SEQUENCE", "SET", "SET OF", "SEQUENCE OF", "CHOICE"}
    for type_name in target_types:
        if type_name in stats[mod].IndentLevels and stats[mod].IndentLevels[type_name]:
            indent_levels = stats[mod].IndentLevels[type_name]
            min_indent = min(indent_levels)
            max_indent = max(indent_levels)
            median_indent = statistics.median(indent_levels)
            avg_indent = statistics.mean(indent_levels)
            total_samples = len(indent_levels)

            print(f"  {type_name}:")
            print(f"    Min nesting level: {min_indent}")
            print(f"    Max nesting level: {max_indent}")
            print(f"    Median nesting level: {median_indent}")
            print(f"    Average nesting level: {avg_indent:.2f}")
            print(f"    Total samples: {total_samples}")
            print(f"    All levels: {sorted(indent_levels)}")

if __name__ == "__main__":
    test_nesting_calculation()