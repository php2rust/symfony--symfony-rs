//! `Symfony\Component\Routing\Attribute`: the `#[Route]` attribute and
//! its `DeprecatedAlias`.
//!
//! Upstream: none

pub mod deprecated_alias;
pub mod route;

pub use deprecated_alias::DeprecatedAlias;
use php_value::{PhpString, Value};
pub use route::{Route, RouteAlias, RouteArguments, RoutePath};

/// `(string) $value` where PHP converts with a warning at most: an array
/// is `"Array"`, an object without `__toString()` an empty string here.
pub(crate) fn string_value(value: &Value) -> PhpString {
    value.to_php_string().unwrap_or_else(|| match value {
        Value::Array(_) => PhpString::from("Array"),
        _ => PhpString::default(),
    })
}
