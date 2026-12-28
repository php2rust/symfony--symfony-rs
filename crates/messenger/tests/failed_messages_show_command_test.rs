//! Upstream: symfony/messenger Tests/Command/FailedMessagesShowCommandTest.php

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::command::{FailedMessagesShowCommand, FailureTransports};
use php2rs_rustfony_messenger::container::ServiceMap;
use php2rs_rustfony_messenger::exception::{Result, Throwable};
use php2rs_rustfony_messenger::stamp::{
    BusNameStamp, ErrorDetailsStamp, HandledStamp, ReceivedStamp, RedeliveryStamp,
    SentToFailureTransportStamp, SerializedMessageStamp, TransportMessageIdStamp,
};
use php2rs_rustfony_messenger::transport::in_memory::InMemoryTransport;
use php2rs_rustfony_messenger::transport::receiver::{
    ListableReceiverInterface, MessageCountAwareInterface, ReceiverInterface,
};
use php2rs_rustfony_messenger::transport::sender::SenderInterface as _;
use symfony_clock::php::{
    DateTimeImmutable, DateTimeZone, date_default_timezone_get, date_default_timezone_set,
};
use symfony_console::env::{putenv, set_server};
use symfony_console::output::output::VERBOSITY_VERY_VERBOSE;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_var_dumper::test::var_dumper_test_trait::string_matches_format;

use crate::support::{Plain, std_class};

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

/// `$_SERVER` of a console that the `symfony` program runs.
pub(crate) fn run_by_symfony_cli() {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/main.rs");
    set_server("SCRIPT_FILENAME", Some(script));
    set_server(
        "SYMFONY_CLI_CONSOLE_COMMAND",
        Some("[\"symfony\",\"console\"]"),
    );
    set_server("SYMFONY_CLI_CONSOLE_SCRIPT", Some(script));
}

pub(crate) fn date(date: &str) -> DateTimeImmutable {
    DateTimeImmutable::new(date, None).unwrap()
}

/// The answers of a failure transport that holds `$envelopes`:
/// `find()` expects the ids of `$expectedIds`, in order.
pub(crate) fn holding(envelopes: Vec<Envelope>, expected_ids: &[i64]) -> MockReceiver {
    let expected_ids: Mutex<VecDeque<i64>> = Mutex::new(expected_ids.iter().copied().collect());
    let listed = envelopes.clone();
    MockReceiver {
        find: Box::new(move |id| {
            let expected = expected_ids
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .pop_front();
            assert_eq!(expected.map(Value::Int).as_ref(), Some(id));

            envelopes
                .iter()
                .find(|envelope| {
                    envelope
                        .last_of::<TransportMessageIdStamp>(TransportMessageIdStamp::CLASS)
                        .is_some_and(|stamp| stamp.get_id().identical(id))
                })
                .cloned()
        }),
        ..MockReceiver::listing(listed)
    }
}

/// `new Envelope(new $class(), [new TransportMessageIdStamp($id),
/// new RedeliveryStamp(0, new \DateTimeImmutable($failedAt))])`; the
/// second stamp only with a date.
pub(crate) fn listed(message: Object, id: i64, failed_at: Option<&str>) -> Envelope {
    let envelope = Envelope::new(
        message,
        vec![Arc::new(TransportMessageIdStamp::new(Value::Int(id)))],
    );
    match failed_at {
        Some(failed_at) => envelope.with_stamp(RedeliveryStamp::new(0, Some(date(failed_at)))),
        None => envelope,
    }
}

