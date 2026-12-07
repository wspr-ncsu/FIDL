import json
import os
import re
import sys

import click
from pycrate_asn1c.asnproc import *

# Global mapping to store known enumerated types and their values
KNOWN_ENUM_TYPES = {}


def convert_to_snake_case(name):
    # Only insert underscore before an uppercase letter that follows a lowercase letter or digit
    result = re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", name)
    return result.lower()


def get_default_value_for_type(field_obj, structure_name=None):
    """Generate a default value based on the ASN.1 field type."""
    field_type = getattr(field_obj, "_type", "Unknown")

    # Handle enumerated types by getting the first enum value
    if field_type in ["ENUM", "ENUMERATED"]:
        # Try multiple ways to get enum values
        enum_values = None

        # Method 1: Check _cont._namedval
        if hasattr(field_obj, "_cont") and hasattr(field_obj._cont, "_namedval"):
            enum_values = field_obj._cont._namedval

        # Method 2: Check _cont._val (alternative structure)
        elif hasattr(field_obj, "_cont") and hasattr(field_obj._cont, "_val"):
            if isinstance(field_obj._cont._val, dict):
                enum_values = field_obj._cont._val

        # Method 3: Check if _cont is a dict directly
        elif hasattr(field_obj, "_cont") and isinstance(field_obj._cont, dict):
            enum_values = field_obj._cont

        # Method 4: Check _val directly
        elif hasattr(field_obj, "_val") and isinstance(field_obj._val, dict):
            enum_values = field_obj._val

        if enum_values and len(enum_values) > 0:
            # Get the first enum value
            first_enum_name = list(enum_values.keys())[0]
            # Format as C enum: StructureName_enumvalue
            if structure_name:
                return f"{structure_name}_{first_enum_name}"
            else:
                # For standalone enums, try to get the type name
                type_name = getattr(field_obj, "_name", None)
                if type_name:
                    return f"{type_name}_{first_enum_name}"
                else:
                    return first_enum_name

        # Print debug info for troubleshooting
        print(
            f"  DEBUG: Enum field has no named values. _cont: {getattr(field_obj, '_cont', 'None')}"
        )
        return "0"  # Fallback for enums without named values

    # Map ASN.1 types to default values
    type_defaults = {
        "BOOL": "1",
        "BOOLEAN": "1",
        "INT": "123",
        "INTEGER": "123",
        "REAL": "3.14159",
        "FLOAT": "3.14159",
        "DOUBLE": "3.14159",
        "ENUM": "0",
        "ENUMERATED": "0",
        "BIT_STR": '"1010"',
        "BIT_STRING": '"1010"',
        "OCT_STR": '"Hello"',
        "OCTET STRING": '"Hello"',
        "UTF8_STR": '"Hello"',
        "UTF8String": '"Hello"',
        "IA5_STR": '"Hello"',
        "IA5String": '"Hello"',
        "PRINT_STR": '"Hello"',
        "PrintableString": '"Hello"',
        "VIS_STR": '"Hello"',
        "VisibleString": '"Hello"',
        "NUM_STR": '"123"',
        "NumericString": '"123"',
        "NULL": "NULL",
    }

    default_value = type_defaults.get(field_type, "456")  # Default fallback

    return default_value


def is_string_type(field_obj):
    """Check if the field is a string type that needs .buf and .size fields."""
    field_type = getattr(field_obj, "_type", "Unknown")
    string_types = [
        "OCT_STR",
        "OCTET_STRING",
        "UTF8_STR",
        "UTF8String",
        "IA5_STR",
        "IA5String",
        "PRINT_STR",
        "PrintableString",
        "VIS_STR",
        "VisibleString",
        "NUM_STR",
        "NumericString",
        "BIT_STR",
        "BIT_STRING",
    ]
    return field_type in string_types


def get_string_length(default_value):
    """Calculate the length of a string value, removing quotes if present."""
    if default_value.startswith('"') and default_value.endswith('"'):
        return str(len(default_value) - 2)  # Remove quotes and get length
    return str(len(default_value))


