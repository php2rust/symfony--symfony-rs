//! `Tests\OAuth2\ClientAuthentication\TlsClientAuthTest`.
//!
//! Upstream: symfony/security-http Tests/OAuth2/ClientAuthentication/TlsClientAuthTest.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_security_http::oauth2::client_authentication::{
    ClientAuthenticationInterface, TlsClientAuth,
};
use rstest::rstest;

const TOKEN_URL: &str = "https://mtls.provider.example.com/token";

#[rstest]
fn testLeavesTheRequestUntouched() {
    let options = php_array![
        "body" => php_array!["grant_type" => "authorization_code", "code" => "auth-code"],
    ];

    assert_eq!(
        options.clone(),
        TlsClientAuth
            .authenticate("test-client-id", TOKEN_URL, options)
            .unwrap()
    );
}

#[rstest]
fn testAddsNoClientIdOfItsOwn() {
    let options = TlsClientAuth
        .authenticate("test-client-id", TOKEN_URL, PhpArray::new())
        .unwrap();

    assert_eq!(PhpArray::new(), options);
}

#[rstest]
fn testReportsItsMethod() {
    assert_eq!("tls_client_auth", TlsClientAuth.get_method());
}
