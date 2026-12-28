//! Port of Symfony\Component\Messenger\Tests\Stamp\ErrorDetailsStampTest.php
//! and Tests\EventListener\AddErrorDetailsStampListenerTest.php.
//!
//! A PHP exception knows the file and line where it was created; here the
//! tests give each exception the line of its `new` in the upstream test.
//!
//! Upstream: symfony/messenger Tests/Stamp/ErrorDetailsStampTest.php Tests/EventListener/AddErrorDetailsStampListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::event::WorkerMessageFailedEvent;
use php2rs_rustfony_messenger::event_listener::AddErrorDetailsStampListener;
use php2rs_rustfony_messenger::exception::{HandlerFailedException, Throwable, ThrowableInterface};
use php2rs_rustfony_messenger::stamp::{ErrorDetailsStamp, STAMP_INTERFACE, Stamp, StampInterface};
use php2rs_rustfony_messenger::transport::serialization::{PhpSerializer, SerializerInterface};
use rstest::rstest;
use symfony_error_handler::FlattenException;
use symfony_error_handler::throwable::Throwable as FlattenThrowable;

use crate::support::std_class;

const STAMP_TEST_FILE: &str = "/messenger/Tests/Stamp/ErrorDetailsStampTest.php";
const LISTENER_TEST_FILE: &str =
    "/messenger/Tests/EventListener/AddErrorDetailsStampListenerTest.php";

/// `new $class($message, $code, $previous)` on line `line` of `file`.
fn exception(class: &str, message: &str, code: i64, file: &str, line: i64) -> Thrown {
    Thrown::new(class, message, code)
        .with_property("file", Value::from(file))
        .with_property("line", Value::Int(line))
}

fn shared(thrown: Thrown) -> Throwable {
    Arc::new(thrown)
}

/// `RecoverableTestException extends \RuntimeException implements
/// RecoverableExceptionInterface`, or `StringCodeTestException` (a string
/// code).
#[derive(Debug, Clone)]
struct TestException {
    class: &'static str,
    recoverable: bool,
    thrown: Thrown,
}

impl ThrowableInterface for TestException {
    fn class(&self) -> String {
        self.class.to_owned()
    }

    fn message(&self) -> PhpString {
        self.thrown.message.clone()
    }

    fn code(&self) -> Value {
        FlattenThrowable::code(self)
    }

    fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class == self.class
            || ["RuntimeException", "Exception", "Throwable"].contains(&class)
            || (self.recoverable
                && class
                    == "Symfony\\Component\\Messenger\\Exception\\RecoverableExceptionInterface")
    }

    fn as_flatten_throwable(&self) -> &dyn FlattenThrowable {
        self
    }
}

impl FlattenThrowable for TestException {
    fn class(&self) -> String {
        self.class.to_owned()
    }

    fn message(&self) -> PhpString {
        self.thrown.message.clone()
    }

    fn code(&self) -> Value {
        FlattenThrowable::code(&self.thrown)
    }

    fn file(&self) -> PhpString {
        FlattenThrowable::file(&self.thrown)
    }

    fn line(&self) -> i64 {
        FlattenThrowable::line(&self.thrown)
    }
}

/// `new RecoverableTestException($message, $code)`.
fn recoverable(message: &str, code: i64, line: i64) -> Throwable {
    Arc::new(TestException {
        class: "Symfony\\Component\\Messenger\\Tests\\Stamp\\RecoverableTestException",
        recoverable: true,
        thrown: exception("RuntimeException", message, code, STAMP_TEST_FILE, line),
    })
}

/// `FlattenException::createFromThrowable($exception)` with
/// `setTrace([], $exception->getFile(), $exception->getLine())`.
fn flatten(exception: &Thrown) -> FlattenException {
    let mut flatten = FlattenException::create_from_throwable(exception, None, PhpArray::new());
    flatten.set_trace(
        &[],
        Some(FlattenThrowable::file(exception)),
        Some(FlattenThrowable::line(exception)),
    );
    flatten
}

