//! Metadata Inspector - A sample application demonstrating the rasn metadata API
//!
//! This application shows how to use the `inventory` crate to inspect ASN.1 type
//! metadata at runtime. It demonstrates:
//! - Iterating through all registered types
//! - Inspecting type properties (name, ASN.1 type, extensibility)
//! - Examining constraints (value ranges, size limits)
//! - Exploring field structures (nested types, optionality, defaults)
//! - Navigating complex nested structures

#![allow(dead_code, unused_imports)]

use rasn::prelude::*;
use rasn::types::{Constraint, TypeMetadata, FieldOptionality, DefaultValue};
use rasn::types::constraints::{Bounded, Value, Size};

// Include the generated ASN.1 schema
mod example_schema {
    use rasn::prelude::*;
    include!(concat!(env!("OUT_DIR"), "/example_schema.rs"));
}

// Re-export for easier access
use example_schema::example_schema::*;

fn main() {
    println!("{}", "=".repeat(80));
    println!("ASN.1 Metadata Inspector");
    println!("{}", "=".repeat(80));
    println!();

    // Collect all metadata using the inventory API
    let all_metadata: Vec<&TypeMetadata> = inventory::iter::<TypeMetadata>().collect();

    println!("Found {} registered types\n", all_metadata.len());

    // Display summary of all types
    print_types_summary(&all_metadata);
    println!();

    // Display detailed information for interesting types
    print_detailed_type_info(&all_metadata, "UserProfile");
    print_detailed_type_info(&all_metadata, "UserAccount");
    print_detailed_type_info(&all_metadata, "Message");
    print_detailed_type_info(&all_metadata, "UserRole");
    print_detailed_type_info(&all_metadata, "ContactMethod");

    // Demonstrate constraint inspection
    println!("\n{}", "=".repeat(80));
    println!("CONSTRAINT ANALYSIS");
    println!("{}", "=".repeat(80));
    analyze_constraints(&all_metadata);

    // Demonstrate field traversal
    println!("\n{}", "=".repeat(80));
    println!("FIELD STRUCTURE ANALYSIS");
    println!("{}", "=".repeat(80));
    analyze_field_structure(&all_metadata, "UserAccount", 0);
}

/// Print a summary table of all registered types
fn print_types_summary(all_metadata: &[&TypeMetadata]) {
    println!("{}", "=".repeat(80));
    println!("TYPE SUMMARY");
    println!("{}", "=".repeat(80));
    println!("{:<25} {:<20} {:<12} {:<10}", "Type Name", "ASN.1 Type", "Extensible", "Fields");
    println!("{}", "-".repeat(80));

    for meta in all_metadata {
        let field_count = meta.fields.map(|f| f.len()).unwrap_or(0);
        let extensible = if meta.is_extensible { "Yes" } else { "No" };
        println!("{:<25} {:<20} {:<12} {:<10}",
            meta.name,
            meta.asn_type_name,
            extensible,
            field_count
        );
    }
}

/// Print detailed information about a specific type
fn print_detailed_type_info(all_metadata: &[&TypeMetadata], type_name: &str) {
    let meta = match all_metadata.iter().find(|m| m.name == type_name) {
        Some(m) => m,
        None => {
            println!("\nType '{}' not found", type_name);
            return;
        }
    };

    println!("\n{}", "=".repeat(80));
    println!("TYPE DETAILS: {}", meta.name);
    println!("{}", "=".repeat(80));
    println!("ASN.1 Type: {}", meta.asn_type_name);
    println!("Extensible: {}", if meta.is_extensible { "Yes" } else { "No" });
    println!("Recursive: {}", if meta.is_recursive { "Yes" } else { "No" });

    // Print constraints
    if !meta.constraints.is_empty() {
        println!("\nConstraints:");
        for constraint in meta.constraints {
            print_constraint(constraint, 1);
        }
    }

    // Print enumerated values if applicable
    if let Some(identifiers) = meta.enumerated_identifiers {
        println!("\nEnumerated Values:");
        for (i, identifier) in identifiers.iter().enumerate() {
            let discriminant = meta.enumerated_discriminants
                .and_then(|d| d.get(i))
                .map(|d| d.to_string())
                .unwrap_or_else(|| "?".to_string());
            println!("  - {} = {}", identifier, discriminant);
        }
    }

    // Print fields
    if let Some(fields) = meta.fields {
        println!("\nFields ({}):", fields.len());
        for (i, field) in fields.iter().enumerate() {
            print_field_info(field, 1, i);
        }
    }
}

/// Print information about a single field
fn print_field_info(field: &TypeMetadata, indent: usize, index: usize) {
    let indent_str = "  ".repeat(indent);

    println!("{}[{}] {}: {}", indent_str, index, field.name, field.asn_type_name);

    // Print optionality
    let optionality = match &field.optionality {
        FieldOptionality::Required => "Required".to_string(),
        FieldOptionality::Optional => "Optional".to_string(),
        FieldOptionality::Default(default) => {
            format!("Default: {}", format_default_value(default))
        }
    };
    println!("{}   Optionality: {}", indent_str, optionality);

    // Print constraints if any
    if !field.constraints.is_empty() {
        println!("{}   Constraints:", indent_str);
        for constraint in field.constraints {
            print_constraint(constraint, indent + 2);
        }
    }

    // Print tag if present
    if let Some(tag) = field.tag {
        println!("{}   Tag: {:?}", indent_str, tag);
    }
}

