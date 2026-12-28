//! Port of `Tests/Routing/OidcLoginRouteLoaderTest.php`.
//!
//! Upstream: symfony/security-bundle Tests/Routing/OidcLoginRouteLoaderTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::routing::oidc_login_route_loader::{
    FirewallPaths, OidcLoginRouteLoader,
};
use symfony_routing::route::Route;

use super::{array, assert_logic_exception, parameters, paths};

fn loader(
    callback_uris: &[(&str, &str)],
    start_paths: &[(&str, &str)],
    back_channel_logout_paths: &[(&str, &str)],
) -> OidcLoginRouteLoader {
    OidcLoginRouteLoader::new(
        FirewallPaths::new(paths(callback_uris), "callbackParameterName"),
        FirewallPaths::new(paths(start_paths), "startParameterName"),
        FirewallPaths::new(
            paths(back_channel_logout_paths),
            "backChannelLogoutParameterName",
        ),
    )
}

/// `new Route($path, ['_controller' => ..., 'firewallName' => ...])`.
fn route(path: &str, controller: &str, firewall_name: &str) -> Route {
    let mut route = Route::new(path).unwrap();
    route
        .set_defaults(&php_array![
            "_controller" => format!("security.authenticator.oidc_login.{controller}"),
            "firewallName" => firewall_name,
        ])
        .unwrap();
    route
}

#[test]
fn testLoad() {
    let callback_uris = [("main", "/callback"), ("admin", "/callback")];
    let start_paths = [("main", "/start"), ("admin", "/admin/start")];
    let back_channel_logout_paths = [("main", "/oidc/backchannel-logout")];

    let collection = loader(&callback_uris, &start_paths, &back_channel_logout_paths)
        .invoke()
        .unwrap();

    assert_eq!(4, collection.count());
    assert_eq!(
        Some(&Route::new("/callback").unwrap()),
        collection.get(b"_oidc_login_callback_main").unwrap()
    );
    assert_eq!(1, collection.aliases().len());
    assert_eq!(
        b"_oidc_login_callback_main".as_slice(),
        collection
            .alias(b"_oidc_login_callback_admin")
            .expect("an alias")
            .id()
            .as_bytes()
    );
    assert_eq!(
        Some(&route("/start", "start_controller", "main")),
        collection.get(b"_oidc_login_start_main").unwrap()
    );
    assert_eq!(
        Some(&route("/admin/start", "start_controller", "admin")),
        collection.get(b"_oidc_login_start_admin").unwrap()
    );
    let mut logout = route(
        "/oidc/backchannel-logout",
        "backchannel_logout_controller",
        "main",
    );
    logout.set_methods(["POST"]);
    assert_eq!(
        Some(&logout),
        collection
            .get(b"_oidc_login_backchannel_logout_main")
            .unwrap()
    );

    let resources = collection.resources();
    assert_eq!(1, resources.len());
    let mut expected = PhpArray::new();
    expected.insert("callbackParameterName", array(&callback_uris));
    expected.insert("startParameterName", array(&start_paths));
    expected.insert(
        "backChannelLogoutParameterName",
        array(&back_channel_logout_paths),
    );
    assert!(Value::Array(expected).identical(&Value::Array(parameters(&resources[0]).clone())));
}

#[test]
fn testRejectsAStartPathSharedBetweenFirewalls() {
    let loader = loader(&[], &[("main", "/start"), ("admin", "/start")], &[]);

    assert_logic_exception(
        loader.invoke(),
        "The \"main\" and \"admin\" firewalls both use \"/start\" as their oidc_login \"start_path\"; give each firewall its own.",
    );
}

#[test]
fn testRejectsABackChannelLogoutPathSharedBetweenFirewalls() {
    let loader = loader(
        &[],
        &[],
        &[("main", "/oidc/logout"), ("admin", "/oidc/logout")],
    );

    assert_logic_exception(
        loader.invoke(),
        "The \"main\" and \"admin\" firewalls both use \"/oidc/logout\" as their oidc_login back-channel logout path; give each firewall its own.",
    );
}
