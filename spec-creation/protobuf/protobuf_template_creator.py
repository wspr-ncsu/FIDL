#!/usr/bin/env python3
"""
Protobuf Template Creator

Parses .proto files using protoc's FileDescriptorSet and generates template data
JSON files for use with mustache templates. This is the protobuf equivalent to
the ASN.1 spec_analyzer.py.

This uses protoc to generate a binary FileDescriptorSet, then parses it with the
protobuf Python library. This correctly handles nested messages, imports, maps,
oneof, qualified types, and all proto3 features.
"""

import json
import pathlib
import re
import subprocess
import tempfile
import argparse
import logging
from typing import List, Dict, Any, Optional

# Configure logging
logging.basicConfig(level=logging.INFO, format='%(asctime)s - %(levelname)s - %(message)s')
logger = logging.getLogger(__name__)

# Constants
PROTOBUF_COMPILERS = {
    'protobuf_c': {'extension': '.c', 'encoding_types': ['protobuf']},
    'protobuf_cpp': {'extension': '.cpp', 'encoding_types': ['protobuf']},
    'protobuf_python': {'extension': '.py', 'encoding_types': ['protobuf']},
    'protobuf_prost': {'extension': '.rs', 'encoding_types': ['protobuf']},
    'protobuf_go': {'extension': '.go', 'encoding_types': ['protobuf']},
}
ENCODING_TYPE = 'protobuf'

# Protobuf field type number to name mapping (from descriptor.proto FieldDescriptorProto.Type)
PROTO_TYPE_MAP = {
    1: 'double',
    2: 'float',
    3: 'int64',
    4: 'uint64',
    5: 'int32',
    6: 'fixed64',
    7: 'fixed32',
    8: 'bool',
    9: 'string',
    10: 'group',
    11: 'message',
    12: 'bytes',
    13: 'uint32',
    14: 'enum',
    15: 'sfixed32',
    16: 'sfixed64',
    17: 'sint32',
    18: 'sint64',
}

# Protobuf field label mapping (from descriptor.proto FieldDescriptorProto.Label)
PROTO_LABEL_MAP = {
    1: 'optional',
    2: 'required',
    3: 'repeated',
}


def get_protobuf_default_value(field_type: str) -> str:
    """Get default value for a protobuf field type."""
    defaults = {
        'string': '""',
        'int32': '0',
        'int64': '0',
        'uint32': '0',
        'uint64': '0',
        'sint32': '0',
        'sint64': '0',
        'fixed32': '0',
        'fixed64': '0',
        'sfixed32': '0',
        'sfixed64': '0',
        'float': '0.0',
        'double': '0.0',
        'bool': 'false',
        'bytes': '""',
        'message': 'NULL',
        'enum': '0',
        'group': 'NULL',
    }
    return defaults.get(field_type, '""')


def camel_to_snake(name: str) -> str:
    """Convert CamelCase to snake_case."""
    result = re.sub(r'([A-Z]+)([A-Z][a-z])', r'\1_\2', name)
    result = re.sub(r'([a-z0-9])([A-Z])', r'\1_\2', result)
    return result.lower()


def pbc_func_name(name: str) -> str:
    # protobuf-c treats `_` in a message name as a component boundary (emits __),
    # and within each segment keeps runs of uppercase together — inserting `_`
    # only at lower/digit → upper transitions. So `CUserAccount_GetX_Req` becomes
    # `cuser_account__get_x__req`, not `c_user_account_get_x_req`.
    segments = [re.sub(r'([a-z0-9])([A-Z])', r'\1_\2', p).lower()
                for p in name.split('_')]
    return '__'.join(segments)


def pbc_type_name(name: str) -> str:
    # protobuf-c strips underscores from the message name for the C typedef,
    # leaving CamelCase concatenated: `CUserAccount_GetX_Req` -> `CUserAccountGetXReq`.
    return name.replace('_', '')


