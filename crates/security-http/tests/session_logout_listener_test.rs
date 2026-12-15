//! Port of `Tests/EventListener/SessionLogoutListenerTest.php`.
//!
//! Upstream: symfony/security-http Tests/EventListener/SessionLogoutListenerTest.php

use symfony_security_http::event::LogoutEvent;
use symfony_security_http::event_listener::SessionLogoutListener;

use crate::common::{RecordingSession, request, request_with_session};

#[test]
fn testOnLogoutIfHasNoSession() {
    // Without a session, `getSession()` would throw.
    let session_logout_listener = SessionLogoutListener;
    session_logout_listener
        .on_logout(&LogoutEvent::new(request(), None))
        .unwrap();
}

#[test]
fn testOnLogoutIfHasSession() {
    let session = RecordingSession::new();

    let request = request_with_session(session.clone());

    let session_logout_listener = SessionLogoutListener;
    session_logout_listener
        .on_logout(&LogoutEvent::new(request, None))
        .unwrap();

    assert_eq!(1, *session.invalidations.lock().unwrap());
}
