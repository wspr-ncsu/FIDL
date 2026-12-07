//! Minimal inventory utilities for ASN.1 type lookup
//!
//! Provides shared functions for accessing TypeMetadata from the inventory,
//! used by both forkserver and harness_automation.

use rasn::types::TypeMetadata;

/// Find type metadata by Rust struct name (e.g., "WLANName")
pub fn find_by_name(name: &str) -> Option<&'static TypeMetadata> {
    inventory::iter::<TypeMetadata>().find(|m| m.name == name)
}

/// Find type metadata by ASN.1 identifier
pub fn find_by_identifier(identifier: &str) -> Option<&'static TypeMetadata> {
    inventory::iter::<TypeMetadata>().find(|m| m.identifier == Some(identifier))
}

/// Check if a type exists by Rust struct name
pub fn exists_by_name(name: &str) -> bool {
    inventory::iter::<TypeMetadata>().any(|m| m.name == name)
}

/// Check if a type exists by ASN.1 identifier
pub fn exists_by_identifier(identifier: &str) -> bool {
    inventory::iter::<TypeMetadata>().any(|m| m.identifier == Some(identifier))
}

/// Iterator over all registered TypeMetadata
pub fn iter_all() -> impl Iterator<Item = &'static TypeMetadata> {
    inventory::iter::<TypeMetadata>()
}