#[test]
fn testGetters() {
    let exception = exception("Exception", "exception message", 0, STAMP_TEST_FILE, 32);
    let flatten_exception = flatten(&exception);

    let stamp = ErrorDetailsStamp::create(&shared(exception));

    assert_eq!("Exception", stamp.get_exception_class());
    assert_eq!(
        "exception message",
        stamp.get_exception_message().to_string_lossy()
    );
    assert_eq!(Some(&flatten_exception), stamp.get_flatten_exception());
}

#[test]
fn testUnwrappingHandlerFailedException() {
    let wrapped_exception = exception("Exception", "I am inside", 123, STAMP_TEST_FILE, 45);
    let envelope = Envelope::new(std_class(), vec![]);
    let exception: Throwable = Arc::new(HandlerFailedException::new(
        envelope,
        vec![(Key::Int(0), shared(wrapped_exception.clone()))],
    ));
    let flatten_exception = flatten(&wrapped_exception);

    let stamp = ErrorDetailsStamp::create(&exception);

    assert_eq!("Exception", stamp.get_exception_class());
    assert_eq!(
        "I am inside",
        stamp.get_exception_message().to_string_lossy()
    );
    assert_eq!(&Value::Int(123), stamp.get_exception_code());
    assert_eq!(Some(&flatten_exception), stamp.get_flatten_exception());
}

#[test]
fn testStripsTraceFromNestedExceptions() {
    let deepest_exception = exception("Exception", "I am the deepest", 0, STAMP_TEST_FILE, 61);
    let mut nested_exception = exception("Exception", "I am nested", 0, STAMP_TEST_FILE, 62);
    nested_exception.previous = Some(Box::new(deepest_exception));
    let mut exception = exception("Exception", "I am on top", 0, STAMP_TEST_FILE, 63);
    exception.previous = Some(Box::new(nested_exception));

    let stamp = ErrorDetailsStamp::create(&shared(exception));
    let flatten_exception = stamp.get_flatten_exception().expect("a FlattenException");

    let nested = flatten_exception
        .get_previous()
        .expect("a previous exception");
    let deepest = nested.get_previous().expect("a previous exception");

    assert_eq!(1, flatten_exception.get_trace().len());
    assert_eq!(1, nested.get_trace().len());
    assert_eq!(1, deepest.get_trace().len());
    assert_ne!("", nested.get_trace_as_string().to_string_lossy());
    assert_ne!("", deepest.get_trace_as_string().to_string_lossy());
}

#[test]
fn testRecoverableExceptionSkipsFlattenException() {
    let exception = recoverable("recoverable message", 10, 112);
    let stamp = ErrorDetailsStamp::create(&exception);

    assert_eq!(exception.class(), stamp.get_exception_class());
    assert_eq!(
        "recoverable message",
        stamp.get_exception_message().to_string_lossy()
    );
    assert_eq!(&Value::Int(10), stamp.get_exception_code());
    assert!(stamp.get_flatten_exception().is_none());
}

#[test]
fn testEqualsUsesFlattenExceptionLocation() {
    let exception_a = exception("RuntimeException", "same", 0, STAMP_TEST_FILE, 124);
    let exception_b = exception("RuntimeException", "same", 0, STAMP_TEST_FILE, 125);

    let stamp_a = ErrorDetailsStamp::create(&shared(exception_a));
    let stamp_b = ErrorDetailsStamp::create(&shared(exception_b));

    assert!(!stamp_a.equals(Some(&stamp_b)));
}

#[test]
fn testEqualsFallsBackToExceptionDetailsWithoutFlattenException() {
    let stamp_a = ErrorDetailsStamp::create(&recoverable("recoverable", 123, 135));
    let stamp_b = ErrorDetailsStamp::create(&recoverable("recoverable", 123, 136));

    assert!(stamp_a.equals(Some(&stamp_b)));
}

