//! The Twig extensions of the bundle (`Extension/`).
//!
//! Upstream: none

mod attribute_callables_extension;

pub use attribute_callables_extension::AttributeCallablesExtension;
pub(crate) use attribute_callables_extension::register_classes;
