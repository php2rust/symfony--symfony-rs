//! Port of `Tests/Functional/ControllerTest.php`, on a kernel built like
//! `Tests/Fixtures/App/Kernel.php` configures it: the kernel's routes
//! match a method and a path, the argument resolver is the default chain
//! with the `PsrServerRequestResolver` of nyholm's `PsrHttpFactory`, and
//! the `PsrResponseListener` turns the controllers' PSR-7 responses into
//! `HttpFoundation` ones. `PsrRequestController`'s actions are closures
//! over nyholm's response and stream factories.
//!
//! Upstream: symfony/psr-http-message-bridge Tests/Functional/ControllerTest.php Tests/Fixtures/App/Kernel.php Tests/Fixtures/App/Controller/PsrRequestController.php

use std::sync::Arc;

use nyholm_psr7::Psr17Factory;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_psr_http_message_bridge::argument_value_resolver::psr_server_request_resolver::PsrServerRequestResolver;
use php2rs_rustfony_psr_http_message_bridge::event_listener::psr_response_listener::PsrResponseListener;
use php2rs_rustfony_psr_http_message_bridge::{
    PsrHttpFactory, ResponseObject, ServerRequestObject,
};
use psr_http_factory::{ResponseFactoryInterface, StreamFactoryInterface};
use psr_http_message::{
    MESSAGE_INTERFACE, MessageInterface, REQUEST_INTERFACE, ResponseInterface,
    SERVER_REQUEST_INTERFACE,
};
use symfony_browser_kit::{AbstractBrowser, RequestOptions};
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface, EventSubscriber};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::argument_resolver::{ArgumentResolver, ValueResolverInterface};
use symfony_http_kernel::controller::{
    Controller, ControllerResolverInterface, ControllerResult, Parameter,
};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::http_kernel::{HttpKernel, Options};
use symfony_http_kernel::http_kernel_browser::HttpKernelBrowser;
use symfony_http_kernel::kernel::HttpKernelObject;

const CONTROLLER: &str =
    "Symfony\\Bridge\\PsrHttpMessage\\Tests\\Fixtures\\App\\Controller\\PsrRequestController";

fn thrown(e: php2rs_compatibility_tools::value::Thrown) -> Throwable {
    Arc::new(PhpException::new(PhpClass::Exception, e.message))
}

/// The PSR-7 request a controller was given.
fn psr_request(arguments: &[Value]) -> Result<ServerRequestObject, Throwable> {
    match arguments {
        [Value::Object(object)] => object.downcast_ref::<ServerRequestObject>().cloned(),
        _ => None,
    }
    .ok_or_else(|| {
        Arc::new(PhpException::new(
            PhpClass::TypeError,
            "the controller expects a PSR-7 request",
        )) as Throwable
    })
}

/// `$this->responseFactory->createResponse()->withStatus($status)
/// ->withBody($this->streamFactory->createStream($body))`.
fn response(status: i64, body: &[u8]) -> Result<ControllerResult, Throwable> {
    let response = Psr17Factory
        .create_response(200, None)
        .map_err(thrown)?
        .with_status(status, b"")
        .map_err(thrown)?
        .with_body(Psr17Factory.create_stream(body).map_err(thrown)?)
        .map_err(thrown)?;
    Ok(ControllerResult::Value(Value::Object(Arc::new(
        ResponseObject::new(response),
    ))))
}

fn html(body: &[u8]) -> Vec<u8> {
    [b"<html><body>".as_slice(), body, b"</body></html>"].concat()
}

/// `serverRequestAction(ServerRequestInterface $request)`.
fn server_request_action() -> Controller {
    Controller::new(|arguments| {
        let request = psr_request(arguments)?;
        response(200, &html(request.request().get_method().as_bytes()))
    })
    .with_name(format!("{CONTROLLER}::serverRequestAction"))
    .with_parameters(vec![
        Parameter::new("request").typed(SERVER_REQUEST_INTERFACE),
    ])
}

