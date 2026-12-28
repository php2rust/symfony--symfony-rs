//! `Tests\OAuth2\AccessTokenType\DpopTokenTypeTest`.
//!
//! Upstream: symfony/security-http Tests/OAuth2/AccessTokenType/DpopTokenTypeTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, php_array};
use php2rs_rustfony_security_http::access_token::oidc::jose::base64url_encode;
use php2rs_rustfony_security_http::oauth2::access_token_type::{
    AccessTokenTypeInterface, DpopTokenType,
};
use php2rs_rustfony_security_http::oauth2::dpop::DpopProofFactory;
use rstest::rstest;
use sha2::{Digest, Sha256};
use symfony_http_client::contracts::{HttpClientInterface, Response};
use symfony_http_client::response::mock_response::MockResponse;

use crate::oidc_support::{array_at, client, decode_payload, ec_jwk, json, string_at};

const TOKEN_URL: &str = "https://provider.example.com/token";

fn create_token_type() -> DpopTokenType {
    DpopTokenType::new(Arc::new(
        DpopProofFactory::new(ec_jwk(), "ES256", None).unwrap(),
    ))
}

/// A mock response only carries its status and its headers once a client has
/// served it.
fn respond(body: &str, info: PhpArray) -> Response {
    client(vec![MockResponse::new(body, info)], None)
        .request("POST", b"https://server.example.com/", PhpArray::new())
        .unwrap()
}

fn refusal_naming(nonce: &str) -> Response {
    respond(
        &json(&php_array!["error" => "use_dpop_nonce"]),
        php_array![
            "http_code" => 400,
            "response_headers" => php_array!["DPoP-Nonce" => nonce],
        ],
    )
}

fn challenge(authenticate: &str) -> Response {
    respond(
        "",
        php_array![
            "http_code" => 401,
            "response_headers" => php_array![
                "WWW-Authenticate" => authenticate,
                "DPoP-Nonce" => "nonce-1",
            ],
        ],
    )
}

/// The payload of `$options['headers']['DPoP']`.
fn proof_of(options: &PhpArray) -> PhpArray {
    decode_payload(&string_at(&array_at(options, "headers"), "DPoP"))
}

/// The proof of a token request.
fn token_request_proof(token_type: &DpopTokenType) -> PhpArray {
    proof_of(
        &token_type
            .prepare_token_request(TOKEN_URL, PhpArray::new())
            .unwrap(),
    )
}

/// The proof of a request that presents a token.
fn presented_proof(token_type: &DpopTokenType, url: &str) -> PhpArray {
    proof_of(
        &token_type
            .present_token("access-123", "GET", url, PhpArray::new())
            .unwrap(),
    )
}

#[rstest]
fn testReportsItsTokenType() {
    assert_eq!("DPoP", create_token_type().get_token_type());
}

/// RFC 9449, Section 7.1: a bound token is presented under the `DPoP` scheme,
/// and the proof of that very request travels beside it.
#[rstest]
fn testPresentsTheTokenUnderItsOwnScheme() {
    let options = create_token_type()
        .present_token(
            "access-123",
            "GET",
            "https://provider.example.com/userinfo?scope=x",
            PhpArray::new(),
        )
        .unwrap();

    assert_eq!(
        "DPoP access-123",
        string_at(&array_at(&options, "headers"), "Authorization")
    );
    let proof = proof_of(&options);
    assert_eq!("GET", string_at(&proof, "htm"));
    assert_eq!(
        "https://provider.example.com/userinfo",
        string_at(&proof, "htu")
    );
    assert_eq!(
        base64url_encode(&Sha256::digest("access-123")),
        string_at(&proof, "ath")
    );
}

/// Section 5: the token request carries a proof although no access token
/// exists yet, which is how the provider learns the key to bind the token it
/// is about to issue to.
#[rstest]
fn testSignsATokenRequestWithoutAnAccessToken() {
    let options = create_token_type()
        .prepare_token_request(
            TOKEN_URL,
            php_array!["body" => php_array!["grant_type" => "authorization_code"]],
        )
        .unwrap();

    let proof = proof_of(&options);
    assert_eq!("POST", string_at(&proof, "htm"));
    assert!(!proof.contains_key(&Key::from("ath")));
    assert_eq!(
        php_array!["grant_type" => "authorization_code"],
        array_at(&options, "body")
    );
}

#[rstest]
fn testAcceptsATokenTheProviderBound() {
    create_token_type()
        .check_token_response(&php_array!["access_token" => "access-123", "token_type" => "DPoP"])
        .unwrap();
}

