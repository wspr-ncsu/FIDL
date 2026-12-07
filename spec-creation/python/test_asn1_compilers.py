#!/usr/bin/env python3
"""
ASN.1 Compiler Compatibility Testing Script

This script tests ASN.1 compiler implementations against all specifications
in the asn1-specs folder to determine which compilers support which features.

Requirements:
- pycrate: For ASN.1 parsing
- click: For command line interface
"""

import os
import sys
import json
import subprocess
import tempfile
import shutil
import glob
import csv
import shutil
from tqdm import tqdm
from pathlib import Path
from typing import Dict, List, Optional, Tuple, Any
import click
from pycrate_asn1c.asnproc import compile_text, GLOBAL

import encoding_probe
from encoding_probe import ENCODINGS, VERIFICATION_LEVEL

ASN1C_BIN = '/data/git/mouse07410/asn1c/asn1c/asn1c'
ASN1C_SKELETONS = '/data/git/mouse07410/asn1c/skeletons'
ASN1SCC_BIN = '/data/git/asn1scc/asn1-docker.sh'
RASN_CLI = '/data/git/original/compiler/target/release/rasn_compiler_cli'
ASN1TOOLS_COMPILE = '/data/git/idl-diff/harness/asn1tools/compile.py'


class ASN1CompilerTester:
    """Test ASN.1 compilers against feature specifications, per encoding.

    Every (compiler, spec, encoding) cell is measured: the compiler generates
    code for that encoding and the harness source calling that encoding's entry
    point is built against it.  No encoding support is read from configuration.
    See python/encoding_probe.py for what the signal can and cannot detect.
    """

    def __init__(self, specs_dir: str, output_dir: str = None):
        self.specs_dir = Path(specs_dir)
        self.output_dir = Path(output_dir) if output_dir else Path(tempfile.mkdtemp())
        self.results = {}
        self._structure_cache: Dict[str, Any] = {}

        # Compiler configurations based on build-specs.sh.  {encoding_flags},
        # {codec} and {gen_dir} are filled in per encoding; {probe_source} is
        # the rendered harness template that calls that encoding's codec.
        self.compilers = {
            'asn1c': {
                'cmd_template': (
                    ASN1C_BIN + ' -fcompound-names -fincludes-quoted -no-gen-example '
                    '-fno-include-deps {encoding_flags} -S ' + ASN1C_SKELETONS +
                    ' -D {gen_dir} {spec_file_abs}'
                ),
                'compile_command': (
                    'gcc -O0 -o {gen_dir}/probe {probe_source} {gen_dir}/*.c '
                    '-I{gen_dir} -I' + ASN1C_SKELETONS + '/ -lm'
                ),
                'output_subdir': 'asn1c',
                'template': 'asn1c',
            },
            'asn1scc': {
                'cmd_template': (
                    'cd {spec_dir} && ' + ASN1SCC_BIN +
                    ' --field-prefix AUTO -c {encoding_flag} {basename}'
                ),
                'compile_command': (
                    'gcc -O0 -c -o {gen_dir}/probe.o {probe_source} -I{gen_dir}'
                ),
                'output_subdir': 'asn1scc',
                'template': 'asn1scc',
            },
            'esnacc': {
                'cmd_template': 'cd {gen_dir} && esnacc -c {spec_file_abs}',
                'compile_command': (
                    'gcc -O0 -o {gen_dir}/probe {probe_source} {gen_dir}/*.c '
                    '-I{gen_dir} -lcasn1 -ldl'
                ),
                'output_subdir': 'esnaccng',
                'template': 'esnaccng',
            },
            'rasn': {
                # Codegen is encoding-independent, so all six bins are built in
                # one cargo invocation; see _probe_rasn.
                'cmd_template': 'cd {gen_dir} && ' + RASN_CLI + ' --module {spec_file_abs}',
                'compile_command': None,
                'output_subdir': 'rasn',
                'template': 'rasn',
                'batched': True,
            },
            'asn1tools': {
                # asn1tools compiles the spec for a named codec; that compile is
                # itself the probe, so there is no second build step.
                'cmd_template': sys.executable + ' ' + ASN1TOOLS_COMPILE + ' {spec_file_abs} {codec}',
                'compile_command': None,
                'output_subdir': 'asn1tools',
                'template': None,
            },
        }

    def setup_output_directories(self):
        """Create output directories for each compiler."""
        self.output_dir.mkdir(parents=True, exist_ok=True)
        for compiler_info in self.compilers.values():
            subdir = self.output_dir / compiler_info['output_subdir']
            subdir.mkdir(parents=True, exist_ok=True)

    def parse_asn1_file(self, spec_file: Path) -> Dict[str, Any]:
        """Parse ASN.1 file to extract metadata using pycrate."""
        try:
            # Read the ASN.1 file
            with open(spec_file, 'r') as f:
                content = f.read()

            # Parse with pycrate
            compile_text(content)

            # Extract module information from GLOBAL.MOD
            modules = list(GLOBAL.MOD.keys())

            # Extract type definitions from modules
            types = []
            for mod_name in modules:
                mod = GLOBAL.MOD[mod_name]
                if hasattr(mod, '_type_'):
                    types.extend(mod._type_)
                if hasattr(mod, '_obj_'):
                    types.extend(mod._obj_)

            return {
                'modules': modules,
                'types': types,
                'parse_success': True,
                'parse_error': None
            }
        except Exception as e:
            return {
                'modules': [],
                'types': [],
                'parse_success': False,
                'parse_error': str(e)
            }
        finally:
            # Clear global state to avoid interference between files
            if hasattr(GLOBAL, 'MOD'):
                GLOBAL.MOD.clear()

    def _spec_structure(self, spec_file: Path) -> Dict[str, Any]:
        """Representative structure for a spec, analyzed once and cached."""
        key = str(spec_file)
        if key not in self._structure_cache:
            data_dir = self.output_dir / 'probe_data' / spec_file.stem
            structures = encoding_probe.analyze_spec(spec_file, data_dir)
            self._structure_cache[key] = encoding_probe.representative_structure(structures)
        return self._structure_cache[key]

    def _write_probe_source(self, compiler_name: str, structure: Dict[str, Any],
                            encoding: str, dest_dir: Path) -> Optional[Path]:
        """Render the harness source calling this encoding's codec entry point."""
        compiler_info = self.compilers[compiler_name]
        if compiler_info['template'] is None or structure is None:
            return None

        suffix = 'rs' if compiler_name == 'rasn' else 'c'
        dest_dir.mkdir(parents=True, exist_ok=True)
        probe_path = dest_dir / f'probe_{encoding}.{suffix}'

        try:
            source = encoding_probe.render_probe_source(compiler_name, structure, encoding)
        except Exception as e:
            print(f'  probe render failed for {compiler_name}/{encoding}: {e}')
            return None

        with open(probe_path, 'w') as f:
            f.write(source)
        return probe_path

    def _result(self, success: bool, stage: str, command: str,
                stdout: str = '', stderr: str = '', return_code: int = 0) -> Dict[str, Any]:
        return {
            'success': success,
            'stage': stage,
            'return_code': return_code,
            'stdout': stdout[-4000:],
            'stderr': stderr[-4000:],
            'command': command,
            'timeout': False,
        }

    def run_compiler(self, compiler_name: str, spec_file: Path, encoding: str) -> Dict[str, Any]:
        """Probe one (compiler, spec, encoding) cell.

        Two stages: generate code for this encoding, then build the harness
        source that calls this encoding's entry point against it.  Failure at
        either stage means the cell is unsupported, and 'stage' records which.
        """
        compiler_info = self.compilers[compiler_name]

        basename = spec_file.name
        basename_no_ext = spec_file.stem
        spec_dir = spec_file.parent.resolve()
        spec_file_abs = spec_file.resolve()
        output_dir = self.output_dir.resolve()
        subdir = output_dir / compiler_info['output_subdir']
        gen_dir = subdir / f'gen_{encoding}'

        # Each cell gets a clean generated-code directory so a previous
        # encoding's artifacts cannot satisfy this one's link step.
        if gen_dir.exists():
            shutil.rmtree(gen_dir, ignore_errors=True)
        gen_dir.mkdir(parents=True, exist_ok=True)

        fmt = dict(
            spec_file=spec_file,
            spec_file_abs=spec_file_abs,
            spec_dir=spec_dir,
            basename=basename,
            basename_no_ext=basename_no_ext,
            output_dir=output_dir,
            gen_dir=gen_dir,
            encoding=encoding,
            encoding_flags=encoding_probe.asn1c_codegen_flags(encoding),
            encoding_flag=encoding_probe.asn1scc_codegen_flag(encoding),
            codec=encoding_probe.asn1tools_codec(encoding),
            probe_source='',
        )

        cmd = compiler_info['cmd_template'].format(**fmt)

        try:
            result = subprocess.run(cmd, shell=True, capture_output=True, text=True, timeout=300)
        except subprocess.TimeoutExpired:
            return self._result(False, 'codegen', cmd, stderr='Timed out', return_code=-1)

        if result.returncode != 0:
            return self._result(False, 'codegen', cmd, result.stdout, result.stderr, result.returncode)

        # Some compilers report unimplemented features on a zero exit code.
        if 'NotYetImplemented' in result.stdout or 'NotYetImplemented' in result.stderr:
            return self._result(False, 'codegen', cmd, result.stdout, result.stderr, result.returncode)

        # asn1scc writes next to the spec; collect its output into gen_dir.
        if compiler_name == 'asn1scc':
            move_cmd = (
                f'cd {spec_dir} && mv "{basename_no_ext}.c" "{basename_no_ext}.h" '
                f'asn1crt*.c asn1crt*.h {gen_dir}/ 2>/dev/null || true'
            )
            subprocess.run(move_cmd, shell=True, capture_output=True, text=True)

        if compiler_info['compile_command'] is None:
            # asn1tools: compiling the spec for the codec is the whole probe.
            return self._result(True, 'codegen', cmd, result.stdout, result.stderr)

        # Compilers whose harness template does not vary by encoding cannot be
        # discriminated by the build alone; check the generated API surface.
        entry_point = encoding_probe.has_entry_point(compiler_name, gen_dir, encoding)
        if entry_point is False:
            return self._result(
                False, 'entry-point', cmd, result.stdout,
                f'Generated code declares no {encoding} entry point')

        structure = self._spec_structure(spec_file)
        probe_source = self._write_probe_source(compiler_name, structure, encoding, subdir)
        if probe_source is None:
            return self._result(False, 'probe-render', cmd,
                                stderr='Could not render a probe for this structure')

        fmt['probe_source'] = str(probe_source)
        build_cmd = compiler_info['compile_command'].format(**fmt)

        try:
            build = subprocess.run(build_cmd, shell=True, capture_output=True, text=True, timeout=600)
        except subprocess.TimeoutExpired:
            return self._result(False, 'build', build_cmd, stderr='Timed out', return_code=-1)

        success = build.returncode == 0
        return self._result(success, 'build', build_cmd, build.stdout, build.stderr, build.returncode)

    def _probe_rasn(self, spec_file: Path) -> Dict[str, Dict[str, Any]]:
        """Probe all encodings for rasn in one cargo build.

        rasn's codegen carries no encoding, and the codec is chosen at the call
        site, so a single generated module serves every encoding and one cargo
        invocation builds all six probe binaries.
        """
        compiler_info = self.compilers['rasn']
        project = self.output_dir.resolve() / 'rasn'
        src = project / 'src'
        bin_dir = src / 'bin'

        if bin_dir.exists():
            shutil.rmtree(bin_dir, ignore_errors=True)
        bin_dir.mkdir(parents=True, exist_ok=True)

        with open(src / 'lib.rs', 'w') as f:
            f.write('pub mod generated;\n')

        cmd = compiler_info['cmd_template'].format(gen_dir=src, spec_file_abs=spec_file.resolve())
        try:
            result = subprocess.run(cmd, shell=True, capture_output=True, text=True, timeout=300)
        except subprocess.TimeoutExpired:
            result = None

        if result is None or result.returncode != 0 or 'NotYetImplemented' in (result.stdout + result.stderr):
            stderr = 'Timed out' if result is None else result.stderr
            stdout = '' if result is None else result.stdout
            return {
                enc: self._result(False, 'codegen', cmd, stdout, stderr, -1)
                for enc in ENCODINGS
            }

        structure = self._spec_structure(spec_file)
        rendered = {}
        for encoding in ENCODINGS:
            path = self._write_probe_source('rasn', structure, encoding, bin_dir)
            if path is not None:
                rendered[encoding] = path.stem

        if not rendered:
            return {
                enc: self._result(False, 'probe-render', cmd,
                                  stderr='Could not render a probe for this structure')
                for enc in ENCODINGS
            }

        # Written rather than copied from harness/rasn: that Cargo.toml carries
        # [[bin]] entries from previous harness runs which no longer exist here.
        self._write_rasn_manifest(project, rendered)

        build_cmd = 'cargo build --message-format=json'
        try:
            build = subprocess.run(build_cmd, shell=True, cwd=str(project),
                                   capture_output=True, text=True, timeout=1800)
        except subprocess.TimeoutExpired:
            return {
                enc: self._result(False, 'build', build_cmd, stderr='Timed out', return_code=-1)
                for enc in ENCODINGS
            }

        built = self._parse_cargo_targets(build.stdout)

        results = {}
        for encoding in ENCODINGS:
            target = rendered.get(encoding)
            if target is None:
                results[encoding] = self._result(False, 'probe-render', build_cmd,
                                                 stderr='No probe rendered')
                continue
            ok = target in built
            results[encoding] = self._result(
                ok, 'build', build_cmd,
                stdout='', stderr='' if ok else build.stderr,
                return_code=0 if ok else build.returncode)
        return results

    @staticmethod
    def _write_rasn_manifest(project: Path, rendered: Dict[str, str]) -> None:
        """Cargo manifest with one [[bin]] per rendered encoding probe.

        Dependency versions track harness/rasn/Cargo.toml so the probe builds
        against the same rasn the fuzzing harness uses.
        """
        harness_manifest = (encoding_probe.HARNESS_DIR / 'rasn' / 'Cargo.toml').read_text()

        preamble = []
        for line in harness_manifest.splitlines():
            if line.strip().startswith('[[bin]]'):
                break
            preamble.append(line)

        bins = []
        for encoding, stem in sorted(rendered.items()):
            bins.append(f'\n[[bin]]\nname = "{stem}"\npath = "src/bin/{stem}.rs"\n')

        with open(project / 'Cargo.toml', 'w') as f:
            f.write('\n'.join(preamble).rstrip() + '\n' + ''.join(bins))

    @staticmethod
    def _parse_cargo_targets(stdout: str) -> set:
        """Names of binaries cargo reported as successfully produced."""
        built = set()
        for line in stdout.splitlines():
            line = line.strip()
            if not line.startswith('{'):
                continue
            try:
                msg = json.loads(line)
            except json.JSONDecodeError:
                continue
            if msg.get('reason') != 'compiler-artifact':
                continue
            if not msg.get('executable'):
                continue
            name = msg.get('target', {}).get('name')
            if name:
                built.add(name)
        return built

    def test_specification(self, spec_file: Path) -> Dict[str, Any]:
        """Test one ASN.1 specification against every compiler and encoding."""
        click.echo(f"Testing {spec_file.name}...")

        parse_info = self.parse_asn1_file(spec_file)

        compiler_results = {}
        for compiler_name, compiler_info in self.compilers.items():
            click.echo(f"  Running {compiler_name}...")

            if compiler_info.get('batched'):
                compiler_results[compiler_name] = self._probe_rasn(spec_file)
                continue

            per_encoding = {}
            for encoding in ENCODINGS:
                per_encoding[encoding] = self.run_compiler(compiler_name, spec_file, encoding)
                mark = 'ok' if per_encoding[encoding]['success'] else 'no'
                click.echo(f"    {encoding}: {mark}")
            compiler_results[compiler_name] = per_encoding

        return {
            'specification': str(spec_file),
            'parse_info': parse_info,
            'compiler_results': compiler_results,
            'summary': {
                compiler: {enc: r['success'] for enc, r in per_encoding.items()}
                for compiler, per_encoding in compiler_results.items()
            }
        }

    def discover_specifications(self) -> List[Path]:
        """Discover all ASN.1 specification files in the specs directory."""
        spec_files = []
        for pattern in ['*.asn1', '*.asn']:
            spec_files.extend(self.specs_dir.glob(pattern))

        # Custom sort: features before combos, then alphabetical within each group
        def sort_key(path):
            name = path.name
            if name.startswith('feature-'):
                return (0, name)  # Features first
            elif name.startswith('combo-'):
                return (1, name)  # Combos second
            else:
                return (2, name)  # Other files last

        return sorted(spec_files, key=sort_key)

    def run_all_tests(self) -> Dict[str, Any]:
        """Run all compiler tests and return comprehensive results."""
        self.setup_output_directories()

        spec_files = self.discover_specifications()
        click.echo(f"Found {len(spec_files)} ASN.1 specifications to test")

        results = {}
        summary_stats = {
            'total_specs': len(spec_files),
            # A compiler "supports" a spec if any encoding worked; the
            # per-encoding breakdown sits alongside it.
            'compiler_success_counts': {name: 0 for name in self.compilers},
            'compiler_encoding_success_counts': {
                name: {enc: 0 for enc in ENCODINGS} for name in self.compilers
            },
            'feature_support_matrix': {},
            'failed_specs': []
        }

        for spec_file in tqdm(spec_files, desc="Testing specifications"):
            try:
                test_result = self.test_specification(spec_file)
                results[spec_file.name] = test_result

                # Update summary statistics
                for compiler, per_encoding in test_result['summary'].items():
                    for encoding, success in per_encoding.items():
                        if success:
                            summary_stats['compiler_encoding_success_counts'][compiler][encoding] += 1
                    if any(per_encoding.values()):
                        summary_stats['compiler_success_counts'][compiler] += 1

                # Track feature support
                feature_name = self.extract_feature_name(spec_file.name)
                summary_stats['feature_support_matrix'][feature_name] = test_result['summary']

                # Track failed specs
                failed_compilers = [
                    compiler for compiler, per_encoding in test_result['summary'].items()
                    if not any(per_encoding.values())
                ]
                if failed_compilers:
                    summary_stats['failed_specs'].append({
                        'spec': spec_file.name,
                        'failed_compilers': failed_compilers
                    })

            except Exception as e:
                click.echo(f"Error testing {spec_file.name}: {str(e)}", err=True)
                results[spec_file.name] = {
                    'specification': str(spec_file),
                    'error': str(e),
                    'summary': {
                        compiler: {enc: False for enc in ENCODINGS}
                        for compiler in self.compilers
                    }
                }

        return {
            'results': results,
            'summary': summary_stats,
            'metadata': {
                'specs_directory': str(self.specs_dir),
                'output_directory': str(self.output_dir),
                'compilers_tested': list(self.compilers.keys()),
                'encodings_tested': list(ENCODINGS),
                'verification_level': VERIFICATION_LEVEL,
                'total_specifications': len(spec_files)
            }
        }

    def extract_feature_name(self, filename: str) -> str:
        """Extract feature name from filename (e.g., 'feature-boolean.asn1' -> 'boolean')."""
        if filename.startswith('feature-'):
            return filename[8:].replace('.asn1', '').replace('.asn', '')
        elif filename.startswith('combo-'):
            return filename[6:].replace('.asn1', '').replace('.asn', '')
        else:
            return filename.replace('.asn1', '').replace('.asn', '')

    def categorize_feature(self, filename: str) -> Tuple[str, str]:
        """Categorize a feature and extract the ASN.1 primitive type."""
        feature_name = self.extract_feature_name(filename)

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

    def save_results(self, results: Dict[str, Any], output_file: str):
        """Save test results to a JSON file."""
        with open(output_file, 'w') as f:
            json.dump(results, f, indent=2, sort_keys=True)
        click.echo(f"Results saved to {output_file}")

    def generate_csv_report(self, results: Dict[str, Any], csv_file: str):
        """Generate CSV report: one row per (compiler, spec, encoding).

        'Verified' says how much the Supported column is worth: 'build' means
        the generated code physically lacks the entry point when unsupported;
        'codegen' means the compiler resolves its codec at run time, so the
        build only proves the call type-checks.
        """
        with open(csv_file, 'w', newline='') as f:
            writer = csv.writer(f)

            writer.writerow([
                'ASN.1 Library',
                'Type of Feature',
                'ASN.1 primitive',
                'ASN.1 Specification File',
                'Encoding',
                'Supported',
                'Verified',
                'Failed Stage'
            ])

            for spec_name, spec_result in results['results'].items():
                feature_category, asn1_primitive = self.categorize_feature(spec_name)

                for compiler in self.compilers.keys():
                    verified = VERIFICATION_LEVEL.get(compiler, 'unknown')
                    per_encoding = (spec_result.get('compiler_results') or {}).get(compiler, {})

                    for encoding in ENCODINGS:
                        result = per_encoding.get(encoding) or {'success': False, 'stage': 'error'}
                        supported = bool(result.get('success'))
                        writer.writerow([
                            compiler,
                            feature_category,
                            asn1_primitive,
                            spec_name,
                            encoding,
                            supported,
                            verified,
                            '' if supported else result.get('stage', 'error')
                        ])

        click.echo(f"CSV report saved to {csv_file}")


