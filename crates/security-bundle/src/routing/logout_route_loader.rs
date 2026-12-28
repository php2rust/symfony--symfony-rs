//! Port of Symfony\Bundle\SecurityBundle\Routing\LogoutRouteLoader.php: one
//! `_logout_<firewall>` route per logout path, and aliases for the
//! firewalls that share a path.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Routing/LogoutRouteLoader.php

use std::collections::HashMap;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_dependency_injection::config::container_parameters_resource::ContainerParametersResource;
use symfony_routing::exception::Error;
use symfony_routing::route::Route;
use symfony_routing::route_collection::RouteCollection;

/// `final class LogoutRouteLoader`.
#[derive(Debug, Clone)]
pub struct LogoutRouteLoader {
    logout_uris: Vec<(String, String)>,
    parameter_name: String,
}

impl LogoutRouteLoader {
    /// `new LogoutRouteLoader($logoutUris, $parameterName)`: the logout
    /// URIs by firewall name, and the name of the container parameter
    /// that holds them.
    pub fn new(logout_uris: Vec<(String, String)>, parameter_name: impl Into<String>) -> Self {
        Self {
            logout_uris,
            parameter_name: parameter_name.into(),
        }
    }

    /// `__invoke()`.
    ///
    /// # Errors
    ///
    /// What the route collection throws for an alias.
    pub fn invoke(&self) -> Result<RouteCollection, Error> {
        let mut collection = RouteCollection::new();
        let mut uris = PhpArray::new();
        for (firewall_name, logout_path) in &self.logout_uris {
            uris.insert(firewall_name.as_str(), Value::from(logout_path.as_str()));
        }
        let mut parameters = PhpArray::new();
        parameters.insert(self.parameter_name.as_str(), Value::Array(uris));
        collection.add_resource(Arc::new(ContainerParametersResource::new(parameters)));

        let mut route_names: HashMap<&str, String> = HashMap::new();
        for (firewall_name, logout_path) in &self.logout_uris {
            let route_name = format!("_logout_{firewall_name}");

            if let Some(existing) = route_names.get(logout_path.as_str()) {
                collection.add_alias(route_name.as_bytes(), existing.as_bytes())?;
            } else {
                collection.add(
                    PhpString::from(route_name.as_str()),
                    Route::new(logout_path.as_str())?,
                    0,
                );
                route_names.insert(logout_path, route_name);
            }
        }

        Ok(collection)
    }
}
