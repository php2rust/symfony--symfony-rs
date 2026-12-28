//! Port of `Tests/Controller/OidcLoginBackChannelLogoutControllerTest.php`.
//!
//! Upstream: symfony/security-bundle Tests/Controller/OidcLoginBackChannelLogoutControllerTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::controller::OidcLoginBackChannelLogoutController;
use symfony_dependency_injection::exception::from_thrown;
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::RequestHandle;

use super::{assert_not_found, content, decoded, header, locator};

/// The logout tokens that the stand-in got.
type LogoutTokens = Arc<Mutex<Vec<Value>>>;

fn create_controller(back_channel_logout: &Value) -> OidcLoginBackChannelLogoutController {
    OidcLoginBackChannelLogoutController::new(locator(vec![("main", back_channel_logout.clone())]))
}

/// A stand-in for `OidcBackChannelLogout`, whose `logout()` throws an
/// `AuthenticationException` with the message, if there is one.
fn create_back_channel_logout(failure: Option<&'static str>) -> (LogoutTokens, Value) {
    let logout_tokens = LogoutTokens::default();
    let tokens = Arc::clone(&logout_tokens);
    let logout = ServiceObject::new("BackChannelLogout")
        .method("logout", move |_, arguments| {
            tokens.lock().unwrap().push(arguments[0].clone());
            match failure {
                None => Ok(Value::Null),
                Some(message) => Err(from_thrown(
                    "Symfony\\Component\\Security\\Core\\Exception\\AuthenticationException",
                    message,
                )),
            }
        })
        .into_value();
    (logout_tokens, logout)
}

fn post(parameters: PhpArray) -> RequestHandle {
    Handle::new(
        Request::create_with(
            "/oidc/backchannel-logout",
            Create {
                method: Some("POST".into()),
                parameters,
                ..Create::default()
            },
        )
        .unwrap(),
    )
}

fn create_request(logout_token: Option<&str>) -> RequestHandle {
    post(match logout_token {
        None => PhpArray::new(),
        Some(token) => php_array!["logout_token" => token],
    })
}

fn invalid_request(description: &str) -> Value {
    Value::Array(php_array![
        "error" => "invalid_request",
        "error_description" => description,
    ])
}

#[test]
fn testTheLogoutTokenOfTheRequestIsHandedToTheFirewall() {
    let (logout_tokens, back_channel_logout) = create_back_channel_logout(None);

    let response = create_controller(&back_channel_logout)
        .invoke(&create_request(Some("the.logout.token")), "main")
        .unwrap();

    assert_eq!(
        vec![Value::from("the.logout.token")],
        *logout_tokens.lock().unwrap()
    );
    assert_eq!(200, response.get_status_code());
    assert_eq!(Some(""), content(&response).as_deref());
    // Back-Channel Logout 1.0, Section 2.8
    assert_eq!(
        Some("no-cache, no-store, private"),
        header(&response, "Cache-Control").as_deref()
    );
}

#[test]
fn testARequestWithoutALogoutTokenIsRefused() {
    let (logout_tokens, back_channel_logout) = create_back_channel_logout(None);

    let response = create_controller(&back_channel_logout)
        .invoke(&create_request(None), "main")
        .unwrap();

    assert_eq!(0, logout_tokens.lock().unwrap().len());
    assert_eq!(400, response.get_status_code());
    assert_eq!(
        invalid_request("The request carries no \"logout_token\" parameter."),
        decoded(&response)
    );
}

#[test]
fn testARefusedLogoutTokenIsReportedToTheProvider() {
    let (_, back_channel_logout) =
        create_back_channel_logout(Some("Invalid logout token: \"nonce\"."));

    let response = create_controller(&back_channel_logout)
        .invoke(&create_request(Some("the.logout.token")), "main")
        .unwrap();

    assert_eq!(400, response.get_status_code());
    assert_eq!(
        invalid_request("Invalid logout token: \"nonce\"."),
        decoded(&response)
    );
}

#[test]
fn testARequestWithAnArrayLogoutTokenIsRefused() {
    let (logout_tokens, back_channel_logout) = create_back_channel_logout(None);

    let response = create_controller(&back_channel_logout)
        .invoke(
            &post(php_array!["logout_token" => php_array!["the.logout.token"]]),
            "main",
        )
        .unwrap();

    assert_eq!(0, logout_tokens.lock().unwrap().len());
    assert_eq!(400, response.get_status_code());
    assert_eq!(
        Some("no-cache, no-store, private"),
        header(&response, "Cache-Control").as_deref()
    );
    assert_eq!(
        invalid_request("The request carries no \"logout_token\" parameter."),
        decoded(&response)
    );
}

#[test]
fn testThrowsNotFoundForAFirewallWithoutBackChannelLogout() {
    let controller = OidcLoginBackChannelLogoutController::new(locator(Vec::new()));

    assert_not_found(
        controller.invoke(&create_request(Some("the.logout.token")), "main"),
        "Back-channel logout is not enabled for the \"main\" firewall.",
    );
}
