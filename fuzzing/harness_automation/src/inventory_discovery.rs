use crate::config::Config;
use log::{debug, info, warn};

/// Discover all ASN.1 types registered in the inventory
pub fn discover_types() -> Vec<String> {
    info!("Discovering ASN.1 types from inventory...");

    let types: Vec<String> = asn1_types::inventory::iter_all()
        .filter_map(|m| m.identifier.map(|id| id.to_string()))
        .collect();

    info!("Discovered {} ASN.1 types from inventory", types.len());
    debug!("Types: {:?}", types);

    types
}

/// Discover all ASN.1 types, sorted alphabetically
pub fn discover_types_sorted() -> Vec<String> {
    let mut types = discover_types();
    types.sort();
    types
}

/// Check if a specific type exists in the inventory
pub fn type_exists(type_name: &str) -> bool {
    asn1_types::inventory::exists_by_identifier(type_name)
}

/// Get detailed information about types in the inventory
pub fn get_type_info() -> Vec<asn1_types::TypeMetadata> {
    asn1_types::inventory::iter_all().cloned().collect()
}

/// Discover only top-level ASN.1 types (filtering out nested/field types)
///
/// A type is considered "top-level" if:
/// 1. It doesn't start with "Anonymous" (generated inner types)
/// 2. It has a "TypeName ::=" definition in the ASN.1 spec files
///
/// If `require_asn1_file` is true, returns an error if any non-Anonymous type
/// cannot be found in the spec files (used when {asn1_file} placeholder is in use).
pub fn discover_top_level_types(config: &Config, require_asn1_file: bool) -> Vec<String> {
    info!("Discovering top-level ASN.1 types from inventory...");

    let all_types: Vec<String> = asn1_types::inventory::iter_all()
        .filter_map(|m| m.identifier.map(|id| id.to_string()))
        .collect();

    info!("Found {} total types in inventory", all_types.len());

    // Filter to only top-level types
    let mut top_level_types = Vec::new();
    let mut non_top_level_count = 0;
    let mut missing_types: Vec<String> = Vec::new();

    for type_name in &all_types {
        if config.is_top_level_type(type_name) {
            top_level_types.push(type_name.clone());
        } else {
            non_top_level_count += 1;
            debug!("Filtering out non-top-level type: {}", type_name);
        }
    }

    info!(
        "Discovered {} top-level types (filtered out {} non-top-level types including Anonymous and nested/field types)",
        top_level_types.len(),
        non_top_level_count
    );

    if require_asn1_file {
        for type_name in &top_level_types {
            if config.find_asn1_file_for_type(type_name).is_none() {
                missing_types.push(type_name.clone());
            }
        }

        if !missing_types.is_empty() {
            let sample: Vec<_> = missing_types.iter().take(10).collect();
            panic!(
                "Failed to find ASN.1 specification files for {} top-level types. \
                 This indicates a configuration problem with asn1_specs_dir. \
                 Sample missing types: {:?}{}",
                missing_types.len(),
                sample,
                if missing_types.len() > 10 { " ..." } else { "" }
            );
        }
    }

    if top_level_types.is_empty() {
        warn!("No top-level types found! Check that asn1_specs_dir is configured correctly.");
    }

    top_level_types
}

/// Discover top-level ASN.1 types, sorted alphabetically
///
/// If `require_asn1_file` is true, panics if any non-Anonymous type
/// cannot be found in the spec files.
pub fn discover_top_level_types_sorted(config: &Config, require_asn1_file: bool) -> Vec<String> {
    let mut types = discover_top_level_types(config, require_asn1_file);
    types.sort();
    types
}
