//! `Tests\Firewall\OidcTokenRefreshListenerTest`.
//!
//! Upstream: symfony/security-http Tests/Firewall/OidcTokenRefreshListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_http::firewall::{
    FirewallListenerInterface, OidcTokenRefreshListener,
};
use rstest::rstest;
use symfony_http_client::response::mock_response::MockResponse;
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};

use crate::common::{kernel, request};
use crate::oidc_support::{client, json_response, json_response_with, timestamp};
use crate::oidc_token_refresher_test::{create_refresher_over, create_token};

fn create_listener(
    token_storage: &Arc<TokenStorage>,
    response: Arc<MockResponse>,
) -> OidcTokenRefreshListener {
    OidcTokenRefreshListener::new(
        token_storage.clone(),
        Arc::new(create_refresher_over(&client(vec![response], None))),
        None,
    )
}

/// The token endpoint gives a new access token.
fn access_456() -> Arc<MockResponse> {
    json_response(php_array!["access_token" => "access-456", "expires_in" => 300])
}

/// The stored token after a request, when the token endpoint answers
/// `$response`.
fn authenticate(token: Option<TokenRef>, response: Arc<MockResponse>) -> Option<TokenRef> {
    let token_storage = Arc::new(TokenStorage::new());
    token_storage.set_token(token).unwrap();
    let mut event = RequestEvent::new(
        kernel(),
        request(),
        Some(<dyn HttpKernelInterface>::MAIN_REQUEST),
    );

    create_listener(&token_storage, response)
        .authenticate(&mut event)
        .unwrap();

    token_storage.get_token().unwrap()
}

fn access_token(token: &TokenRef) -> Value {
    token.get_attribute("oauth2_access_token").unwrap()
}

/// A lazy firewall calls `supports()` before the security token is restored.
///
/// It drops every listener that answers false, so anything but null evicts
/// this one for good.
#[rstest]
fn testSupportsDefersToAuthenticateSoLazyFirewallsKeepTheListener() {
    let token_storage = Arc::new(TokenStorage::new());
    token_storage
        .set_token(Some(create_token(&PhpArray::new())))
        .unwrap();

    let supports = create_listener(&token_storage, access_456())
        .supports(&request())
        .unwrap();

    assert_eq!(None, supports);
}

#[rstest]
fn testDoesNothingWithoutASecurityToken() {
    assert!(authenticate(None, access_456()).is_none());
}

#[rstest]
fn testDoesNothingWhenTheSecurityTokenCarriesNoRefreshToken() {
    let token = create_token(&php_array!["oauth2_refresh_token" => Value::Null]);

    authenticate(Some(token.clone()), access_456());

    assert_eq!(Value::from("access-123"), access_token(&token));
}

#[rstest]
fn testRenewsTheExpiredAccessToken() {
    let token = create_token(&PhpArray::new());

    let stored = authenticate(Some(token.clone()), access_456()).unwrap();

    assert!(Arc::ptr_eq(&token, &stored));
    assert_eq!(Value::from("access-456"), access_token(&token));
}

/// The refresh token is gone for good, so the login this application kept can
/// no longer be backed by the provider session it came from.
#[rstest]
fn testEndsTheSessionWhenTheProviderRejectsTheRefreshToken() {
    let response = json_response_with(
        php_array!["error" => "invalid_grant"],
        php_array!["http_code" => 400],
    );

    assert!(authenticate(Some(create_token(&PhpArray::new())), response).is_none());
}

/// An unreachable provider says nothing about the refresh token, so logging
/// the user out here would turn a provider outage into a mass logout.
#[rstest]
fn testKeepsTheSessionWhenTheProviderCannotBeReached() {
    let token = create_token(&PhpArray::new());
    let response = MockResponse::new("Service Unavailable", php_array!["http_code" => 503]);

    let stored = authenticate(Some(token.clone()), response).unwrap();

    assert!(Arc::ptr_eq(&token, &stored));
    assert_eq!(Value::from("access-123"), access_token(&token));
}

#[rstest]
fn testLeavesAValidAccessTokenAlone() {
    let expires_at = timestamp("2026-09-06 12:00:00") + 300;
    let token = create_token(&php_array!["oauth2_access_token_expires_at" => expires_at]);

    authenticate(Some(token.clone()), access_456());

    assert_eq!(Value::from("access-123"), access_token(&token));
}
