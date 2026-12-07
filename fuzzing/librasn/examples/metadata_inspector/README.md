# Metadata Inspector - ASN.1 Metadata API Example

This is a sample independent application that demonstrates how to use the rasn metadata API to introspect ASN.1 types at runtime.

## Overview

The Metadata Inspector shows how to leverage the `inventory` crate integration in rasn to discover and analyze ASN.1 type metadata without parsing generated code strings. This enables powerful introspection capabilities for:

- **Schema documentation generation**
- **Runtime validation tools**
- **Interactive schema browsers**
- **Testing and debugging utilities**
- **Code generation tools**

## Features Demonstrated

### 1. Type Discovery
```rust
// Find all registered types using inventory
let all_metadata: Vec<&TypeMetadata> = inventory::iter::<TypeMetadata>().collect();

// Find specific type by name
let user_profile = all_metadata.iter()
    .find(|m| m.name == "UserProfile");
```

### 2. Type Information
- ASN.1 type category (SEQUENCE, CHOICE, ENUMERATED, INTEGER, etc.)
- Extensibility flags
- Recursive type detection
- Tag information

### 3. Constraint Inspection
```rust
for constraint in metadata.constraints {
    match constraint {
        Constraint::Value(v) => {
            // Access integer range constraints
            let bounded = &*v.constraint;
            match bounded {
                Bounded::Range { start, end } => {
                    println!("Range: {:?}..{:?}", start, end);
                }
                Bounded::Single(val) => {
                    println!("Single value: {}", val);
                }
                _ => {}
            }
        }
        Constraint::Size(s) => {
            // Access size constraints
            let bounded = &*s.constraint;
            // ... inspect size bounds
        }
        _ => {}
    }
}
```

### 4. Field Structure Analysis
```rust
if let Some(fields) = metadata.fields {
    for field in fields {
        println!("{}: {}", field.name, field.asn_type_name);

        // Check optionality
        match &field.optionality {
            FieldOptionality::Required => println!("Required"),
            FieldOptionality::Optional => println!("Optional"),
            FieldOptionality::Default(val) => println!("Default: {:?}", val),
        }

        // Navigate nested types
        if field.fields.is_some() {
            // Field has nested structure
        }
    }
}
```

### 5. Enumerated Value Inspection
```rust
if let Some(identifiers) = metadata.enumerated_identifiers {
    for (i, identifier) in identifiers.iter().enumerate() {
        let discriminant = metadata.enumerated_discriminants
            .and_then(|d| d.get(i));
        println!("{} = {:?}", identifier, discriminant);
    }
}
```

## Project Structure

```
metadata_inspector/
├── Cargo.toml           # Dependencies and build configuration
├── build.rs             # Compile-time ASN.1 schema compilation
├── schema/
│   └── example.asn1     # Sample ASN.1 schema
└── src/
    └── main.rs          # Metadata introspection application
```

## How It Works

### Build-Time Code Generation

The `build.rs` script runs during compilation and:

1. Reads the ASN.1 schema from `schema/example.asn1`
2. Compiles it using `rasn-compiler`
3. Writes the generated Rust code to `$OUT_DIR/example_schema.rs`

```rust
let compiled = rasn_compiler::Compiler::<rasn_compiler::prelude::RasnBackend, _>::new()
    .add_asn_literal(&asn1_content)
    .compile_to_string()
    .expect("Failed to compile ASN.1 schema");
```

### Runtime Metadata Access

The generated code includes `inventory::submit!` macros that register type metadata:

```rust
inventory::submit! {
    rasn::types::TypeMetadata {
        name: "UserProfile",
        asn_type_name: "SEQUENCE",
        optionality: FieldOptionality::Required,
        is_extensible: false,
        constraints: &USER_PROFILE_CONSTRAINTS,
        fields: Some(&USER_PROFILE_FIELDS),
        // ... more metadata
    }
}
```

At runtime, the application uses `inventory::iter()` to access all registered metadata:

```rust
for metadata in inventory::iter::<TypeMetadata>() {
    // Access metadata fields directly
    println!("Type: {}", metadata.name);
    println!("ASN.1 Type: {}", metadata.asn_type_name);
    // ... inspect constraints, fields, etc.
}
```

## Building and Running

```bash
# Build the application
cargo build

# Run the metadata inspector
cargo run
```

## Sample Output

The application produces formatted output showing:

