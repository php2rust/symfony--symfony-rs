//! The constructors of the route loaders of `security.php`. The routing
//! loader calls them (`__invoke()`) and gets a route collection object.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::Result;
use symfony_http_kernel::exception::to_thrown;
use symfony_http_kernel::services::argument;
use symfony_routing::exception::Error as RoutingError;
use symfony_routing::route_collection::{RouteCollection, RouteCollectionObject};

use super::object::{Method, ServiceObject};
use super::{add, iterable, string, type_error};
use crate::routing::LogoutRouteLoader;
use crate::routing::oidc_login_route_loader::{self, FirewallPaths, OidcLoginRouteLoader};
use crate::routing::protected_resource_metadata_route_loader::{
    self, ProtectedResourceMetadataRouteLoader,
};
use crate::routing::security_route_loader::{self, Loader, SecurityRouteLoader};

const LOGOUT_ROUTE_LOADER: &str = "Symfony\\Bundle\\SecurityBundle\\Routing\\LogoutRouteLoader";

/// A route loader service: its `__invoke()`.
struct RouteLoader(Loader);

const METHODS: &[Method<RouteLoader>] = &[("__invoke", |loader, _| {
    (loader.0)()
        .map(|collection| RouteCollectionObject::new(collection).to_value())
        .map_err(|e| thrown(&e))
})];

fn thrown(error: &RoutingError) -> Thrown {
    to_thrown(error)
}

/// A route loader service of class `class`.
fn loader_value(
    class: &str,
    loader: impl Fn() -> std::result::Result<RouteCollection, RoutingError> + Send + Sync + 'static,
) -> Value {
    ServiceObject::with_methods(class, &[], Arc::new(RouteLoader(Arc::new(loader))), METHODS)
}

/// `array<string, string>`: a path by firewall name.
fn paths(
    arguments: &PhpArray,
    class: &str,
    position: i64,
    name: &str,
) -> Result<Vec<(String, String)>> {
    let value = argument(arguments, position, name);
    let Some(array) = value.as_array() else {
        return Err(type_error(class, position, name, "array", &value));
    };
    Ok(array
        .iter()
        .map(|(firewall, path)| {
            (
                String::from_utf8_lossy(&firewall.bytes()).into_owned(),
                path.to_php_string()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
            )
        })
        .collect())
}

/// Declares to `registry` the constructors of the route loaders.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    // `new LogoutRouteLoader($logoutUris, $parameterName)`.
    add(registry, LOGOUT_ROUTE_LOADER, |arguments| {
        let loader = LogoutRouteLoader::new(
            paths(arguments, LOGOUT_ROUTE_LOADER, 0, "logoutUris")?,
            string(arguments, 1, "parameterName").unwrap_or_default(),
        );
        Ok(loader_value(LOGOUT_ROUTE_LOADER, move || loader.invoke()))
    });
    // `new OidcLoginRouteLoader($callbackUris, $callbackUrisParameter,
    // $startPaths, $startPathsParameter, $backChannelLogoutPaths,
    // $backChannelLogoutPathsParameter)`.
    add(registry, oidc_login_route_loader::CLASS, |arguments| {
        let class = oidc_login_route_loader::CLASS;
        let firewall_paths = |position, name, parameter| {
            Ok(FirewallPaths::new(
                paths(arguments, class, position, name)?,
                string(arguments, position + 1, parameter).unwrap_or_default(),
            ))
        };
        let loader = OidcLoginRouteLoader::new(
            firewall_paths(0, "callbackUris", "callbackUrisParameterName")?,
            firewall_paths(2, "startPaths", "startPathsParameterName")?,
            firewall_paths(
                4,
                "backChannelLogoutPaths",
                "backChannelLogoutPathsParameterName",
            )?,
        );
        Ok(loader_value(class, move || loader.invoke()))
    });
    // `new ProtectedResourceMetadataRouteLoader($paths, $parameterName)`.
    add(
        registry,
        protected_resource_metadata_route_loader::CLASS,
        |arguments| {
            let class = protected_resource_metadata_route_loader::CLASS;
            let loader = ProtectedResourceMetadataRouteLoader::new(
                paths(arguments, class, 0, "paths")?,
                string(arguments, 1, "parameterName").unwrap_or_default(),
            );
            Ok(loader_value(class, move || loader.invoke()))
        },
    );
    // `new SecurityRouteLoader($loaders)`.
    add(registry, security_route_loader::CLASS, |arguments| {
        let class = security_route_loader::CLASS;
        let loaders = iterable(arguments, class, 0, "loaders")?
            .values()?
            .iter()
            .map(|value| {
                ServiceObject::<RouteLoader>::of(value)
                    .map(|loader| Arc::clone(&loader.0))
                    .ok_or_else(|| type_error(class, 0, "loaders", "iterable<callable>", value))
            })
            .collect::<Result<Vec<Loader>>>()?;
        let loader = SecurityRouteLoader::new(loaders);
        Ok(loader_value(class, move || loader.invoke()))
    });
}
