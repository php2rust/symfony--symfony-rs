//! `Tests\EventListener\OidcEndSessionListenerTest`.
//!
//! Upstream: symfony/security-http Tests/EventListener/OidcEndSessionListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_security_http::authenticator::token::PostAuthenticationToken;
use php2rs_rustfony_security_http::event::LogoutEvent;
use php2rs_rustfony_security_http::event_listener::{
    ClearSiteDataLogoutListener, DefaultLogoutListener, OidcEndSessionListener,
};
use php2rs_rustfony_security_http::oidc::OidcDiscovery;
use rstest::rstest;
use symfony_event_dispatcher::{
    ContractsEventDispatcherInterface as _, EventDispatcher, EventDispatcherInterface,
};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::response::Response;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::user::InMemoryUser;

use crate::common::{create_request, http_utils};
use crate::oidc_support::{never_queried_discovery, provider_discovery};

/// A token of the `main` firewall, without an ID token.
fn token_without_id_token() -> TokenRef {
    let user = InMemoryUser::new(Some("john"), None, Vec::new(), true).unwrap();

    PostAuthenticationToken::new(Arc::new(user), "main", vec!["ROLE_USER".to_owned()])
        .unwrap()
        .into_ref()
}

fn create_token() -> TokenRef {
    let token = token_without_id_token();
    token
        .set_attribute("oidc_id_token", Value::from("my-id-token"))
        .unwrap();
    token
}

fn create_event(token: Option<TokenRef>) -> LogoutEvent {
    LogoutEvent::new(create_request("/logout", "GET", PhpArray::new()), token)
}

/// A provider with this end session endpoint.
fn end_session_at(url: &str) -> Arc<OidcDiscovery> {
    provider_discovery(php_array!["end_session_endpoint" => url])
}

fn provider() -> Arc<OidcDiscovery> {
    end_session_at("https://provider.example.com/logout")
}

fn target_url(event: &LogoutEvent) -> Option<String> {
    event.get_response().map(|response| {
        response.with(|r| {
            r.redirect_target_url()
                .expect("a RedirectResponse")
                .to_string_lossy()
                .into_owned()
        })
    })
}

/// The URL that the logout of `$token` redirects to.
fn log_out(
    discovery: Arc<OidcDiscovery>,
    post_logout_redirect_path: Option<&str>,
    firewall_name: Option<&str>,
    token: Option<TokenRef>,
) -> Option<String> {
    let mut event = create_event(token);
    OidcEndSessionListener::new(
        discovery,
        http_utils(),
        post_logout_redirect_path,
        None,
        firewall_name,
    )
    .on_logout(&mut event)
    .unwrap();

    target_url(&event)
}

#[rstest]
fn testOnLogoutRedirectsToEndSessionEndpoint() {
    let url = log_out(provider(), Some("/"), None, Some(create_token())).unwrap();

    assert!(
        url.starts_with("https://provider.example.com/logout?"),
        "{url}"
    );
    assert!(url.contains("id_token_hint=my-id-token"), "{url}");
}

#[rstest]
fn testOnLogoutIncludesPostLogoutRedirectUri() {
    let url = log_out(provider(), Some("/logged-out"), None, Some(create_token())).unwrap();

    assert!(url.contains("post_logout_redirect_uri="), "{url}");
    assert!(url.contains("logged-out"), "{url}");
}

#[rstest]
fn testOnLogoutWithoutPostLogoutRedirectPath() {
    let url = log_out(provider(), None, None, Some(create_token())).unwrap();

    assert!(url.contains("id_token_hint=my-id-token"), "{url}");
    assert!(!url.contains("post_logout_redirect_uri"), "{url}");
}

#[rstest]
fn testOnLogoutFallsBackToLocalLogoutWhenEndSessionEndpointMissing() {
    let discovery = provider_discovery(php_array!["issuer" => "https://provider.example.com"]);

    assert_eq!(
        None,
        log_out(discovery, Some("/"), None, Some(create_token()))
    );
}

#[rstest]
fn testOnLogoutDoesNothingWithoutOidcIdToken() {
    assert_eq!(
        None,
        log_out(
            never_queried_discovery(),
            Some("/"),
            None,
            Some(token_without_id_token())
        )
    );
}

#[rstest]
fn testOnLogoutDoesNothingWithoutToken() {
    assert_eq!(
        None,
        log_out(never_queried_discovery(), Some("/"), None, None)
    );
}

/// Whoever sets the logout response first wins, as for the default logout
/// response, so a listener customizing it keeps working with RP logout
/// enabled.
#[rstest]
fn testOnLogoutRespectsAResponseSetByAnEarlierListener() {
    let listener = OidcEndSessionListener::new(
        never_queried_discovery(),
        http_utils(),
        Some("/"),
        None,
        None,
    );
    let mut event = create_event(Some(create_token()));
    let custom = Handle::new(
        Response::new(Some("custom goodbye page"), 200, ResponseHeaderBag::empty()).unwrap(),
    );
    event.set_response(custom.clone());

    listener.on_logout(&mut event).unwrap();

    assert!(custom.same(event.get_response().unwrap()));
}

#[rstest]
fn testOnLogoutIgnoresTheTokenOfAnotherFirewall() {
    assert_eq!(
        None,
        log_out(
            never_queried_discovery(),
            Some("/"),
            Some("admin"),
            Some(create_token())
        )
    );
}

#[rstest]
fn testOnLogoutRedirectsWithTheTokenOfItsFirewall() {
    let url = log_out(provider(), Some("/"), Some("main"), Some(create_token())).unwrap();

    assert!(url.contains("id_token_hint=my-id-token"), "{url}");
}

/// The listeners decorating the response, like Clear-Site-Data, act on the
/// final one.
#[rstest]
fn testOnLogoutReplacesTheDefaultLogoutResponse() {
    let dispatcher = EventDispatcher::new();
    dispatcher
        .add_subscriber(Arc::new(DefaultLogoutListener::new(
            http_utils(),
            Some("/after-logout"),
        )))
        .unwrap();
    dispatcher
        .add_subscriber(Arc::new(ClearSiteDataLogoutListener::new(vec![
            "cookies".to_owned(),
        ])))
        .unwrap();
    dispatcher
        .add_subscriber(Arc::new(OidcEndSessionListener::new(
            provider(),
            http_utils(),
            Some("/"),
            None,
            None,
        )))
        .unwrap();

    let mut event = create_event(Some(create_token()));
    dispatcher.dispatch(&mut event, None).unwrap();

    let url = target_url(&event).unwrap();
    assert!(
        url.starts_with("https://provider.example.com/logout?"),
        "{url}"
    );
    assert!(
        event
            .get_response()
            .unwrap()
            .with(|r| r.headers().has("Clear-Site-Data"))
    );
}

#[rstest]
fn testOnLogoutKeepsTheQueryStringOfTheEndSessionEndpoint() {
    let discovery = end_session_at("https://provider.example.com/logout?tenant=acme");
    let url = log_out(discovery, Some("/"), None, Some(create_token())).unwrap();

    assert!(
        url.starts_with("https://provider.example.com/logout?tenant=acme&id_token_hint="),
        "{url}"
    );
}

#[rstest]
fn testOnLogoutFallsBackToLocalLogoutWhenEndSessionEndpointIsNotHttps() {
    let discovery = end_session_at("http://provider.example.com/logout");

    assert_eq!(
        None,
        log_out(discovery, Some("/"), None, Some(create_token()))
    );
}