/// `serialize()` and `unserialize()` keep the stamp, its
/// `FlattenException` included (PHP's private properties).
#[test]
fn error_details_survive_the_php_serializer() {
    let mut exception = exception("LogicException", "on top", 3, STAMP_TEST_FILE, 10);
    exception.previous = Some(Box::new(self::exception(
        "Exception",
        "below",
        0,
        STAMP_TEST_FILE,
        9,
    )));
    let stamps: Vec<Stamp> = vec![
        Arc::new(ErrorDetailsStamp::create(&shared(exception))),
        Arc::new(ErrorDetailsStamp::create(&recoverable(
            "recoverable",
            123,
            1,
        ))),
        Arc::new(ErrorDetailsStamp::new(
            "StringCodeTestException",
            Value::from("23000"),
            "string code",
            None,
        )),
    ];
    let serializer = PhpSerializer::new();
    let envelope = Envelope::new(std_class(), stamps.clone());
    let decoded = serializer
        .decode(&serializer.encode(&envelope).unwrap())
        .unwrap();
    let decoded: Vec<ErrorDetailsStamp> = decoded
        .all_of(ErrorDetailsStamp::CLASS)
        .iter()
        .map(|stamp| {
            php2rs_rustfony_messenger::stamp::stamp_as::<ErrorDetailsStamp>(stamp)
                .unwrap()
                .clone()
        })
        .collect();
    let expected: Vec<ErrorDetailsStamp> = stamps
        .iter()
        .map(|stamp| {
            php2rs_rustfony_messenger::stamp::stamp_as::<ErrorDetailsStamp>(stamp)
                .unwrap()
                .clone()
        })
        .collect();
    assert_eq!(expected, decoded);
}

/// `new \Exception(...)` given to an envelope as a stamp: PHP's envelope
/// files any object under its class.
#[derive(Debug)]
struct ExceptionAsStamp;

impl PhpObject for ExceptionAsStamp {
    fn class(&self) -> &'static str {
        "Exception"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == STAMP_INTERFACE
    }
}

impl StampInterface for ExceptionAsStamp {}

fn last_error_details(envelope: &Envelope) -> Option<ErrorDetailsStamp> {
    envelope.last_of::<ErrorDetailsStamp>(ErrorDetailsStamp::CLASS)
}

#[test]
fn testExceptionDetailsAreAdded() {
    let listener = AddErrorDetailsStampListener::new();

    let envelope = Envelope::new(std_class(), vec![]);
    let exception = shared(exception(
        "Exception",
        "It failed!",
        0,
        LISTENER_TEST_FILE,
        26,
    ));
    let mut event = WorkerMessageFailedEvent::new(envelope, "my_receiver", Arc::clone(&exception));
    let expected_stamp = ErrorDetailsStamp::create(&exception);

    listener.on_message_failed(&mut event);

    assert_eq!(
        Some(expected_stamp),
        last_error_details(event.get_envelope())
    );
}

#[test]
fn testWorkerAddsNewErrorDetailsStampOnFailure() {
    let listener = AddErrorDetailsStampListener::new();

    let first = shared(exception(
        "InvalidArgumentException",
        "First error!",
        0,
        LISTENER_TEST_FILE,
        41,
    ));
    let envelope = Envelope::new(
        std_class(),
        vec![Arc::new(ErrorDetailsStamp::create(&first)) as Stamp],
    );

    let exception = shared(exception(
        "Exception",
        "Second error!",
        0,
        LISTENER_TEST_FILE,
        44,
    ));
    let mut event = WorkerMessageFailedEvent::new(envelope, "my_receiver", Arc::clone(&exception));
    let expected_stamp = ErrorDetailsStamp::create(&exception);

    listener.on_message_failed(&mut event);

    assert_eq!(
        Some(expected_stamp),
        last_error_details(event.get_envelope())
    );
    assert_eq!(
        2,
        event.get_envelope().all_of(ErrorDetailsStamp::CLASS).len()
    );
}

