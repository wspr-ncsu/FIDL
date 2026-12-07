#!/usr/bin/env python3
"""
ASN.1 Compiler Compatibility Report Generator

This script generates human-readable reports from the JSON results produced
by the test_asn1_compilers.py script.
"""

import json
import sys
import csv
from pathlib import Path
from typing import Dict, Any
import click


def load_results(results_file: str) -> Dict[str, Any]:
    """Load results from JSON file."""
    with open(results_file, 'r') as f:
        return json.load(f)


def get_encodings(results: Dict[str, Any]) -> list:
    """Encodings the run measured, in the order it measured them."""
    return results['metadata'].get('encodings_tested', [])


def cell_supported(support: Any) -> bool:
    """Reduce one compiler's per-encoding result to a single boolean."""
    if isinstance(support, dict):
        return any(support.values())
    return bool(support)


def generate_feature_matrix_report(results: Dict[str, Any]) -> str:
    """Generate a feature support matrix report, one block per encoding."""
    report = []
    report.append("ASN.1 COMPILER FEATURE SUPPORT MATRIX")
    report.append("=" * 50)

    all_compilers = results['metadata']['compilers_tested']
    encodings = get_encodings(results)
    feature_matrix = results['summary']['feature_support_matrix']

    def block(title: str, value_for) -> None:
        report.append("")
        report.append(title)
        header = f"{'Feature':<40}"
        for compiler in all_compilers:
            header += f"{compiler:>10}"
        report.append(header)
        report.append("-" * (40 + 10 * len(all_compilers)))

        for feature, support in sorted(feature_matrix.items()):
            row = f"{feature:<40}"
            for compiler in all_compilers:
                status = "✓" if value_for(support, compiler) else "✗"
                row += f"{status:>10}"
            report.append(row)

    block("ANY ENCODING", lambda s, c: cell_supported(s.get(c, False)))

    for encoding in encodings:
        block(
            encoding.upper(),
            lambda s, c, e=encoding: bool((s.get(c) or {}).get(e, False))
            if isinstance(s.get(c), dict) else False,
        )

    return "\n".join(report)


def generate_compiler_summary_report(results: Dict[str, Any]) -> str:
    """Generate a compiler summary report."""
    report = []
    report.append("ASN.1 COMPILER SUMMARY")
    report.append("=" * 30)
    
    summary = results['summary']
    total_specs = summary['total_specs']
    all_compilers = results['metadata']['compilers_tested']
    
    for compiler in all_compilers:
        report.append(f"\n{compiler.upper()}:")
        
        success_count = summary['compiler_success_counts'][compiler]
        success_rate = (success_count / total_specs * 100) if total_specs > 0 else 0
        
        verified = results['metadata'].get('verification_level', {}).get(compiler, 'unknown')
        report.append(f"  Success rate (any encoding): {success_count}/{total_specs} "
                      f"({success_rate:.1f}%)  [verified: {verified}]")

        per_encoding = summary.get('compiler_encoding_success_counts', {}).get(compiler)
        if per_encoding:
            for encoding in get_encodings(results):
                count = per_encoding.get(encoding, 0)
                rate = (count / total_specs * 100) if total_specs > 0 else 0
                report.append(f"    {encoding:<6} {count}/{total_specs} ({rate:.1f}%)")

        # Show some failed specs
        failed_specs = [
            spec['spec'] for spec in summary['failed_specs']
            if compiler in spec['failed_compilers']
        ]
        
        if failed_specs:
            report.append(f"  Failed specifications ({len(failed_specs)}):")
            for spec in failed_specs[:5]:  # Show first 5
                report.append(f"    - {spec}")
            if len(failed_specs) > 5:
                report.append(f"    ... and {len(failed_specs) - 5} more")
    
    return "\n".join(report)


