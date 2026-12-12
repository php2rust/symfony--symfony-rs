//! Upstream: symfony/messenger Tests/Command/FailedMessagesShowCommandTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php_value::compare::loose_equals;
use php_value::{Object, PhpArray, PhpObject, Thrown, Value};
use symfony_console::env::putenv;
use symfony_console::output::output::VERBOSITY_VERY_VERBOSE;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_messenger::Envelope;
use symfony_messenger::command::{FailedMessagesShowCommand, FailureTransports};
use symfony_messenger::container::ServiceMap;
use symfony_messenger::exception::{Result, Throwable};
use symfony_messenger::stamp::{
    ErrorDetailsStamp, RedeliveryStamp, SentToFailureTransportStamp, TransportMessageIdStamp,
};
use symfony_messenger::transport::receiver::{
    ListableReceiverInterface, MessageCountAwareInterface, ReceiverInterface,
};
use symfony_var_dumper::test::var_dumper_test_trait::string_matches_format;

use crate::support::std_class;

type FindFn = Box<dyn Fn(&Value) -> Option<Envelope> + Send + Sync>;
type AllFn = Box<dyn Fn(Option<i64>) -> Vec<Envelope> + Send + Sync>;

/// `createMock(ListableReceiverInterface::class)` (or a stub): `find()`
/// and `all()` answer from callbacks and record their arguments;
/// `count` makes it `MessageCountAwareInterface` too, `listable: false`
/// a plain `ReceiverInterface`.
pub(crate) struct MockReceiver {
    pub find: FindFn,
    pub all: AllFn,
    pub listable: bool,
    pub count: Option<i64>,
    pub finds: Mutex<Vec<Value>>,
    pub alls: Mutex<Vec<Option<i64>>>,
    pub rejected: Mutex<Vec<Envelope>>,
    pub acked: Mutex<usize>,
}

impl MockReceiver {
    /// `createStub(ListableReceiverInterface::class)`.
    pub(crate) fn stub() -> Self {
        Self {
            find: Box::new(|_| None),
            all: Box::new(|_| Vec::new()),
            listable: true,
            count: None,
            finds: Mutex::new(Vec::new()),
            alls: Mutex::new(Vec::new()),
            rejected: Mutex::new(Vec::new()),
            acked: Mutex::new(0),
        }
    }

    /// `->method('find')->willReturn($envelope)`.
    pub(crate) fn finding(envelope: Option<Envelope>) -> Self {
        Self {
            find: Box::new(move |_| envelope.clone()),
            ..Self::stub()
        }
    }

    /// `->method('all')->willReturn($envelopes)`.
    pub(crate) fn listing(envelopes: Vec<Envelope>) -> Self {
        Self {
            all: Box::new(move |_| envelopes.clone()),
            ..Self::stub()
        }
    }

