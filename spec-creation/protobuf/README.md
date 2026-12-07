# Protobuf Templates for IDL-diff

This directory contains comprehensive protobuf template support for the IDL-diff testing harness, implementing the same shared memory + pipe communication protocol as the existing ASN.1 templates.

## 📁 Directory Structure

```
protobuf/
├── README.md                        # This file
├── USAGE.md                         # Usage guide
├── protobuf_template_creator.py     # Parses .proto files via protoc FileDescriptorSet (isolated)
├── protobuf_generator.py            # Processes mustache templates with protobuf data (isolated)  
├── coordinator.c                    # Main coordinator (copy from harness/)
├── build-proto-specs.sh             # Multi-compiler build orchestration (parallel to ASN.1 build-specs.sh)
├── compatibility.json               # Protobuf compiler encoding support configuration
├── requirements.txt                 # Python dependencies
├── examples/                        # Sample .proto files for testing
│   ├── simple.proto                # Basic message types
│   ├── person.proto                # Simple person record
│   ├── addressbook.proto           # Complex nested messages with enums
│   ├── feature-varint.proto        # Feature: varint-encoded integer types
│   ├── feature-fixed.proto         # Feature: fixed-width numeric types
│   ├── feature-string.proto        # Feature: string type
│   ├── feature-bytes.proto         # Feature: bytes type
│   ├── feature-enum.proto          # Feature: enum types
│   ├── feature-nested.proto        # Feature: nested/embedded messages
│   ├── feature-repeated.proto      # Feature: repeated fields (arrays)
│   ├── feature-oneof.proto         # Feature: oneof (union) fields
│   ├── feature-map.proto           # Feature: map<K,V> fields
│   └── feature-optional.proto      # Feature: explicit optional fields (proto3)
├── templates/                       # Mustache templates for code generation
│   ├── protobuf_c.mustache         # C template using protobuf-c library
│   ├── protobuf_cpp.mustache       # C++ template using Google's protobuf library  
│   ├── protobuf_python.mustache    # Python template using protobuf Python bindings
│   ├── protobuf_prost.mustache     # Rust template using prost crate
│   └── CMakeLists.mustache         # CMake build system template
├── prost/                           # Rust (prost) secondary process project
│   ├── Cargo.toml                  # Rust project configuration
│   ├── src/lib.rs                  # Library root
│   ├── src/bin/                    # Generated binary targets (from templates)
│   └── update_cargo.sh            # Script to update Cargo.toml with new [[bin]] entries
└── test_protobuf_templates.sh      # End-to-end test script (41 tests)
```

## 🚀 Quick Start

### 1. Generate Template Data from .proto File

```bash
python3 protobuf_template_creator.py \
  --proto-file examples/simple.proto \
  --output-dir /tmp/protobuf_data/
```

This uses `protoc` to parse the .proto file via FileDescriptorSet for reliable analysis,
then creates JSON data files for each protobuf implementation:
- `protobuf_c_SimpleMessage.json`
- `protobuf_cpp_SimpleMessage.json` 
- `protobuf_python_SimpleMessage.json`
- `protobuf_prost_SimpleMessage.json`

### 2. Generate Code Templates

```bash
# Generate C code using protobuf-c
python3 protobuf_generator.py \
  --template templates/protobuf_c.mustache \
  --data /tmp/protobuf_data/ \
  --output-dir /tmp/generated/

# Generate C++ code using Google protobuf
python3 protobuf_generator.py \
  --template templates/protobuf_cpp.mustache \
  --data /tmp/protobuf_data/ \
  --output-dir /tmp/generated/

# Generate Python code
python3 protobuf_generator.py \
  --template templates/protobuf_python.mustache \
  --data /tmp/protobuf_data/ \
  --output-dir /tmp/generated/

# Generate Rust/prost code
python3 protobuf_generator.py \
  --template templates/protobuf_prost.mustache \
  --data /tmp/protobuf_data/ \
  --output-dir /tmp/generated/
```

### 3. Generate Build System

```bash
python3 protobuf_generator.py \
  --template templates/CMakeLists.mustache \
  --data /tmp/protobuf_data/ \
  --output-dir /tmp/generated/ \
  --spec-path examples/simple.proto
```

### 4. Full Pipeline (build-proto-specs.sh)

```bash
./build-proto-specs.sh examples/simple.proto /tmp/output/
```

This runs the complete pipeline:
1. Runs `protoc` / `protoc-c` / `cargo` for each supported compiler
2. Generates JSON metadata via `protobuf_template_creator.py`
3. Renders templates for all successful compilers
4. Generates `CMakeLists.txt`
5. Builds with CMake + Ninja (if available)

### 5. Test the Complete Pipeline

```bash
./test_protobuf_templates.sh
```

## 🎯 Templates

### **protobuf_c.mustache** - C Implementation
- Uses the **protobuf-c** library
- Generates `.c` files that decode/encode protobuf messages
- Function naming: `message_name__pack()`, `message_name__unpack()`
- Memory management: `message_name__free_unpacked()`

### **protobuf_cpp.mustache** - C++ Implementation  
- Uses **Google's protobuf C++ library**
- Generates `.cpp` files with C++ protobuf API
- Methods: `SerializeToArray()`, `ParseFromArray()`
- Object-oriented interface with automatic memory management

