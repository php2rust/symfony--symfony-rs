//! Port of `Tests/Routing/SecurityRouteLoaderTest.php`.
//!
//! Upstream: symfony/security-bundle Tests/Routing/SecurityRouteLoaderTest.php

use std::sync::Arc;

use php2rs_rustfony_security_bundle::routing::oidc_login_route_loader::{
    FirewallPaths, OidcLoginRouteLoader,
};
use php2rs_rustfony_security_bundle::routing::{
    LogoutRouteLoader, ProtectedResourceMetadataRouteLoader, SecurityRouteLoader,
};
use symfony_routing::route::Route;

use super::{parameters, paths};

#[test]
fn testLoad() {
    let logout = LogoutRouteLoader::new(
        paths(&[("main", "/logout"), ("admin", "/logout")]),
        "security.logout_uris",
    );
    let oidc_login = OidcLoginRouteLoader::new(
        FirewallPaths::new(
            paths(&[("main", "/oidc/callback")]),
            "security.oidc_login.callback_uris",
        ),
        FirewallPaths::new(
            paths(&[("main", "/oidc/start")]),
            "security.oidc_login.start_paths",
        ),
        FirewallPaths::new(Vec::new(), "security.oidc_login.backchannel_logout_paths"),
    );
    let metadata = ProtectedResourceMetadataRouteLoader::new(
        paths(&[("api", "/.well-known/oauth-protected-resource")]),
        "security.access_token.resource_metadata_paths",
    );
    let loader = SecurityRouteLoader::new(vec![
        Arc::new(move || logout.invoke()),
        Arc::new(move || oidc_login.invoke()),
        Arc::new(move || metadata.invoke()),
    ]);
    let collection = loader.invoke().unwrap();

    let names: Vec<String> = collection
        .all()
        .into_iter()
        .map(|(name, _)| name.to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        vec![
            "_logout_main",
            "_oidc_login_callback_main",
            "_oidc_login_start_main",
            "_oauth_protected_resource_metadata_api",
        ],
        names
    );
    assert_eq!(
        Some(&Route::new("/logout").unwrap()),
        collection.get(b"_logout_main").unwrap()
    );
    assert_eq!(
        b"_logout_main".as_slice(),
        collection
            .alias(b"_logout_admin")
            .expect("an alias")
            .id()
            .as_bytes()
    );

    let parameter_names: Vec<String> = collection
        .resources()
        .iter()
        .flat_map(|resource| {
            parameters(resource)
                .keys()
                .map(|key| String::from_utf8_lossy(&key.bytes()).into_owned())
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(
        vec![
            "security.logout_uris",
            "security.oidc_login.callback_uris",
            "security.oidc_login.start_paths",
            "security.oidc_login.backchannel_logout_paths",
            "security.access_token.resource_metadata_paths",
        ],
        parameter_names
    );
}
