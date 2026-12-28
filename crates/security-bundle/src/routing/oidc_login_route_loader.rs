//! Port of Symfony\Bundle\SecurityBundle\Routing\OidcLoginRouteLoader.php:
//! a route
//! for the callback path, the start path and the back-channel logout path of
//! each `oidc_login` firewall.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Routing/OidcLoginRouteLoader.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, php_array};
use symfony_dependency_injection::config::container_parameters_resource::ContainerParametersResource;
use symfony_routing::exception::{Class, Error};
use symfony_routing::route::Route;
use symfony_routing::route_collection::RouteCollection;

use super::paths_value;

/// `OidcLoginRouteLoader::class`.
pub const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\Routing\\OidcLoginRouteLoader";

/// Some paths by firewall name, and the name of the container parameter
/// that holds them.
#[derive(Debug, Clone, Default)]
pub struct FirewallPaths {
    /// The paths by firewall name.
    pub paths: Vec<(String, String)>,
    /// The name of the container parameter.
    pub parameter_name: String,
}

impl FirewallPaths {
    /// `$paths, $pathsParameterName`.
    pub fn new(paths: Vec<(String, String)>, parameter_name: impl Into<String>) -> Self {
        Self {
            paths,
            parameter_name: parameter_name.into(),
        }
    }
}

/// `final class OidcLoginRouteLoader`.
#[derive(Debug, Clone)]
pub struct OidcLoginRouteLoader {
    callback_uris: FirewallPaths,
    start_paths: FirewallPaths,
    back_channel_logout_paths: FirewallPaths,
}

impl OidcLoginRouteLoader {
    /// `new OidcLoginRouteLoader($callbackUris,
    /// $callbackUrisParameterName, $startPaths, $startPathsParameterName,
    /// $backChannelLogoutPaths, $backChannelLogoutPathsParameterName)`.
    pub fn new(
        callback_uris: FirewallPaths,
        start_paths: FirewallPaths,
        back_channel_logout_paths: FirewallPaths,
    ) -> Self {
        Self {
            callback_uris,
            start_paths,
            back_channel_logout_paths,
        }
    }

    /// `__invoke()`.
    ///
    /// # Errors
    ///
    /// A `LogicException` when two firewalls use the same start path or the
    /// same back-channel logout path.
    pub fn invoke(&self) -> Result<RouteCollection, Error> {
        let mut collection = RouteCollection::new();
        let mut parameters = PhpArray::new();
        for paths in [
            &self.callback_uris,
            &self.start_paths,
            &self.back_channel_logout_paths,
        ] {
            parameters.insert(paths.parameter_name.as_str(), paths_value(&paths.paths));
        }
        collection.add_resource(Arc::new(ContainerParametersResource::new(parameters)));

        let mut route_names: Vec<(&str, String)> = Vec::new();
        for (firewall_name, callback_path) in &self.callback_uris.paths {
            let route_name = format!("_oidc_login_callback_{firewall_name}");

            if let Some((_, known)) = route_names.iter().find(|(path, _)| path == callback_path) {
                collection.add_alias(route_name.as_bytes(), known.as_bytes())?;
            } else {
                collection.add(
                    PhpString::from(route_name.as_str()),
                    Route::new(callback_path.as_str())?,
                    0,
                );
                route_names.push((callback_path, route_name));
            }
        }

        let mut start_firewalls: Vec<(&str, &str)> = Vec::new();
        for (firewall_name, start_path) in &self.start_paths.paths {
            // the route carries the firewall name, so unlike a callback path, a start
            // path cannot be shared: the route of one firewall would start the other's flow
            if let Some((_, other)) = start_firewalls.iter().find(|(path, _)| path == start_path) {
                return Err(Error::new(
                    Class::PhpLogic,
                    format!(
                        "The \"{other}\" and \"{firewall_name}\" firewalls both use \"{start_path}\" as their oidc_login \"start_path\"; give each firewall its own."
                    ),
                ));
            }

            start_firewalls.push((start_path, firewall_name));
            let route = controller_route(
                start_path,
                "security.authenticator.oidc_login.start_controller",
                firewall_name,
            )?;
            let name = format!("_oidc_login_start_{firewall_name}");
            collection.add(PhpString::from(name.as_str()), route, 0);
        }

        let mut logout_firewalls: Vec<(&str, &str)> = Vec::new();
        for (firewall_name, logout_path) in &self.back_channel_logout_paths.paths {
            // the route carries the firewall name, as a start path does, and for the same
            // reason: the provider of one firewall must not end the sessions of the other
            if let Some((_, other)) = logout_firewalls
                .iter()
                .find(|(path, _)| path == logout_path)
            {
                return Err(Error::new(
                    Class::PhpLogic,
                    format!(
                        "The \"{other}\" and \"{firewall_name}\" firewalls both use \"{logout_path}\" as their oidc_login back-channel logout path; give each firewall its own."
                    ),
                ));
            }

            logout_firewalls.push((logout_path, firewall_name));
            // the provider posts the logout token (Back-Channel Logout 1.0, Section 2.5), so
            // anything else is answered by the router rather than by the endpoint
            let mut route = controller_route(
                logout_path,
                "security.authenticator.oidc_login.backchannel_logout_controller",
                firewall_name,
            )?;
            route.set_methods(["POST"]);
            let name = format!("_oidc_login_backchannel_logout_{firewall_name}");
            collection.add(PhpString::from(name.as_str()), route, 0);
        }

        Ok(collection)
    }
}

/// `new Route($path, ['_controller' => $controller, 'firewallName' =>
/// $firewallName])`.
pub(super) fn controller_route(
    path: &str,
    controller: &str,
    firewall_name: &str,
) -> Result<Route, Error> {
    let mut route = Route::new(path)?;
    route
        .set_defaults(&php_array!["_controller" => controller, "firewallName" => firewall_name])?;
    Ok(route)
}