#[test]
fn testWorkerDoesNotAddDuplicateErrorDetailsStampOnFailure() {
    let listener = AddErrorDetailsStampListener::new();

    let envelope = Envelope::new(std_class(), vec![Arc::new(ExceptionAsStamp) as Stamp]);
    let mut event = WorkerMessageFailedEvent::new(
        envelope,
        "my_receiver",
        shared(exception(
            "Exception",
            "It failed!",
            0,
            LISTENER_TEST_FILE,
            59,
        )),
    );

    listener.on_message_failed(&mut event);

    assert_eq!(
        1,
        event.get_envelope().all_of(ErrorDetailsStamp::CLASS).len()
    );
}

/// The stamps of `oracle/recorders/messenger_error_details.php`, as Rust
/// makes them.
fn recorded_cases() -> Vec<(&'static str, ErrorDetailsStamp)> {
    let mut with_previous = exception("LogicException", "on top\0é", 3, "/app/a.php", 10);
    let mut below = exception("Exception", "below", 0, "/app/b.php", 9);
    below.previous = Some(Box::new(exception(
        "RuntimeException",
        "deepest",
        0,
        "/app/c.php",
        1,
    )));
    with_previous.previous = Some(Box::new(below));
    let string_code = exception("RuntimeException", "string code", 0, "/app/d.php", 4)
        .with_property("code", Value::from("23000"));
    vec![
        (
            "exception",
            ErrorDetailsStamp::create(&shared(exception(
                "Exception",
                "exception message",
                0,
                "/app/a.php",
                12,
            ))),
        ),
        (
            "with previous exceptions",
            ErrorDetailsStamp::create(&shared(with_previous)),
        ),
        (
            "string code",
            ErrorDetailsStamp::create(&shared(string_code)),
        ),
        (
            "recoverable",
            ErrorDetailsStamp::create(
                &(Arc::new(TestException {
                    class: "RecoverableTestException",
                    recoverable: true,
                    thrown: Thrown::new("RuntimeException", "recoverable", 123),
                }) as Throwable),
            ),
        ),
        (
            "constructed",
            ErrorDetailsStamp::new(
                "StringCodeTestException",
                Value::from("23000"),
                "string code",
                None,
            ),
        ),
    ]
}

/// `serialize()` writes what PHP writes for these stamps, and
/// `unserialize()` gives them back.
#[test]
fn serialized_stamps_match_php() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/error_details.json");
    let data: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let recorded = data["stamps"].as_array().unwrap();
    let cases = recorded_cases();
    assert_eq!(recorded.len(), cases.len());
    for (case, (name, stamp)) in recorded.iter().zip(cases) {
        assert_eq!(case["name"].as_str(), Some(name));
        let expected = php2rs_compatibility_tools::value::base64::decode(
            case["serialized"].as_str().unwrap().as_bytes(),
        );
        let serialized = php2rs_compatibility_tools::value::serialize::serialize(&Value::Object(
            Arc::new(stamp.clone()),
        ));
        assert_eq!(
            String::from_utf8_lossy(&expected),
            serialized.to_string_lossy(),
            "{name}"
        );
        // the recorded stamp in an envelope, read by PhpSerializer
        let envelope = Envelope::CLASS;
        let mut body = format!(
            "O:{}:\"{envelope}\":2:{{s:{}:\"\0{envelope}\0stamps\";a:1:{{s:{}:\"{}\";a:1:{{i:0;",
            envelope.len(),
            envelope.len() + 8,
            ErrorDetailsStamp::CLASS.len(),
            ErrorDetailsStamp::CLASS,
        )
        .into_bytes();
        body.extend_from_slice(&expected);
        body.extend_from_slice(
            format!(
                "}}}}s:{}:\"\0{envelope}\0message\";O:8:\"stdClass\":0:{{}}}}",
                envelope.len() + 9
            )
            .as_bytes(),
        );
        let mut encoded = PhpArray::new();
        encoded.insert(
            "body",
            Value::String(
                php2rs_rustfony_messenger::transport::serialization::php_serializer::addslashes(
                    &body,
                )
                .into(),
            ),
        );
        let decoded = PhpSerializer::new().decode(&encoded).unwrap();
        assert_eq!(Some(stamp), last_error_details(&decoded), "{name}");
    }
}

