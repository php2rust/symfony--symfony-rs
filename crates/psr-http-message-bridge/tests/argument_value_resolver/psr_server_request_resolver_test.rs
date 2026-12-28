//! Port of `Tests/ArgumentValueResolver/PsrServerRequestResolverTest.php`.
//!
//! The mocked `HttpMessageFactoryInterface` counts its calls and keeps the
//! address of the request it was given (`identicalTo($symfonyRequest)`);
//! the stub PSR-7 request is a fixture request, the same object when its
//! body is the same.
//!
//! Upstream: symfony/psr-http-message-bridge Tests/ArgumentValueResolver/PsrServerRequestResolverTest.php

use std::ptr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{Handle, Value};
use php2rs_rustfony_psr_http_message_bridge::argument_value_resolver::psr_server_request_resolver::PsrServerRequestResolver;
use php2rs_rustfony_psr_http_message_bridge::{
    HttpMessageFactoryInterface, Result, ServerRequestObject,
};
use psr_http_message::{
    MESSAGE_INTERFACE, MessageInterface, REQUEST_INTERFACE, SERVER_REQUEST_INTERFACE,
};
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::argument_resolver::{ArgumentResolver, ValueResolverInterface};
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter};
use symfony_http_kernel::controller_metadata::ArgumentMetadata;

use crate::fixtures::{Response, ServerRequest, Stream, Uri};

#[derive(Default)]
struct Calls {
    count: AtomicUsize,
    request: AtomicUsize,
}

/// `$this->createMock(HttpMessageFactoryInterface::class)`.
#[derive(Clone)]
struct MessageFactory {
    psr_request: ServerRequest,
    calls: Arc<Calls>,
}

impl HttpMessageFactoryInterface for MessageFactory {
    type ServerRequest = ServerRequest;
    type Response = Response;

    fn create_request(&self, symfony_request: &mut Request) -> Result<ServerRequest> {
        self.calls.count.fetch_add(1, Ordering::Relaxed);
        self.calls
            .request
            .store(ptr::from_mut(symfony_request).addr(), Ordering::Relaxed);
        Ok(self.psr_request.clone())
    }

    fn create_response(
        &self,
        _symfony_response: &mut symfony_http_foundation::response::Response,
    ) -> Result<Response> {
        Ok(Response::new("1.1", vec![], Stream::default(), 200))
    }
}

/// `$this->createStub(ServerRequestInterface::class)`.
fn psr_request() -> ServerRequest {
    ServerRequest::new(
        "1.1",
        vec![],
        Stream::default(),
        "/",
        "GET",
        Uri::shared(""),
    )
}

fn bootstrap_resolver(psr_request: &ServerRequest) -> (ArgumentResolver, Arc<Calls>) {
    let calls = Arc::new(Calls::default());
    let message_factory = MessageFactory {
        psr_request: psr_request.clone(),
        calls: Arc::clone(&calls),
    };
    let resolver = ArgumentResolver::new(
        None,
        vec![(
            None,
            Arc::new(PsrServerRequestResolver::new(message_factory))
                as Arc<dyn ValueResolverInterface>,
        )],
        None,
    );
    (resolver, calls)
}

/// `static function (<type> $name): void {}`.
fn closure(name: &str, type_name: &str) -> Controller {
    Controller::new(|_| Ok(ControllerResult::Value(Value::Null)))
        .with_name("{closure}")
        .with_parameters(vec![Parameter::new(name).typed(type_name)])
}

/// `assertSame([$psrRequest], $resolver->getArguments(...))` and the
/// mock's `expects(self::once())->with(self::identicalTo($symfonyRequest))`.
fn resolves_to_the_psr_request(name: &str, type_name: &str) -> (bool, usize, bool) {
    let symfony_request: RequestHandle = Handle::new(new_request());
    let psr_request = psr_request();
    let (resolver, calls) = bootstrap_resolver(&psr_request);

    let arguments = resolver
        .get_arguments(&symfony_request, &closure(name, type_name), None)
        .unwrap();

    let same = match arguments.as_slice() {
        [Value::Object(object)] => {
            object
                .downcast_ref::<ServerRequestObject>()
                .is_some_and(|object| {
                    ptr::addr_eq(
                        Arc::as_ptr(&object.request().get_body()),
                        Arc::as_ptr(&psr_request.get_body()),
                    )
                })
        }
        _ => false,
    };
    let address = symfony_request.with_mut(|request| ptr::from_mut(request).addr());
    (
        same,
        calls.count.load(Ordering::Relaxed),
        calls.request.load(Ordering::Relaxed) == address,
    )
}

#[test]
fn test_server_request() {
    assert_eq!(
        (true, 1, true),
        resolves_to_the_psr_request("serverRequest", SERVER_REQUEST_INTERFACE)
    );
}

#[test]
fn test_request() {
    assert_eq!(
        (true, 1, true),
        resolves_to_the_psr_request("request", REQUEST_INTERFACE)
    );
}

#[test]
fn test_message() {
    assert_eq!(
        (true, 1, true),
        resolves_to_the_psr_request("request", MESSAGE_INTERFACE)
    );
}

#[test]
fn test_untyped_argument_is_not_resolved() {
    let resolver = PsrServerRequestResolver::new(MessageFactory {
        psr_request: psr_request(),
        calls: Arc::default(),
    });

    let values = resolver
        .resolve(
            &Handle::new(new_request()),
            &ArgumentMetadata::new("foo", None, false, false, Value::Null, false, vec![], ""),
        )
        .unwrap();

    assert_eq!(Vec::<Value>::new(), values);
}

/// `new Request()`.
fn new_request() -> Request {
    Request::new(Parameters::default()).unwrap()
}
