//! Port of Symfony\Bridge\Monolog\Tests\Handler\ServerLogHandlerTest.php
//!
//! `testWritingAndFormatting` listens on a free port, not on 9999, so
//! that parallel test runs do not clash. PHP reads the record back with
//! `unserialize()` allowing `Data` and `Stub`, then `getValue(true)`; here
//! the classes stay incomplete, and the `process_id` is read from the
//! `Data` object's rows.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Tests/Handler/ServerLogHandlerTest.php

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::sync::Arc;

use monolog::formatter::JsonFormatter;
use monolog::handler::{
    FormattableHandlerInterface, HandlerInterface, ProcessableHandlerInterface,
};
use monolog::processor::ProcessIdProcessor;
use monolog::{Level, SharedFormatter};
use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::serialize::{Classes, unserialize};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, base64};
use php2rs_rustfony_monolog_bridge::formatter::VarDumperFormatter;
use php2rs_rustfony_monolog_bridge::handler::ServerLogHandler;

use crate::record_factory::RecordFactory;

/// `new ServerLogHandler('tcp://127.0.0.1:9999', $level)`.
fn handler(level: Level) -> ServerLogHandler {
    ServerLogHandler::new("tcp://127.0.0.1:9999", level, true).unwrap()
}

/// `$formatter instanceof VarDumperFormatter`.
fn is_var_dumper_formatter(formatter: &SharedFormatter) -> bool {
    formatter
        .as_any()
        .is_some_and(<dyn std::any::Any>::is::<VarDumperFormatter>)
}

#[test]
fn testFormatter() {
    let handler = handler(Level::Debug);
    assert!(is_var_dumper_formatter(&handler.get_formatter().unwrap()));

    let formatter: SharedFormatter = Arc::new(JsonFormatter::default());
    handler.set_formatter(Arc::clone(&formatter)).unwrap();

    assert!(Arc::ptr_eq(&formatter, &handler.get_formatter().unwrap()));
}

#[test]
fn testIsHandling() {
    let handler = handler(Level::Info);
    let record = RecordFactory {
        level: Level::Debug,
        ..RecordFactory::default()
    }
    .create();

    assert!(
        !handler.is_handling(&record),
        "->isHandling returns false when no output is set"
    );
}

#[test]
fn testGetFormatter() {
    let handler = handler(Level::Debug);

    assert!(
        is_var_dumper_formatter(&handler.get_formatter().unwrap()),
        "->getFormatter returns VarDumperFormatter by default"
    );
}

/// `$array[$key]`.
fn at<'a>(array: &'a PhpArray, key: &str) -> &'a Value {
    array.get(&Key::from(key)).unwrap()
}

/// The `process_id` of a `Data` object's rows (its private `$data`).
fn process_id(data: &Value) -> Option<Value> {
    let Value::Object(data) = data else {
        return None;
    };
    let properties = data.properties();
    let Some(Value::Array(rows)) = properties.get(&Key::from_bytes(
        b"\0Symfony\\Component\\VarDumper\\Cloner\\Data\0data",
    )) else {
        return None;
    };
    rows.values().find_map(|row| match row {
        Value::Array(row) => row.get(&Key::from("process_id")).cloned(),
        _ => None,
    })
}

#[test]
fn testWritingAndFormatting() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let host = format!("tcp://{}", listener.local_addr().unwrap());
    let handler = ServerLogHandler::new(&host, Level::Info, false).unwrap();
    handler.push_processor(Arc::new(ProcessIdProcessor));
    let info_record = RecordFactory {
        level: Level::Info,
        message: "My info message".to_owned(),
        channel: "app".to_owned(),
        datetime: Some("2013-05-29 16:21:54"),
        ..RecordFactory::default()
    }
    .create();

    assert!(
        handler.handle(info_record).unwrap(),
        "The handler finished handling the log as bubble is false."
    );

    let (stream, _) = listener.accept().unwrap();
    let mut message = String::new();
    BufReader::new(stream).read_line(&mut message).unwrap();
    let record = unserialize(
        &base64::decode(message.trim_end().as_bytes()),
        &Classes::new(),
        &Registry::empty(),
    );

    let Some(Value::Array(record)) = record else {
        panic!("not an array: {record:?}");
    };
    assert_eq!(&Value::from("My info message"), at(&record, "message"));
    let Value::String(datetime) = at(&record, "datetime") else {
        panic!("datetime is not a string");
    };
    let datetime = DateTimeImmutable::create_from_format(
        "Y-m-d\\TH:i:s.uP",
        &datetime.to_string_lossy(),
        None,
    )
    .unwrap();
    assert_eq!("2013-05-29 16:21:54", datetime.format("Y-m-d H:i:s"));
    let extra = at(&record, "extra");
    let Value::Object(object) = extra else {
        panic!("extra is not an object");
    };
    assert_eq!(
        Some(&Value::from("Symfony\\Component\\VarDumper\\Cloner\\Data")),
        object
            .properties()
            .get(&Key::from("__PHP_Incomplete_Class_Name"))
    );
    assert_eq!(
        Some(Value::Int(i64::from(std::process::id()))),
        process_id(extra)
    );
}
