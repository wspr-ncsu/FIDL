#!/usr/bin/env python3
"""
Protobuf Template Generator

Generates code from protobuf mustache templates using template data JSON files.
This is isolated from the ASN.1 template_creator.py and works specifically with protobuf templates.
"""

import json
import pathlib
import pystache
import argparse
import logging
from typing import List, Dict, Any, Set

# Configure logging
logging.basicConfig(level=logging.INFO, format='%(asctime)s - %(levelname)s - %(message)s')
logger = logging.getLogger(__name__)

# Protobuf compiler configuration
PROTOBUF_COMPILERS = {
    'protobuf_c': {'extension': '.c', 'encoding_types': ['protobuf']},
    'protobuf_cpp': {'extension': '.cpp', 'encoding_types': ['protobuf']},
    'protobuf_python': {'extension': '.py', 'encoding_types': ['protobuf']},
    'protobuf_prost': {'extension': '.rs', 'encoding_types': ['protobuf']},
    'protobuf_go': {'extension': '.go', 'encoding_types': ['protobuf']},
}


def load_json_data(data_file: pathlib.Path) -> Dict[str, Any]:
    """Load and validate JSON data from file."""
    try:
        with open(data_file, "r") as f:
            return json.load(f)
    except (json.JSONDecodeError, IOError) as e:
        logger.error(f"Error reading data file {data_file}: {e}")
        raise


def determine_compiler_from_filename(filename: str) -> str:
    """Determine compiler type from data file name."""
    for compiler in PROTOBUF_COMPILERS:
        if filename.startswith(f'{compiler}_'):
            return compiler
    
    raise ValueError(f"Unknown protobuf compiler type in file {filename}")


def get_output_config(compiler: str, structure_name: str) -> Dict[str, str]:
    """Get output configuration for a compiler."""
    config = PROTOBUF_COMPILERS.get(compiler, {})
    extension = config.get('extension', '.txt')
    
    return {
        'extension': extension,
        'compiler_dir': compiler,
        'filename': f"{compiler}_{structure_name}{extension}"
    }


def process_cmake_template(template_content: str, data_files: List[pathlib.Path],
                           output_dir_path: pathlib.Path, spec_path: pathlib.Path,
                           enabled_compilers: Set[str]) -> None:
    """Process CMakeLists template by collecting all structures."""
    logger.info("Processing CMakeLists template for protobuf")

    structures_dict = {}
    renderer = pystache.Renderer()

    for data_file in data_files:
        logger.debug(f"Processing data file for CMakeLists: {data_file}")

        json_data = load_json_data(data_file)
        json_data.update({
            "specification_full_path": str(spec_path.absolute()),
            "specification_directory": str(spec_path.parent.absolute()),
            "specification_file_name": str(spec_path.stem),
            "specification_file_name_with_extension": str(spec_path.name)
        })
        try:
            data_compiler = determine_compiler_from_filename(data_file.name)
        except ValueError:
            logger.debug(f"Skipping unknown compiler data file: {data_file.name}")
            continue

        structure_key = f"{json_data['structure_name']}_{json_data.get('specification_file_name', 'unknown')}"

        if structure_key not in structures_dict:
            struct_name = json_data['structure_name']
            structures_dict[structure_key] = {
                'structure_name': struct_name,
                'specification_file_name': json_data.get('specification_file_name', 'unknown'),
                'specification_file_name_with_extension': json_data.get('specification_file_name_with_extension', 'unknown'),
                'specification_full_path': json_data.get('specification_full_path', ''),
                'specification_directory': json_data.get('specification_directory', ''),
                'module_name': json_data.get('module_name', ''),
                'available_compilers': set(),
            }
        structures_dict[structure_key]['available_compilers'].add(data_compiler)

    structures = []
    for struct in structures_dict.values():
        available = struct.pop('available_compilers')
        struct['has_c'] = 'protobuf_c' in enabled_compilers and 'protobuf_c' in available
        struct['has_cpp'] = 'protobuf_cpp' in enabled_compilers and 'protobuf_cpp' in available
        struct['has_python'] = 'protobuf_python' in enabled_compilers and 'protobuf_python' in available
        struct['has_prost'] = 'protobuf_prost' in enabled_compilers and 'protobuf_prost' in available
        struct['has_go'] = 'protobuf_go' in enabled_compilers and 'protobuf_go' in available
        structures.append(struct)

    cmake_data = {
        'specification_full_path': str(spec_path.absolute()),
        'specification_directory': str(spec_path.parent.absolute()),
        'structures': structures
    }
    
    rendered = renderer.render(template_content, cmake_data)
    
    output_path = output_dir_path / "CMakeLists.txt"
    try:
        with open(output_path, "w") as f:
            f.write(rendered)
        logger.info(f"Generated CMakeLists.txt: {output_path}")
    except IOError as e:
        logger.error(f"Failed to write CMakeLists.txt: {e}")
        raise
    
    # Copy coordinator.c to the output directory
    import shutil
    coordinator_source = pathlib.Path(__file__).parent / "coordinator.c"
    coordinator_dest = output_dir_path / "coordinator.c"
    
    try:
        if coordinator_source.exists():
            shutil.copy2(coordinator_source, coordinator_dest)
            logger.info(f"Copied coordinator.c to: {coordinator_dest}")
        else:
            logger.warning(f"coordinator.c not found at: {coordinator_source}")
    except IOError as e:
        logger.error(f"Failed to copy coordinator.c: {e}")
        raise


