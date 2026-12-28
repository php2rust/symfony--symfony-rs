//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\MessengerTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `Messenger`
//! test case (`functional_app`); the messages, their handlers and
//! `MessengerController` are in `functional_controllers`.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/MessengerTest.php
#![allow(non_snake_case)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, php_array};
use php2rs_rustfony_framework_bundle::test::phpunit::AssertionError;
use php2rs_rustfony_framework_bundle::test::web_test_assertions::assert_response_redirects;
use symfony_messenger::dependency_injection::services::bus_of;
use symfony_messenger::exception::{ThrowableError, wrapped_exceptions};
use symfony_messenger::stamp::{DelayStamp, Stamp};
use symfony_messenger::transport::in_memory::InMemoryTransport;
use symfony_messenger::transport::receiver::MessageCountAwareInterface;

use super::functional_app::{Case, with_test_case};
use super::functional_client::{
    assertion_failure, boot, client_of, follow_redirect, request, service,
};
use super::functional_controllers::{
    BAR_MESSAGE, ChainedMessage, FOO_MESSAGE, RecordingMessageHandler, bar_message, foo_message,
    messenger_program,
};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\MessengerTest";

const SECOND_MESSAGE: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Messenger\\SecondMessage";

/// `setUp()`, then the test `name`.
fn with_messenger(name: &str, test: impl FnOnce(&Case)) {
    RecordingMessageHandler::set_up();
    symfony_http_kernel::program::declare(messenger_program());
    symfony_type_info::class_table::declare_class(
        php2rs_compatibility_tools::value::reflection::ClassInfo::new(SECOND_MESSAGE),
    );
    with_test_case(CLASS, name, test);
}

/// `self::getContainer()->get(MessageBusInterface::class)->dispatch($message,
/// $stamps)`, booting the kernel when it is not.
fn dispatch(case: &Case, message: Object, stamps: Vec<Stamp>) {
    if !case.booted() {
        boot(case, &php_array!["test_case" => "Messenger"]);
    }
    bus_of(&service(
        case,
        "Symfony\\Component\\Messenger\\MessageBusInterface",
    ))
    .expect("the bus")
    .dispatch(message, stamps)
    .expect("dispatch");
}

/// `assertQueuedMessageCount($count, $transport, $messageClass)`.
fn assert_queued(case: &Case, count: usize, transport: &str, class: Option<&str>) {
    case.assert_queued_message_count(count, transport, class, "")
        .expect("assertQueuedMessageCount");
}

/// `consumeQueuedMessages($transport, $limit)`.
fn consume(case: &Case, transport: Option<&str>, limit: Option<i64>) -> u64 {
    case.consume_queued_messages(transport, limit)
        .expect("consumeQueuedMessages")
}

/// `assertSame($expected, RecordingMessageHandler::$handled)`.
fn assert_handled(expected: &[Object]) {
    assert_same(expected, &RecordingMessageHandler::handled());
}

/// `assertSame()` on lists of objects.
fn assert_same(expected: &[Object], actual: &[Object]) {
    let same = expected.len() == actual.len()
        && expected
            .iter()
            .zip(actual)
            .all(|(expected, actual)| Arc::ptr_eq(expected, actual));
    assert!(same, "{expected:?} is not {actual:?}");
}

/// The classes of the handled messages.
fn handled_classes() -> Vec<String> {
    RecordingMessageHandler::handled()
        .iter()
        .map(|message| message.class().to_owned())
        .collect()
}

/// The classes of the messages queued on `async`.
fn queued_classes(case: &Case) -> Vec<String> {
    case.get_queued_messages("async")
        .expect("getQueuedMessages")
        .iter()
        .map(|envelope| envelope.get_message().class().to_owned())
        .collect()
}

/// `$transport` fails with the failure that exhausts the retries.
fn assert_rethrows(case: &Case, transport: Option<&str>) {
    let Err(AssertionError::Thrown(error)) = case.consume_queued_messages(transport, None) else {
        panic!("The failure that exhausts the retries should have been rethrown.");
    };
    let error = error
        .downcast_ref::<ThrowableError>()
        .expect("a Throwable of the worker");
    let wrapped = wrapped_exceptions(&error.0).expect("HandlerFailedException");
    let (_, first) = &wrapped.get_wrapped_exceptions(None, false)[0];
    assert_eq!("Handling failed.", first.message().to_string_lossy());
}

