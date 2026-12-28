//! `Tests\OAuth2\ClientAuthentication\ClientSecretPostTest`.
//!
//! Upstream: symfony/security-http Tests/OAuth2/ClientAuthentication/ClientSecretPostTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_security_http::oauth2::client_authentication::{
    ClientAuthenticationInterface, ClientSecretPost,
};
use rstest::rstest;

use crate::oidc_support::{array_at, at, string_at};

fn authenticate(options: PhpArray) -> PhpArray {
    ClientSecretPost::new("test-client-secret")
        .unwrap()
        .authenticate(
            "test-client-id",
            "https://provider.example.com/token",
            options,
        )
        .unwrap()
}

#[rstest]
fn testSendsTheSecretInTheBody() {
    let options = authenticate(php_array!["body" => php_array!["grant_type" => "refresh_token"]]);

    let body = array_at(&options, "body");
    assert_eq!("test-client-secret", string_at(&body, "client_secret"));
    assert_eq!("refresh_token", string_at(&body, "grant_type"));
    assert!(!options.contains_key(&Key::from("auth_basic")));
}

#[rstest]
fn testKeepsTheOptionsItIsGiven() {
    let options = authenticate(php_array!["body" => PhpArray::new(), "timeout" => 3]);

    assert_eq!(Value::from(3), at(&options, "timeout"));
}

#[rstest]
fn testReportsItsMethod() {
    let authentication = ClientSecretPost::new("test-client-secret").unwrap();

    assert_eq!("client_secret_post", authentication.get_method());
}

#[rstest]
fn testRejectsAnEmptySecret() {
    let e = ClientSecretPost::new("").unwrap_err();

    assert!(e.is_a("InvalidArgumentException"), "{e:?}");
    assert!(
        e.message
            .starts_with("The OAuth2 client secret cannot be empty."),
        "{}",
        e.message
    );
}
