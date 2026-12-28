//! FragmentListenerTest.php at symfony/http-kernel v8.2.2. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: symfony/http-kernel Tests/EventListener/FragmentListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_http_kernel::event::RequestEvent;
use php2rs_rustfony_http_kernel::exception::{HttpException, instance_of};
use php2rs_rustfony_http_kernel::fragment_listener::FragmentListener;
use php2rs_rustfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::uri_signer::{Expiration, UriSigner};

use crate::event_fixtures::{equals, kernel};

const MAIN_REQUEST: i64 = <dyn HttpKernelInterface>::MAIN_REQUEST;
const SUB_REQUEST: i64 = <dyn HttpKernelInterface>::SUB_REQUEST;

fn signer() -> Arc<UriSigner> {
    Arc::new(UriSigner::new("foo", None, None, None).unwrap())
}

fn create(uri: impl AsRef<[u8]>) -> RequestHandle {
    Handle::new(Request::create(uri).unwrap())
}

/// `Request::create($uri, $method, [], [], [], ['REMOTE_ADDR' =>
/// '10.0.0.1'])`.
fn create_from(uri: impl AsRef<[u8]>, method: &str) -> RequestHandle {
    Handle::new(
        Request::create_with(
            uri,
            Create {
                method: Some(PhpString::from(method)),
                server: php_array! { "REMOTE_ADDR" => "10.0.0.1" },
                ..Create::default()
            },
        )
        .unwrap(),
    )
}

fn create_request_event(request: &RequestHandle, request_type: i64) -> RequestEvent {
    RequestEvent::new(kernel(), request.clone(), Some(request_type))
}

fn attributes(request: &RequestHandle) -> PhpArray {
    request.with(|r| r.attributes().all().clone())
}

fn has_path(request: &RequestHandle) -> bool {
    request.with(|r| r.query().has("_path"))
}

#[test]
fn testOnlyTriggeredOnFragmentRoute() {
    let request = create("http://example.com/foo?_path=foo%3Dbar%26_controller%3Dfoo");

    let listener = FragmentListener::new(signer(), None);
    let event = create_request_event(&request, MAIN_REQUEST);

    let expected = attributes(&request);

    listener.on_kernel_request(&event).unwrap();

    assert_eq!((attributes(&request), has_path(&request)), (expected, true));
}

#[test]
fn testOnlyTriggeredIfControllerWasNotDefinedYet() {
    let request = create("http://example.com/_fragment?_path=foo%3Dbar%26_controller%3Dfoo");
    request.with_mut(|r| r.attributes_mut().set("_controller", Value::string("bar")));

    let listener = FragmentListener::new(signer(), None);
    let event = create_request_event(&request, SUB_REQUEST);

    let expected = attributes(&request);

    listener.on_kernel_request(&event).unwrap();

    assert_eq!(expected, attributes(&request));
}

fn is_access_denied(e: &php2rs_rustfony_http_kernel::exception::Throwable) -> bool {
    e.downcast_ref::<HttpException>()
        .is_some_and(|e| e.get_status_code() == 403)
        && instance_of(
            e.as_ref(),
            "Symfony\\Component\\HttpKernel\\Exception\\AccessDeniedHttpException",
        )
}

#[test]
fn testAccessDeniedWithNonSafeMethods() {
    let request = Handle::new(
        Request::create_with(
            "http://example.com/_fragment",
            Create {
                method: Some(PhpString::from("POST")),
                ..Create::default()
            },
        )
        .unwrap(),
    );

    let listener = FragmentListener::new(signer(), None);
    let event = create_request_event(&request, MAIN_REQUEST);

    assert!(is_access_denied(
        &listener.on_kernel_request(&event).unwrap_err()
    ));
}

#[test]
fn testAccessDeniedWithWrongSignature() {
    let request = create_from("http://example.com/_fragment", "GET");

    let listener = FragmentListener::new(signer(), None);
    let event = create_request_event(&request, MAIN_REQUEST);

    assert!(is_access_denied(
        &listener.on_kernel_request(&event).unwrap_err()
    ));
}

/// `new \DateTimeImmutable('2099-01-01 00:00:00')`.
fn year_2099() -> Expiration {
    Expiration::Timestamp(4_070_908_800)
}

#[test]
fn testWithSignature() {
    let signer = signer();
    let request = create_from(
        signer
            .sign(
                b"http://example.com/_fragment?_path=foo%3Dbar%26_controller%3Dfoo",
                Some(&year_2099()),
                None,
            )
            .unwrap()
            .as_bytes(),
        "GET",
    );

    let listener = FragmentListener::new(signer, None);
    let event = create_request_event(&request, MAIN_REQUEST);

    listener.on_kernel_request(&event).unwrap();

    let route_params = request.with(|r| r.attributes().get("_route_params", Value::Null));
    assert_eq!(
        (
            equals(
                &Value::Array(php_array! {
                    "foo" => "bar",
                    "_controller" => "foo",
                    "_check_controller_is_allowed" => -1,
                }),
                &route_params
            ),
            has_path(&request)
        ),
        (true, false)
    );
}

#[test]
fn testRemovesPathWithControllerDefined() {
    let request = create("http://example.com/_fragment?_path=foo%3Dbar%26_controller%3Dfoo");

    let listener = FragmentListener::new(signer(), None);
    let event = create_request_event(&request, SUB_REQUEST);

    listener.on_kernel_request(&event).unwrap();

    assert!(!has_path(&request));
}

#[test]
fn testRemovesPathWithControllerNotDefined() {
    let signer = signer();
    let request = create_from(
        signer
            .sign(
                b"http://example.com/_fragment?_path=foo%3Dbar",
                Some(&year_2099()),
                None,
            )
            .unwrap()
            .as_bytes(),
        "GET",
    );

    let listener = FragmentListener::new(signer, None);
    let event = create_request_event(&request, MAIN_REQUEST);

    listener.on_kernel_request(&event).unwrap();

    assert!(!has_path(&request));
}
