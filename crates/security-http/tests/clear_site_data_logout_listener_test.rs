//! Port of `Tests/EventListener/ClearSiteDataLogoutListenerTest.php`.
//!
//! Upstream: symfony/security-http Tests/EventListener/ClearSiteDataLogoutListenerTest.php

use php_value::Handle;
use rstest::rstest;
use symfony_http_foundation::response::Response;
use symfony_security_http::event::LogoutEvent;
use symfony_security_http::event_listener::ClearSiteDataLogoutListener;

use crate::common::request;

#[rstest]
#[case::all(&["*"], r#""*""#)]
#[case::cache_cookies_storage(
    &["cache", "cookies", "storage", "executionContexts"],
    r#""cache", "cookies", "storage", "executionContexts""#
)]
#[case::hints_and_caches(
    &["clientHints", "executionContexts", "prefetchCache", "prerenderCache"],
    r#""clientHints", "executionContexts", "prefetchCache", "prerenderCache""#
)]
fn testLogout(#[case] clear_site_data_config: &[&str], #[case] expected_header: &str) {
    let response = Handle::new(Response::default());
    let mut event = LogoutEvent::new(request(), None);
    event.set_response(response.clone());

    let listener = ClearSiteDataLogoutListener::new(
        clear_site_data_config
            .iter()
            .map(|v| (*v).to_owned())
            .collect(),
    );

    let header_count_before = response.with(|r| r.headers().count());

    listener.on_logout(&event).unwrap();

    response.with(|r| {
        assert_eq!(header_count_before + 1, r.headers().count());

        let header = r.headers().get("Clear-Site-Data", None);
        assert_eq!(
            Some(expected_header.to_owned()),
            header.map(|h| h.to_string_lossy().into_owned())
        );
    });
}