/// `new (new class extends \stdClass {})()`.
pub(crate) fn another_class() -> Object {
    Arc::new(Plain("stdClass@anonymous"))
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
        FailedMessagesShowCommand::command(Some(global.to_owned()), transports, None, None)
            .unwrap(),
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
    run_by_symfony_cli();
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
    for action in ["retry", "remove"] {
        assert!(
            display.contains(&format!(
                "symfony console messenger:failed:{action} 15 --transport=failure_receiver"
            )),
            "{display}"
        );
    }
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
    run_by_symfony_cli();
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
            "Run symfony console messenger:failed:show {id} --transport=failure_receiver -vv to see message details."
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
    run_by_symfony_cli();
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
            "Run symfony console messenger:failed:show {id} --transport=failure<info> -vv to see message details."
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
        display
            .contains("symfony console messenger:failed:retry id<info> --transport=failure<info>"),
        "{display}"
    );

    assert_eq!(1, receiver.alls().len());
    assert_called_with(&[Value::from("id<info>")], &receiver.finds());
}

#[test]
fn testListMessagesAppliesMaxAfterClassFilter() {
    let _columns = Columns::set();
    let transport = Arc::new(InMemoryTransport::new(None, None));
    for (i, class) in ["stdClass", "ArrayObject", "stdClass", "stdClass"]
        .into_iter()
        .enumerate()
    {
        transport
            .send(Envelope::new(
                Arc::new(Plain(class)),
                vec![Arc::new(ErrorDetailsStamp::create(&exception(
                    "RuntimeException",
                    &format!("Error {}", i + 1),
                    0,
                    0,
                )))],
            ))
            .unwrap();
    }
    let mut transports: ServiceMap<dyn ReceiverInterface> = ServiceMap::default();
    transports.set("failure_receiver", transport);

    let mut tester = command("failure_receiver", Arc::new(transports));
    tester
        .execute(
            input(&[
                ("--class-filter", Value::from("stdClass")),
                ("--max", Value::Int(2)),
            ]),
            ExecuteOptions::default(),
        )
        .unwrap();

    let display = tester.get_display(true).unwrap();
    assert!(display.contains("Error 1"), "{display}");
    assert!(display.contains("Error 3"), "{display}");
    assert!(!display.contains("Error 4"), "{display}");
    assert!(display.contains("Showing first 2 messages."), "{display}");
}

/// Shows the message 42, `$envelope`, very verbosely.
fn assert_very_verbose(envelope: Envelope, expected: &str) {
    let _columns = Columns::set();
    let receiver = Arc::new(MockReceiver::finding(Some(envelope)));
    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );
    tester
        .execute(input(&[("id", Value::Int(42))]), very_verbose(None))
        .unwrap();

    assert_called_with(&[Value::Int(42)], &receiver.finds());
    let display = tester.get_display(true).unwrap();
    assert!(
        string_matches_format(expected.as_bytes(), display.as_bytes()),
        "{display}"
    );
}

fn things_are_bad() -> ErrorDetailsStamp {
    ErrorDetailsStamp::create(&exception("RuntimeException", "Things are bad!", 0, 1))
}

#[test]
fn testVeryVerboseOutputForSingleMessageContainsStamps() {
    assert_very_verbose(
        Envelope::new(
            std_class(),
            vec![
                Arc::new(TransportMessageIdStamp::new(Value::Int(15))),
                Arc::new(SentToFailureTransportStamp::new("async")),
                Arc::new(RedeliveryStamp::new(
                    2,
                    Some(date("2026-01-02 03:04:05 UTC")),
                )),
                Arc::new(BusNameStamp::new("messenger.bus.default")),
                Arc::new(HandledStamp::new(
                    Value::from("result"),
                    "App\\Handler\\OrderHandler::__invoke",
                )),
                Arc::new(ReceivedStamp::new("failure_receiver")),
                Arc::new(SerializedMessageStamp::new("{\"serialized\": \"body\"}")),
                Arc::new(things_are_bad()),
            ],
        ),
        r#"%A
Stamps:
=======

[
  Symfony\Component\Messenger\Stamp\TransportMessageIdStamp {
    -id: 15
  },
  Symfony\Component\Messenger\Stamp\SentToFailureTransportStamp {
    -originalReceiverName: "async"
  },
  Symfony\Component\Messenger\Stamp\RedeliveryStamp {
    -redeliveredAt: DateTimeImmutable @1767323045 {%A}
    -retryCount: 2
  },
  Symfony\Component\Messenger\Stamp\BusNameStamp {
    -busName: "messenger.bus.default"
  },
  Symfony\Component\Messenger\Stamp\HandledStamp {
    -result: "result"
    -handlerName: "App\Handler\OrderHandler::__invoke"
  }
]

Exception:
==========
%A"#,
    );
}