    pub(crate) fn finds(&self) -> Vec<Value> {
        self.finds
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(crate) fn alls(&self) -> Vec<Option<i64>> {
        self.alls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(crate) fn acked(&self) -> usize {
        *self.acked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn rejected(&self) -> usize {
        self.rejected
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }
}

impl ReceiverInterface for MockReceiver {
    fn get(&self, _fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        Ok(Vec::new())
    }

    fn ack(&self, _envelope: &Envelope) -> Result<()> {
        *self.acked.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        Ok(())
    }

    fn reject(&self, envelope: &Envelope) -> Result<()> {
        self.rejected
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(envelope.clone());
        Ok(())
    }

    fn as_listable_receiver(&self) -> Option<&dyn ListableReceiverInterface> {
        self.listable
            .then_some(self as &dyn ListableReceiverInterface)
    }

    fn as_message_count_aware(&self) -> Option<&dyn MessageCountAwareInterface> {
        self.count
            .is_some()
            .then_some(self as &dyn MessageCountAwareInterface)
    }
}

impl ListableReceiverInterface for MockReceiver {
    fn all(&self, limit: Option<i64>) -> Result<Vec<Envelope>> {
        self.alls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(limit);
        Ok((self.all)(limit))
    }

    fn find(&self, id: &Value) -> Result<Option<Envelope>> {
        self.finds
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(id.clone());
        Ok((self.find)(id))
    }
}

impl MessageCountAwareInterface for MockReceiver {
    fn get_message_count(&self) -> Result<i64> {
        Ok(self.count.unwrap_or_default())
    }
}

/// `new ServiceLocator([$name => fn () => $receiver, ...])`.
pub(crate) fn locator(receivers: &[(&str, &Arc<MockReceiver>)]) -> FailureTransports {
    let mut map: ServiceMap<dyn ReceiverInterface> = ServiceMap::default();
    for (name, receiver) in receivers {
        map.set(*name, Arc::clone(receiver) as Arc<dyn ReceiverInterface>);
    }
    Arc::new(map)
}

/// `->with($expected)`: PHPUnit's `equalTo()` (loose comparison).
pub(crate) fn assert_called_with(expected: &[Value], actual: &[Value]) {
    assert_eq!(expected.len(), actual.len(), "{actual:?}");
    for (expected, actual) in expected.iter().zip(actual) {
        assert!(loose_equals(expected, actual), "{expected:?} != {actual:?}");
    }
}

/// `new \Exception($message, $code)` thrown at `$line` of this file.
pub(crate) fn exception(class: &str, message: &str, code: i64, line: i64) -> Throwable {
    Arc::new(
        Thrown::new(class, message, code)
            .with_property("file", Value::from(file!()))
            .with_property("line", Value::Int(line)),
    )
}

pub(crate) fn input(entries: &[(&str, Value)]) -> PhpArray {
    let mut input = PhpArray::new();
    for (key, value) in entries {
        input.insert(*key, value.clone());
    }
    input
}

/// `setUp()` and `tearDown()`: `COLUMNS=120` for the test's duration.
struct Columns;

impl Columns {
    fn set() -> Self {
        putenv("COLUMNS", Some("120"));
        Self
    }
}

impl Drop for Columns {
    fn drop(&mut self) {
        putenv("COLUMNS", None);
    }
}

fn command(global: &str, transports: FailureTransports) -> CommandTester {
    CommandTester::new(
        FailedMessagesShowCommand::command(Some(global.to_owned()), transports, None).unwrap(),
    )
}

fn very_verbose(decorated: Option<bool>) -> ExecuteOptions {
    ExecuteOptions {
        decorated,
        verbosity: Some(VERBOSITY_VERY_VERBOSE),
        ..ExecuteOptions::default()
    }
}

/// `new Envelope(new \stdClass(), [TransportMessageIdStamp(15),
/// SentToFailureTransportStamp('async'), RedeliveryStamp(0),
/// ErrorDetailsStamp::create(new \RuntimeException('Things are bad!'))])`.
fn failed_envelope() -> (Envelope, RedeliveryStamp) {
    let redelivery_stamp = RedeliveryStamp::new(0, None);
    let envelope = Envelope::new(
        std_class(),
        vec![
            Arc::new(TransportMessageIdStamp::new(Value::Int(15))),
            Arc::new(SentToFailureTransportStamp::new("async")),
            Arc::new(redelivery_stamp.clone()),
            Arc::new(ErrorDetailsStamp::create(&exception(
                "RuntimeException",
                "Things are bad!",
                0,
                i64::from(line!()),
            ))),
        ],
    );
    (envelope, redelivery_stamp)
}

#[test]
fn testVeryVerboseOutputForSingleMessageContainsExceptionWithTraceWithServiceLocator() {
    let exception_line = i64::from(line!()) + 9;
    let envelope = Envelope::new(
        std_class(),
        vec![
            Arc::new(TransportMessageIdStamp::new(Value::Int(15))),
            Arc::new(SentToFailureTransportStamp::new("async")),
            Arc::new(RedeliveryStamp::new(0, None)),
            Arc::new(ErrorDetailsStamp::create(&exception(
                "RuntimeException",
                "Things are bad!",
                0,
                exception_line,
            ))),
        ],
    );
    let receiver = Arc::new(MockReceiver::finding(Some(envelope)));

    let failure_transport_name = "failure_receiver";
    let mut tester = command(
        failure_transport_name,
        locator(&[(failure_transport_name, &receiver)]),
    );
    tester
        .execute(input(&[("id", Value::Int(42))]), very_verbose(None))
        .unwrap();
    assert_called_with(&[Value::Int(42)], &receiver.finds());
    let expected = format!(
        concat!(
            "%A\n",
            "Exception:\n",
            "==========\n",
            "\n",
            "RuntimeException {{\n",
            "  message: \"Things are bad!\"\n",
            "  code: 0\n",
            "  file: \"{}\"\n",
            "  line: %d\n",
            "  trace: {{\n",
            "%A",
        ),
        file!()
    );
    let display = tester.get_display(true).unwrap();
    assert!(
        string_matches_format(expected.as_bytes(), display.as_bytes()),
        "{display}"
    );
}

#[test]
fn testBasicRunWithServiceLocator() {
    let _columns = Columns::set();
    let redelivery_stamp = RedeliveryStamp::new(0, None);
    let envelope = Envelope::new(
        std_class(),
        vec![
            Arc::new(TransportMessageIdStamp::new(Value::Int(15))),
            Arc::new(SentToFailureTransportStamp::new("async")),
            Arc::new(redelivery_stamp.clone()),
            Arc::new(ErrorDetailsStamp::create(&exception(
                "Exception",
                "Things are bad!",
                123,
                i64::from(line!()),
            ))),
        ],
    );
    let receiver = Arc::new(MockReceiver::finding(Some(envelope)));

    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );
    tester
        .execute(input(&[("id", Value::Int(15))]), ExecuteOptions::default())
        .unwrap();

    assert_called_with(&[Value::Int(15)], &receiver.finds());
    let expected = format!(
        concat!(
            " ------------- --------------------- \n",
            "  Class         stdClass             \n",
            "  Message Id    15                   \n",
            "  Failed at     {}  \n",
            "  Error         Things are bad!      \n",
            "  Error Code    123                  \n",
            "  Error Class   Exception            \n",
            "  Transport     async",
        ),
        redelivery_stamp.get_redelivered_at().format("Y-m-d H:i:s")
    );
    let display = tester.get_display(true).unwrap();
    assert!(display.contains(&expected), "{display}");
}

#[test]
fn testMultipleRedeliveryFailsWithServiceLocator() {
    let _columns = Columns::set();
    let redelivery_stamp1 = RedeliveryStamp::new(0, None);
    let redelivery_stamp2 = RedeliveryStamp::new(0, None);
    let envelope = Envelope::new(
        std_class(),
        vec![
            Arc::new(TransportMessageIdStamp::new(Value::Int(15))),
            Arc::new(SentToFailureTransportStamp::new("async")),
            Arc::new(redelivery_stamp1),
            Arc::new(ErrorDetailsStamp::create(&exception(
                "Exception",
                "Things are bad!",
                123,
                i64::from(line!()),
            ))),
            Arc::new(redelivery_stamp2.clone()),
        ],
    );
    let receiver = Arc::new(MockReceiver::finding(Some(envelope)));

    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );
    tester
        .execute(input(&[("id", Value::Int(15))]), ExecuteOptions::default())
        .unwrap();

    assert_called_with(&[Value::Int(15)], &receiver.finds());
    let expected = format!(
        concat!(
            " ------------- --------------------- \n",
            "  Class         stdClass             \n",
            "  Message Id    15                   \n",
            "  Failed at     {}  \n",
            "  Error         Things are bad!      \n",
            "  Error Code    123                  \n",
            "  Error Class   Exception            \n",
            "  Transport     async",
        ),
        redelivery_stamp2.get_redelivered_at().format("Y-m-d H:i:s")
    );
    let display = tester.get_display(true).unwrap();
    assert!(display.contains(&expected), "{display}");
}

#[test]
fn testReceiverShouldBeListableWithServiceLocator() {
    let _columns = Columns::set();
    let receiver = Arc::new(MockReceiver {
        listable: false,
        ..MockReceiver::stub()
    });

    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );
    let e = tester
        .execute(input(&[("id", Value::Int(15))]), ExecuteOptions::default())
        .unwrap_err();

