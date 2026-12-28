//! Port of Symfony\Bridge\Monolog\Tests\Processor\DebugProcessorTest.php
//! and its fixture ClassThatInheritDebugProcessor.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Tests/Processor/DebugProcessorTest.php

use monolog::{Level, LogRecord};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_monolog_bridge::processor::DebugProcessor;
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};

use crate::record_factory::{RecordFactory, create_level};

/// `getRecord($level)`.
fn get_record(level: Level) -> LogRecord {
    create_level(level)
}

/// `$records[0][$key]`.
fn first(records: &[PhpArray], key: &str) -> Value {
    records[0].get(&Key::from(key)).cloned().unwrap()
}

fn new_request() -> RequestHandle {
    RequestHandle::new(Request::default())
}

#[rstest]
#[case::testDatetimeFormat("timestamp", Value::Int(1_546_300_860))]
#[case::testDatetimeRfc3339Format(
    "timestamp_rfc3339",
    Value::from("2019-01-01T00:01:00.000+00:00")
)]
fn datetime_format(#[case] key: &str, #[case] expected: Value) {
    let record = RecordFactory {
        datetime: Some("2019-01-01T00:01:00+00:00"),
        ..RecordFactory::default()
    }
    .create();
    let processor = DebugProcessor::new(None);
    processor.invoke(record);

    let records = processor.get_logs(None);
    assert_eq!(1, records.len());
    assert_eq!(expected, first(&records, key));
}

#[test]
fn testDebugProcessor() {
    let processor = DebugProcessor::new(None);
    processor.invoke(get_record(Level::Warning));
    processor.invoke(get_record(Level::Error));

    assert_eq!(2, processor.get_logs(None).len());
    assert_eq!(1, processor.count_errors(None));
}

#[test]
fn testDebugProcessorWithoutLogs() {
    let processor = DebugProcessor::new(None);

    assert_eq!(0, processor.get_logs(None).len());
    assert_eq!(0, processor.count_errors(None));
}

#[test]
fn testWithRequestStack() {
    let stack = RequestStack::default();
    let processor = DebugProcessor::new(Some(stack.clone()));
    processor.invoke(get_record(Level::Warning));
    processor.invoke(get_record(Level::Error));

    assert_eq!(2, processor.get_logs(None).len());
    assert_eq!(1, processor.count_errors(None));

    let request = new_request();
    stack.push(request.clone());

    processor.invoke(get_record(Level::Warning));
    processor.invoke(get_record(Level::Error));

    assert_eq!(4, processor.get_logs(None).len());
    assert_eq!(2, processor.count_errors(None));

    assert_eq!(2, processor.get_logs(Some(&request)).len());
    assert_eq!(1, processor.count_errors(Some(&request)));

    assert_eq!(0, processor.get_logs(Some(&new_request())).len());
    assert_eq!(0, processor.count_errors(Some(&new_request())));
}

/// `ClassThatInheritDebugProcessor`: overrides `getLogs()` and
/// `countErrors()` with calls to the parent.
#[derive(Default)]
struct ClassThatInheritDebugProcessor(DebugProcessor);

impl ClassThatInheritDebugProcessor {
    fn get_logs(&self, request: Option<&RequestHandle>) -> Vec<PhpArray> {
        self.0.get_logs(request)
    }

    fn count_errors(&self, request: Option<&RequestHandle>) -> i64 {
        self.0.count_errors(request)
    }
}

#[test]
fn testInheritedClassCallGetLogsWithoutArgument() {
    let debug_processor_child = ClassThatInheritDebugProcessor::default();
    assert_eq!(Vec::<PhpArray>::new(), debug_processor_child.get_logs(None));
}

#[test]
fn testInheritedClassCallCountErrorsWithoutArgument() {
    let debug_processor_child = ClassThatInheritDebugProcessor::default();
    assert_eq!(0, debug_processor_child.count_errors(None));
}
