//! Port of `Tests/Controller/ProtectedResourceMetadataControllerTest.php`.
//!
//! Upstream: symfony/security-bundle Tests/Controller/ProtectedResourceMetadataControllerTest.php

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::controller::ProtectedResourceMetadataController;
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::response::Response;

use super::{assert_not_found, content, decoded, header};

const URI: &str = "https://api.example.com/.well-known/oauth-protected-resource";

fn invoke(
    controller: &ProtectedResourceMetadataController,
    uri: &str,
    method: &str,
    server: PhpArray,
    firewall_name: &str,
) -> Response {
    let request = Request::create_with(
        uri,
        Create {
            method: Some(method.into()),
            server,
            ..Create::default()
        },
    );
    controller
        .invoke(&Handle::new(request.unwrap()), firewall_name)
        .unwrap()
}

fn get(
    controller: &ProtectedResourceMetadataController,
    uri: &str,
    firewall_name: &str,
) -> Response {
    invoke(controller, uri, "GET", PhpArray::new(), firewall_name)
}

/// The controller of the one firewall `main` with this resource.
fn main_controller() -> ProtectedResourceMetadataController {
    ProtectedResourceMetadataController::new(php_array![
        "main" => php_array!["resource" => "https://api.example.com"],
    ])
}

fn accounts() -> PhpArray {
    php_array!["https://accounts.example.com"]
}

#[test]
fn testServesTheMetadataOfTheFirewall() {
    let main = php_array![
        "resource" => "https://api.example.com",
        "authorization_servers" => accounts(),
        "bearer_methods_supported" => php_array!["header"],
    ];
    let controller = ProtectedResourceMetadataController::new(php_array![
        "main" => main.clone(),
        "admin" => php_array!["resource" => "https://api.example.com/admin"],
    ]);

    let response = get(&controller, URI, "main");

    assert_eq!(200, response.get_status_code());
    assert_eq!(
        Some("application/json"),
        header(&response, "Content-Type").as_deref()
    );
    assert!(Value::Array(main).identical(&decoded(&response)));
}

#[test]
fn testServesPlainSlashes() {
    let response = get(&main_controller(), URI, "main");

    assert_eq!(
        Some(r#"{"resource":"https://api.example.com"}"#),
        content(&response).as_deref()
    );
}

#[test]
fn testAnyOriginCanReadTheDocument() {
    let response = invoke(
        &main_controller(),
        URI,
        "GET",
        php_array!["HTTP_ORIGIN" => "https://client.example.org"],
        "main",
    );

    assert_eq!(
        Some("*"),
        header(&response, "Access-Control-Allow-Origin").as_deref()
    );
}

#[test]
fn testAnswersThePreflightOfAnyOrigin() {
    let response = invoke(
        &main_controller(),
        URI,
        "OPTIONS",
        php_array![
            "HTTP_ORIGIN" => "https://client.example.org",
            "HTTP_ACCESS_CONTROL_REQUEST_METHOD" => "GET",
            "HTTP_ACCESS_CONTROL_REQUEST_HEADERS" => "mcp-protocol-version",
        ],
        "main",
    );

    assert_eq!(204, response.get_status_code());
    assert_eq!(Some(""), content(&response).as_deref());
    for (name, value) in [
        ("Access-Control-Allow-Origin", "*"),
        ("Access-Control-Allow-Methods", "GET"),
        ("Access-Control-Allow-Headers", "*"),
    ] {
        assert_eq!(Some(value), header(&response, name).as_deref(), "{name}");
    }
}

#[test]
fn testServesThePinnedResourceOfAFirewallCoveringAPath() {
    let controller = ProtectedResourceMetadataController::new(php_array![
        "admin" => php_array!["resource" => "https://api.example.com/admin"],
    ]);

    let response = get(&controller, &format!("{URI}/admin"), "admin");

    assert_eq!(
        Value::Array(php_array!["resource" => "https://api.example.com/admin"]),
        decoded(&response)
    );
}

#[test]
fn testTheResourceDefaultsToTheOriginTheDocumentIsServedFrom() {
    let controller = ProtectedResourceMetadataController::new(php_array![
        "main" => php_array!["authorization_servers" => accounts()],
    ]);

    let response = get(
        &controller,
        "https://api.example.com:8443/.well-known/oauth-protected-resource",
        "main",
    );

    assert!(
        Value::Array(php_array![
            "resource" => "https://api.example.com:8443",
            "authorization_servers" => accounts(),
        ])
        .identical(&decoded(&response))
    );
}

#[test]
fn testAResourcePathIsResolvedAgainstTheOriginTheDocumentIsServedFrom() {
    let controller = ProtectedResourceMetadataController::new(php_array![
        "mcp" => php_array!["resource" => "/mcp", "authorization_servers" => accounts()],
    ]);

    let response = get(
        &controller,
        "https://api.example.com:8443/.well-known/oauth-protected-resource/mcp",
        "mcp",
    );

    assert!(
        Value::Array(php_array![
            "resource" => "https://api.example.com:8443/mcp",
            "authorization_servers" => accounts(),
        ])
        .identical(&decoded(&response))
    );
}

#[test]
fn testThrowsNotFoundForAnUnknownFirewall() {
    let controller = ProtectedResourceMetadataController::new(PhpArray::new());
    let request = Request::create("/.well-known/oauth-protected-resource").unwrap();

    assert_not_found(
        controller.invoke(&Handle::new(request), "main"),
        "No protected resource metadata is configured for the \"main\" firewall.",
    );
}
