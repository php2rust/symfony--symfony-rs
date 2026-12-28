//! Port of Symfony\Bundle\SecurityBundle\Routing\ProtectedResourceMetadataRouteLoader.php:
//! a
//! route that serves the RFC 9728 protected resource metadata document of each
//! `access_token` firewall that configures one.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Routing/ProtectedResourceMetadataRouteLoader.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString};
use symfony_dependency_injection::config::container_parameters_resource::ContainerParametersResource;
use symfony_routing::exception::{Class, Error};
use symfony_routing::route_collection::RouteCollection;

use super::oidc_login_route_loader::controller_route;
use super::paths_value;

/// `ProtectedResourceMetadataRouteLoader::class`.
pub const CLASS: &str =
    "Symfony\\Bundle\\SecurityBundle\\Routing\\ProtectedResourceMetadataRouteLoader";

/// `final class ProtectedResourceMetadataRouteLoader`.
#[derive(Debug, Clone)]
pub struct ProtectedResourceMetadataRouteLoader {
    paths: Vec<(String, String)>,
    parameter_name: String,
}

impl ProtectedResourceMetadataRouteLoader {
    /// `new ProtectedResourceMetadataRouteLoader($paths, $parameterName)`:
    /// the well-known paths by firewall name, and the name of the container
    /// parameter that holds them.
    pub fn new(paths: Vec<(String, String)>, parameter_name: impl Into<String>) -> Self {
        Self {
            paths,
            parameter_name: parameter_name.into(),
        }
    }

    /// `__invoke()`.
    ///
    /// # Errors
    ///
    /// A `LogicException` when two firewalls use the same path.
    pub fn invoke(&self) -> Result<RouteCollection, Error> {
        let mut collection = RouteCollection::new();
        let mut parameters = PhpArray::new();
        parameters.insert(self.parameter_name.as_str(), paths_value(&self.paths));
        collection.add_resource(Arc::new(ContainerParametersResource::new(parameters)));

        let mut firewalls: Vec<(&str, &str)> = Vec::new();
        for (firewall_name, path) in &self.paths {
            // the route carries the firewall name, so two firewalls cannot share a path:
            // one would serve the metadata document of the other
            if let Some((_, other)) = firewalls.iter().find(|(known, _)| known == path) {
                return Err(Error::new(
                    Class::PhpLogic,
                    format!(
                        "The \"{other}\" and \"{firewall_name}\" firewalls both serve their protected resource metadata at \"{path}\"; give each firewall a \"resource\" with its own path component, as described in RFC 9728, Section 3.1."
                    ),
                ));
            }

            firewalls.push((path, firewall_name));
            let mut route = controller_route(
                path,
                "security.authenticator.access_token.protected_resource_metadata_controller",
                firewall_name,
            )?;
            route.set_methods(["GET", "OPTIONS"]);
            let name = format!("_oauth_protected_resource_metadata_{firewall_name}");
            collection.add(PhpString::from(name.as_str()), route, 0);
        }

        Ok(collection)
    }
}
