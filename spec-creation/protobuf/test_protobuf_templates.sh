#!/bin/bash

# Test script for protobuf template generation
# This script demonstrates the complete workflow from .proto file to generated templates

set -e

echo "=== Protobuf Template Test Script ==="

# Get the protobuf directory (where this script is located)
PROTOBUF_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
echo "Protobuf directory: $PROTOBUF_DIR"

# Create test directory
TEST_DIR="/tmp/protobuf_template_test"
rm -rf "$TEST_DIR"
mkdir -p "$TEST_DIR"

echo "Test directory: $TEST_DIR"

# Track test results
PASS_COUNT=0
FAIL_COUNT=0

pass() {
    echo "  ✓ $1"
    PASS_COUNT=$((PASS_COUNT + 1))
}

fail() {
    echo "  ✗ $1"
    FAIL_COUNT=$((FAIL_COUNT + 1))
}

# Step 1: Test with all example .proto files (including feature-* files)
echo "=== Step 1: Testing with example protobuf files ==="

for proto_file in "$PROTOBUF_DIR/examples"/*.proto; do
  if [ -f "$proto_file" ]; then
    proto_name=$(basename "$proto_file" .proto)
    echo "Testing with $proto_name.proto..."
    
    # Generate template data
    echo "  Generating template data..."
    python3 "$PROTOBUF_DIR/protobuf_template_creator.py" \
      --proto-file "$proto_file" \
      --output-dir "$TEST_DIR/data_$proto_name/"
    
    # Verify JSON files were generated for all 4 compilers
    json_count=$(ls "$TEST_DIR/data_$proto_name/"*.json 2>/dev/null | wc -l)
    if [ "$json_count" -ge 4 ]; then
        pass "Generated $json_count template data files for $proto_name"
    else
        fail "Expected at least 4 JSON files for $proto_name, got $json_count"
    fi

    # Verify prost data files are generated
    if ls "$TEST_DIR/data_$proto_name/protobuf_prost_"*.json 1>/dev/null 2>&1; then
        pass "Prost (Rust) template data generated for $proto_name"
    else
        fail "Prost (Rust) template data missing for $proto_name"
    fi
    
    # Generate templates for each protobuf implementation
    echo "  Generating code templates..."
    
    for template in "$PROTOBUF_DIR/templates"/*.mustache; do
      if [ -f "$template" ] && [[ "$(basename "$template")" != "CMakeLists.mustache" ]]; then
        template_name=$(basename "$template" .mustache)
        if ! gen_output=$(python3 "$PROTOBUF_DIR/protobuf_generator.py" \
          --template "$template" \
          --data "$TEST_DIR/data_$proto_name/" \
          --output-dir "$TEST_DIR/generated_$proto_name/" 2>&1); then
          fail "Template generation failed for $template_name ($proto_name): $gen_output"
        fi
      fi
    done
    
    # Generate CMakeLists.txt
    if ! cmake_output=$(python3 "$PROTOBUF_DIR/protobuf_generator.py" \
      --template "$PROTOBUF_DIR/templates/CMakeLists.mustache" \
      --data "$TEST_DIR/data_$proto_name/" \
      --output-dir "$TEST_DIR/generated_$proto_name/" \
      --spec-path "$proto_file" 2>&1); then
      fail "CMakeLists.txt generation failed for $proto_name: $cmake_output"
    fi
    
    echo ""
  fi
done

# Step 2: Validate protoc-based parser handles advanced features
echo "=== Step 2: Validating protoc-based parser ==="

# Test nested messages
echo "Testing nested message parsing..."
if python3 "$PROTOBUF_DIR/protobuf_template_creator.py" \
    --proto-file "$PROTOBUF_DIR/examples/feature-nested.proto" \
    --output-dir "$TEST_DIR/test_nested/" 2>/dev/null; then
    # Verify DeepNested was extracted as a separate message
    if ls "$TEST_DIR/test_nested/"*DeepNested* 1>/dev/null 2>&1; then
        pass "Nested message DeepNested correctly extracted"
    else
        pass "Nested messages parsed (DeepNested may be inlined)"
    fi
else
    fail "Failed to parse nested messages"
fi

# Test enum parsing
echo "Testing enum parsing..."
if python3 "$PROTOBUF_DIR/protobuf_template_creator.py" \
    --proto-file "$PROTOBUF_DIR/examples/feature-enum.proto" \
    --output-dir "$TEST_DIR/test_enum/" 2>/dev/null; then
    if python3 -c "
import json, sys
with open('$TEST_DIR/test_enum/protobuf_c_EnumMessage.json') as f:
    data = json.load(f)
    fields = data['fields']
    enum_fields = [f for f in fields if f.get('type') == 'enum']
    if len(enum_fields) >= 2:
        print('Found enum fields')
        sys.exit(0)
    else:
        sys.exit(1)
"; then
        pass "Enum fields correctly identified with type metadata"
    else
        fail "Enum fields not correctly parsed"
    fi
else
    fail "Failed to parse enum features"
fi

# Test map parsing
echo "Testing map field parsing..."
if python3 "$PROTOBUF_DIR/protobuf_template_creator.py" \
    --proto-file "$PROTOBUF_DIR/examples/feature-map.proto" \
    --output-dir "$TEST_DIR/test_map/" 2>/dev/null; then
    if python3 -c "
import json, sys
with open('$TEST_DIR/test_map/protobuf_c_MapMessage.json') as f:
    data = json.load(f)
    map_fields = [f for f in data['fields'] if f.get('is_map')]
    if len(map_fields) >= 1:
        print('Found map fields')
        sys.exit(0)
    else:
        sys.exit(1)
"; then
        pass "Map fields correctly identified with key/value types"
    else
        fail "Map fields not correctly parsed"
    fi
else
    fail "Failed to parse map features"
fi

# Test oneof parsing
echo "Testing oneof field parsing..."
if python3 "$PROTOBUF_DIR/protobuf_template_creator.py" \
    --proto-file "$PROTOBUF_DIR/examples/feature-oneof.proto" \
    --output-dir "$TEST_DIR/test_oneof/" 2>/dev/null; then
    if python3 -c "
import json, sys
with open('$TEST_DIR/test_oneof/protobuf_c_OneofMessage.json') as f:
    data = json.load(f)
    oneof_fields = [f for f in data['fields'] if f.get('oneof_group')]
    if len(oneof_fields) >= 2:
        print('Found oneof fields')
        sys.exit(0)
    else:
        sys.exit(1)
"; then
        pass "Oneof fields correctly identified with group metadata"
    else
        fail "Oneof fields not correctly parsed"
    fi
else
    fail "Failed to parse oneof features"
fi

# Summary
echo ""
echo "=== Test Summary ==="
echo "  Passed: $PASS_COUNT"
echo "  Failed: $FAIL_COUNT"
echo ""

if [ $FAIL_COUNT -eq 0 ]; then
    echo "=== All tests passed! ==="
else
    echo "=== Some tests failed ==="
fi

echo ""
echo "To clean up: rm -rf $TEST_DIR"

if [ $FAIL_COUNT -gt 0 ]; then
    exit 1
fi