def get_field_name_with_buffer(field_name, field_obj):
    """Generate appropriate field name, adding .buf for string types if needed."""
    field_type = getattr(field_obj, "_type", "Unknown")

    # String types that typically use .buf in C implementations
    string_types = [
        "OCT_STR",
        "OCTET_STRING",
        "UTF8_STR",
        "UTF8String",
        "IA5_STR",
        "IA5String",
        "PRINT_STR",
        "PrintableString",
        "VIS_STR",
        "VisibleString",
    ]

    if field_type in string_types:
        return f"{field_name}->buf"
    else:
        return field_name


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


def generate_json_for_structure(
    structure_name, structure_type, fields_data, encoding_type, spec_file, module_name
):
    """Generate JSON structure for a given ASN.1 structure."""
    json_data = {
        "structure_name": structure_name.replace("-", "_"),
        "type": structure_type,
        "original_structure_name": structure_name,
        "title_case_structure_name": to_rust_title_case(structure_name),
        "encoding_type": encoding_type,
        "specification_full_path": spec_file,
        "fields": fields_data,
    }

    json_data["module_name"] = convert_to_snake_case(module_name)

    return json_data


def generate_encoding_json_file(
    structure_name,
    structure_type,
    fields_data,
    encoding_type,
    spec_file,
    output_dir,
    module_name,
):
    """Generate and write a JSON file for a specific encoding type."""
    json_data = generate_json_for_structure(
        structure_name,
        structure_type,
        fields_data,
        encoding_type,
        str(spec_file),
        module_name,
    )
    filename = os.path.join(
        output_dir, f"{structure_name.lower()}_{encoding_type}.json"
    )

    with open(filename, "w") as f:
        json.dump(json_data, f, indent="\t")
    print(f"Generated: {filename}")