### **protobuf_python.mustache** - Python Implementation
- Uses **protobuf Python bindings**
- Generates `.py` files that import `*_pb2` modules
- Methods: `SerializeToString()`, `ParseFromString()`
- Dynamic message creation and field access

### **protobuf_prost.mustache** - Rust Implementation
- Uses the **prost** crate for Rust protobuf support
- Generates `.rs` files using `prost::Message` trait
- Methods: `Message::decode()`, `Message::encode_to_vec()`
- Follows same IPC pattern as the ASN.1 rasn template

### **CMakeLists.mustache** - Build System
- Automatically detects protobuf dependencies
- Generates protobuf code using `protoc`, `protoc-c`
- Links appropriate libraries (`libprotobuf-c`, `libprotobuf`)
- Creates build targets for AFL++ fuzzing with sanitizers
- Prost (Rust) targets are built separately via Cargo

## 🔧 Communication Protocol

All templates implement the same shared memory + pipe communication protocol:

### Shared Memory Layout
```
[8 bytes: payload length][payload data buffer]
```

### Pipe Communication Codes
```c
#define BEGIN_DECODE         0x00  // Start decode operation
#define REENCODE_SUCCESS     0x01  // Decode+reencode successful  
#define DECODE_FAIL          0x02  // Decode failed
#define REENCODE_FAIL        0x03  // Reencode failed
#define BEGIN_ORACLE         0x04  // Start oracle comparison
#define ORACLE_CMP_UNKNOWN   0x05  // Oracle failed to decode
#define ORACLE_DECODE_FAIL   0x06  // Oracle decode failed  
#define ORACLE_CMP_FAIL      0x07  // Oracle comparison failed
#define ORACLE_SUCCESS       0x08  // Oracle comparison successful
```

## 📦 Feature Test Suite

The `feature-*.proto` files provide granular testing of individual protobuf features,
mirroring the ASN.1 `feature-*.asn1` pattern:

| Feature File | Tests | Wire Types |
|---|---|---|
| `feature-varint.proto` | int32, int64, uint32, uint64, sint32, sint64, bool | Varint (0) |
| `feature-fixed.proto` | fixed32, fixed64, sfixed32, sfixed64, float, double | 32-bit (5), 64-bit (1) |
| `feature-string.proto` | string, repeated string | Length-delimited (2) |
| `feature-bytes.proto` | bytes, repeated bytes | Length-delimited (2) |
| `feature-enum.proto` | enum definitions and fields | Varint (0) |
| `feature-nested.proto` | embedded messages, deeply nested types | Length-delimited (2) |
| `feature-repeated.proto` | repeated int32, string, double, bool | Packed/unpacked |
| `feature-oneof.proto` | oneof (union) field grouping | Various |
| `feature-map.proto` | map<K,V> fields with various key/value types | Length-delimited (2) |
| `feature-optional.proto` | proto3 explicit optional keyword | Various |

## 🔬 Parser Architecture

The `protobuf_template_creator.py` uses `protoc` to parse `.proto` files:

- Runs `protoc --descriptor_set_out` to generate a binary `FileDescriptorSet`, then parses
  it with the Python protobuf library. This correctly handles nested messages, imports, maps,
  oneofs, qualified types, comments, and all proto2/proto3 features.
- `protoc` must be installed and available on `PATH`. The tool will fail if `protoc` is not available.

## 🧪 Testing

The `test_protobuf_templates.sh` script validates the complete workflow:

1. **Template Data Generation** - Parses all example `.proto` files (including feature-* files)
2. **Code Generation** - Creates C, C++, Python, and Rust implementations  
3. **Build System** - Generates CMakeLists.txt with proper dependencies
4. **Parser Validation** - Verifies correct handling of nested messages, enums, maps, oneofs

**Expected Output:**
```
=== Test Summary ===
  Passed: 41
  Failed: 0

=== All tests passed! ===
```

## 🔗 Integration with Main IDL-diff

This protobuf support is designed to work alongside existing ASN.1 templates:

- **Same communication protocol** - Can be used in same fuzzing harness
- **Same build patterns** - CMakeLists.txt follows same structure  
- **Same data format** - JSON template data compatible with main template_creator.py
- **Isolated directory** - No modifications to existing ASN.1 code
- **Parallel build script** - `build-proto-specs.sh` mirrors `build-specs.sh`

## 📋 Requirements

**For template generation:**
- Python 3.6+
- `pystache` (pip install pystache)
- `protoc` (protobuf compiler) - for full parsing support

**For building generated code:**
- protobuf compiler (`protoc`)
- protobuf-c compiler (`protoc-c`) 
- libprotobuf-c-dev
- libprotobuf-dev
- cmake + ninja
- afl++ (for fuzzing)
- cargo + prost (for Rust targets)

## 🤝 Contributing

To add support for new protobuf implementations:

1. Create new `.mustache` template in `templates/`
2. Update `protobuf_template_creator.py` to generate appropriate function names
3. Add compiler support to `CMakeLists.mustache`  
4. Update `compatibility.json` with the new compiler entry
5. Update `test_protobuf_templates.sh` validation
6. Test with example `.proto` files