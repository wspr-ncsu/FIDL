# Metadata Constraint Testing Suite

This directory contains comprehensive tests for ASN.1 constraint metadata generation.

## Overview

The metadata system captures ASN.1 type information and constraints at compile time and makes them available at runtime via the `inventory` crate. These tests ensure that all constraint types are correctly captured and accessible.

## Test Files

### 1. `metadata_constraints.rs` (48 tests)
**Purpose:** Tests code generation for all ASN.1 constraint types

**Coverage:**
- ✅ Integer value constraints (single, range, open-ended, extensible)
- ✅ Size constraints (fixed, range, extensible)
- ✅ Pattern constraints (regular expressions)
- ✅ Complex constraint combinations
- ✅ Sequence field constraints
- ✅ Choice variant constraints
- ✅ Extensible types (SEQUENCE, CHOICE, ENUMERATED)
- ✅ Default values with constraints
- ✅ Nested default values
- ✅ Metadata structure validation
- ✅ Recursive type handling
- ✅ Table constraints (information objects)
- ✅ Containing constraints
- ✅ Multiple constraints on same type

**Run:**
```bash
cargo test --test metadata_constraints
```

**Key Tests:**
```rust
test_integer_single_value_constraint()  // INTEGER (42)
test_integer_range_constraint()         // INTEGER (0..255)
test_size_single_value()                // UTF8String (SIZE(10))
test_pattern_constraint()               // PATTERN "[A-Z][0-9]{3}"
test_sequence_field_constraints()       // Fields with constraints
test_extensible_sequence()              // SEQUENCE { ..., }
test_nested_default_value()             // Complex defaults
```

### 2. `metadata_runtime_validation.rs` (12 integration tests)
**Purpose:** Runtime validation using the inventory system

**Coverage:**
- Runtime metadata accessibility
- Inventory collection correctness
- Complex nested structures
- Default value preservation
- Field optionality tracking

**Run:**
```bash
# These tests require network access to download dependencies
cargo test --test metadata_runtime_validation --ignored
```

**Architecture:**
Each test creates a temporary Rust project with:
1. ASN.1 schema compilation
2. Generated code with metadata
3. Runtime program that queries inventory
4. Validation of metadata contents

**Key Tests:**
```rust
test_integer_value_constraint_runtime()     // Validates constraint at runtime
test_sequence_with_constraints_runtime()    // Field metadata validation
test_complex_nested_default_runtime()       // Critical regression test
```

### 3. `constraint_code_generation.rs` (30+ tests)
**Purpose:** Validates specific code generation patterns

**Coverage:**
- Bounded syntax validation
- Constraint array structure
- Const declaration patterns
- Extensible flag handling
- Field optionality representation
- Regression tests for known bugs

**Run:**
```bash
cargo test --test constraint_code_generation
```

**Critical Regression Tests:**
```rust
test_bounded_range_syntax()              // Uses Range{}, not const_new
test_no_temporary_references_in_defaults() // No &#DefaultValue
test_nested_default_const_structure()    // Proper const declarations
test_no_const_new_method_calls()         // Bounded::const_new doesn't exist
```

### 4. `constraints_test_schema.asn1`
**Purpose:** Reference ASN.1 schema with all constraint types

**Contents:**
```asn1
-- Value Constraints
SingleValueInt ::= INTEGER (42)
RangedInt ::= INTEGER (0..255)
ExtensibleInt ::= INTEGER (0..100, ...)

-- Size Constraints
FixedSizeString ::= UTF8String (SIZE(10))
VariableSizeString ::= UTF8String (SIZE(1..100))

-- Pattern Constraints
EmailAddress ::= UTF8String (PATTERN "[a-zA-Z0-9._%+-]+@...")

-- Combined Constraints
RestrictedZipCode ::= UTF8String (SIZE(5..10) ^ PATTERN "[0-9]{5}...")

-- Complex Default Values
NestedDefaults ::= SEQUENCE {
    config DefaultConfig DEFAULT {
        timeout 60,
        maxRetries 5
    }
}

-- And many more examples...
```

## Running the Tests

### Quick Check (No Network Required)
```bash
# Run all compile-time tests
cd compiler/rasn-compiler-tests
cargo test --test metadata_constraints
cargo test --test constraint_code_generation

# Expected: All tests pass
```