/// `new Serializer(new SymfonySerializer([new ArrayDenormalizer(), new
/// FlattenExceptionNormalizer(), new ObjectNormalizer()], [new
/// JsonEncoder()]))`.
fn json_serializer() -> php2rs_rustfony_messenger::transport::serialization::Serializer {
    use php2rs_rustfony_messenger::transport::serialization::normalizer::FlattenExceptionNormalizer;
    use symfony_serializer::encoder::JsonEncoder;
    use symfony_serializer::normalizer::{
        ArrayDenormalizer, ObjectNormalizer, ObjectNormalizerArgs,
    };

    let symfony = symfony_serializer::Serializer::new(
        vec![
            Arc::new(ArrayDenormalizer::new()),
            Arc::new(FlattenExceptionNormalizer::new()),
            Arc::new(ObjectNormalizer::new(ObjectNormalizerArgs::default()).unwrap()),
        ],
        vec![Arc::new(JsonEncoder::default())],
        PhpArray::new(),
    )
    .unwrap();
    php2rs_rustfony_messenger::transport::serialization::Serializer::new(
        Some(symfony),
        "json",
        PhpArray::new(),
        Vec::new(),
    )
    .unwrap()
}

#[test]
fn testInvalidUtf8IsReplacedInMessages() {
    let at = |class: &str, message: &[u8], code: i64| {
        Thrown::new(class, message.to_vec(), code)
            .with_property("file", Value::from(STAMP_TEST_FILE))
    };
    let mut nested = at("LogicException", "I am nésted".as_bytes(), 2);
    nested.previous = Some(Box::new(at("DomainException", b"I am the d\xE9epest", 3)));
    let mut exception = at("RuntimeException", b"I am on t\xF6p", 1);
    exception.previous = Some(Box::new(nested));

    let stamp = ErrorDetailsStamp::create(&shared(exception));

    assert_eq!("RuntimeException", stamp.get_exception_class());
    assert_eq!(&Value::Int(1), stamp.get_exception_code());
    assert_eq!(
        "I am on t\u{FFFD}p".as_bytes(),
        stamp.get_exception_message().as_bytes()
    );

    let flatten = stamp.get_flatten_exception().unwrap();
    assert_eq!(
        "I am on t\u{FFFD}p".as_bytes(),
        flatten.get_message().as_bytes()
    );
    let nested = flatten.get_previous().unwrap();
    assert_eq!("I am nésted".as_bytes(), nested.get_message().as_bytes());
    let deepest = nested.get_previous().unwrap();
    assert_eq!("DomainException", deepest.get_class());
    assert_eq!(&Value::Int(3), deepest.get_code());
    assert_eq!(
        "I am the d\u{FFFD}epest".as_bytes(),
        deepest.get_message().as_bytes()
    );
}

#[rstest]
#[case::empty("")]
#[case::ascii("A \"quoted\" path: C:\\tmp/file.txt\n\tand a control character \0")]
#[case::multibyte("Échec : привет, 你好, \u{1F600}, \u{2028}")]
#[case::json_literal("null")]
fn testValidMessagesAreLeftUntouched(#[case] message: &str) {
    let mut exception = exception("RuntimeException", message, 0, STAMP_TEST_FILE, 105);
    exception.previous = Some(Box::new(Thrown::new("LogicException", message, 0)));

    let stamp = ErrorDetailsStamp::create(&shared(exception));

    let flatten = stamp.get_flatten_exception().unwrap();
    for actual in [
        stamp.get_exception_message(),
        flatten.get_message(),
        flatten.get_previous().unwrap().get_message(),
    ] {
        assert_eq!(message.as_bytes(), actual.as_bytes());
    }
}

