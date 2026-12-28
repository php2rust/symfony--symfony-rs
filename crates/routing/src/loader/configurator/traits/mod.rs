//! `Symfony\Component\Routing\Loader\Configurator\Traits`: the code the
//! configurators and the file loaders share, as functions on a
//! collection.
//!
//! Upstream: none

pub mod add_trait;
pub mod glob_resource_trait;
pub mod host_trait;
pub mod localized_route_trait;
pub mod prefix_trait;
pub mod route_trait;

pub use add_trait::AddTrait;
pub use glob_resource_trait::track_glob_resource;
pub use host_trait::add_host;
pub use localized_route_trait::{Links, create_localized_route};
use php2rs_compatibility_tools::value::{Key, Value};
pub use prefix_trait::add_prefix;
pub use route_trait::RouteTrait;

/// `(string) $value`; arrays and objects that cannot be strings give `''`.
pub(crate) fn bytes_of(value: &Value) -> Vec<u8> {
    value
        .to_php_string_or_stringable()
        .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
}

/// `$key` of a `foreach ($array as $key => ...)`, as a string.
pub(crate) fn key_of(key: &Key) -> Vec<u8> {
    crate::php::key_bytes(key)
}
