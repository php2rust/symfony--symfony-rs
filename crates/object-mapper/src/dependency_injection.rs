//! Port of the `DependencyInjection` namespace of symfony/object-mapper.
//!
//! Upstream: none

pub mod reverse_mapping_pass;
pub mod services;

pub use reverse_mapping_pass::ReverseMappingPass;