def generate_csv_matrix_report(results: Dict[str, Any]) -> str:
    """Generate a CSV-compatible matrix report."""
    report = []
    report.append("ASN.1 Library,Type of Feature,ASN.1 primitive,ASN.1 Specification File,Encoding,Supported,Verified")

    # Get all compilers from metadata
    all_compilers = results['metadata']['compilers_tested']
    encodings = get_encodings(results)
    verification = results['metadata'].get('verification_level', {})
    
    def categorize_feature(filename: str):
        """Categorize a feature and extract the ASN.1 primitive type."""
        feature_name = filename.replace('.asn1', '').replace('.asn', '')
        
        if feature_name.startswith('feature-'):
            feature_name = feature_name[8:]
        elif feature_name.startswith('combo-'):
            feature_name = feature_name[6:]
        
        # Map feature names to categories and ASN.1 primitives
        type_mapping = {
            # Basic types
            'boolean': ('Type', 'BOOLEAN'),
            'integer': ('Type', 'INTEGER'),
            'bitstring': ('Type', 'BIT STRING'),
            'octetstring': ('Type', 'OCTET STRING'),
            'null': ('Type', 'NULL'),
            'oid': ('Type', 'OBJECT IDENTIFIER'),
            'real': ('Type', 'REAL'),
            'enumerated': ('Type', 'ENUMERATED'),
            
            # String types
            'utf8string': ('Type', 'UTF8String'),
            'numericstring': ('Type', 'NumericString'),
            'printablestring': ('Type', 'PrintableString'),
            'telexstring': ('Type', 'TeletexString'),
            't61string': ('Type', 'T61String'),
            'videotexstring': ('Type', 'VideotexString'),
            'ia5string': ('Type', 'IA5String'),
            'graphicstring': ('Type', 'GraphicString'),
            'visiblestring': ('Type', 'VisibleString'),
            'generalstring': ('Type', 'GeneralString'),
            'universalstring': ('Type', 'UniversalString'),
            'bmpstring': ('Type', 'BMPString'),
            
            # Time types
            'utctime': ('Type', 'UTCTime'),
            'generalizedtime': ('Type', 'GeneralizedTime'),
            
            # Constructed types
            'choice': ('Type', 'CHOICE'),
            'sequence': ('Type', 'SEQUENCE'),
            'sequenceof': ('Type', 'SEQUENCE OF'),
            'set': ('Type', 'SET'),
            'setof': ('Type', 'SET OF'),
            
            # Tagging
            'application-tag': ('Tag', 'APPLICATION'),
            'private-tag': ('Tag', 'PRIVATE'),
            'explicit-tag': ('Tag', 'EXPLICIT'),
            'implicit-tag': ('Tag', 'IMPLICIT'),
            'automatic-tag': ('Tag', 'AUTOMATIC'),
            
            # Constraints
            'value-constraint': ('Constraint', 'VALUE'),
            'size-constraint': ('Constraint', 'SIZE'),
            'content-constraint': ('Constraint', 'CONTENT'),
            
            # Advanced features
            'information-object-sets': ('Advanced', 'INFORMATION OBJECT'),
        }
        
        # Handle combination features
        if feature_name.startswith(('integer-', 'bitstring-', 'octetstring-', 'real-')):
            base_type = feature_name.split('-')[0]
            if 'range' in feature_name or 'value' in feature_name:
                return ('Constraint', type_mapping.get(base_type, ('Type', base_type.upper()))[1])
            elif 'size' in feature_name:
                return ('Constraint', type_mapping.get(base_type, ('Type', base_type.upper()))[1])
            elif 'named' in feature_name:
                return ('Type', type_mapping.get(base_type, ('Type', base_type.upper()))[1])
        
        # Handle string constraints
        for string_type in ['utf8string', 'printablestring', 'ia5string', 'bmpstring', 
                           'generalstring', 'graphicstring', 'visiblestring', 'universalstring']:
            if feature_name.startswith(string_type + '-'):
                if 'size' in feature_name:
                    return ('Constraint', type_mapping[string_type][1])
                elif 'value' in feature_name:
                    return ('Constraint', type_mapping[string_type][1])
        
        # Handle choice constraints
        if feature_name.startswith('choice-'):
            return ('Constraint', 'CHOICE')
        
        # Handle enumerated constraints
        if feature_name.startswith('enumerated-'):
            return ('Constraint', 'ENUMERATED')
        
        # Default mapping
        return type_mapping.get(feature_name, ('Type', feature_name.upper()))
    
    # Process results for each specification
    for spec_name, spec_result in results['results'].items():
        # Extract feature information
        feature_category, asn1_primitive = categorize_feature(spec_name)
        
        # One row per (compiler, spec, encoding); a spec that failed to test at
        # all is reported unsupported across the board.
        for compiler in all_compilers:
            verified = verification.get(compiler, 'unknown')
            per_encoding = (spec_result.get('compiler_results') or {}).get(compiler, {})

            for encoding in encodings:
                result = per_encoding.get(encoding) or {}
                supported = bool(result.get('success', False))
                report.append(
                    f"{compiler},{feature_category},{asn1_primitive},{spec_name},"
                    f"{encoding},{supported},{verified}"
                )
    
    return "\n".join(report)


