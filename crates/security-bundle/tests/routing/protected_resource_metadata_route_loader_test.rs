//! Port of `Tests/Routing/ProtectedResourceMetadataRouteLoaderTest.php`.
//!
//! Upstream: symfony/security-bundle Tests/Routing/ProtectedResourceMetadataRouteLoaderTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::routing::ProtectedResourceMetadataRouteLoader;
use symfony_routing::route::Route;

use super::{array, assert_logic_exception, parameters, paths};

const PATH: &str = "/.well-known/oauth-protected-resource";
const ADMIN_PATH: &str = "/.well-known/oauth-protected-resource/admin";

fn expected(path: &str, firewall_name: &str) -> Route {
    let mut route = Route::new(path).unwrap();
    route
        .set_defaults(&php_array![
            "_controller" => "security.authenticator.access_token.protected_resource_metadata_controller",
            "firewallName" => firewall_name,
        ])
        .unwrap();
    route.set_methods(["GET", "OPTIONS"]);
    route
}

#[test]
fn testLoad() {
    let firewall_paths = [("main", PATH), ("admin", ADMIN_PATH)];

    let loader = ProtectedResourceMetadataRouteLoader::new(paths(&firewall_paths), "parameterName");
    let collection = loader.invoke().unwrap();

    assert_eq!(2, collection.count());
    assert_eq!(
        Some(&expected(PATH, "main")),
        collection
            .get(b"_oauth_protected_resource_metadata_main")
            .unwrap()
    );
    assert_eq!(
        Some(&expected(ADMIN_PATH, "admin")),
        collection
            .get(b"_oauth_protected_resource_metadata_admin")
            .unwrap()
    );

    let resources = collection.resources();
    assert_eq!(1, resources.len());
    let mut expected = PhpArray::new();
    expected.insert("parameterName", array(&firewall_paths));
    assert!(Value::Array(expected).identical(&Value::Array(parameters(&resources[0]).clone())));
}

#[test]
fn testLoadWithoutAnyConfiguredFirewall() {
    let collection = ProtectedResourceMetadataRouteLoader::new(Vec::new(), "parameterName")
        .invoke()
        .unwrap();

    assert_eq!(0, collection.count());
}

#[test]
fn testRejectsAPathSharedBetweenFirewalls() {
    let loader = ProtectedResourceMetadataRouteLoader::new(
        paths(&[("main", PATH), ("admin", PATH)]),
        "parameterName",
    );

    assert_logic_exception(
        loader.invoke(),
        "The \"main\" and \"admin\" firewalls both serve their protected resource metadata at \"/.well-known/oauth-protected-resource\"; give each firewall a \"resource\" with its own path component, as described in RFC 9728, Section 3.1.",
    );
}