#[test]
fn testQueuedMessagesAreConsumedThroughTheBus() {
    with_messenger("testQueuedMessagesAreConsumed", |case| {
        let (foo, bar) = (foo_message(), bar_message());
        dispatch(case, foo.clone(), Vec::new());
        dispatch(case, bar.clone(), Vec::new());

        let _: Arc<InMemoryTransport> = case
            .get_messenger_transport("async")
            .expect("getMessengerTransport");
        assert_queued(case, 2, "async", None);
        assert_queued(case, 1, "async", Some(FOO_MESSAGE));
        assert_queued(case, 0, "async", Some(SECOND_MESSAGE));
        let queued: Vec<Object> = case
            .get_queued_messages("async")
            .expect("getQueuedMessages")
            .iter()
            .map(|envelope| envelope.get_message().clone())
            .collect();
        assert_same(&[foo.clone(), bar.clone()], &queued);
        assert_handled(&[]);

        assert_eq!(2, consume(case, Some("async"), None));

        assert_queued(case, 0, "async", None);
        assert_eq!(0, queued_classes(case).len());
        assert_handled(&[foo.clone(), bar.clone()]);

        assert_eq!(0, consume(case, Some("async"), None));

        // Consuming an empty queue returns without handling anything
        assert_handled(&[foo, bar]);
    });
}

#[test]
fn testConsumeQueuedMessagesWithLimit() {
    with_messenger("testConsumeWithLimit", |case| {
        let foo = [foo_message(), foo_message(), foo_message()];
        for message in &foo {
            dispatch(case, message.clone(), Vec::new());
        }

        consume(case, Some("async"), Some(2));

        assert_queued(case, 1, "async", None);
        assert_handled(&foo[..2]);

        consume(case, Some("async"), Some(2));

        assert_queued(case, 0, "async", None);
        assert_handled(&foo);
    });
}

#[test]
fn testConsumeQueuedMessagesReplaysARetryUntilItSucceeds() {
    with_messenger("testConsumeReplaysARetry", |case| {
        RecordingMessageHandler::set_failures(1);
        let foo = foo_message();
        dispatch(case, foo.clone(), Vec::new());

        assert_eq!(1, consume(case, Some("async"), None));

        // the retry was consumed without waiting for the 10 seconds of the retry strategy
        assert_eq!(2, RecordingMessageHandler::attempts());
        assert_handled(&[foo]);
        assert_queued(case, 0, "async", None);
    });
}

#[test]
fn testConsumeQueuedMessagesRethrowsTheFailureThatExhaustsTheRetries() {
    with_messenger("testConsumeRethrows", |case| {
        RecordingMessageHandler::set_failures(i64::MAX);
        dispatch(case, foo_message(), Vec::new());

        assert_rethrows(case, Some("async"));

        // the default strategy allows three retries, and none of them waited
        assert_eq!(4, RecordingMessageHandler::attempts());
        assert_queued(case, 0, "async", None);
        assert_handled(&[]);
    });
}

#[test]
fn testConsumeQueuedMessagesLeavesAMessageDelayedByTheApplication() {
    with_messenger("testConsumeLeavesADelayed", |case| {
        dispatch(
            case,
            foo_message(),
            vec![Arc::new(DelayStamp::new(3_600_000))],
        );

        assert_eq!(0, consume(case, Some("async"), None));

        assert_queued(case, 1, "async", None);
        assert_eq!(0, RecordingMessageHandler::attempts());
    });
}

#[test]
fn testConsumeQueuedMessagesOfAllInMemoryTransports() {
    with_messenger("testConsumeOfAll", |case| {
        let (foo, bar) = (foo_message(), bar_message());
        dispatch(case, foo.clone(), Vec::new());
        dispatch(case, ChainedMessage::new(Some(bar.clone())), Vec::new());

        assert_eq!(3, consume(case, None, None));

        assert_queued(case, 0, "async", None);
        assert_queued(case, 0, "events", None);
        assert_handled(&[foo, bar]);
    });
}

#[test]
fn testConsumeQueuedMessagesOfAllInMemoryTransportsWithLimit() {
    with_messenger("testConsumeOfAllWithLimit", |case| {
        let bar = bar_message();
        dispatch(case, ChainedMessage::new(Some(foo_message())), Vec::new());
        dispatch(case, bar.clone(), Vec::new());

        assert_eq!(2, consume(case, None, Some(2)));

        assert_queued(case, 1, "async", Some(FOO_MESSAGE));
        assert_queued(case, 0, "events", None);
        assert_handled(&[bar]);
    });
}

#[test]
fn testConsumeQueuedMessagesOfAllInMemoryTransportsLeavesTheFailedMessages() {
    with_messenger("testConsumeLeavesTheFailed", |case| {
        RecordingMessageHandler::set_failures(i64::MAX);
        let foo = foo_message();
        dispatch(case, foo.clone(), Vec::new());

        assert_rethrows(case, None);

        assert_eq!(4, RecordingMessageHandler::attempts());
        assert_queued(case, 0, "async", None);
        assert_queued(case, 1, "failed", None);

        RecordingMessageHandler::set_failures(0);

        assert_eq!(1, consume(case, Some("failed"), None));
        assert_queued(case, 0, "failed", None);
        assert_handled(&[foo]);
    });
}