### Full Validation (Requires Network)
```bash
# Run integration tests
cargo test --test metadata_runtime_validation --ignored

# Expected: Tests build temp projects and validate runtime metadata
```

### Run All Tests
```bash
# All tests including network-dependent ones
cargo test --all-features -- --include-ignored
```

## Test Strategy

### 1. Compile-Time Tests
- Fast execution (no network needed)
- Validate generated code structure
- Check for syntax errors
- Verify constraint representation

### 2. Runtime Integration Tests
- Slower execution (requires network)
- Validate actual runtime behavior
- Test inventory system integration
- Verify metadata accessibility

### 3. Regression Tests
- Prevent known bugs from reoccurring
- Test specific edge cases
- Validate fixes remain in place

## Common Issues and Solutions

### Network Access Errors
If you see:
```
error: failed to get `syn` as a dependency
Caused by: failed to get successful HTTP response from `https://index.crates.io/config.json`
```

**Solution:** Run only compile-time tests:
```bash
cargo test --test metadata_constraints
cargo test --test constraint_code_generation
```

### Test Failures

#### If `test_bounded_range_syntax` fails:
The code is using `Bounded::const_new()` which doesn't exist.
Should use: `Bounded::Range { start: Some(min), end: Some(max) }`

#### If `test_nested_default_const_structure` fails:
The code has temporary references in const contexts.
Check that nested defaults generate intermediate const declarations.

#### If `test_no_temporary_references_in_defaults` fails:
The code contains patterns like `&#DefaultValue::` or `&#inner`.
All references must be to const items, not temporaries.

## Constraint Types Tested

### Value Constraints
- [x] Single value: `INTEGER (42)`
- [x] Range: `INTEGER (0..255)`
- [x] Open start: `INTEGER (MIN..100)`
- [x] Open end: `INTEGER (100..MAX)`
- [x] Union: `INTEGER (0..10 | 20..30)`
- [x] Extensible: `INTEGER (0..100, ...)`

### Size Constraints
- [x] Fixed size: `UTF8String (SIZE(10))`
- [x] Size range: `UTF8String (SIZE(1..100))`
- [x] Open size: `UTF8String (SIZE(1..MAX))`
- [x] Extensible: `UTF8String (SIZE(1..10, ...))`
- [x] OCTET STRING size
- [x] BIT STRING size
- [x] SEQUENCE OF size

### Pattern Constraints
- [x] Simple pattern: `PATTERN "[0-9]{5}"`
- [x] Complex pattern: Email regex
- [x] Phone number pattern
- [x] Alphanumeric pattern

### Combined Constraints
- [x] Size AND pattern: `(SIZE(5..10) ^ PATTERN "...")`
- [x] Multiple constraints on derived types

### Containing Constraints
- [x] OCTET STRING CONTAINING type
- [x] BIT STRING CONTAINING type

### Table Constraints
- [x] Information object sets
- [x] Table constraint references

### Default Values
- [x] Simple defaults: `INTEGER DEFAULT 42`
- [x] String defaults: `UTF8String DEFAULT "text"`
- [x] Nested sequence defaults
- [x] Choice defaults
- [x] Complex nested structures

### Extensibility
- [x] Extensible SEQUENCE
- [x] Extensible CHOICE
- [x] Extensible ENUMERATED
- [x] Extension fields

## Expected Test Results

When all tests pass, you should see:

```
test_integer_single_value_constraint ... ok
test_integer_range_constraint ... ok
test_size_single_value ... ok
test_pattern_constraint ... ok
test_sequence_field_constraints ... ok
test_extensible_sequence ... ok
test_nested_default_value ... ok
test_bounded_range_syntax ... ok
test_no_temporary_references_in_defaults ... ok
... (and many more)

test result: ok. XX passed; 0 failed; YY ignored
```

## Contributing

When adding new constraint types or features:

1. Add example to `constraints_test_schema.asn1`
2. Add compile-time test to `metadata_constraints.rs`
3. Add code generation test to `constraint_code_generation.rs`
4. Add runtime test to `metadata_runtime_validation.rs` (optional)
5. Run all tests and ensure they pass

## See Also

- [ASN.1 Constraint Specification](https://www.itu.int/rec/T-REC-X.680)
- [Inventory Crate Documentation](https://docs.rs/inventory/)
- [Main metadata implementation](../../../rasn/src/types.rs)
- [Compiler constraint handling](../../rasn-compiler/src/generator/rasn/utils.rs)