def analyze_structure(struct_obj, struct_name, output_dir, spec_file, module_name):
    """Analyze a single ASN.1 structure and generate JSON files."""
    print(f"Found structure: {struct_name}")
    print(f"Type: {struct_obj._type}")

    # if not hasattr(struct_obj, '_cont') or not struct_obj._cont:
    # 	print(f"  No content found for {struct_name}")
    # 	return

    # Handle parameterized types
    if hasattr(struct_obj, "_param") and struct_obj._param:
        # Find existing asn_DEF definitions for asn1c.
        print("test")

    # Handle different structure types
    if struct_obj._type == "ENUMERATED":
        # Handle standalone enumerated types
        if hasattr(struct_obj, "_cont") and hasattr(struct_obj._cont, "_dict"):
            # Get the first enum value
            enum_values = struct_obj._cont._dict
            if enum_values:
                first_enum_name = list(enum_values.keys())[0]
                enum_value = f"{struct_name}_{first_enum_name}"
                print(f"  Standalone enum value: {enum_value}")

                # Generate JSON files for all encoding types
                fields_data = [{"field": "value", "value": enum_value}]
                for encoding in ["uper", "der", "aper", "oer", "jer", "xer"]:
                    generate_encoding_json_file(
                        struct_name,
                        struct_obj._type,
                        fields_data,
                        encoding,
                        spec_file,
                        output_dir,
                        module_name,
                    )

                return
        else:
            print(f"  No enum values found for {struct_name}")
            return

    elif struct_obj._type == "SEQUENCE OF":
        # Handle SEQUENCE OF types - these are arrays of elements
        if hasattr(struct_obj, "_cont") and hasattr(struct_obj._cont, "_typeref"):
            element_type_ref = struct_obj._cont._typeref
            print(f"  SEQUENCE OF element type: {element_type_ref}")

            # Get the element type from cache
            if (
                hasattr(struct_obj._cont, "_cache")
                and "cont" in struct_obj._cont._cache
            ):
                element_fields = struct_obj._cont._cache["cont"]
                if element_fields and hasattr(element_fields, "items"):
                    print(f"  Element fields: {list(element_fields.keys())}")

                    # Process fields of the element type
                    fields = []
                    for field_name, field_obj in element_fields.items():
                        if field_obj is None:
                            continue

                        field_type = getattr(field_obj, "_type", "Unknown")
                        print(
                            f"    Processing element field: {field_name} (type: {field_type})"
                        )

                        # Handle enumerated fields
                        if field_type in ["ENUM", "ENUMERATED"]:
                            enum_value = get_enum_value_for_field(field_obj, field_name)
                            fields.append({"field": field_name, "value": enum_value})
                            continue

                        # Handle string types that need both .buf and .size
                        if field_type in [
                            "IA5_STR",
                            "IA5String",
                            "UTF8_STR",
                            "UTF8String",
                            "OCT_STR",
                            "OCTET STRING",
                            "PRINT_STR",
                            "PrintableString",
                            "BIT_STR",
                            "BIT_STRING",
                        ]:
                            default_value = get_default_value_for_type(
                                field_obj, struct_name
                            )
                            if default_value.startswith('"') and default_value.endswith(
                                '"'
                            ):
                                string_content = default_value[1:-1]
                                size_value = len(string_content)
                            else:
                                size_value = len(default_value)

                            fields.append(
                                {"field": f"{field_name}->buf", "value": default_value}
                            )
                            fields.append(
                                {
                                    "field": f"{field_name}->size",
                                    "value": str(size_value),
                                }
                            )
                            continue

                        # Handle other field types normally
                        default_value = get_default_value_for_type(
                            field_obj, struct_name
                        )
                        fields.append(
                            {"field": "->" + field_name, "value": default_value}
                        )

                    if fields:
                        # For SEQUENCE OF, the fields represent the structure of array elements
                        # Generate JSON files for all encoding types
                        for encoding in ["uper", "der", "aper", "oer", "jer", "xer"]:
                            generate_encoding_json_file(
                                struct_name,
                                struct_obj._type,
                                fields,
                                encoding,
                                spec_file,
                                output_dir,
                                module_name,
                            )

                        return
                else:
                    print(f"  No valid element fields found for {struct_name}")
                    # Generate a fallback for SEQUENCE OF types
                    fields_data = [{"field": "example", "value": "placeholder"}]

                    # Generate JSON files for all encoding types
                    for encoding in ["uper", "der", "aper", "oer", "jer", "xer"]:
                        generate_encoding_json_file(
                            struct_name,
                            struct_obj._type,
                            fields_data,
                            encoding,
                            spec_file,
                            output_dir,
                            module_name,
                        )

                    return
            else:
                print(f"  No cache entry found for SEQUENCE OF {struct_name}")
                # Generate a fallback for SEQUENCE OF types
                fields_data = [{"field": "example", "value": "placeholder"}]

                # Generate JSON files for all encoding types
                for encoding in ["uper", "der", "aper", "oer", "jer", "xer"]:
                    generate_encoding_json_file(
                        struct_name,
                        struct_obj._type,
                        fields_data,
                        encoding,
                        spec_file,
                        output_dir,
                        module_name,
                    )

                return

        print(f"  No processable element type found for SEQUENCE OF {struct_name}")
        return

    # For non-enumerated types, process fields normally
    fields = []

    # Different structures store fields differently
    # Check if _cont has _dict (ASN1Dict structure) - this is the most common case
    if hasattr(struct_obj._cont, "_dict"):
        struct_fields = struct_obj._cont._dict
        print(f"  Processing {len(struct_fields)} fields from _dict")
    elif hasattr(struct_obj._cont, "_namedval"):
        # SEQUENCE/CHOICE with named values
        struct_fields = struct_obj._cont._namedval
        print(f"  Processing {len(struct_fields)} named fields")
    elif hasattr(struct_obj._cont, "_val"):
        # Handle alternative field storage
        if isinstance(struct_obj._cont._val, dict):
            struct_fields = struct_obj._cont._val
            print(f"  Processing {len(struct_fields)} _val fields")
        else:
            struct_fields = {}
            print("  No processable fields found")
    else:
        struct_fields = {}
        print(f"  No fields found for {struct_name}")

    # Process each field
    for field_name, field_obj in struct_fields.items():
        if field_obj is None:
            continue

        field_type = getattr(field_obj, "_type", "Unknown")
        print(f"  Processing field: {field_name} (type: {field_type})")

        # Handle enumerated fields by looking up their definition
        if field_type in ["ENUM", "ENUMERATED"]:
            enum_value = get_enum_value_for_field(field_obj, field_name)
            fields.append({"field": field_name, "value": enum_value})
            print(f"  Field: {field_name} -> {enum_value} (type: {field_type})")
            continue

        # Handle string types that need both .buf and .size
        if field_type in [
            "IA5_STR",
            "IA5String",
            "UTF8_STR",
            "UTF8String",
            "OCT_STR",
            "OCTET STRING",
            "PRINT_STR",
            "PrintableString",
            "BIT_STR",
            "BIT_STRING",
        ]:
            default_value = get_default_value_for_type(field_obj, struct_name)
            if default_value.startswith('"') and default_value.endswith('"'):
                # Remove quotes for size calculation
                string_content = default_value[1:-1]
                size_value = len(string_content)
            else:
                size_value = len(default_value)

            # Add both .buf and .size fields
            fields.append({"field": f"{field_name}->buf", "value": default_value})
            fields.append({"field": f"{field_name}->size", "value": str(size_value)})
            print(f"  Field: {field_name}->buf -> {default_value} (type: {field_type})")
            print(f"  Field: {field_name}->size -> {size_value}")
            continue

        # Handle other field types normally
        default_value = get_default_value_for_type(field_obj, struct_name)
        fields.append({"field": field_name, "value": default_value})
        print(f"  Field: {field_name} -> {default_value} (type: {field_type})")

    # Generate JSON files for all encoding types
    for encoding in ["uper", "der", "aper", "oer", "jer", "xer"]:
        generate_encoding_json_file(
            struct_name,
            struct_obj._type,
            fields,
            encoding,
            spec_file,
            output_dir,
            module_name,
        )


