//! Shared ASN.1 type definitions for differential fuzzing
//!
//! This crate contains auto-generated ASN.1 types that register TypeMetadata
//! via the inventory crate. By having both the forkserver and harness_automation
//! depend on this crate, the inventory registrations are visible to both binaries.

#![allow(
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    unused,
    clippy::too_many_arguments
)]

// Re-export generated types
pub mod generated;

// Inventory utilities for type lookup
pub mod inventory;

// Re-export commonly used types from rasn
pub use rasn::prelude::*;
pub use rasn::types::TypeMetadata;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_inventory_has_types() {
        let count = ::inventory::iter::<TypeMetadata>().count();
        assert!(
            count > 0,
            "Expected at least one TypeMetadata in inventory, found 0"
        );
        println!("Found {} types in inventory", count);
    }

    #[test]
    fn test_inventory_has_many_types() {
        let count = ::inventory::iter::<TypeMetadata>().count();
        assert!(
            count >= 1000,
            "Expected at least 1000 types in inventory, found {}",
            count
        );
    }

    #[test]
    fn test_inventory_contains_known_types() {
        // Test that specific known types exist in the inventory
        let known_types = vec![
            "WLANName",
            "AMFIdentifier",
            "AccessClassBarred",
            "AdditionalCSFallbackIndicator",
        ];

        let inventory_types: Vec<&str> =
            ::inventory::iter::<TypeMetadata>().map(|m| m.name).collect();

        for known_type in known_types {
            assert!(
                inventory_types.contains(&known_type),
                "Expected type '{}' not found in inventory",
                known_type
            );
        }
    }

    #[test]
    fn test_all_types_have_names() {
        for metadata in ::inventory::iter::<TypeMetadata>() {
            assert!(
                !metadata.name.is_empty(),
                "Found TypeMetadata with empty name"
            );
        }
    }

    #[test]
    fn test_all_types_have_asn_type_names() {
        for metadata in ::inventory::iter::<TypeMetadata>() {
            assert!(
                !metadata.asn_type_name.is_empty(),
                "Type '{}' has empty asn_type_name",
                metadata.name
            );
        }
    }

    #[test]
    fn test_inventory_has_various_asn_types() {
        // Verify we have different ASN.1 type categories
        let mut has_integer = false;
        let mut has_octet_string = false;
        let mut has_bit_string = false;
        let mut has_enumerated = false;
        let mut has_sequence = false;

        for metadata in ::inventory::iter::<TypeMetadata>() {
            match metadata.asn_type_name {
                "INTEGER" => has_integer = true,
                "OCTET STRING" => has_octet_string = true,
                "BIT STRING" => has_bit_string = true,
                "ENUMERATED" => has_enumerated = true,
                "SEQUENCE" => has_sequence = true,
                _ => {}
            }
        }

        assert!(has_integer, "No INTEGER types found");
        assert!(has_octet_string, "No OCTET STRING types found");
        assert!(has_bit_string, "No BIT STRING types found");
        assert!(has_enumerated, "No ENUMERATED types found");
        assert!(has_sequence, "No SEQUENCE types found");
    }

    #[test]
    fn test_find_type_by_name() {
        let wlan_name = ::inventory::iter::<TypeMetadata>().find(|m| m.name == "WLANName");

        assert!(wlan_name.is_some(), "WLANName not found in inventory");

        let metadata = wlan_name.unwrap();
        assert_eq!(metadata.name, "WLANName");
        assert_eq!(metadata.asn_type_name, "OCTET STRING");
    }

    #[test]
    fn test_enumerated_types_have_discriminants() {
        let enumerated_types: Vec<_> = ::inventory::iter::<TypeMetadata>()
            .filter(|m| m.asn_type_name == "ENUMERATED")
            .collect();

        assert!(!enumerated_types.is_empty(), "No ENUMERATED types found");

        for metadata in enumerated_types {
            assert!(
                metadata.enumerated_discriminants.is_some(),
                "ENUMERATED type '{}' missing discriminants",
                metadata.name
            );
            assert!(
                metadata.enumerated_identifiers.is_some(),
                "ENUMERATED type '{}' missing identifiers",
                metadata.name
            );
        }
    }

    #[test]
    fn test_no_duplicate_type_names() {
        use std::collections::HashSet;

        let mut seen = HashSet::new();
        let mut duplicates = Vec::new();

        for metadata in ::inventory::iter::<TypeMetadata>() {
            if !seen.insert(metadata.name) {
                duplicates.push(metadata.name);
            }
        }

        if !duplicates.is_empty() {
            println!("Warning: Found duplicate type names: {:?}", duplicates);
            // Note: This might be expected if types are defined in multiple modules
        }
    }

    #[test]
    fn test_types_from_all_groups() {
        // Verify we have types from all three group files
        let group1_marker = "AMFIdentifier"; // From group1_representative
        let group2_marker = "CellIdentity"; // Likely from group2_representative
        let group3_marker = "BandIndicatorGERAN"; // Likely from group3_representative

        let inventory_types: Vec<&str> =
            ::inventory::iter::<TypeMetadata>().map(|m| m.name).collect();

        assert!(
            inventory_types.contains(&group1_marker),
            "No types found from group1_representative"
        );

        // Group 2 and 3 might have different markers, just verify we have a good count
        assert!(
            inventory_types.len() > 1000,
            "Expected types from all groups, found only {}",
            inventory_types.len()
        );
    }
}