#[test]
fn testVeryVerboseOutputForSingleMessageWithoutStampsToDisplay() {
    assert_very_verbose(
        Envelope::new(
            std_class(),
            vec![
                Arc::new(ReceivedStamp::new("failure_receiver")),
                Arc::new(things_are_bad()),
            ],
        ),
        "%A
Stamps:
=======

(no data)

Exception:
==========
%A",
    );
}

/// `createFailedEnvelope($id, $failedAt, $error)`.
fn create_failed_envelope(id: i64, failed_at: &str, error: &str) -> Envelope {
    failing(&listed(std_class(), id, Some(failed_at)), error)
        .with_stamp(SentToFailureTransportStamp::new("async"))
}

/// `$envelope` with the details of a `\RuntimeException`.
fn failing(envelope: &Envelope, error: &str) -> Envelope {
    envelope.with_stamp(ErrorDetailsStamp::create(&exception(
        "RuntimeException",
        error,
        0,
        1,
    )))
}

/// Runs the command with `$options` on a transport that holds
/// `$envelopes`.
fn display_of(envelopes: Vec<Envelope>, options: &[(&str, Value)]) -> String {
    let _columns = Columns::set();
    let receiver = Arc::new(MockReceiver::listing(envelopes));
    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );
    tester
        .execute(input(options), ExecuteOptions::default())
        .unwrap();

    assert_eq!(1, receiver.alls().len());
    tester.get_display(true).unwrap()
}

fn failures() -> Vec<Envelope> {
    vec![
        create_failed_envelope(10, "2024-05-01 10:00:00", "Older failure"),
        create_failed_envelope(20, "2024-05-02 10:00:00", "Recent failure"),
        create_failed_envelope(30, "2024-05-03 10:00:00", "Newest failure"),
    ]
}

/// `assertStringContainsString()` and `assertStringNotContainsString()`.
fn assert_display(display: &str, contains: &[&str], not_contains: &[&str]) {
    for text in contains {
        assert!(display.contains(text), "{text}: {display}");
    }
    for text in not_contains {
        assert!(!display.contains(text), "{text}: {display}");
    }
}

#[test]
fn testListMessagesFilteredByFailureTime() {
    assert_display(
        &display_of(
            failures(),
            &[
                ("--failed-after", Value::from("2024-05-02 00:00:00")),
                ("--failed-before", Value::from("2024-05-02 23:59:59")),
            ],
        ),
        &[
            "Recent failure",
            "Displaying only messages that failed after 2024-05-02 00:00:00",
            "Displaying only messages that failed before 2024-05-02 23:59:59",
            "Showing 1 message(s).",
        ],
        &["Older failure", "Newest failure"],
    );
}

#[test]
fn testListMessagesFilteredByRelativeFailureTimeWithoutAClock() {
    let _clock = php2rs_compatibility_tools::value::clock::mock(
        date("2024-05-02 12:00:00 UTC").get_timestamp(),
    );
    let envelopes = vec![
        create_failed_envelope(10, "2024-05-02 10:00:00 UTC", "Older failure"),
        create_failed_envelope(20, "2024-05-02 11:30:00 UTC", "Recent failure"),
    ];
    let timezone: DateTimeZone = date_default_timezone_get();
    assert!(date_default_timezone_set("Europe/Paris"));

    let display = display_of(envelopes, &[("--failed-after", Value::from("-1 hour"))]);
    date_default_timezone_set(&timezone.get_name());

    assert_display(
        &display,
        &[
            "Displaying only messages that failed after 2024-05-02 13:00:00",
            "Recent failure",
        ],
        &["Older failure"],
    );
}