def get_enum_value_for_field(field_obj, field_name):
    """Get the appropriate enum value for an enumerated field."""
    # Try to find enum values in the field object
    enum_values = None

    # Check if _cont has _dict (ASN1Dict structure)
    if hasattr(field_obj, "_cont") and hasattr(field_obj._cont, "_dict"):
        enum_values = field_obj._cont._dict

    # Try to iterate over _cont directly
    elif hasattr(field_obj, "_cont") and field_obj._cont:
        try:
            enum_values = dict(field_obj._cont)
        except:
            enum_values = None

    # Check if the field_obj itself has _dict
    elif hasattr(field_obj, "_dict"):
        enum_values = field_obj._dict

    if enum_values and len(enum_values) > 0:
        first_enum_name = list(enum_values.keys())[0]
        # Try to get the type name from the field object
        type_name = getattr(field_obj, "_name", None)
        if type_name:
            return f"{type_name}_{first_enum_name}"
        else:
            # Fall back to generic enum format
            return f"ENUM_{first_enum_name}"
    else:
        # If enum values aren't directly accessible, use pycrate's type resolution

        # Try to get the type reference from the field object
        type_ref = None
        if hasattr(field_obj, "_typeref"):
            type_ref = field_obj._typeref
        elif hasattr(field_obj, "_type") and hasattr(field_obj, "_name"):
            # Try to resolve the type from the global module definitions
            type_name = getattr(field_obj, "_type", None)

        # If we have a type reference, try to resolve it using pycrate's module system
        if type_ref:
            # Extract module and type name from the reference
            try:
                ref_str = str(type_ref)
                # Format: ASN1RefType(ModuleName.TypeName)
                if "(" in ref_str and ")" in ref_str:
                    ref_path = ref_str.split("(")[1].split(")")[0]
                    if "." in ref_path:
                        module_name, type_name = ref_path.split(".", 1)

                        # Look up the type in the global modules
                        for mod in GLOBAL.MOD:
                            if mod in ["_IMPL_", "_USER_"]:
                                continue

                            for structure_name, structure_obj in mod._dict.items():
                                if structure_name == type_name and hasattr(
                                    structure_obj, "_text_def"
                                ):
                                    resolved_type = structure_obj

                                    if hasattr(resolved_type, "_cont") and hasattr(
                                        resolved_type._cont, "_dict"
                                    ):
                                        enum_values = resolved_type._cont._dict
                                        if enum_values:
                                            first_enum_name = list(enum_values.keys())[
                                                0
                                            ]
                                            enum_value = (
                                                f"{type_name}_{first_enum_name}"
                                            )
                                            return enum_value
                                    break
            except Exception as e:
                pass

        # Try to find the type in the global KNOWN_ENUM_TYPES by searching for matching field types
        for type_name, values in KNOWN_ENUM_TYPES.items():
            # Check if this could be the right type based on the field name or other context
            field_type_info = str(field_obj)
            if type_name in field_type_info:
                first_enum_name = list(values.keys())[0]
                enum_value = f"{type_name}_{first_enum_name}"
                return enum_value

        return "0"  # Fallback