#[rstest::rstest]
#[case::all(
    None,
    "The in-memory Messenger transports are not empty after 1000 messages. A handler might be dispatching messages endlessly. Pass a limit to consumeQueuedMessages() to consume more messages."
)]
#[case::events(
    Some("events"),
    "The \"events\" Messenger transport is not empty after 1000 messages. A handler might be dispatching messages endlessly. Pass a limit to consumeQueuedMessages() to consume more messages."
)]
fn testConsumeQueuedMessagesFailsWhenAHandlerDispatchesEndlessly(
    #[case] transport: Option<&str>,
    #[case] expected_message: &str,
) {
    with_messenger("testConsumeEndlessly", |case| {
        let message = ChainedMessage::new(None);
        *message.next() = Some(Arc::clone(&message) as Object);
        dispatch(case, Arc::clone(&message) as Object, Vec::new());

        assert_eq!(5, consume(case, transport, Some(5)));

        let failure = assertion_failure(case.consume_queued_messages(transport, None));
        // the message holds itself: PHP's garbage collector is not here
        *message.next() = None;
        assert!(failure.contains(expected_message), "{failure}");
    });
}

#[test]
fn testMessagesQueuedBeforeARebootAreKept() {
    with_messenger("testQueuedAreKept", |case| {
        let client = client_of(case, "Messenger");
        request(&client, "GET", "/messenger/dispatch/foo");
        assert_response_redirects(Some("/messenger"), None, "", None)
            .expect("assertResponseRedirects");
        follow_redirect(&client);

        assert_queued(case, 1, "async", Some(FOO_MESSAGE));
        assert_eq!(1, consume(case, Some("async"), None));
        assert_eq!(1, RecordingMessageHandler::handled().len());
        assert_queued(case, 0, "async", None);
    });
}

#[test]
fn testMessagesQueuedBeforeARebootAreConsumedInOrderWithTheNewOnes() {
    with_messenger("testQueuedAreConsumedInOrder", |case| {
        let client = client_of(case, "Messenger");
        request(&client, "GET", "/messenger/dispatch/foo");
        request(&client, "GET", "/messenger/dispatch/bar");
        request(&client, "GET", "/messenger/dispatch/foo");

        assert_eq!(
            [FOO_MESSAGE, BAR_MESSAGE, FOO_MESSAGE].as_slice(),
            queued_classes(case)
        );
        assert_eq!(3, consume(case, Some("async"), None));
        assert_eq!(
            [FOO_MESSAGE, BAR_MESSAGE, FOO_MESSAGE].as_slice(),
            handled_classes()
        );
        assert_queued(case, 0, "async", None);
    });
}

#[test]
fn testMessagesQueuedBeforeARebootAreConsumedWithAllInMemoryTransports() {
    with_messenger("testQueuedAreConsumedWithAll", |case| {
        let client = client_of(case, "Messenger");
        request(&client, "GET", "/messenger/dispatch/foo");
        request(&client, "GET", "/messenger/dispatch/bar");

        assert_eq!(2, consume(case, None, None));
        assert_eq!([FOO_MESSAGE, BAR_MESSAGE].as_slice(), handled_classes());
        assert_queued(case, 0, "async", None);
    });
}

#[test]
fn testAKeptMessageIsConsumedOnce() {
    with_messenger("testAKeptMessageOnce", |case| {
        let client = client_of(case, "Messenger");
        request(&client, "GET", "/messenger/dispatch/foo");
        follow_redirect(&client);

        assert_eq!(1, consume(case, Some("async"), None));

        request(&client, "GET", "/messenger");

        assert_queued(case, 0, "async", None);
        assert_eq!(0, consume(case, Some("async"), None));
        assert_eq!(1, RecordingMessageHandler::handled().len());
    });
}

#[test]
fn testAKeptMessageThatFailsIsRetriedOnce() {
    with_messenger("testAKeptMessageThatFails", |case| {
        RecordingMessageHandler::set_failures(1);
        let client = client_of(case, "Messenger");
        request(&client, "GET", "/messenger/dispatch/foo");
        follow_redirect(&client);

        assert_eq!(1, consume(case, Some("async"), None));
        assert_eq!(2, RecordingMessageHandler::attempts());
        assert_queued(case, 0, "async", None);

        request(&client, "GET", "/messenger");

        assert_queued(case, 0, "async", None);
        assert_eq!(1, RecordingMessageHandler::handled().len());
    });
}