def to_prost_upper_camel(name: str) -> str:
    """Match prost-build (heck 0.5) UpperCamelCase conversion.

    Implements heck's word-boundary rules:
    - Underscores are word separators (removed).
    - Within a segment, mode tracks the case of the last cased character
      (boundary / lower / upper); digits keep the current mode.
    - Rule 1: mode becomes lower and next char is uppercase → split after current.
    - Rule 2: mode is upper, current is uppercase, next is lowercase → split before current.
    Each word is capitalized (first char upper, rest lower).

    e.g. ChromeOSAppListLaunchEventProto -> ChromeOsAppListLaunchEventProto,
         ICCA2B0Lut16 -> Icca2b0Lut16, Color4Shader -> Color4Shader,
         CEcon_getInventory_request -> CEconGetInventoryRequest.
    """
    if not name:
        return name
    words: List[str] = []
    for segment in name.split('_'):
        if not segment:
            continue
        n = len(segment)
        init = 0
        # mode: 'b'=boundary, 'l'=lower, 'u'=upper
        mode = 'b'
        for i in range(n - 1):
            c, nxt = segment[i], segment[i + 1]
            if c.islower():
                next_mode = 'l'
            elif c.isupper():
                next_mode = 'u'
            else:
                next_mode = mode  # digit keeps current mode
            # Rule 1: lowercase/digit mode followed by an uppercase char → split after c
            if next_mode == 'l' and nxt.isupper():
                words.append(segment[init:i + 1])
                init = i + 1
                mode = 'b'
            # Rule 2: upper run, current is uppercase, next is lowercase → split before c
            elif mode == 'u' and c.isupper() and nxt.islower():
                if init < i:
                    words.append(segment[init:i])
                init = i
                mode = 'b'
            else:
                mode = next_mode
        words.append(segment[init:])
    result = ''.join(w[0].upper() + w[1:].lower() for w in words if w)
    # Mirror prost-build sanitize_identifier: keywords that can't use r# get _ suffix,
    # and names starting with a digit get _ prefix.
    _PROST_SUFFIX_KW = frozenset({"_", "super", "self", "Self", "extern", "crate"})
    if result in _PROST_SUFFIX_KW:
        return result + '_'
    if result and result[0].isdigit():
        return '_' + result
    return result


def to_go_type_name(name: str) -> str:
    """Approximate protoc-gen-go type-name mapping for message identifiers.

    Keeps underscores as segment separators, uppercases segment starts, and
    uppercases letters that follow digits (e.g., Mat2x4 -> Mat2X4).
    """
    def normalize_segment(segment: str) -> str:
        if not segment:
            return segment
        out: List[str] = []
        capitalize_next = True
        for ch in segment:
            if capitalize_next and ch.isalpha():
                out.append(ch.upper())
            else:
                out.append(ch)
            capitalize_next = ch.isdigit()
        return ''.join(out)

    segments = name.split('_')
    return '_'.join(normalize_segment(seg) for seg in segments)


