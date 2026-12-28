//! `Tests\OAuth2\ClientAuthentication\ClientSecretBasicTest`.
//!
//! Upstream: symfony/security-http Tests/OAuth2/ClientAuthentication/ClientSecretBasicTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, php_array};
use php2rs_rustfony_security_http::oauth2::client_authentication::{
    ClientAuthenticationInterface, ClientSecretBasic,
};
use rstest::rstest;

use crate::oidc_support::{array_at, string_at};

const TOKEN_URL: &str = "https://provider.example.com/token";

#[rstest]
fn testSendsTheCredentialsAsHttpBasicAndNotInTheBody() {
    let options = ClientSecretBasic::new("test-client-secret")
        .unwrap()
        .authenticate(
            "test-client-id",
            TOKEN_URL,
            php_array!["body" => php_array!["grant_type" => "refresh_token"]],
        )
        .unwrap();

    assert_eq!(
        "test-client-id:test-client-secret",
        string_at(&options, "auth_basic")
    );
    let body = array_at(&options, "body");
    assert_eq!("refresh_token", string_at(&body, "grant_type"));
    assert!(!body.contains_key(&Key::from("client_secret")));
}

/// The client identifier and the secret are each form-urlencoded before being
/// combined.
///
/// RFC 6749, Section 2.3.1 asks for it, so that a colon, a percent sign or a
/// non-ASCII byte in either of them survives the round trip.
#[rstest]
fn testFormUrlEncodesEachCredential() {
    let options = ClientSecretBasic::new("sec:ret% +é")
        .unwrap()
        .authenticate(
            "client:id",
            TOKEN_URL,
            php_array!["body" => PhpArray::new()],
        )
        .unwrap();

    assert_eq!(
        "client%3Aid:sec%3Aret%25+%2B%C3%A9",
        string_at(&options, "auth_basic")
    );
}

#[rstest]
fn testReportsItsMethod() {
    let authentication = ClientSecretBasic::new("test-client-secret").unwrap();

    assert_eq!("client_secret_basic", authentication.get_method());
}

#[rstest]
fn testRejectsAnEmptySecret() {
    let e = ClientSecretBasic::new("").unwrap_err();

    assert!(e.is_a("InvalidArgumentException"), "{e:?}");
    assert!(
        e.message
            .starts_with("The OAuth2 client secret cannot be empty."),
        "{}",
        e.message
    );
}