/// `requestAction(RequestInterface $request)`.
fn request_action() -> Controller {
    Controller::new(|arguments| {
        let request = psr_request(arguments)?;
        let request = request.request();
        let contents = request.get_body().get_contents().map_err(thrown)?;
        let body = [request.get_method().as_bytes(), b" ", contents.as_bytes()].concat();
        response(403, &html(&body))
    })
    .with_name(format!("{CONTROLLER}::requestAction"))
    .with_parameters(vec![Parameter::new("request").typed(REQUEST_INTERFACE)])
}

/// `messageAction(MessageInterface $request)`.
fn message_action() -> Controller {
    Controller::new(|arguments| {
        let request = psr_request(arguments)?;
        let header = request.request().get_header(b"X-My-Header");
        let first = header.first().map_or(&b""[..], PhpString::as_bytes);
        response(422, &html(first))
    })
    .with_name(format!("{CONTROLLER}::messageAction"))
    .with_parameters(vec![Parameter::new("request").typed(MESSAGE_INTERFACE)])
}

/// `configureRoutes()`: `server_request` (GET), `request` (POST) and
/// `message` (PUT).
struct Routes;

impl ControllerResolverInterface for Routes {
    fn get_controller(&self, request: &RequestHandle) -> Result<Option<Controller>, Throwable> {
        let (method, path) = request
            .with_mut(|request: &mut Request| {
                Ok::<_, symfony_http_foundation::exception::Error>((
                    request.get_method()?,
                    request.get_path_info()?,
                ))
            })
            .map_err(|e| Arc::new(e) as Throwable)?;
        Ok(match (method.as_bytes(), path.as_bytes()) {
            (b"GET", b"/server-request") => Some(server_request_action()),
            (b"POST", b"/request") => Some(request_action()),
            (b"PUT", b"/message") => Some(message_action()),
            _ => None,
        })
    }
}

/// `self::createClient()` of the fixture kernel.
fn create_client() -> AbstractBrowser<HttpKernelBrowser> {
    let dispatcher = Arc::new(EventDispatcher::new());
    dispatcher
        .add_subscriber(Arc::new(PsrResponseListener::default()) as Arc<dyn EventSubscriber>)
        .unwrap();
    let mut resolvers: Vec<(Option<String>, Arc<dyn ValueResolverInterface>)> =
        ArgumentResolver::get_default_argument_value_resolvers()
            .into_iter()
            .map(|resolver| (None, resolver))
            .collect();
    resolvers.push((
        None,
        Arc::new(PsrServerRequestResolver::new(PsrHttpFactory::new())),
    ));
    let kernel = HttpKernel::new(
        dispatcher,
        Arc::new(Routes),
        Options {
            request_stack: None,
            argument_resolver: Arc::new(ArgumentResolver::new(None, resolvers, None)),
            handle_all_throwables: true,
        },
    );
    HttpKernelBrowser::browser(
        HttpKernelObject::terminable(
            "Symfony\\Bridge\\PsrHttpMessage\\Tests\\Fixtures\\App\\Kernel",
            kernel,
        ),
        &PhpArray::new(),
        None,
        None,
    )
}

/// The status code and the crawler's text after `$client->request()`.
fn request(method: &str, uri: &str, options: RequestOptions) -> (i64, String) {
    let mut client = create_client();
    client.request(method, uri, options).unwrap();
    let status = client
        .get_response()
        .unwrap()
        .with(symfony_http_foundation::response::Response::get_status_code);
    let text = client.get_crawler().unwrap().text(None, true).unwrap();
    (status, text)
}

#[test]
fn test_server_request_action() {
    assert_eq!(
        (200, "GET".to_owned()),
        request("GET", "/server-request", RequestOptions::default())
    );
}

#[test]
fn test_request_action() {
    assert_eq!(
        (403, "POST some content".to_owned()),
        request(
            "POST",
            "/request",
            RequestOptions {
                content: Some(PhpString::from("some content")),
                ..RequestOptions::default()
            }
        )
    );
}

#[test]
fn test_message_action() {
    let mut server = PhpArray::new();
    server.insert("HTTP_X_MY_HEADER", Value::from("some content"));
    assert_eq!(
        (422, "some content".to_owned()),
        request(
            "PUT",
            "/message",
            RequestOptions {
                server,
                ..RequestOptions::default()
            }
        )
    );
}
