//! Port of Symfony\Bridge\Monolog\Tests\Processor\RouteProcessorTest.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Tests/Processor/RouteProcessorTest.php

use std::sync::Arc;

use monolog::LogRecord;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_monolog_bridge::processor::RouteProcessor;
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::event::{FinishRequestEvent, RequestEvent};
use symfony_http_kernel::http_kernel::HttpKernelInterface;

use crate::record_factory::RecordFactory;
use crate::stub_kernel::StubKernel;

const TEST_CONTROLLER: &str = "App\\Controller\\SomeController::someMethod";
const TEST_ROUTE: &str = "someRouteName";

/// `self::TEST_PARAMS`.
fn test_params() -> PhpArray {
    php_array!["param1" => "value1"]
}

/// `getRequestEvent($request, $requestType)`.
fn get_request_event(request: &RequestHandle, request_type: i64) -> RequestEvent {
    RequestEvent::new(Arc::new(StubKernel), request.clone(), Some(request_type))
}

/// `getFinishRequestEvent($request)`.
fn get_finish_request_event(request: &RequestHandle) -> FinishRequestEvent {
    FinishRequestEvent::new(
        Arc::new(StubKernel),
        request.clone(),
        Some(<dyn HttpKernelInterface>::MAIN_REQUEST),
        None,
    )
}

/// `mockRequest($attributes)`: `new Request([], [], $attributes)`.
fn mock_request(attributes: PhpArray) -> RequestHandle {
    RequestHandle::new(
        Request::new(Parameters {
            attributes,
            ..Parameters::default()
        })
        .unwrap(),
    )
}

/// `mockFilledRequest($controller)`.
fn mock_filled_request(controller: &str) -> RequestHandle {
    mock_request(php_array![
        "_controller" => controller,
        "_route" => TEST_ROUTE,
        "_route_params" => test_params(),
    ])
}

/// `createRecord()`.
fn create_record() -> LogRecord {
    RecordFactory {
        datetime: Some("2023-07-25 00:00:00"),
        ..RecordFactory::default()
    }
    .create()
}

/// `$record['extra']['requests']`, when set.
fn requests(record: &LogRecord) -> Option<PhpArray> {
    match record.extra.get(&Key::from("requests")) {
        Some(Value::Array(requests)) => Some(requests.clone()),
        Some(other) => panic!("requests is not an array: {other:?}"),
        None => None,
    }
}

/// `$requests[$index]`.
fn request_at(requests: &PhpArray, index: i64) -> Value {
    requests.get(&Key::Int(index)).cloned().unwrap()
}

/// `['controller' => $controller, 'route' => TEST_ROUTE]`.
fn route_data(controller: &str) -> Value {
    Value::Array(php_array!["controller" => controller, "route" => TEST_ROUTE])
}

const MAIN: i64 = <dyn HttpKernelInterface>::MAIN_REQUEST;
const SUB: i64 = <dyn HttpKernelInterface>::SUB_REQUEST;

#[test]
fn testProcessor() {
    let request = mock_filled_request(TEST_CONTROLLER);
    let processor = RouteProcessor::default();
    processor.add_route_data(&get_request_event(&request, MAIN));

    let requests = requests(&processor.invoke(create_record())).unwrap();

    assert_eq!(1, requests.len());
    assert_eq!(
        Value::Array(php_array![
            "controller" => TEST_CONTROLLER,
            "route" => TEST_ROUTE,
            "route_params" => test_params(),
        ]),
        request_at(&requests, 0)
    );
}

#[test]
fn testProcessorWithoutParams() {
    let request = mock_filled_request(TEST_CONTROLLER);
    let processor = RouteProcessor::new(false);
    processor.add_route_data(&get_request_event(&request, MAIN));

    let requests = requests(&processor.invoke(create_record())).unwrap();

    assert_eq!(1, requests.len());
    assert_eq!(route_data(TEST_CONTROLLER), request_at(&requests, 0));
}

#[test]
fn testProcessorWithSubRequests() {
    let controller_from_sub_request = "OtherController::otherMethod";
    let main_request = mock_filled_request(TEST_CONTROLLER);
    let sub_request = mock_filled_request(controller_from_sub_request);

    let processor = RouteProcessor::new(false);
    processor.add_route_data(&get_request_event(&main_request, MAIN));
    processor.add_route_data(&get_request_event(&sub_request, SUB));

    let requests = requests(&processor.invoke(create_record())).unwrap();

    assert_eq!(2, requests.len());
    assert_eq!(route_data(TEST_CONTROLLER), request_at(&requests, 0));
    assert_eq!(
        route_data(controller_from_sub_request),
        request_at(&requests, 1)
    );
}

#[test]
fn testFinishRequestRemovesRelatedEntry() {
    let main_request = mock_filled_request(TEST_CONTROLLER);
    let sub_request = mock_filled_request("OtherController::otherMethod");

    let processor = RouteProcessor::new(false);
    processor.add_route_data(&get_request_event(&main_request, MAIN));
    processor.add_route_data(&get_request_event(&sub_request, SUB));
    processor.remove_route_data(&get_finish_request_event(&sub_request));

    let requests = requests(&processor.invoke(create_record())).unwrap();
    assert_eq!(1, requests.len());
    assert_eq!(route_data(TEST_CONTROLLER), request_at(&requests, 0));

    processor.remove_route_data(&get_finish_request_event(&main_request));
    assert_eq!(None, requests_of(&processor));
}

/// The record's `requests` after the processor.
fn requests_of(processor: &RouteProcessor) -> Option<PhpArray> {
    requests(&processor.invoke(create_record()))
}

/// `assertEquals($this->createRecord(), $record)`: the same fields.
fn assert_unchanged(record: &LogRecord) {
    let expected = create_record();
    assert_eq!(expected.extra, record.extra);
    assert_eq!(expected.context, record.context);
    assert_eq!(expected.message, record.message);
    assert_eq!(expected.channel, record.channel);
    assert_eq!(expected.level, record.level);
    assert_eq!(
        expected.datetime.format("Y-m-d H:i:s.u e"),
        record.datetime.format("Y-m-d H:i:s.u e")
    );
}

#[test]
fn testProcessorWithEmptyRequest() {
    let request = mock_request(PhpArray::new());
    let processor = RouteProcessor::default();
    processor.add_route_data(&get_request_event(&request, MAIN));

    assert_unchanged(&processor.invoke(create_record()));
}

#[test]
fn testProcessorDoesNothingWhenNoRequest() {
    let processor = RouteProcessor::default();

    assert_unchanged(&processor.invoke(create_record()));
}
