//! Upstream: symfony/messenger Tests/DataCollector/MessengerDataCollectorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_messenger::data_collector::MessengerDataCollector;
use php2rs_rustfony_messenger::exception::thrown;
use php2rs_rustfony_messenger::{Envelope, MessageBusInterface, TraceableMessageBus};
use symfony_http_kernel::data_collector::LateDataCollectorInterface;
use symfony_var_dumper::test::var_dumper_test_trait::string_matches_format;
use symfony_var_dumper::{CliDumper, Data, DataDumperInterface};

use crate::support::{MockBus, dummy_message, std_class};

/// `setUp()`'s dumper, without colors.
fn dumper() -> CliDumper {
    let mut dumper = CliDumper::new(None, None, 0);
    dumper.set_colors(false);
    dumper
}

/// `getDataAsString($data)`.
fn get_data_as_string(data: &Value) -> String {
    let data = Data::from_value(data).expect("a Data");
    let dump = dumper().dump(data, true).unwrap().unwrap();
    dump.to_string_lossy().trim_end().to_owned()
}

fn assert_string_matches_format(format: &str, actual: &str) {
    assert!(
        string_matches_format(format.as_bytes(), actual.as_bytes()),
        "format:\n{format}\nactual:\n{actual}"
    );
}

/// `$data[$key]`.
fn at(data: &Value, key: &str) -> Value {
    Data::from_value(data).expect("a Data").get(&Key::from(key))
}

fn first(messages: &PhpArray, index: i64) -> Value {
    messages.get(&Key::Int(index)).cloned().unwrap()
}

#[test]
fn testHandle() {
    let message = dummy_message("dummy message");
    let envelope = Envelope::new(Arc::clone(&message), Vec::new());

    let mock = MockBus::returning(envelope);
    let bus = Arc::new(TraceableMessageBus::new(Arc::clone(&mock) as _, None));

    let mut collector = MessengerDataCollector::new();
    collector.register_bus("default", Arc::clone(&bus));

    bus.dispatch(Arc::clone(&message), Vec::new()).unwrap();

    collector.late_collect();

    assert_eq!(1, mock.calls());
    assert!(Arc::ptr_eq(&message, &mock.calls.lock().unwrap()[0].0));
    let messages = collector.get_messages(None);
    assert_eq!(1, messages.len());

    let file = file!();
    let expected = format!(
        r#"array:5 [
  "bus" => "default"
  "stamps" => []
  "stamps_after_dispatch" => []
  "message" => array:2 [
    "type" => "Symfony\Component\Messenger\Tests\Fixtures\DummyMessage"
    "value" => Symfony\Component\Messenger\Tests\Fixtures\DummyMessage %A
      -message: "dummy message"
    }}
  ]
  "caller" => array:3 [
    "name" => "messenger_data_collector_test.rs"
    "file" => "{file}"
    "line" => %d
  ]
]"#
    );

    assert_string_matches_format(&expected, &get_data_as_string(&first(&messages, 0)));
}

#[test]
fn testHandleWithException() {
    let message = dummy_message("dummy message");

    let mock = Arc::new(MockBus {
        calls: std::sync::Mutex::default(),
        answer: Box::new(|| Err(thrown("RuntimeException", "foo"))),
    });
    let bus = Arc::new(TraceableMessageBus::new(Arc::clone(&mock) as _, None));

    let mut collector = MessengerDataCollector::new();
    collector.register_bus("default", Arc::clone(&bus));

    let line = line!() + 1;
    let _ignored = bus.dispatch(Arc::clone(&message), Vec::new());

    collector.late_collect();

    assert_eq!(1, mock.calls());
    let messages = collector.get_messages(None);
    assert_eq!(1, messages.len());

    let file = file!();
    let expected = format!(
        r#"array:6 [
  "bus" => "default"
  "stamps" => []
  "stamps_after_dispatch" => []
  "message" => array:2 [
    "type" => "Symfony\Component\Messenger\Tests\Fixtures\DummyMessage"
    "value" => Symfony\Component\Messenger\Tests\Fixtures\DummyMessage %A
      -message: "dummy message"
    }}
  ]
  "caller" => array:3 [
    "name" => "messenger_data_collector_test.rs"
    "file" => "{file}"
    "line" => {line}
  ]
  "exception" => array:2 [
    "type" => "RuntimeException"
    "value" => RuntimeException %A
  ]
]"#
    );
    assert_string_matches_format(&expected, &get_data_as_string(&first(&messages, 0)));
}

#[test]
fn testKeepsOrderedDispatchCalls() {
    let first_bus = Arc::new(TraceableMessageBus::new(
        MockBus::returning(Envelope::new(std_class(), Vec::new())),
        None,
    ));
    let second_bus = Arc::new(TraceableMessageBus::new(
        MockBus::returning(Envelope::new(std_class(), Vec::new())),
        None,
    ));

    let mut collector = MessengerDataCollector::new();
    collector.register_bus("first bus", Arc::clone(&first_bus));
    collector.register_bus("second bus", Arc::clone(&second_bus));

    first_bus.dispatch(dummy_message("#1"), Vec::new()).unwrap();
    second_bus
        .dispatch(dummy_message("#2"), Vec::new())
        .unwrap();
    second_bus
        .dispatch(dummy_message("#3"), Vec::new())
        .unwrap();
    first_bus.dispatch(dummy_message("#4"), Vec::new()).unwrap();
    second_bus
        .dispatch(dummy_message("#5"), Vec::new())
        .unwrap();

    collector.late_collect();

    let messages = collector.get_messages(None);
    assert_eq!(5, messages.len());

    for (index, (text, bus)) in [
        ("#1", "first bus"),
        ("#2", "second bus"),
        ("#3", "second bus"),
        ("#4", "first bus"),
        ("#5", "second bus"),
    ]
    .into_iter()
    .enumerate()
    {
        let message = first(&messages, i64::try_from(index).unwrap());
        assert_eq!(
            Value::from(text),
            at(&at(&at(&message, "message"), "value"), "message")
        );
        assert_eq!(Value::from(bus), at(&message, "bus"));
    }
}
