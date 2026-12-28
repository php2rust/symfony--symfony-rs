//! Tests of the `Routing` namespace.
//!
//! Upstream: none

mod logout_route_loader_test;
mod oidc_login_route_loader_test;
mod protected_resource_metadata_route_loader_test;
mod security_route_loader_test;

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_config::resource::ResourceInterface;
use symfony_dependency_injection::config::container_parameters_resource::ContainerParametersResource;
use symfony_routing::exception::Error;
use symfony_routing::route_collection::RouteCollection;

/// The paths by firewall name.
fn paths(paths: &[(&str, &str)]) -> Vec<(String, String)> {
    paths
        .iter()
        .map(|(firewall, path)| ((*firewall).to_owned(), (*path).to_owned()))
        .collect()
}

/// The same paths as a PHP array.
fn array(paths: &[(&str, &str)]) -> Value {
    let mut array = PhpArray::new();
    for &(firewall, path) in paths {
        array.insert(firewall, Value::from(path));
    }
    Value::Array(array)
}

/// `getParameters()` of a `ContainerParametersResource`.
fn parameters(resource: &Arc<dyn ResourceInterface>) -> &PhpArray {
    resource
        .as_any()
        .and_then(|any| any.downcast_ref::<ContainerParametersResource>())
        .expect("a ContainerParametersResource")
        .get_parameters()
}

/// The loader throws a `\LogicException` with this message.
fn assert_logic_exception(result: Result<RouteCollection, Error>, message: &str) {
    let Err(error) = result else {
        panic!("no exception");
    };
    assert_eq!("LogicException", error.class().name());
    assert_eq!(message, error.message().to_string_lossy());
}
