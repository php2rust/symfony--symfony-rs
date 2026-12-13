//! Port of Symfony\Component\WebLink\Tests\EventListener\AddLinkHeaderListenerTest.php.
//!
//! Upstream: symfony/web-link Tests/EventListener/AddLinkHeaderListenerTest.php

use std::sync::Arc;

use php_value::{Handle, PhpString};
use symfony_event_dispatcher::{EventSubscriber, Subscription};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::ResponseEvent;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::{HttpKernelInterface, KernelEvents};
use symfony_web_link::event_listener::add_link_header_listener::AddLinkHeaderListener;
use symfony_web_link::{GenericLinkProvider, Link};

/// `$this->createStub(HttpKernelInterface::class)`.
struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        Ok(Handle::new(Response::default()))
    }
}

#[test]
fn testOnKernelResponse() {
    let mut request = Request::default();
    request.attributes_mut().set(
        "_links",
        GenericLinkProvider::new([Arc::new(Link::new(Some("preload"), "/foo"))]).value(),
    );
    let response = Handle::new(
        Response::new(
            Some(PhpString::from("")),
            200,
            ResponseHeaderBag::new([(
                "Link",
                "<https://demo.api-platform.com/docs.jsonld>; rel=\"http://www.w3.org/ns/hydra/core#apiDocumentation\"",
            )])
            .unwrap(),
        )
        .unwrap(),
    );

    let subscriber = AddLinkHeaderListener::default();

    let event = ResponseEvent::new(
        Arc::new(StubKernel),
        Handle::new(request),
        <dyn HttpKernelInterface>::MAIN_REQUEST,
        response.clone(),
        None,
    );

    subscriber.on_kernel_response(&event).unwrap();

    // `assertInstanceOf(EventSubscriberInterface::class, $subscriber)`.
    let _: &dyn EventSubscriber = &subscriber;

    let expected = vec![
        Some(PhpString::from(
            "<https://demo.api-platform.com/docs.jsonld>; rel=\"http://www.w3.org/ns/hydra/core#apiDocumentation\"",
        )),
        Some(PhpString::from("</foo>; rel=\"preload\"")),
    ];

    assert_eq!(expected, response.with(|r| r.headers().all_of("link")));
}

#[test]
fn testSubscribedEvents() {
    let events = AddLinkHeaderListener::get_subscribed_events();
    assert_eq!(1, events.len());
    assert_eq!(KernelEvents::RESPONSE, events[0].0);
    assert!(matches!(
        events[0].1,
        Subscription::Method("onKernelResponse")
    ));
}