def process_regular_template(template_content: str, data_file: pathlib.Path, 
                           output_dir_path: pathlib.Path, template_path: pathlib.Path) -> None:
    """Process a regular protobuf template with data from a JSON file."""
    logger.debug(f"Processing template {template_path.name} with data {data_file}")
    
    # Determine template compiler type
    template_name = template_path.stem  # e.g., "protobuf_c" from "protobuf_c.mustache"
    
    # Only process data files that match the template compiler type
    try:
        data_compiler = determine_compiler_from_filename(data_file.name)
        if template_name != data_compiler:
            logger.debug(f"Skipping {data_file.name} - doesn't match template {template_name}")
            return
    except ValueError:
        logger.debug(f"Skipping {data_file.name} - unknown compiler type")
        return
    
    renderer = pystache.Renderer()
    json_data = load_json_data(data_file)

    rendered = renderer.render(template_content, json_data)

    structure_name = json_data.get('structure_name', 'unknown')
    
    try:
        compiler = determine_compiler_from_filename(data_file.name)
        output_config = get_output_config(compiler, structure_name)
    except ValueError:
        output_config = {
            'extension': '.txt',
            'compiler_dir': template_name,
            'filename': f"{template_name}_{structure_name}.txt"
        }

    compiler_output_dir = output_dir_path / output_config['compiler_dir']
    compiler_output_dir.mkdir(parents=True, exist_ok=True)
    
    output_path = compiler_output_dir / output_config['filename']
    
    try:
        with open(output_path, "w") as f:
            f.write(rendered)
        logger.info(f"Generated: {output_path}")
    except IOError as e:
        logger.error(f"Failed to write {output_path}: {e}")
        raise


def collect_data_files(data_path: pathlib.Path) -> List[pathlib.Path]:
    """Collect JSON data files from path (file or directory)."""
    if data_path.is_dir():
        data_files = list(data_path.glob("*.json"))
        if not data_files:
            raise ValueError(f"No JSON data files found in {data_path}")
        return data_files
    else:
        return [data_path]


def main():
    """Main function for protobuf template generator."""
    parser = argparse.ArgumentParser(
        description='Generate code from protobuf mustache templates'
    )
    parser.add_argument(
        '--template', 
        type=pathlib.Path, 
        required=True,
        help='Path to the mustache template file'
    )
    parser.add_argument(
        '--data', 
        type=pathlib.Path, 
        required=True,
        help='Path to JSON data file or directory containing JSON files'
    )
    parser.add_argument(
        '--output-dir', 
        type=pathlib.Path, 
        required=True,
        help='Output directory for generated files'
    )
    parser.add_argument(
        '--spec-path', 
        type=pathlib.Path,
        help='Path to protobuf specification file (.proto) - required for CMakeLists template'
    )
    parser.add_argument(
        '--enabled-compilers',
        default='',
        help='Comma-separated compilers enabled for this build run'
    )
    parser.add_argument(
        '--verbose', '-v', 
        action='store_true',
        help='Enable verbose logging'
    )
    
    args = parser.parse_args()
    
    if args.verbose:
        logging.getLogger().setLevel(logging.DEBUG)
    
    # Validate inputs
    if not args.template.exists():
        logger.error(f"Template file not found: {args.template}")
        return 1
    
    if not args.data.exists():
        logger.error(f"Data path not found: {args.data}")
        return 1
    
    # Create output directory
    args.output_dir.mkdir(parents=True, exist_ok=True)

    # Load template content
    try:
        with open(args.template, "r") as f:
            template_content = f.read()
    except IOError as e:
        logger.error(f"Failed to read template {args.template}: {e}")
        return 1

    # Process template based on type
    if args.template.name == "CMakeLists.mustache":
        if not args.spec_path:
            logger.error("--spec-path is required for CMakeLists template")
            return 1
        
        if not args.spec_path.exists():
            logger.error(f"Spec file not found: {args.spec_path}")
            return 1

        enabled_compilers: Set[str]
        if args.enabled_compilers.strip():
            enabled_compilers = {
                c.strip() for c in args.enabled_compilers.split(",") if c.strip()
            }
        else:
            enabled_compilers = set(PROTOBUF_COMPILERS.keys())

        unknown = enabled_compilers - set(PROTOBUF_COMPILERS.keys())
        if unknown:
            logger.warning(f"Ignoring unknown enabled compilers: {sorted(unknown)}")
        enabled_compilers &= set(PROTOBUF_COMPILERS.keys())

        try:
            data_files = collect_data_files(args.data)
            process_cmake_template(
                template_content, data_files, args.output_dir, args.spec_path, enabled_compilers
            )
        except Exception as e:
            logger.error(f"Failed to process CMakeLists template: {e}")
            return 1
    else:
        try:
            data_files = collect_data_files(args.data)
            
            processed_files = set()
            for data_file in data_files:
                file_key = f"{args.template.name}_{data_file.name}"
                if file_key not in processed_files:
                    process_regular_template(template_content, data_file, args.output_dir, args.template)
                    processed_files.add(file_key)
                else:
                    logger.debug(f"Skipping duplicate: {file_key}")
                    
        except Exception as e:
            logger.error(f"Failed to process template: {e}")
            return 1
    
    logger.info("Template processing completed successfully")
    return 0


if __name__ == "__main__":
    exit(main())