    assert_eq!(
        "The \"failure_receiver\" receiver does not support listing or showing specific messages.",
        e.message()
    );
}

#[test]
fn testListMessagesWithServiceLocator() {
    let _columns = Columns::set();
    let (envelope, redelivery_stamp) = failed_envelope();
    let receiver = Arc::new(MockReceiver::listing(vec![envelope]));

    let mut tester = command(
        "failure_receiver",
        locator(&[
            ("failure_receiver", &receiver),
            ("failure_receiver_2", &receiver),
            ("failure_receiver_3", &receiver),
        ]),
    );
    tester.set_inputs(["0"]);
    tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap();

    assert_eq!(1, receiver.alls().len());
    let display = tester.get_display(true).unwrap();
    assert!(
        display.contains(&format!(
            "15   stdClass   {}   Things are bad!",
            redelivery_stamp.get_redelivered_at().format("Y-m-d H:i:s")
        )),
        "{display}"
    );

    let expected_loading_message = "> Available failure transports are: failure_receiver, failure_receiver_2, failure_receiver_3";

    let display = tester.get_display(false).unwrap();
    assert!(display.contains(expected_loading_message), "{display}");
    assert!(
        display.contains(
            "Run messenger:failed:show {id} --transport=failure_receiver -vv to see message details."
        ),
        "{display}"
    );
}

