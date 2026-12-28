//! `Tests\OAuth2\ClientAuthentication\SelfSignedTlsClientAuthTest`.
//!
//! Upstream: symfony/security-http Tests/OAuth2/ClientAuthentication/SelfSignedTlsClientAuthTest.php

use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_security_http::oauth2::client_authentication::{
    ClientAuthenticationInterface, SelfSignedTlsClientAuth,
};
use rstest::rstest;

const TOKEN_URL: &str = "https://mtls.provider.example.com/token";

#[rstest]
fn testLeavesTheRequestUntouched() {
    let options = php_array![
        "body" => php_array!["grant_type" => "authorization_code"],
    ];

    assert_eq!(
        options.clone(),
        SelfSignedTlsClientAuth
            .authenticate("test-client-id", TOKEN_URL, options)
            .unwrap()
    );
}

#[rstest]
fn testReportsItsMethod() {
    assert_eq!(
        "self_signed_tls_client_auth",
        SelfSignedTlsClientAuth.get_method()
    );
}