#[test]
fn testListMessagesFilteredByClassAndFailureTime() {
    assert_display(
        &display_of(
            vec![
                create_failed_envelope(10, "2024-05-02 10:00:00", "Matching failure"),
                failing(
                    &listed(another_class(), 20, Some("2024-05-02 11:00:00")),
                    "Other class failure",
                ),
                create_failed_envelope(30, "2024-05-05 10:00:00", "Out of window failure"),
            ],
            &[
                ("--class-filter", Value::from("stdClass")),
                ("--failed-before", Value::from("2024-05-03 00:00:00")),
            ],
        ),
        &["Matching failure"],
        &["Other class failure", "Out of window failure"],
    );
}

#[test]
fn testListMessagesExcludesMessagesWithoutRedeliveryStampWhenFilteringByFailureTime() {
    let envelopes = vec![
        failing(&listed(std_class(), 10, None), "Never redelivered"),
        create_failed_envelope(20, "2024-05-02 10:00:00", "Redelivered once"),
    ];

    assert_display(
        &display_of(envelopes.clone(), &[]),
        &["Never redelivered", "Redelivered once"],
        &[],
    );
    assert_display(
        &display_of(
            envelopes,
            &[("--failed-after", Value::from("2024-05-01 00:00:00"))],
        ),
        &["Redelivered once"],
        &["Never redelivered"],
    );
}

#[test]
fn testListMessagesPerClassFilteredByFailureTime() {
    assert_display(
        &display_of(
            failures(),
            &[
                ("--stats", Value::Bool(true)),
                ("--failed-after", Value::from("2024-05-02 00:00:00")),
            ],
        ),
        &["stdClass   2"],
        &[],
    );
}

#[test]
fn testListMessagesWithFilterMatchingNothing() {
    assert_display(
        &display_of(
            vec![create_failed_envelope(
                10,
                "2024-05-01 10:00:00",
                "Older failure",
            )],
            &[("--failed-after", Value::from("2024-06-01 00:00:00"))],
        ),
        &["[OK] No failed messages were found."],
        &[],
    );
}

pub(crate) const IDS_AND_FILTER: &str = "You cannot specify message ids when using the \"--class-filter\", \"--failed-after\" or \"--failed-before\" options.";

/// Runs `$tester` with `$options`: the class and the message of what it
/// throws.
pub(crate) fn thrown_by(tester: &mut CommandTester, options: &[(&str, Value)]) -> (String, String) {
    let e = tester
        .execute(input(options), ExecuteOptions::default())
        .unwrap_err();

    (e.class().to_owned(), e.message().to_owned())
}

pub(crate) const RUNTIME_EXCEPTION: &str =
    "Symfony\\Component\\Console\\Exception\\RuntimeException";
pub(crate) const INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\Component\\Messenger\\Exception\\InvalidArgumentException";

fn stub_command() -> CommandTester {
    command(
        "failure_receiver",
        locator(&[("failure_receiver", &Arc::new(MockReceiver::stub()))]),
    )
}

#[test]
fn testShowWithIdAndFilterThrows() {
    assert_eq!(
        (RUNTIME_EXCEPTION.to_owned(), IDS_AND_FILTER.to_owned()),
        thrown_by(
            &mut stub_command(),
            &[
                ("id", Value::from("10")),
                ("--failed-after", Value::from("2024-05-01 00:00:00")),
            ],
        )
    );
}

#[test]
fn testShowWithUnparsableFailureTimeThrows() {
    assert_eq!(
        (
            INVALID_ARGUMENT_EXCEPTION.to_owned(),
            "The value of the \"--failed-after\" option is not a valid date: \"last thursdayish\"."
                .to_owned()
        ),
        thrown_by(
            &mut stub_command(),
            &[("--failed-after", Value::from("last thursdayish"))],
        )
    );
}