#[test]
fn testListMessagesReturnsNoMessagesFoundWithServiceLocator() {
    let _columns = Columns::set();
    let receiver = Arc::new(MockReceiver::listing(Vec::new()));

    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );
    tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap();

    assert_eq!(1, receiver.alls().len());
    let display = tester.get_display(true).unwrap();
    assert!(
        display.contains("[OK] No failed messages were found."),
        "{display}"
    );
}

#[test]
fn testListMessagesReturnsPaginatedMessagesWithServiceLocator() {
    let _columns = Columns::set();
    let (envelope, _) = failed_envelope();
    let receiver = Arc::new(MockReceiver::listing(vec![envelope]));

    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );
    tester
        .execute(
            input(&[("--max", Value::Int(1))]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(1, receiver.alls().len());
    let display = tester.get_display(true).unwrap();
    assert!(display.contains("Showing first 1 messages."), "{display}");
}

#[test]
fn testListMessagesReturnsFilteredByClassMessage() {
    let _columns = Columns::set();
    let (envelope, _) = failed_envelope();
    let receiver = Arc::new(MockReceiver::listing(vec![envelope]));

    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );
    tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap();
    assert!(
        tester
            .get_display(true)
            .unwrap()
            .contains("Things are bad!")
    );
    tester
        .execute(
            input(&[("--class-filter", Value::from("stdClass"))]),
            ExecuteOptions::default(),
        )
        .unwrap();
    let display = tester.get_display(true).unwrap();
    assert!(display.contains("Things are bad!"), "{display}");
    assert!(display.contains("Showing 1 message(s)."), "{display}");
    assert!(
        display.contains("Displaying only 'stdClass' messages"),
        "{display}"
    );

    tester
        .execute(
            input(&[("--class-filter", Value::from("namespace\\otherClass"))]),
            ExecuteOptions::default(),
        )
        .unwrap();
    let display = tester.get_display(true).unwrap();
    assert!(
        display.contains("[OK] No failed messages were found."),
        "{display}"
    );
    assert!(
        display.contains("Displaying only 'namespace\\otherClass' messages"),
        "{display}"
    );
    assert_eq!(3, receiver.alls().len());
}