def get_protobuf_encoding_functions(structure_name: str, module_name: str, compiler: str,
                                    parent_prefix: str = "",
                                    go_import_path: str = "example.com/idldiff/gen") -> Dict[str, str]:
    """Generate protobuf encoding/decoding functions for different compilers."""

    if compiler == 'protobuf_c':
        # For protobuf-c, the naming convention is:
        # Type: Package__MessageName (e.g., Simple__SimpleMessage)
        # Functions: package__message_name__* (e.g., simple__simple_message__pack)
        # For nested messages (e.g., Outer.DeepNested):
        # Type: Package__Outer__DeepNested
        # Functions: package__outer__deep_nested__*

        snake_case_message = pbc_func_name(structure_name)
        func_prefix = f"{module_name.lower()}__{snake_case_message}"

        package_parts = module_name.split('_')
        package_capitalized = ''.join(p.capitalize() for p in package_parts)
        type_name = f"{package_capitalized}__{pbc_type_name(structure_name)}"

        if parent_prefix:
            parent_parts = parent_prefix.split(".")
            parent_type = "__".join(pbc_type_name(p) for p in parent_parts)
            parent_func = "__".join(pbc_func_name(p) for p in parent_parts)
            type_name = f"{package_capitalized}__{parent_type}__{pbc_type_name(structure_name)}"
            func_prefix = f"{module_name.lower()}__{parent_func}__{snake_case_message}"

        return {
            'protobuf_c_type_name': type_name,
            'protobuf_c_func_prefix': func_prefix,
            'encoding_function': f"{func_prefix}__unpack(NULL, *payload_len, payload_data)",
            'decoding_function': f"{func_prefix}__pack(decoded, payload_data)",
            'oracle_decode': f"{func_prefix}__free_unpacked(new_decoded, NULL)",
            'oracle_encode': f"{func_prefix}__free_unpacked(decoded, NULL)",
            'bit_to_byte': ""
        }
    elif compiler == 'protobuf_cpp':
        # For C++, nested messages use Parent::Nested syntax
        # e.g., feature_nested::Outer::DeepNested
        if parent_prefix:
            parent_path = "::".join(parent_prefix.split("."))
            cpp_qualified_name = f"{module_name}::{parent_path}::{structure_name}"
        else:
            cpp_qualified_name = f"{module_name}::{structure_name}"
        return {
            'cpp_qualified_name': cpp_qualified_name,
            'encoding_function': f"decoded->ParseFromArray(payload_data, *payload_len)",
            'decoding_function': f"decoded->SerializeToArray(payload_data, SHMEM_BUF_LEN)",
            'oracle_decode': f"delete new_decoded",
            'oracle_encode': f"delete decoded",
            'bit_to_byte': ""
        }
    elif compiler == 'protobuf_python':
        return {
            'encoding_function': f"decoded.ParseFromString(payload_data[:payload_len[0]])",
            'decoding_function': f"decoded.SerializeToString()",
            'oracle_decode': f"# Python garbage collection handles cleanup",
            'oracle_encode': f"# Python garbage collection handles cleanup",
            'bit_to_byte': ""
        }
    elif compiler == 'protobuf_prost':
        # prost-build normalizes names via heck (UpperCamelCase) — acronyms like
        # DOM/OS/IO collapse to Dom/Os/Io. The generated Rust code uses those,
        # so type references in our .rs wrapper must match. Filenames/CMake
        # targets keep the original name to stay consistent with other
        # compilers.
        prost_type = to_prost_upper_camel(structure_name)
        if parent_prefix:
            parent_modules = "::".join(camel_to_snake(p) for p in parent_prefix.split("."))
            prost_use_path = f"proto::{parent_modules}::{prost_type}"
        else:
            prost_use_path = f"proto::{prost_type}"
        return {
            'prost_type_name': prost_type,
            'prost_use_path': prost_use_path,
            'encoding_function': f"{prost_type}::decode",
            'decoding_function': f"{prost_type}::encode",
            'oracle_decode': "",
            'oracle_encode': "",
            'bit_to_byte': ""
        }
    elif compiler == 'protobuf_go':
        # For Go (google.golang.org/protobuf), generated types live in the "gen" package.
        # Import path is provided by the build script and is spec-scoped to avoid
        # cross-spec package collisions in a shared output root.
        #
        # Nested messages use Go's flattened naming: Outer_Inner_Leaf.
        # Also apply protoc-gen-go-compatible identifier normalization
        # (e.g. Mat2x4 -> Mat2X4).
        if parent_prefix:
            parent_go = '_'.join(
                to_go_type_name(part) for part in parent_prefix.split('.')
            )
            go_type_name = f"{parent_go}_{to_go_type_name(structure_name)}"
        else:
            go_type_name = to_go_type_name(structure_name)
        return {
            'go_import_path': go_import_path,
            'go_type_name': go_type_name,
            'encoding_function': f"proto.Unmarshal(payloadData, decoded)",
            'decoding_function': f"proto.Marshal(decoded)",
            'oracle_decode': "",
            'oracle_encode': "",
            'bit_to_byte': ""
        }
    else:
        raise ValueError(f"Unknown protobuf compiler: {compiler}")