def analyze_asn1_spec(spec_file, output_dir):
    """Analyze an ASN.1 specification file and generate JSON files."""
    if not output_dir:
        print(f"Output directory {output_dir} is not provided")
        sys.exit(1)

    if not os.path.isdir(output_dir):
        print(f"Output directory {output_dir} does not exist, creating it...")
        os.makedirs(output_dir, exist_ok=True)

    if not os.access(output_dir, os.W_OK):
        print(f"Output directory {output_dir} is not writable")
        sys.exit(1)

    try:
        # Read the ASN.1 specification file
        with open(spec_file, "r") as f:
            asn1_text = f.read()

        # Parse the ASN.1 specification
        modules_dict = compile_text(asn1_text)
        print(f"Analyzing ASN.1 specification: {spec_file}")
        print("=" * 50)

        structures_found = []

        for mod in GLOBAL.MOD:
            if mod == "_IMPL_" or mod == "_USER_":
                continue

            module = GLOBAL.MOD[mod]

            for structure_name, structure_obj in module._dict.items():
                if hasattr(structure_obj, "_text_def"):
                    # structure_obj = GLOBAL.MOD[mod][structure_name]

                    # Can't fuzz a value
                    if (
                        structure_obj._mode == "VALUE"
                        and structure_obj._type != "CLASS"
                    ):
                        print(f"Skipping VALUE definition: {structure_name}")
                        continue

                    # TODO: parameterized structures need additional work to map types between compilers
                    elif hasattr(structure_obj, "_param") and structure_obj._param:
                        print(
                            f"  Note: Structure {structure_name} has parameters: {structure_obj._name} {structure_obj._param}"
                        )
                        print("")
                        continue

                    # we only fuzz objects
                    # This is an information object CLASS, the real class definition.
                    elif (
                        structure_obj._type == "CLASS" and structure_obj._mode == "TYPE"
                    ):
                        print(f"Skipping CLASS definition: {structure_name}")
                        continue

                    # This is an information object definition, not the class definition.
                    elif (
                        structure_obj._type == "CLASS"
                        and structure_obj._mode == "VALUE"
                    ):
                        print(f"Skipping CLASS value definition: {structure_name}")
                        continue

                    elif (
                        structure_obj._type == "CLASS" and structure_obj._mode == "SET"
                    ):
                        print(f"Skipping CLASS set definition: {structure_name}")
                        continue

                    # Use the new analyze_structure function
                    analyze_structure(
                        structure_obj, structure_name, output_dir, spec_file, mod
                    )

                    if hasattr(structure_obj, "_param") and structure_obj._param:
                        print(
                            f"  Note: Structure {structure_name} has parameters: {structure_obj._name} {structure_obj._param}"
                        )
                        print("")

                    structures_found.append(structure_name)
                    print("-" * 30)

        print(f"\nSummary:")
        print(
            f"Generated JSON files for {len(structures_found)} structures: {', '.join(structures_found)}"
        )

    except Exception as e:
        print(f"Error analyzing ASN.1 specification: {e}")
        import traceback

        traceback.print_exc()
        sys.exit(1)


@click.command()
@click.argument("spec_file", type=click.Path(exists=True))
@click.argument("output-dir", type=click.Path())
def main(spec_file, output_dir):
    """Analyze an ASN.1 specification file and generate JSON files to be used by mustache templates."""
    analyze_asn1_spec(spec_file, output_dir)


if __name__ == "__main__":
    main()