#[test]
fn testAKeptMessageDelayedByTheApplicationIsLeftUntilDue() {
    with_messenger("testAKeptMessageDelayed", |case| {
        let client = client_of(case, "Messenger");
        request(&client, "GET", "/messenger/dispatch/foo?delay=3600000");
        follow_redirect(&client);

        assert_eq!(0, consume(case, Some("async"), None));
        assert_queued(case, 1, "async", None);
        assert_eq!(0, RecordingMessageHandler::attempts());
    });
}

#[test]
fn testMessagesAreKeptWhenRebootIsDisabled() {
    with_messenger("testKeptWithoutReboot", |case| {
        let client = client_of(case, "Messenger");
        client.with_mut(|browser| browser.client_mut().disable_reboot());
        request(&client, "GET", "/messenger/dispatch/foo");
        request(&client, "GET", "/messenger/dispatch/bar");

        assert_queued(case, 2, "async", None);
        assert_eq!(2, consume(case, Some("async"), None));
        assert_eq!([FOO_MESSAGE, BAR_MESSAGE].as_slice(), handled_classes());
    });
}

#[test]
fn testKeptMessagesAreNotPutBackOnTheTransport() {
    with_messenger("testKeptAreNotPutBack", |case| {
        let client = client_of(case, "Messenger");
        request(&client, "GET", "/messenger/dispatch/foo");
        request(&client, "GET", "/messenger/dispatch/bar");

        let transport = case
            .get_messenger_transport("async")
            .expect("getMessengerTransport");
        let sent: Vec<String> = transport
            .get_sent()
            .expect("getSent")
            .iter()
            .map(|envelope| envelope.get_message().class().to_owned())
            .collect();
        assert_eq!([BAR_MESSAGE].as_slice(), sent);
        assert_eq!(
            1,
            MessageCountAwareInterface::get_message_count(&*transport).expect("getMessageCount")
        );
        assert_queued(case, 2, "async", None);
    });
}

#[test]
fn testKeptMessagesDoNotOutliveTheKernel() {
    with_messenger("testKeptDoNotOutlive", |case| {
        let client = client_of(case, "Messenger");
        request(&client, "GET", "/messenger/dispatch/foo");
        follow_redirect(&client);
        case.ensure_kernel_shutdown().expect("ensureKernelShutdown");
        // `getContainer()` boots the kernel of the test's `createKernel()`
        boot(case, &php_array!["test_case" => "Messenger"]);

        assert_queued(case, 0, "async", None);
    });
}

#[test]
fn testAssertQueuedMessageCountRejectsAnUnknownMessageClass() {
    with_messenger("testRejectsAnUnknownClass", |case| {
        boot(case, &php_array!["test_case" => "Messenger"]);
        let Err(AssertionError::Thrown(error)) =
            case.assert_queued_message_count(0, "async", Some("App\\Message\\Unknown"), "")
        else {
            panic!("InvalidArgumentException expected");
        };
        assert!(
            error.to_string().contains(
                "The message class \"App\\Message\\Unknown\" given to assertQueuedMessageCount() does not exist."
            ),
            "{error}"
        );
    });
}

#[test]
fn testGetMessengerTransportRequiresAnInMemoryTransport() {
    with_messenger("testRequiresAnInMemory", |case| {
        boot(case, &php_array!["test_case" => "Messenger"]);
        assert_eq!(
            "The \"sync\" Messenger transport is not an in-memory transport. Configure \"in-memory://\" as its DSN in the test environment to make queued message assertions.",
            assertion_failure(case.get_messenger_transport("sync").map(drop))
        );
    });
}

#[test]
fn testGetMessengerTransportRequiresAConfiguredTransport() {
    with_messenger("testRequiresAConfigured", |case| {
        boot(case, &php_array!["test_case" => "Messenger"]);
        assert_eq!(
            "The \"unknown\" Messenger transport is not registered. Did you forget to configure it under \"framework.messenger.transports\"?",
            assertion_failure(case.get_messenger_transport("unknown").map(drop))
        );
    });
}

#[test]
fn testConsumeQueuedMessagesOfAllInMemoryTransportsRequiresMessenger() {
    with_messenger("testRequiresMessenger", |case| {
        boot(
            case,
            &php_array!["test_case" => "Messenger", "root_config" => "disabled.yml"],
        );
        assert_eq!(
            "Cannot list the Messenger transports. Is Messenger enabled, and is the \"symfony/console\" package installed?",
            assertion_failure(case.consume_queued_messages(None, None))
        );
    });
}
