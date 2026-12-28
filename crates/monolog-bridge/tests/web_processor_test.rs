//! Port of Symfony\Bridge\Monolog\Tests\Processor\WebProcessorTest.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Tests/Processor/WebProcessorTest.php

use std::sync::Arc;

use monolog::processor::ProcessorInterface;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_monolog_bridge::processor::WebProcessor;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::http_kernel::HttpKernelInterface;

use crate::record_factory::create;
use crate::stub_kernel::StubKernel;

/// `createRequestEvent($additionalServerParameters)`.
fn create_request_event(additional_server_parameters: &[(&str, &str)]) -> (RequestEvent, PhpArray) {
    let mut parameters = vec![
        ("REQUEST_URI", "A"),
        ("REMOTE_ADDR", "192.168.0.1"),
        ("REQUEST_METHOD", "C"),
        ("SERVER_NAME", "D"),
        ("HTTP_REFERER", "E"),
    ];
    parameters.extend_from_slice(additional_server_parameters);
    let mut server = PhpArray::new();
    for (key, value) in &parameters {
        server.insert(*key, Value::from(*value));
    }

    let mut request = Request::default();
    request.server_mut().replace(server.clone());
    request.headers_mut().replace(parameters).unwrap();
    let event = RequestEvent::new(
        Arc::new(StubKernel),
        RequestHandle::new(request),
        Some(<dyn HttpKernelInterface>::MAIN_REQUEST),
    );

    (event, server)
}

/// `$array[$key]`.
fn at(array: &PhpArray, key: &str) -> Value {
    array.get(&Key::from(key)).cloned().unwrap()
}

/// `$record['extra']` after `onKernelRequest()` and a record.
fn extra(processor: &WebProcessor, event: &RequestEvent) -> PhpArray {
    processor.on_kernel_request(event).unwrap();
    processor.process(create()).unwrap().extra
}

#[test]
fn testUsesRequestServerData() {
    let (event, server) = create_request_event(&[]);
    let extra = extra(&WebProcessor::default(), &event);

    assert_eq!(5, extra.len());
    assert_eq!(at(&server, "REQUEST_URI"), at(&extra, "url"));
    assert_eq!(at(&server, "REMOTE_ADDR"), at(&extra, "ip"));
    assert_eq!(at(&server, "REQUEST_METHOD"), at(&extra, "http_method"));
    assert_eq!(at(&server, "SERVER_NAME"), at(&extra, "server"));
    assert_eq!(at(&server, "HTTP_REFERER"), at(&extra, "referrer"));
}

#[test]
fn testUseRequestClientIp() {
    Request::set_trusted_proxies(["192.168.0.1"], Request::HEADER_X_FORWARDED_FOR).unwrap();
    let (event, server) = create_request_event(&[("X_FORWARDED_FOR", "192.168.0.2")]);
    let extra = extra(&WebProcessor::default(), &event);
    Request::set_trusted_proxies(Vec::<&str>::new(), -1).unwrap();

    assert_eq!(5, extra.len());
    assert_eq!(at(&server, "REQUEST_URI"), at(&extra, "url"));
    assert_eq!(at(&server, "X_FORWARDED_FOR"), at(&extra, "ip"));
    assert_eq!(at(&server, "REQUEST_METHOD"), at(&extra, "http_method"));
    assert_eq!(at(&server, "SERVER_NAME"), at(&extra, "server"));
    assert_eq!(at(&server, "HTTP_REFERER"), at(&extra, "referrer"));
}

#[test]
fn testCanBeConstructedWithExtraFields() {
    let (event, server) = create_request_event(&[]);
    let processor = WebProcessor::new(Some(php_array!["url", "referrer"]));
    let extra = extra(&processor, &event);

    assert_eq!(2, extra.len());
    assert_eq!(at(&server, "REQUEST_URI"), at(&extra, "url"));
    assert_eq!(at(&server, "HTTP_REFERER"), at(&extra, "referrer"));
}
