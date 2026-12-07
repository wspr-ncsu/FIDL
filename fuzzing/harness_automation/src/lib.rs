pub mod config;
pub mod executor;
pub mod failed_jobs;
pub mod inventory_discovery;
pub mod job;
pub mod job_analysis;
pub mod job_generation;
pub mod progress;
pub mod state;

// Force linking of asn1_types to ensure inventory registrations are included
// The generated ASN.1 types contain inventory::submit! macros that register
// TypeMetadata. By referencing this crate, we ensure the linker includes it.
#[allow(unused_imports)]
use asn1_types as _;
