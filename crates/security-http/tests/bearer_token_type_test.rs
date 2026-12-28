//! `Tests\OAuth2\AccessTokenType\BearerTokenTypeTest`.
//!
//! Upstream: symfony/security-http Tests/OAuth2/AccessTokenType/BearerTokenTypeTest.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_security_http::oauth2::access_token_type::{
    AccessTokenTypeInterface, BearerTokenType,
};
use rstest::rstest;
use symfony_http_client::contracts::HttpClientInterface;
use symfony_http_client::response::mock_response::MockResponse;

use crate::oidc_support::client;

#[rstest]
fn testReportsItsTokenType() {
    assert_eq!("Bearer", BearerTokenType.get_token_type());
}

/// RFC 6750, Section 2.1: the token travels in the `Authorization` header,
/// which is what the `auth_bearer` option of the HTTP client writes.
#[rstest]
fn testPresentsTheTokenAsABearerToken() {
    let options = BearerTokenType
        .present_token(
            "access-123",
            "GET",
            "https://provider.example.com/userinfo",
            php_array!["max_redirects" => 0],
        )
        .unwrap();

    assert_eq!(
        php_array!["max_redirects" => 0, "auth_bearer" => "access-123"],
        options
    );
}

/// Nothing is proven at the token endpoint by a client that proves nothing
/// anywhere.
#[rstest]
fn testAddsNothingToATokenRequest() {
    let options = php_array!["body" => php_array!["grant_type" => "authorization_code"]];

    assert_eq!(
        options.clone(),
        BearerTokenType
            .prepare_token_request("https://provider.example.com/token", options)
            .unwrap()
    );
}

#[rstest]
#[case::the_type_the_specification_writes(php_array!["access_token" => "access-123", "token_type" => "Bearer"])]
#[case::another_case_the_value_being_case_insensitive(php_array!["access_token" => "access-123", "token_type" => "bearer"])]
#[case::no_type_at_all_which_a_provider_does_leave_out(php_array!["access_token" => "access-123"])]
#[case::an_empty_type(php_array!["access_token" => "access-123", "token_type" => ""])]
fn testAcceptsATokenItCanPresent(#[case] token_response: PhpArray) {
    BearerTokenType
        .check_token_response(&token_response)
        .unwrap();
}

fn assert_refused(token_response: &PhpArray, message: &str) {
    let e = BearerTokenType
        .check_token_response(token_response)
        .unwrap_err();

    assert!(e.is_authentication_exception(), "{e:?}");
    assert!(e.message.contains(message), "{e:?}");
}

/// RFC 6749, Section 7.1: "The client MUST NOT use an access token if it does
/// not understand the token type.".
///
/// A bound token presented as a bearer token is refused by the resource
/// server anyway (RFC 9449, Section 7.2), and saying so here names what is
/// wrong.
#[rstest]
fn testRefusesATokenOfAnotherType() {
    assert_refused(
        &php_array!["access_token" => "access-123", "token_type" => "DPoP"],
        "issued an access token of the \"DPoP\" type, which this client cannot use",
    );
}

#[rstest]
fn testRefusesATokenTypeThatIsNoString() {
    assert_refused(
        &php_array!["access_token" => "access-123", "token_type" => php_array!["Bearer"]],
        "of the \"array\" type, which this client cannot use",
    );
}

/// Nothing a server answers asks a bearer token client to send its request
/// again.
#[rstest]
fn testNeverRepeatsARequest() {
    let url = "https://provider.example.com/token";
    let response = client(
        vec![MockResponse::new(
            "",
            php_array![
                "http_code" => 401,
                "response_headers" => php_array![
                    "WWW-Authenticate" => "DPoP error=\"use_dpop_nonce\"",
                    "DPoP-Nonce" => "nonce-1",
                ],
            ],
        )],
        None,
    )
    .request("POST", url.as_bytes(), PhpArray::new())
    .unwrap();
    // The refusal is the caller's to report, and reading it here is what
    // keeps the response from throwing when nothing else looks at it.
    response.get_content(false).unwrap();

    assert!(!BearerTokenType.on_response(&response, url).unwrap());
}