#[test]
fn testEqualsAfterRoundTripOfAnInvalidUtf8Message() {
    let serializer = json_serializer();
    let exception: Throwable = Arc::new(TestException {
        class: "Symfony\\Component\\Messenger\\Tests\\Stamp\\RecoverableTestException",
        recoverable: true,
        thrown: Thrown::new("RuntimeException", b"recover\xE9".to_vec(), 123),
    });
    let stamp = ErrorDetailsStamp::create(&exception);

    let envelope = Envelope::new(std_class(), vec![Arc::new(stamp.clone()) as Stamp]);
    let decoded = serializer
        .decode(&serializer.encode(&envelope).unwrap())
        .unwrap()
        .last_of::<ErrorDetailsStamp>(ErrorDetailsStamp::CLASS)
        .expect("an ErrorDetailsStamp");

    assert!(decoded.equals(Some(&stamp)), "{stamp:?} != {decoded:?}");
}

#[test]
fn testDeserialization() {
    let exception = exception("Exception", "exception message", 0, STAMP_TEST_FILE, 83);
    let stamp = ErrorDetailsStamp::create(&shared(exception));

    // FlattenExceptionNormalizer drops trace args, mirror that on the
    // expected stamp
    let mut flatten_exception = stamp.get_flatten_exception().unwrap().clone();
    let trace = flatten_exception
        .get_trace()
        .iter()
        .map(|frame| {
            let mut frame = frame.clone();
            frame.remove(&"args".into());
            frame
        })
        .collect();
    flatten_exception.set_raw_trace(trace);
    let stamp = ErrorDetailsStamp::new(
        stamp.get_exception_class(),
        stamp.get_exception_code().clone(),
        stamp.get_exception_message().clone(),
        Some(flatten_exception),
    );

    let serializer = json_serializer();

    let envelope = Envelope::new(std_class(), vec![Arc::new(stamp.clone()) as Stamp]);
    let deserialized = serializer
        .decode(&serializer.encode(&envelope).unwrap())
        .unwrap();

    let deserialized_stamp = deserialized
        .last_of::<ErrorDetailsStamp>(ErrorDetailsStamp::CLASS)
        .expect("an ErrorDetailsStamp");
    assert_eq!(stamp, deserialized_stamp);
}

#[test]
fn testEqualsAfterXmlRoundTrip() {
    let serializer = php2rs_rustfony_messenger::transport::serialization::Serializer::new(
        None,
        "xml",
        PhpArray::new(),
        Vec::new(),
    )
    .unwrap();

    let string_code: Throwable = Arc::new(TestException {
        class: "Symfony\\Component\\Messenger\\Tests\\Stamp\\StringCodeTestException",
        recoverable: false,
        thrown: exception("RuntimeException", "string code", 0, STAMP_TEST_FILE, 150)
            .with_property("code", Value::from("23000")),
    });
    for stamp in [
        ErrorDetailsStamp::create(&recoverable("recoverable", 123, 149)),
        ErrorDetailsStamp::create(&string_code),
        ErrorDetailsStamp::new(
            "Symfony\\Component\\Messenger\\Tests\\Stamp\\StringCodeTestException",
            Value::from("23000"),
            "string code",
            None,
        ),
    ] {
        let envelope = Envelope::new(std_class(), vec![Arc::new(stamp.clone()) as Stamp]);
        let decoded = serializer
            .decode(&serializer.encode(&envelope).unwrap())
            .unwrap()
            .last_of::<ErrorDetailsStamp>(ErrorDetailsStamp::CLASS)
            .expect("an ErrorDetailsStamp");

        assert!(decoded.equals(Some(&stamp)), "{stamp:?} != {decoded:?}");
    }
}
