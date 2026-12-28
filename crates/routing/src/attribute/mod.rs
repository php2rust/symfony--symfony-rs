//! `Symfony\Component\Routing\Attribute`: the `#[Route]` attribute and
//! its `DeprecatedAlias`, and the attributes of route loaders and condition
//! services.
//!
//! Upstream: none

pub mod as_route_loader;
pub mod as_routing_condition_service;
pub mod deprecated_alias;
pub mod route;

pub use as_route_loader::AsRouteLoader;
pub use as_routing_condition_service::AsRoutingConditionService;
pub use deprecated_alias::DeprecatedAlias;
use php2rs_compatibility_tools::value::{PhpString, Value};
pub use route::{Route, RouteAlias, RouteArguments, RoutePath};

/// `(string) $value` where PHP converts with a warning at most: an array
/// is `"Array"`, an object without `__toString()` an empty string here.
pub(crate) fn string_value(value: &Value) -> PhpString {
    value.to_php_string().unwrap_or_else(|| match value {
        Value::Array(_) => PhpString::from("Array"),
        _ => PhpString::default(),
    })
}