def run_protoc_descriptor(proto_file_path: pathlib.Path) -> Optional[bytes]:
    """Run protoc to generate a FileDescriptorSet binary for the given .proto file.

    Returns the raw bytes of the descriptor set, or None on failure.
    """
    with tempfile.NamedTemporaryFile(suffix='.pb', delete=False) as tmp:
        descriptor_path = tmp.name

    try:
        abs_proto = proto_file_path.absolute()
        cmd = [
            'protoc',
            f'--proto_path={abs_proto.parent}',
            f'--descriptor_set_out={descriptor_path}',
            '--include_source_info',
            str(abs_proto.name),
        ]
        logger.debug(f"Running protoc: {' '.join(cmd)}")
        try:
            result = subprocess.run(
                cmd,
                capture_output=True,
                text=True,
                cwd=str(abs_proto.parent),
            )
        except FileNotFoundError:
            logger.error("protoc not found. Please install the protobuf compiler.")
            return None
        if result.returncode != 0:
            logger.error(f"protoc failed: {result.stderr}")
            return None

        with open(descriptor_path, 'rb') as f:
            return f.read()
    finally:
        pathlib.Path(descriptor_path).unlink(missing_ok=True)


def parse_protobuf_file(proto_file_path: pathlib.Path) -> List[Dict[str, Any]]:
    """Parse a .proto file using protoc's FileDescriptorSet.

    Requires protoc to be installed and available on PATH.
    """
    logger.info(f"Parsing protobuf file: {proto_file_path}")

    descriptor_bytes = run_protoc_descriptor(proto_file_path)
    if descriptor_bytes is None:
        logger.error("protoc failed or is not available. protoc is required.")
        return []

    return _parse_from_descriptor(descriptor_bytes, proto_file_path)


def _parse_from_descriptor(descriptor_bytes: bytes, proto_file_path: pathlib.Path) -> List[Dict[str, Any]]:
    """Parse messages from a protoc-generated FileDescriptorSet."""
    from google.protobuf import descriptor_pb2

    file_descriptor_set = descriptor_pb2.FileDescriptorSet()
    file_descriptor_set.ParseFromString(descriptor_bytes)

    messages = []

    for file_descriptor in file_descriptor_set.file:
        package_name = file_descriptor.package if file_descriptor.package else "default"
        logger.debug(f"Processing file descriptor, package: {package_name}")

        def _process_message(msg_descriptor, parent_prefix=""):
            """Recursively process message descriptors, including nested messages."""
            message_name = msg_descriptor.name
            full_prefix = f"{parent_prefix}{message_name}" if not parent_prefix else f"{parent_prefix}.{message_name}"
            fields = []
            oneof_fields = {}  # Track oneof groupings

            # Build oneof name map
            for idx, oneof_desc in enumerate(msg_descriptor.oneof_decl):
                oneof_fields[idx] = oneof_desc.name

            # Pre-build map entry lookup for O(1) access instead of O(n) per field
            map_entries = {}
            for nested in msg_descriptor.nested_type:
                if nested.options and nested.options.map_entry:
                    full_entry_name = f"{package_name}.{full_prefix}.{nested.name}"
                    entry_info = {}
                    for entry_field in nested.field:
                        if entry_field.name == 'key':
                            entry_info['map_key_type'] = PROTO_TYPE_MAP.get(entry_field.type, 'unknown')
                        elif entry_field.name == 'value':
                            entry_info['map_value_type'] = PROTO_TYPE_MAP.get(entry_field.type, 'unknown')
                    map_entries[full_entry_name] = entry_info

            for field in msg_descriptor.field:
                type_name = PROTO_TYPE_MAP.get(field.type, 'unknown')
                label = PROTO_LABEL_MAP.get(field.label, 'optional')

                field_info = {
                    'name': field.name,
                    'type': type_name,
                    'number': field.number,
                    'value': get_protobuf_default_value(type_name),
                    'label': label,
                }

                # Add type name for message/enum references
                if field.type_name:
                    field_info['type_name'] = field.type_name.lstrip('.')

                # Track oneof membership
                if field.HasField('oneof_index'):
                    oneof_name = oneof_fields.get(field.oneof_index, '')
                    field_info['oneof_group'] = oneof_name

                # Mark map fields using pre-built lookup
                if label == 'repeated' and type_name == 'message' and field.type_name:
                    normalized_type = field.type_name.lstrip('.')
                    if normalized_type in map_entries:
                        field_info['is_map'] = True
                        field_info.update(map_entries[normalized_type])

                fields.append(field_info)

            messages.append({
                'name': message_name,
                'fields': fields,
                'package': package_name,
                'parent_prefix': parent_prefix,
                'is_nested': bool(parent_prefix),
            })

            # Process nested messages (skip map entry types)
            for nested in msg_descriptor.nested_type:
                if not (nested.options and nested.options.map_entry):
                    _process_message(nested, full_prefix)

        for msg_descriptor in file_descriptor.message_type:
            _process_message(msg_descriptor)

    logger.info(f"Found {len(messages)} messages in {proto_file_path} (via protoc descriptor)")
    return messages