#[rstest]
fn testAcceptsTheTokenTypeInAnyCase() {
    create_token_type()
        .check_token_response(&php_array!["access_token" => "access-123", "token_type" => "dpop"])
        .unwrap();
}

/// Section 5: a provider may issue a token it did not bind, saying so with
/// "Bearer", and "the client MUST discard the response \[...\] if this
/// protection is deemed important for the security of the application".
///
/// Holding a key and signing for every request is what deems it important.
#[rstest]
#[case::a_bearer_token(php_array!["access_token" => "access-123", "token_type" => "Bearer"])]
#[case::no_token_type_at_all(php_array!["access_token" => "access-123"])]
#[case::a_token_type_that_is_no_string(php_array!["access_token" => "access-123", "token_type" => 1])]
fn testRefusesATokenTheProviderDidNotBind(#[case] token_response: PhpArray) {
    let e = create_token_type()
        .check_token_response(&token_response)
        .unwrap_err();

    assert!(e.is_authentication_exception(), "{e:?}");
    assert!(
        e.message.contains(
            "it did not bind the access token to the key of this client (RFC 9449, Section 5)"
        ),
        "{e:?}"
    );
}

/// Section 8: a server may refuse a proof until it carries a nonce it named
/// itself.
#[rstest]
fn testARefusalNamingANonceAsksForTheRequestAgain() {
    let token_type = create_token_type();

    assert!(
        token_type
            .on_response(&refusal_naming("nonce-1"), TOKEN_URL)
            .unwrap()
    );
    assert_eq!(
        "nonce-1",
        string_at(&token_request_proof(&token_type), "nonce")
    );
}

/// A challenge is where a protected resource says it, rather than a JSON
/// error.
#[rstest]
fn testAChallengeNamingANonceAsksForTheRequestAgain() {
    let response = challenge("DPoP error=\"use_dpop_nonce\"");

    assert!(
        create_token_type()
            .on_response(&response, "https://resource.example.com/userinfo")
            .unwrap()
    );
}

#[rstest]
fn testAChallengeNamingAnotherErrorAsksForNothing() {
    let response = challenge(
        "DPoP error=\"invalid_token\", error_description=\"the token expired, use_dpop_nonce would not help\"",
    );

    assert!(
        !create_token_type()
            .on_response(&response, "https://resource.example.com/userinfo")
            .unwrap()
    );
}

/// Sending the same proof again would be refused for the same reason.
#[rstest]
fn testARequestIsNotRepeatedWhenTheServerNamesNoNewNonce() {
    let token_type = create_token_type();

    assert!(
        token_type
            .on_response(&refusal_naming("nonce-1"), TOKEN_URL)
            .unwrap()
    );
    assert!(
        !token_type
            .on_response(&refusal_naming("nonce-1"), TOKEN_URL)
            .unwrap()
    );
}

#[rstest]
fn testASuccessfulResponseAsksForNothing() {
    let response = respond(
        &json(&php_array!["access_token" => "access-123"]),
        php_array!["response_headers" => php_array!["DPoP-Nonce" => "nonce-1"]],
    );

    assert!(
        !create_token_type()
            .on_response(&response, TOKEN_URL)
            .unwrap()
    );
}

/// Section 9: "nonces will be only accepted by the server that issued them".
///
/// The provider and a protected resource are not the same server, so a nonce
/// is kept by the origin that named it and never sent to another.
#[rstest]
fn testANonceIsKeptByTheServerThatNamedIt() {
    let token_type = create_token_type();
    token_type
        .on_response(&refusal_naming("provider-nonce"), TOKEN_URL)
        .unwrap();

    let to_the_provider = token_request_proof(&token_type);
    let to_the_resource = presented_proof(&token_type, "https://resource.example.com/userinfo");

    assert_eq!("provider-nonce", string_at(&to_the_provider, "nonce"));
    assert!(!to_the_resource.contains_key(&Key::from("nonce")));
}

/// The origin is the whole of it: a server on another port is another server.
#[rstest]
fn testAPortIsPartOfTheOrigin() {
    let token_type = create_token_type();
    token_type
        .on_response(
            &refusal_naming("nonce-1"),
            "https://provider.example.com:8443/token",
        )
        .unwrap();

    assert!(!token_request_proof(&token_type).contains_key(&Key::from("nonce")));
}

/// A nonce named at one path is the server's, not the path's.
#[rstest]
fn testANonceIsSharedByEveryEndpointOfOneOrigin() {
    let token_type = create_token_type();
    token_type
        .on_response(&refusal_naming("nonce-1"), TOKEN_URL)
        .unwrap();

    let proof = presented_proof(&token_type, "https://provider.example.com/userinfo");

    assert_eq!("nonce-1", string_at(&proof, "nonce"));
}