```
================================================================================
ASN.1 Metadata Inspector
================================================================================

Found 17 registered types

================================================================================
TYPE SUMMARY
================================================================================
Type Name                 ASN.1 Type           Extensible   Fields
--------------------------------------------------------------------------------
UserProfile               SEQUENCE             No           6
UserAccount               SEQUENCE             Yes          5
Message                   SEQUENCE             No           9
...

================================================================================
TYPE DETAILS: UserProfile
================================================================================
ASN.1 Type: SEQUENCE
Extensible: No
Recursive: No

Fields (6):
  [0] userId: UserId
     Optionality: Required
  [1] username: Username
     Optionality: Required
  [2] email: Email
     Optionality: Optional
  [3] age: Age
     Optionality: Optional
  [4] role: UserRole
     Optionality: Required
  [5] status: Status
     Optionality: Default: Enumerated value

================================================================================
CONSTRAINT ANALYSIS
================================================================================

Types with Value Constraints:
  UserId: Range { start: Some(1), end: Some(1000000) }
  Port: Range { start: Some(1), end: Some(65535) }
  Percentage: Range { start: Some(0), end: Some(100) }
  Age: Range { start: Some(0), end: Some(150) }

Types with Size Constraints:
  Username: Range { start: Some(3), end: Some(32) }
  Email: Range { start: Some(5), end: Some(255) }
  PhoneNumber: Range { start: Some(10), end: Some(15) }
...

================================================================================
FIELD STRUCTURE ANALYSIS
================================================================================
UserAccount (SEQUENCE)
  - profile: UserProfile
    UserProfile (SEQUENCE)
      - userId: UserId (INTEGER)
      - username: Username (UTF8String)
      - email: Email [OPTIONAL] (UTF8String)
      - age: Age [OPTIONAL] (INTEGER)
      - role: UserRole (ENUMERATED)
      - status: Status [DEFAULT] (ENUMERATED)
  - address: Address [OPTIONAL]
  - preferredContact: ContactMethod [OPTIONAL]
  - createdAt: UTF8String
  - lastLogin: UTF8String [OPTIONAL]
```

## Key API Usage Patterns

### Finding Specific Types

```rust
fn find_type(name: &str) -> Option<&'static TypeMetadata> {
    inventory::iter::<TypeMetadata>()
        .find(|m| m.name == name)
}
```

### Extracting Constraint Values

```rust
fn get_value_range(metadata: &TypeMetadata) -> Option<(Option<i128>, Option<i128>)> {
    for constraint in metadata.constraints {
        if let Constraint::Value(v) = constraint {
            if let Bounded::Range { start, end } = &*v.constraint {
                return Some((*start, *end));
            }
        }
    }
    None
}
```

### Traversing Field Hierarchies

```rust
fn traverse_fields(metadata: &TypeMetadata, depth: usize) {
    if let Some(fields) = metadata.fields {
        for field in fields {
            println!("{}{}: {}", "  ".repeat(depth), field.name, field.asn_type_name);

            // Recurse into nested structures
            if let Some(nested_fields) = field.fields {
                traverse_fields(field, depth + 1);
            }
        }
    }
}
```

## Use Cases

This metadata API enables various practical applications:

1. **Documentation Generators**: Automatically generate schema documentation with constraint information
2. **Validation Tools**: Build runtime validators that check data against ASN.1 constraints
3. **Schema Browsers**: Create interactive tools to explore ASN.1 schemas
4. **Test Data Generators**: Generate test data that respects type constraints
5. **Code Generators**: Generate bindings for other languages based on metadata
6. **Migration Tools**: Compare schemas to detect breaking changes
7. **Debugging Tools**: Inspect types and constraints during development

## API Reference

Key types used in this example:

- `TypeMetadata`: Core metadata structure containing all type information
- `Constraint`: Enum representing different constraint types (Value, Size, PermittedAlphabet, etc.)
- `FieldOptionality`: Enum for Required, Optional, or Default with value
- `DefaultValue`: Enum representing different default value types
- `Bounded<T>`: Generic constraint boundary (Range, Single, None)

## Learn More

- See the `rasn-compiler-tests/tests/metadata_api_validation.rs` for comprehensive API usage examples
- Check `rasn/src/types.rs` for full `TypeMetadata` structure definition
- Review `rasn/src/types/constraints.rs` for constraint types and helpers

## License

This example is part of the rasn project and shares the same license.
