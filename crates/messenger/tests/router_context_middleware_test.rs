//! Upstream: symfony/messenger Tests/Middleware/RouterContextMiddlewareTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::Handle;
use symfony_messenger::Envelope;
use symfony_messenger::middleware::{
    Middleware, MiddlewareInterface, RouterContextMiddleware, StackMiddleware,
};
use symfony_messenger::stamp::{ConsumedByWorkerStamp, RouterContextStamp, Stamp};
use symfony_routing::request_context::{RequestContext, RequestContextAwareInterface};

use crate::support::{CallbackMiddleware, get_stack_mock, std_class};

/// `createMock(RequestContextAwareInterface::class)`: `getContext()`
/// gives `context`, and counts its calls.
struct MockRouter {
    context: Handle<RequestContext>,
    calls: AtomicUsize,
}

impl MockRouter {
    fn new(context: &Handle<RequestContext>) -> Arc<Self> {
        Arc::new(Self {
            context: context.clone(),
            calls: AtomicUsize::new(0),
        })
    }
}

impl RequestContextAwareInterface for MockRouter {
    fn get_context(&self) -> Handle<RequestContext> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.context.clone()
    }
}

/// `new RequestContext($baseUrl, $method, $host)`.
fn request_context(base_url: &str, method: &str, host: &str) -> Handle<RequestContext> {
    Handle::new(RequestContext::new(
        base_url, method, host, "http", 80, 443, "/", "", None,
    ))
}

#[test]
fn testMiddlewareStoreContext() {
    let context = request_context("/", "GET", "symfony.com");

    let router = MockRouter::new(&context);

    let middleware = RouterContextMiddleware::new(Arc::clone(&router) as _);

    let envelope = Envelope::new(std_class(), Vec::new());
    let (stack, _) = get_stack_mock(true);
    let envelope = middleware.handle(envelope, &*stack).unwrap();

    assert_eq!(1, router.calls.load(Ordering::SeqCst));
    let stamp = envelope
        .last_of::<RouterContextStamp>(RouterContextStamp::CLASS)
        .unwrap();
    assert_eq!("symfony.com", stamp.get_host());
}

#[test]
fn testMiddlewareRestoreContext() {
    let context = request_context("", "POST", "github.com");
    let router = MockRouter::new(&context);

    let middleware = RouterContextMiddleware::new(Arc::clone(&router) as _);
    let envelope = Envelope::new(
        std_class(),
        vec![
            Arc::new(ConsumedByWorkerStamp::new()) as Stamp,
            Arc::new(RouterContextStamp::new(
                "",
                "GET",
                "symfony.com",
                "https",
                80,
                443,
                "/",
                "",
            )),
        ],
    );

    let seen = context.clone();
    let next_middleware = CallbackMiddleware::new(move |envelope, _| {
        assert_eq!(
            b"symfony.com",
            seen.with(|c| c.host().as_bytes().to_vec()).as_slice()
        );

        Ok(envelope)
    });

    middleware
        .handle(
            envelope,
            &StackMiddleware::of(Arc::clone(&next_middleware) as Middleware),
        )
        .unwrap();

    assert_eq!(1, router.calls.load(Ordering::SeqCst));
    assert_eq!(1, next_middleware.calls());
    assert_eq!(
        b"github.com",
        context.with(|c| c.host().as_bytes().to_vec()).as_slice()
    );
}
