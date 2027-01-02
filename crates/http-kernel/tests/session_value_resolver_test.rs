//! SessionValueResolverTest.php at symfony/http-kernel v8.2.3, on
//! `SessionValueResolver`. Names and assertions are PHPUnit's; the
//! resolved session is a `SessionObject`, compared by the session it
//! holds (`assertSame()`).
//!
//! Upstream: symfony/http-kernel Tests/Controller/ArgumentResolver/SessionValueResolverTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, Value};
use php2rs_rustfony_http_kernel::argument_resolver::ValueResolverInterface;
use php2rs_rustfony_http_kernel::controller_metadata::ArgumentMetadata;
use php2rs_rustfony_http_kernel::value_resolver::SessionValueResolver;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_foundation::session_object::{SESSION_INTERFACE, SessionObject};

use crate::sessions::{is_same_session, session};

/// `Request::create('/')` with `setSession($session)`.
fn request_with(session: &Arc<dyn SessionInterface>) -> RequestHandle {
    let request = Handle::new(Request::create("/").unwrap());
    request.with_mut(|r| r.set_session(Arc::clone(session)));
    request
}

fn metadata(name: &str, type_name: &str) -> ArgumentMetadata {
    ArgumentMetadata::simple(name, Some(type_name), false, false, Value::Null)
}

#[test]
fn testResolveReturnsSession() {
    let resolver = SessionValueResolver;
    let session: Arc<dyn SessionInterface> = Arc::new(session());
    let request = request_with(&session);

    let metadata = metadata("session", SESSION_INTERFACE);

    assert!(is_same_session(
        &resolver.resolve(&request, &metadata).unwrap(),
        &session
    ));
}

#[test]
fn testResolveSkipsWhenNoSession() {
    let resolver = SessionValueResolver;
    let request = Handle::new(Request::create("/").unwrap());

    let metadata = metadata("session", SESSION_INTERFACE);

    assert_eq!(
        Vec::<Value>::new(),
        resolver.resolve(&request, &metadata).unwrap()
    );
}

#[test]
fn testResolveSkipsUnrelatedTypes() {
    let resolver = SessionValueResolver;
    let session: Arc<dyn SessionInterface> = Arc::new(session());
    let request = request_with(&session);

    let metadata = metadata("foo", "stdClass");

    assert_eq!(
        Vec::<Value>::new(),
        resolver.resolve(&request, &metadata).unwrap()
    );
}

#[test]
fn testResolveDefersWhenMatchingNamedAttributeExists() {
    let resolver = SessionValueResolver;
    let session: Arc<dyn SessionInterface> = Arc::new(session());
    let request = request_with(&session);
    request.with_mut(|r| {
        r.attributes_mut()
            .set("session", SessionObject::value(Arc::new(self::session())));
    });

    let metadata = metadata("session", SESSION_INTERFACE);

    assert_eq!(
        Vec::<Value>::new(),
        resolver.resolve(&request, &metadata).unwrap()
    );
}