#[test]
fn testListMessagesReturnsCountByClassName() {
    let _columns = Columns::set();
    let (envelope, _) = failed_envelope();
    let receiver = Arc::new(MockReceiver::listing(vec![envelope.clone(), envelope]));

    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );
    tester
        .execute(
            input(&[("--stats", Value::Int(1))]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(1, receiver.alls().len());
    let display = tester.get_display(true).unwrap();
    assert!(display.contains("stdClass   2"), "{display}");
}

#[test]
fn testStatsIgnoresDefaultMaxAndCountsAllMessages() {
    let _columns = Columns::set();
    let (envelope, _) = failed_envelope();
    let receiver = Arc::new(MockReceiver::listing(vec![
        envelope.clone(),
        envelope.clone(),
        envelope,
    ]));

    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );
    tester
        .execute(
            input(&[("--stats", Value::Bool(true))]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(vec![None], receiver.alls());
    let display = tester.get_display(true).unwrap();
    assert!(display.contains("stdClass   3"), "{display}");
}

#[test]
fn testStatsHonorsExplicitMax() {
    let _columns = Columns::set();
    let (envelope, _) = failed_envelope();
    let receiver = Arc::new(MockReceiver::listing(vec![envelope]));

    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );
    tester
        .execute(
            input(&[("--stats", Value::Bool(true)), ("--max", Value::Int(10))]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(vec![Some(10)], receiver.alls());
    let display = tester.get_display(true).unwrap();
    assert!(display.contains("stdClass   1"), "{display}");
}

#[test]
fn testInvalidMessagesThrowsExceptionWithServiceLocator() {
    let _columns = Columns::set();
    let receiver = Arc::new(MockReceiver::stub());

    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );
    let e = tester
        .execute(input(&[("id", Value::Int(15))]), ExecuteOptions::default())
        .unwrap_err();

    assert_eq!("The message \"15\" was not found.", e.message());
}

#[test]
fn testListMessagesWithServiceLocatorFromSpecificTransport() {
    let _columns = Columns::set();
    let (envelope, redelivery_stamp) = failed_envelope();
    let receiver = Arc::new(MockReceiver::listing(vec![envelope]));

    let mut tester = command(
        "global_but_not_used",
        locator(&[("failure_receiver_another", &receiver)]),
    );
    tester
        .execute(
            input(&[("--transport", Value::from("failure_receiver_another"))]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(1, receiver.alls().len());
    let display = tester.get_display(true).unwrap();
    assert!(
        display.contains(&format!(
            "15   stdClass   {}   Things are bad!",
            redelivery_stamp.get_redelivered_at().format("Y-m-d H:i:s")
        )),
        "{display}"
    );
}

#[test]
fn testCompletingTransport() {
    let _columns = Columns::set();
    let receiver = Arc::new(MockReceiver::stub());

    let command = FailedMessagesShowCommand::command(
        Some("failure_receiver".to_owned()),
        locator(&[
            ("global_receiver", &receiver),
            ("failure_receiver", &receiver),
        ]),
        None,
    )
    .unwrap();
    let tester = CommandCompletionTester::new(command);

    let suggestions = tester.complete(&["--transport"]).unwrap();
    assert_eq!(
        ["global_receiver", "failure_receiver"],
        suggestions.as_slice()
    );
}

/// `Envelope::wrap(new \stdClass(), [new TransportMessageIdStamp($id)])`.
pub(crate) fn with_id(id: &str) -> Envelope {
    Envelope::wrap(
        std_class(),
        vec![Arc::new(TransportMessageIdStamp::new(Value::from(id)))],
    )
}

#[test]
fn testCompleteId() {
    let _columns = Columns::set();
    let receiver = Arc::new(MockReceiver::listing(vec![
        with_id("2ab50dfa1fbf"),
        with_id("78c2da843723"),
    ]));

    let command = FailedMessagesShowCommand::command(
        Some("failure_receiver".to_owned()),
        locator(&[("failure_receiver", &receiver)]),
        None,
    )
    .unwrap();
    let tester = CommandCompletionTester::new(command);

    let suggestions = tester.complete(&[""]).unwrap();

    assert_eq!(vec![Some(50)], receiver.alls());
    assert_eq!(["2ab50dfa1fbf", "78c2da843723"], suggestions.as_slice());
}

#[test]
fn testCompleteIdWithSpecifiedTransport() {
    let _columns = Columns::set();
    let receiver = Arc::new(MockReceiver::listing(vec![
        with_id("2ab50dfa1fbf"),
        with_id("78c2da843723"),
    ]));

    let command = FailedMessagesShowCommand::command(
        Some("failure_receiver".to_owned()),
        locator(&[("another_receiver", &receiver)]),
        None,
    )
    .unwrap();
    let tester = CommandCompletionTester::new(command);

    let suggestions = tester
        .complete(&["--transport", "another_receiver", " "])
        .unwrap();

    assert_eq!(vec![Some(50)], receiver.alls());
    assert_eq!(["2ab50dfa1fbf", "78c2da843723"], suggestions.as_slice());
}

#[test]
fn testTableOutputGoesToStdout() {
    let _columns = Columns::set();
    let envelope = Envelope::new(
        std_class(),
        vec![
            Arc::new(TransportMessageIdStamp::new(Value::from("2ab50dfa1fbf"))),
            Arc::new(SentToFailureTransportStamp::new("async")),
            Arc::new(RedeliveryStamp::new(0, None)),
        ],
    );
    let receiver = Arc::new(MockReceiver::listing(vec![envelope]));

    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );
    tester.set_capture_stderr_separately(true);
    tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap();

    let stdout = tester.get_display(false).unwrap();
    let stderr = tester.get_error_output(false).unwrap();

    assert_eq!(vec![Some(50)], receiver.alls());
    assert!(stdout.contains("2ab50dfa1fbf"), "{stdout}");
    assert!(stderr.contains("messenger:failed:show"), "{stderr}");
    assert!(!stderr.contains("2ab50dfa1fbf"), "{stderr}");
}

#[test]
fn testPendingMessageCountGoesToStdout() {
    let _columns = Columns::set();
    let receiver = Arc::new(MockReceiver {
        count: Some(3),
        ..MockReceiver::stub()
    });

    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );
    tester.set_capture_stderr_separately(true);
    tester
        .execute(
            input(&[("--max", Value::Int(5))]),
            ExecuteOptions::default(),
        )
        .unwrap();

    let stdout = tester.get_display(false).unwrap();
    let stderr = tester.get_error_output(false).unwrap();

    assert!(stdout.contains("There are"), "{stdout}");
    assert!(stdout.contains('3'), "{stdout}");
    assert!(stdout.contains("messages pending"), "{stdout}");
    assert!(!stderr.contains("messages pending"), "{stderr}");
}

/// `(object) ['payload' => $payload]`.
#[derive(Debug)]
struct Payload(&'static str);

impl PhpObject for Payload {
    fn class(&self) -> &'static str {
        "stdClass"
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("payload", Value::from(self.0));
        properties
    }
}

#[test]
fn testMarkupInFailureDetailsAndTransportName() {
    let _columns = Columns::set();
    let payload: Object = Arc::new(Payload("<info>val</info></error>"));
    let envelope = Envelope::new(
        payload,
        vec![
            Arc::new(TransportMessageIdStamp::new(Value::from("id<info>"))),
            Arc::new(SentToFailureTransportStamp::new("async<info>")),
            Arc::new(RedeliveryStamp::new(0, None)),
            Arc::new(ErrorDetailsStamp::create(&exception(
                "RuntimeException",
                "Failed with <info>markup</info> and </error>",
                0,
                i64::from(line!()),
            ))),
        ],
    );
    let receiver = Arc::new(MockReceiver {
        find: {
            let envelope = envelope.clone();
            Box::new(move |_| Some(envelope.clone()))
        },
        ..MockReceiver::listing(vec![envelope])
    });

    let mut tester = command("failure<info>", locator(&[("failure<info>", &receiver)]));
    tester
        .execute(
            input(&[("--class-filter", Value::from("stdClass"))]),
            ExecuteOptions {
                decorated: Some(false),
                ..ExecuteOptions::default()
            },
        )
        .unwrap();
    let display = tester.get_display(true).unwrap();
    assert!(display.contains("id<info>"), "{display}");
    assert!(
        display.contains("Failed with <info>markup</info> and </error>"),
        "{display}"
    );
    assert!(
        display.contains(
            "Run messenger:failed:show {id} --transport=failure<info> -vv to see message details."
        ),
        "{display}"
    );

    tester
        .execute(
            input(&[("id", Value::from("id<info>"))]),
            very_verbose(Some(false)),
        )
        .unwrap();
    let display = tester.get_display(true).unwrap();
    // /Error +Failed with <info>markup<\/info> and <\/error>/
    let error_row = display.match_indices("Error").any(|(at, _)| {
        let rest = &display[at + "Error".len()..];
        let text = rest.trim_start_matches(' ');
        text.len() < rest.len() && text.starts_with("Failed with <info>markup</info> and </error>")
    });
    assert!(error_row, "{display}");
    assert!(
        display.contains("message: \"Failed with <info>markup</info> and </error>\""),
        "{display}"
    );
    assert!(display.contains("async<info>"), "{display}");
    assert!(display.contains("<info>val</info></error>"), "{display}");
    assert!(
        display.contains("messenger:failed:retry id<info> --transport=failure<info>"),
        "{display}"
    );

    assert_eq!(1, receiver.alls().len());
    assert_called_with(&[Value::from("id<info>")], &receiver.finds());
}
