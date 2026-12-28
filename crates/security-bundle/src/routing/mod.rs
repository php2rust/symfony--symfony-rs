//! Routing/: the logout routes.
//!
//! Upstream: none

pub mod logout_route_loader;
pub mod oidc_login_route_loader;
pub mod protected_resource_metadata_route_loader;
pub mod security_route_loader;

pub use logout_route_loader::LogoutRouteLoader;
pub use oidc_login_route_loader::OidcLoginRouteLoader;
pub use protected_resource_metadata_route_loader::ProtectedResourceMetadataRouteLoader;
pub use security_route_loader::SecurityRouteLoader;

/// Paths by firewall name, as a parameter value.
fn paths_value(paths: &[(String, String)]) -> php_value::Value {
    let mut array = php_value::PhpArray::new();
    for (firewall_name, path) in paths {
        array.insert(
            firewall_name.as_str(),
            php_value::Value::from(path.as_str()),
        );
    }
    php_value::Value::Array(array)
}