@click.command()
@click.option('--specs-dir', default='asn1-specs',
              help='Directory containing ASN.1 specifications')
@click.option('--output-dir', default=None,
              help='Output directory for compiler artifacts (temporary if not specified)')
@click.option('--results-file', default='compiler_compatibility_results.json',
              help='Output file for test results')
@click.option('--csv-file', default='compiler_compatibility_matrix.csv',
              help='Output CSV file for compatibility matrix')
@click.option('--cleanup/--no-cleanup', default=True,
              help='Clean up temporary output directory after testing')
@click.option('--spec', default=None,
              help='Test a single specification by filename instead of the whole directory')
def main(specs_dir: str, output_dir: str, results_file: str, csv_file: str,
         cleanup: bool, spec: str):
    """Test ASN.1 compiler compatibility against feature specifications."""

    if not os.path.exists(specs_dir):
        click.echo(f"Error: Specifications directory not found: {specs_dir}", err=True)
        return 1

    # Initialize tester
    tester = ASN1CompilerTester(specs_dir, output_dir)
    temp_dir = output_dir is None

    if spec:
        spec_path = Path(specs_dir) / spec
        if not spec_path.exists():
            click.echo(f"Error: Specification not found: {spec_path}", err=True)
            return 1
        tester.discover_specifications = lambda: [spec_path]

    try:
        # Run all tests
        click.echo("Starting ASN.1 compiler compatibility testing...")
        results = tester.run_all_tests()

        # Save results
        tester.save_results(results, results_file)

        # Generate CSV report
        tester.generate_csv_report(results, csv_file)

        # Print summary
        summary = results['summary']
        click.echo("\n" + "="*60)
        click.echo("COMPILER COMPATIBILITY SUMMARY")
        click.echo("="*60)
        click.echo(f"Total specifications tested: {summary['total_specs']}")

        click.echo("\nCompiler Success Rates (any encoding):")
        for compiler in tester.compilers.keys():
            count = summary['compiler_success_counts'][compiler]
            percentage = (count / summary['total_specs']) * 100 if summary['total_specs'] > 0 else 0
            click.echo(f"  {compiler}: {count}/{summary['total_specs']} ({percentage:.1f}%)"
                       f"  [{VERIFICATION_LEVEL.get(compiler, 'unknown')}]")
            per_encoding = summary['compiler_encoding_success_counts'][compiler]
            breakdown = '  '.join(
                f"{enc}={per_encoding[enc]}" for enc in ENCODINGS
            )
            click.echo(f"      {breakdown}")

        if summary['failed_specs']:
            click.echo(f"\nSpecs with failures: {len(summary['failed_specs'])}")
            for failed in summary['failed_specs'][:5]:  # Show first 5
                click.echo(f"  {failed['spec']}: {', '.join(failed['failed_compilers'])}")
            if len(summary['failed_specs']) > 5:
                click.echo(f"  ... and {len(summary['failed_specs']) - 5} more")

        click.echo(f"\nDetailed results saved to: {results_file}")

    finally:
        # Cleanup temporary directory if needed
        if temp_dir and cleanup and tester.output_dir.exists():
            shutil.rmtree(tester.output_dir)
            click.echo(f"Cleaned up temporary directory: {tester.output_dir}")


if __name__ == '__main__':
    main()