def create_template_data(message: Dict[str, Any], proto_file_path: pathlib.Path, compiler: str,
                         go_import_path: str = "example.com/idldiff/gen") -> Dict[str, Any]:
    """Create template data for a specific message and compiler."""
    message_name = message['name']
    package_name = message['package']
    fields = message['fields']
    parent_prefix = message.get('parent_prefix', '')

    encoding_functions = get_protobuf_encoding_functions(
        message_name, package_name, compiler, parent_prefix, go_import_path
    )

    return {
        'structure_name': message_name,
        'encoding_type': ENCODING_TYPE,
        'specification_full_path': str(proto_file_path.absolute()),
        'specification_directory': str(proto_file_path.parent.absolute()),
        'specification_file_name': proto_file_path.stem,
        'specification_file_name_with_extension': proto_file_path.name,
        'module_name': package_name,
        'fields': fields,
        **encoding_functions
    }


def save_template_data(template_data: Dict[str, Any], output_dir: pathlib.Path,
                      compiler: str, message_name: str) -> pathlib.Path:
    """Save template data to JSON file."""
    output_filename = f"{compiler}_{message_name}.json"
    output_path = output_dir / output_filename

    try:
        with open(output_path, 'w') as f:
            json.dump(template_data, f, indent=2)
        logger.info(f"Generated: {output_path}")
        return output_path
    except IOError as e:
        logger.error(f"Failed to write {output_path}: {e}")
        raise


def main():
    """Main function for protobuf template creator."""
    parser = argparse.ArgumentParser(
        description='Generate protobuf template data from .proto files'
    )
    parser.add_argument(
        '--proto-file',
        type=pathlib.Path,
        required=True,
        help='Path to the .proto file'
    )
    parser.add_argument(
        '--output-dir',
        type=pathlib.Path,
        required=True,
        help='Output directory for generated files'
    )
    parser.add_argument(
        '--go-import-path',
        default='example.com/idldiff/gen',
        help='Go import path used by generated protobuf_go coordinators'
    )
    parser.add_argument(
        '--verbose', '-v',
        action='store_true',
        help='Enable verbose logging'
    )

    args = parser.parse_args()

    if args.verbose:
        logging.getLogger().setLevel(logging.DEBUG)

    # Validate input
    if not args.proto_file.exists():
        logger.error(f"Proto file not found: {args.proto_file}")
        return 1

    # Create output directory
    args.output_dir.mkdir(parents=True, exist_ok=True)

    # Parse protobuf file
    messages = parse_protobuf_file(args.proto_file)

    if not messages:
        logger.error(f"No messages found in {args.proto_file}")
        return 1

    # Generate template data for each message and compiler
    generated_files = []
    for message in messages:
        message_name = message['name']
        logger.info(f"Processing message: {message_name}")

        for compiler in PROTOBUF_COMPILERS:
            # protobuf-c only emits __init (not __pack/__unpack) for truly nested
            # messages, so they can't be used as standalone fuzz targets.
            if compiler == 'protobuf_c' and message.get('is_nested'):
                logger.debug(f"Skipping nested message {message_name} for protobuf_c")
                continue
            try:
                template_data = create_template_data(
                    message, args.proto_file, compiler, args.go_import_path
                )
                output_path = save_template_data(template_data, args.output_dir, compiler, message_name)
                generated_files.append(output_path)
            except Exception as e:
                logger.error(f"Failed to process {message_name} for {compiler}: {e}")
                return 1

    logger.info(f"Successfully generated {len(generated_files)} template data files")
    return 0


if __name__ == "__main__":
    exit(main())
