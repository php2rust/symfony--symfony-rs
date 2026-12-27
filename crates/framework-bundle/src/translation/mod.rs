//! The `Translation` namespace: the translator that 8.2 moved to the
//! Translation component, under its old path ([`crate::moved_classes`]).
//!
//! Upstream: none

pub use symfony_translation::dependency_injection::Translator;
pub use symfony_translation::dependency_injection::translator_object::{
    LocatorContainer, TRANSLATOR, translator_value,
};
