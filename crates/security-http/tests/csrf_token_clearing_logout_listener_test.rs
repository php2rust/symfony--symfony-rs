//! Port of `Tests/EventListener/CsrfTokenClearingLogoutListenerTest.php`.
//!
//! Upstream: symfony/security-http Tests/EventListener/CsrfTokenClearingLogoutListenerTest.php

use std::sync::Arc;

use php2rs_rustfony_security_http::event::LogoutEvent;
use php2rs_rustfony_security_http::event_listener::CsrfTokenClearingLogoutListener;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_security_csrf::token_storage::SessionTokenStorage;

use crate::common::request;

#[test]
fn testSkipsClearingSessionTokenStorageOnStatelessRequest() {
    // `clear()` must not be called if the request is not associated with
    // a session instance: it would throw a `SessionNotFoundException`.
    CsrfTokenClearingLogoutListener::new(Arc::new(SessionTokenStorage::new(
        RequestStack::new([]),
        None,
    )))
    .on_logout(&LogoutEvent::new(request(), None))
    .expect("clear() must not be called if the request is not associated with a session instance");
}
