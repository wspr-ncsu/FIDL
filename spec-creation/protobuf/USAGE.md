# Protobuf IDL-diff Support

A unified tool for generating protobuf fuzzing harnesses compatible with the IDL-diff framework.

## Features

- **Multi-compiler support**: protobuf-c (C), protobuf (C++), prost (Rust), protobuf (Python), protobuf (Go)
- **Template-based generation**: Uses mustache templates for flexible code generation
- **CMake integration**: Generates build files for testing
- **Robust parsing**: Uses protoc FileDescriptorSet for reliable .proto file analysis
- **Feature test suite**: 10 feature-*.proto files for granular protobuf feature testing
- **Standalone build script**: `build-proto-specs.sh` for full pipeline orchestration
- **Proper logging**: Detailed logging with verbosity control
- **Error handling**: Robust error handling and validation

## Installation

Install dependencies:
```bash
pip install -r requirements.txt
```

Ensure `protoc` is installed:
```bash
sudo apt-get install protobuf-compiler python3-protobuf
```

## Usage

### 1. Create Template Data

Generate JSON template data from .proto files:

```bash
python3 protobuf_template_creator.py \
  --proto-file examples/simple.proto \
  --output-dir data/
```

### 2. Generate Code

Generate code from templates:

```bash
# Generate C code
python3 protobuf_generator.py \
  --template templates/protobuf_c.mustache \
  --data data/ \
  --output-dir generated/

# Generate C++ code
python3 protobuf_generator.py \
  --template templates/protobuf_cpp.mustache \
  --data data/ \
  --output-dir generated/

# Generate Rust/prost code
python3 protobuf_generator.py \
  --template templates/protobuf_prost.mustache \
  --data data/ \
  --output-dir generated/

# Generate CMakeLists.txt
python3 protobuf_generator.py \
  --template templates/CMakeLists.mustache \
  --data data/ \
  --output-dir generated/ \
  --spec-path examples/simple.proto
```

### 3. Full Workflow

Use the build script for the complete pipeline:

```bash
./build-proto-specs.sh examples/simple.proto /tmp/output/
```

Or use the test script for validation:

```bash
./test_protobuf_templates.sh
```

## Architecture

- `protobuf_template_creator.py`: Parses .proto files via protoc FileDescriptorSet, generates JSON metadata
- `protobuf_generator.py`: Renders mustache templates with JSON data
- `build-proto-specs.sh`: Full pipeline orchestration (parallel to ASN.1 build-specs.sh)
- `compatibility.json`: Compiler encoding support configuration
- `templates/`: Mustache templates for different compilers (C, C++, Python, Rust)
- `examples/`: Sample .proto files and feature-*.proto test suite
- `prost/`: Rust (prost) project scaffolding

## Template Variables

Templates use these variables:
- `structure_name`: Message name (e.g., "SimpleMessage")
- `encoding_type`: Always "protobuf"
- `specification_full_path`: Full path to .proto file
- `module_name`: Package name from .proto file
- `fields`: Array of field definitions (with type, name, number, label, oneof_group, is_map, etc.)
- `encoding_function`: Compiler-specific parse function
- `decoding_function`: Compiler-specific serialize function
- `oracle_encode`/`oracle_decode`: Memory cleanup functions

## Compiler-Specific Functions

### protobuf-c (C)
- Parse: `message__unpack(NULL, *payload_len, payload_data)`
- Serialize: `message__pack(decoded, payload_data)`
- Cleanup: `message__free_unpacked(decoded, NULL)`

### protobuf (C++)
- Parse: `decoded->ParseFromArray(payload_data, *payload_len)`
- Serialize: `decoded->SerializeToArray(payload_data, SHMEM_BUF_LEN)`
- Cleanup: `delete decoded`

### prost (Rust)
- Parse: `Message::decode(payload)`
- Serialize: `Message::encode_to_vec()`
- Cleanup: Automatic (Rust drop)

### protobuf (Python)
- Parse: `decoded.ParseFromString(payload_data[:payload_len])`
- Serialize: `decoded.SerializeToString()`
- Cleanup: Automatic memory management