//! symfony/framework-bundle. So far: the bundle (`FrameworkBundle`), its
//! own compiler passes
//! (`DependencyInjection\Compiler\*` and
//! `DependencyInjection\VirtualRequestStackPass`), its configuration tree
//! (`DependencyInjection\Configuration`), its service files
//! (`Resources/config/*.php`, in [`resources::config`]) and most of its
//! extension (`DependencyInjection\FrameworkExtension`).
//!
//! The passes work on symfony-dependency-injection's `ContainerBuilder`,
//! which runs no PHP: a class is its class metadata in the container's
//! class registry, and a static method a pass calls
//! (`$collectorClass::getTemplate()`) is the value the metadata gives.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod cache_warmer;
pub mod data_collector;
pub mod dependency_injection;
pub mod framework_bundle;
pub mod kernel;
pub mod resources;
pub mod test;

pub use framework_bundle::FrameworkBundle;
use php_value::Value;
use symfony_dependency_injection::{Error, ErrorKind, Reference};

/// `(string) $value` of a reference, an alias or a string.
fn id_of(value: &Value) -> String {
    if let Some(reference) = Reference::from_value(value) {
        return reference.id().to_string();
    }
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `$id && '.' !== $id[0]`: a non-empty id other than `"0"` that does not
/// start with a dot.
fn is_visible_id(id: &str) -> bool {
    !id.is_empty() && id != "0" && !id.starts_with('.')
}

/// PHP's `Error` (a call on `null`, for example).
fn php_error(message: String) -> Error {
    Error::new(ErrorKind::Other("Error".to_string()), message)
}
