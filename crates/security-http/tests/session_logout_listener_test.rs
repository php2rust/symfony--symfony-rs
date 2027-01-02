//! Port of `Tests/EventListener/SessionLogoutListenerTest.php`.
//!
//! Upstream: symfony/security-http Tests/EventListener/SessionLogoutListenerTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_security_http::event::LogoutEvent;
use php2rs_rustfony_security_http::event_listener::SessionLogoutListener;

use crate::common::{RecordingSession, native_session, request, request_with_session};
use crate::native_session::SavePath;

#[test]
fn testOnLogoutIfHasNoSession() {
    // Without a session, `getSession()` would throw.
    let session_logout_listener = SessionLogoutListener::default();
    session_logout_listener
        .on_logout(&LogoutEvent::new(request(), None))
        .unwrap();
}

#[test]
fn testOnLogoutMigratesTheSessionWhenItIsNotInvalidated() {
    let session = RecordingSession::new();

    let request = request_with_session(session.clone());

    let session_logout_listener = SessionLogoutListener::new(false);
    session_logout_listener
        .on_logout(&LogoutEvent::new(request, None))
        .unwrap();

    assert_eq!(0, *session.invalidations.lock().unwrap());
    assert_eq!(vec![true], *session.migrations.lock().unwrap());
}

#[test]
fn testOnLogoutIfHasSession() {
    let session = RecordingSession::new();

    let request = request_with_session(session.clone());

    let session_logout_listener = SessionLogoutListener::default();
    session_logout_listener
        .on_logout(&LogoutEvent::new(request, None))
        .unwrap();

    assert_eq!(1, *session.invalidations.lock().unwrap());
}

/// PHPUnit runs it in a process of its own; here a session belongs to the
/// thread of its test.
#[test]
fn testOnLogoutDestroysASessionThatWasSaved() {
    let save_path = SavePath::set_up();

    let session = native_session();
    session.set("foo", Value::from("bar")).unwrap();
    session.save().unwrap();
    let id = session.get_id();

    let session = native_session();
    session.set_id(&id).unwrap();
    session.start().unwrap();
    session.save().unwrap();

    let request = request_with_session(session.clone());
    request.with_mut(|r| {
        let name = session.get_name();
        r.cookies_mut()
            .set(&name, Value::from(id.as_str()))
            .unwrap();
    });

    SessionLogoutListener::default()
        .on_logout(&LogoutEvent::new(request, None))
        .unwrap();

    let file = format!("sess_{id}");
    assert!(!save_path.dir.join(file).exists());
}