/// Format a default value for display
fn format_default_value(default: &DefaultValue) -> String {
    match default {
        DefaultValue::Integer(i) => i.to_string(),
        DefaultValue::String(s) => format!("\"{}\"", s),
        DefaultValue::Boolean(b) => b.to_string(),
        DefaultValue::Null => "NULL".to_string(),
        DefaultValue::Real(r) => r.to_string(),
        DefaultValue::BitString(bs) => format!("{:?}", bs),
        DefaultValue::OctetString(os) => format!("{:?}", os),
        DefaultValue::Enumerated(_) => "Enumerated value".to_string(),
        DefaultValue::Reference(_) => "Reference to type".to_string(),
        DefaultValue::Choice { .. } => "Choice value".to_string(),
        DefaultValue::SequenceOrSet(_) => "Sequence/Set value".to_string(),
    }
}

/// Print constraint information
fn print_constraint(constraint: &Constraint, indent: usize) {
    let indent_str = "  ".repeat(indent);

    match constraint {
        Constraint::Value(v) => {
            // Value derefs to Bounded<i128>
            let bounded = &*v.constraint;
            match bounded {
                Bounded::Range { start, end } => {
                    let start_str = start.map(|s| s.to_string()).unwrap_or_else(|| "MIN".to_string());
                    let end_str = end.map(|e| e.to_string()).unwrap_or_else(|| "MAX".to_string());
                    println!("{}Value: {}..{}", indent_str, start_str, end_str);
                }
                Bounded::Single(val) => {
                    println!("{}Value: {}", indent_str, val);
                }
                Bounded::None => {
                    println!("{}Value: unconstrained", indent_str);
                }
            }
        }
        Constraint::Size(s) => {
            // Size derefs to Bounded<usize>
            let bounded = &*s.constraint;
            match bounded {
                Bounded::Range { start, end } => {
                    let start_str = start.map(|s| s.to_string()).unwrap_or_else(|| "0".to_string());
                    let end_str = end.map(|e| e.to_string()).unwrap_or_else(|| "MAX".to_string());
                    println!("{}Size: {}..{}", indent_str, start_str, end_str);
                }
                Bounded::Single(val) => {
                    println!("{}Size: {}", indent_str, val);
                }
                Bounded::None => {
                    println!("{}Size: unconstrained", indent_str);
                }
            }
        }
        Constraint::PermittedAlphabet(pa) => {
            println!("{}PermittedAlphabet: {} characters", indent_str, pa.constraint.as_inner().len());
        }
        Constraint::Extensible => {
            println!("{}Extensible", indent_str);
        }
        Constraint::Pattern(p) => {
            println!("{}Pattern: {}", indent_str, p.pattern);
        }
        Constraint::Table(t) => {
            println!("{}Table: {}", indent_str, t.object_set_name);
        }
        Constraint::Containing(_c) => {
            println!("{}Containing: (constraint type)", indent_str);
        }
        Constraint::UserDefined(u) => {
            println!("{}UserDefined: {}", indent_str, u.definition);
        }
        Constraint::PropertySettings(ps) => {
            println!("{}PropertySettings: {}", indent_str, ps.settings);
        }
    }
}

/// Analyze and display constraints across all types
fn analyze_constraints(all_metadata: &[&TypeMetadata]) {
    println!("\nTypes with Value Constraints:");
    for meta in all_metadata {
        for constraint in meta.constraints {
            if let Constraint::Value(v) = constraint {
                println!("  {}: {:?}", meta.name, &*v.constraint);
            }
        }
    }

    println!("\nTypes with Size Constraints:");
    for meta in all_metadata {
        for constraint in meta.constraints {
            if let Constraint::Size(s) = constraint {
                println!("  {}: {:?}", meta.name, &*s.constraint);
            }
        }
    }
}

/// Recursively analyze field structure
fn analyze_field_structure(all_metadata: &[&TypeMetadata], type_name: &str, depth: usize) {
    if depth > 5 {
        println!("{}... (max depth reached)", "  ".repeat(depth));
        return;
    }

    let meta = match all_metadata.iter().find(|m| m.name == type_name) {
        Some(m) => m,
        None => return,
    };

    let indent = "  ".repeat(depth);
    println!("{}{} ({})", indent, meta.name, meta.asn_type_name);

    if let Some(fields) = meta.fields {
        for field in fields {
            let optionality = match &field.optionality {
                FieldOptionality::Required => "",
                FieldOptionality::Optional => " [OPTIONAL]",
                FieldOptionality::Default(_) => " [DEFAULT]",
            };

            println!("{}  - {}: {}{}", indent, field.name, field.asn_type_name, optionality);

            // If this field references another type, recurse
            if field.fields.is_none() && !is_primitive_type(field.asn_type_name) {
                analyze_field_structure(all_metadata, field.asn_type_name, depth + 2);
            }
        }
    }
}

/// Check if a type name is a primitive ASN.1 type
fn is_primitive_type(type_name: &str) -> bool {
    matches!(type_name,
        "INTEGER" | "BOOLEAN" | "OCTET STRING" | "BIT STRING" |
        "UTF8String" | "IA5String" | "PrintableString" | "NumericString" |
        "VisibleString" | "GeneralString" | "BMPString" | "UniversalString" |
        "OBJECT IDENTIFIER" | "NULL" | "ENUMERATED"
    )
}
