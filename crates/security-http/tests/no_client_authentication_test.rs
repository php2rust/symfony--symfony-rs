//! `Tests\OAuth2\ClientAuthentication\NoClientAuthenticationTest`.
//!
//! Upstream: symfony/security-http Tests/OAuth2/ClientAuthentication/NoClientAuthenticationTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, php_array};
use php2rs_rustfony_security_http::oauth2::client_authentication::{
    ClientAuthenticationInterface, NoClientAuthentication,
};
use rstest::rstest;
use symfony_security_core::Error;

use crate::oidc_support::{array_at, string_at};

fn authenticate(body: PhpArray) -> Result<PhpArray, Error> {
    NoClientAuthentication.authenticate(
        "test-client-id",
        "https://provider.example.com/token",
        php_array!["body" => body],
    )
}

fn assert_needs_pkce(body: PhpArray) {
    let e = authenticate(body).unwrap_err();

    assert!(e.is_a("LogicException"), "{e:?}");
    assert!(
        e.message
            .contains("must exchange the authorization code with PKCE"),
        "{e:?}"
    );
}

#[rstest]
fn testSendsNoCredentialAtAll() {
    let options = authenticate(
        php_array!["grant_type" => "authorization_code", "code_verifier" => "my-code-verifier"],
    )
    .unwrap();

    let body = array_at(&options, "body");
    assert_eq!("my-code-verifier", string_at(&body, "code_verifier"));
    assert!(!body.contains_key(&Key::from("client_secret")));
    assert!(!options.contains_key(&Key::from("auth_basic")));
}

/// Without a secret and without PKCE, nothing binds the authorization code to
/// this client.
///
/// An intercepted code could then be redeemed by anyone.
#[rstest]
fn testRefusesToExchangeACodeWithoutPkce() {
    assert_needs_pkce(php_array!["grant_type" => "authorization_code"]);
}

/// An empty verifier would make the exchange look protected while it is not.
#[rstest]
fn testRefusesAnEmptyCodeVerifier() {
    assert_needs_pkce(php_array!["grant_type" => "authorization_code", "code_verifier" => ""]);
}

/// PKCE binds the authorization code to this client.
///
/// The refresh token grant of RFC 6749, Section 6 carries neither a code nor
/// a verifier.
#[rstest]
fn testAsksForNoCodeVerifierOnTheRefreshTokenGrant() {
    let options =
        authenticate(php_array!["grant_type" => "refresh_token", "refresh_token" => "refresh-123"])
            .unwrap();

    assert_eq!(
        "refresh-123",
        string_at(&array_at(&options, "body"), "refresh_token")
    );
}

/// A code redeemed under another name is a code redeemed: what the verifier
/// binds is checked by its presence and not only by the grant naming it.
#[rstest]
fn testRefusesACodeRedeemedUnderAnotherGrantName() {
    assert_needs_pkce(
        php_array!["grant_type" => "urn:example:grant", "code" => "an-authorization-code"],
    );
}

/// RFC 8628, Section 3.4: the device code is what a public client redeeming
/// it holds, and no browser redirect carried it, so there is nothing for a
/// verifier to bind.
#[rstest]
fn testAsksForNoCodeVerifierOnTheDeviceCodeGrant() {
    let options = authenticate(php_array![
        "grant_type" => "urn:ietf:params:oauth:grant-type:device_code",
        "device_code" => "device-123",
    ])
    .unwrap();

    assert_eq!(
        "device-123",
        string_at(&array_at(&options, "body"), "device_code")
    );
}

/// RFC 7009: a public client revokes the token it holds, which names no code
/// and no grant.
#[rstest]
fn testAsksForNoCodeVerifierOnARevocation() {
    let options = NoClientAuthentication
        .authenticate(
            "test-client-id",
            "https://provider.example.com/revoke",
            php_array!["body" => php_array![
                "token" => "refresh-123",
                "token_type_hint" => "refresh_token",
            ]],
        )
        .unwrap();

    assert_eq!(
        "refresh-123",
        string_at(&array_at(&options, "body"), "token")
    );
}

#[rstest]
fn testReportsItsMethod() {
    assert_eq!("none", NoClientAuthentication.get_method());
}