def generate_detailed_failures_report(results: Dict[str, Any]) -> str:
    """Generate a detailed failures report."""
    report = []
    report.append("DETAILED FAILURE ANALYSIS")
    report.append("=" * 30)
    
    # Group failures by error type
    error_patterns = {}
    
    for spec_name, spec_result in results['results'].items():
        if 'compiler_results' not in spec_result:
            continue
            
        for compiler, per_encoding in spec_result['compiler_results'].items():
            for encoding, result in per_encoding.items():
                if result.get('success'):
                    continue
                stderr = result.get('stderr') or ''
                error_key = stderr[:100] if stderr else "Unknown error"
                if error_key not in error_patterns:
                    error_patterns[error_key] = []
                error_patterns[error_key].append({
                    'spec': spec_name,
                    'compiler': f'{compiler}/{encoding}',
                    'stage': result.get('stage', ''),
                    'full_error': stderr
                })
    
    if not error_patterns:
        report.append("No failures found.")
        return "\n".join(report)
    
    for error_pattern, failures in error_patterns.items():
        report.append(f"\nError Pattern: {error_pattern}")
        report.append(f"Affected specs: {len(failures)}")
        report.append("Examples:")
        for failure in failures[:3]:  # Show first 3 examples
            report.append(f"  - {failure['spec']} ({failure['compiler']})")
    
    return "\n".join(report)


@click.command()
@click.argument('results_file')
@click.option('--format', 'output_format', 
              type=click.Choice(['summary', 'matrix', 'failures', 'csv', 'all']),
              default='all', help='Report format to generate')
@click.option('--output', '-o', help='Output file (default: stdout)')
def main(results_file: str, output_format: str, output: str):
    """Generate reports from ASN.1 compiler compatibility test results."""
    
    if not Path(results_file).exists():
        click.echo(f"Error: Results file not found: {results_file}", err=True)
        return 1
    
    try:
        results = load_results(results_file)
    except Exception as e:
        click.echo(f"Error loading results: {e}", err=True)
        return 1
    
    # Generate reports
    reports = []
    
    if output_format in ['summary', 'all']:
        reports.append(generate_compiler_summary_report(results))
    
    if output_format in ['matrix', 'all']:
        reports.append(generate_feature_matrix_report(results))
    
    if output_format in ['failures', 'all']:
        reports.append(generate_detailed_failures_report(results))
    
    if output_format == 'csv':
        # For CSV format, output the CSV content directly
        final_report = generate_csv_matrix_report(results)
    else:
        # Output results
        final_report = "\n\n".join(reports)
    
    if output:
        with open(output, 'w') as f:
            f.write(final_report)
        click.echo(f"Report saved to {output}")
    else:
        click.echo(final_report)


if __name__ == '__main__':
    main()