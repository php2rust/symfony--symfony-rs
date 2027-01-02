//! Upstream: symfony/messenger Tests/Command/FailedMessagesRemoveCommandTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::command::{FailedMessagesRemoveCommand, FailureTransports};
use php2rs_rustfony_messenger::stamp::TransportMessageIdStamp;
use symfony_clock::{MockClock, PsrClockInterface};
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use crate::failed_messages_show_command_test::{
    IDS_AND_FILTER, INVALID_ARGUMENT_EXCEPTION, MockReceiver, RUNTIME_EXCEPTION, another_class,
    assert_called_with, holding, input, listed, locator, thrown_by, with_id,
};
use crate::support::{Plain, std_class};

fn command(global: &str, transports: FailureTransports) -> CommandTester {
    CommandTester::new(
        FailedMessagesRemoveCommand::command(Some(global.to_owned()), transports, None, None)
            .unwrap(),
    )
}

/// `new Envelope(new \stdClass())`.
fn envelope() -> Envelope {
    Envelope::new(std_class(), Vec::new())
}

fn ids(ids: &[i64]) -> Value {
    Value::Array(PhpArray::list(ids.iter().map(|id| Value::Int(*id))))
}

/// `->method('find')->willReturnCallback()` over `$series`: each call
/// takes the next expected id and answer.
fn series(series: Vec<(Value, Option<Envelope>)>) -> MockReceiver {
    let series = Mutex::new(series.into_iter());
    MockReceiver {
        find: Box::new(move |id| {
            let (expected, answer) = series
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .next()
                .unwrap();
            assert_called_with(&[expected], std::slice::from_ref(id));
            answer
        }),
        ..MockReceiver::stub()
    }
}

#[test]
fn testRemoveSingleMessageWithServiceLocator() {
    let receiver = Arc::new(MockReceiver::finding(Some(envelope())));

    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );
    tester
        .execute(
            input(&[("id", Value::Int(20)), ("--force", Value::Bool(true))]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_called_with(&[Value::Int(20)], &receiver.finds());
    let display = tester.get_display(false).unwrap();
    assert!(display.contains("Failed Message Details"), "{display}");
    assert!(display.contains("Message with id 20 removed."), "{display}");
}

#[test]
fn testRemoveUniqueMessageWithServiceLocator() {
    let receiver = Arc::new(MockReceiver::finding(Some(envelope())));

    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );
    tester
        .execute(
            input(&[("id", ids(&[20])), ("--force", Value::Bool(true))]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_called_with(&[Value::Int(20)], &receiver.finds());
    let display = tester.get_display(false).unwrap();
    assert!(display.contains("Failed Message Details"), "{display}");
    assert!(display.contains("Message with id 20 removed."), "{display}");
}

#[test]
fn testRemoveUniqueMessageWithServiceLocatorFromSpecificFailureTransport() {
    let receiver = Arc::new(MockReceiver::finding(Some(envelope())));

    let mut tester = command(
        "specific_failure_receiver",
        locator(&[("specific_failure_receiver", &receiver)]),
    );
    tester
        .execute(
            input(&[
                ("id", ids(&[20])),
                ("--transport", Value::from("specific_failure_receiver")),
                ("--force", Value::Bool(true)),
            ]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_called_with(&[Value::Int(20)], &receiver.finds());
    let display = tester.get_display(false).unwrap();
    assert!(display.contains("Failed Message Details"), "{display}");
    assert!(display.contains("Message with id 20 removed."), "{display}");
}

#[test]
fn testThrowExceptionIfFailureTransportNotDefinedWithServiceLocator() {
    let mut tester = command("failure_receiver", locator(&[]));
    let e = tester
        .execute(
            input(&[
                ("id", ids(&[20])),
                ("--transport", Value::from("failure_receiver")),
                ("--force", Value::Bool(true)),
            ]),
            ExecuteOptions::default(),
        )
        .unwrap_err();

    assert_eq!(
        "Symfony\\Component\\Messenger\\Exception\\InvalidArgumentException",
        e.class()
    );
}

#[test]
fn testRemoveMultipleMessagesWithServiceLocator() {
    let receiver = Arc::new(series(vec![
        (Value::Int(20), Some(envelope())),
        (Value::Int(30), None),
        (Value::Int(40), Some(envelope())),
    ]));

    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );
    tester
        .execute(
            input(&[("id", ids(&[20, 30, 40])), ("--force", Value::Bool(true))]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(3, receiver.finds().len());
    let display = tester.get_display(false).unwrap();
    assert!(!display.contains("Failed Message Details"), "{display}");
    assert!(display.contains("Message with id 20 removed."), "{display}");
    assert!(
        display.contains("The message with id \"30\" was not found."),
        "{display}"
    );
    assert!(display.contains("Message with id 40 removed."), "{display}");
}

#[test]
fn testRemoveMultipleMessagesAndDisplayMessagesWithServiceLocator() {
    let receiver = Arc::new(series(vec![
        (Value::Int(20), Some(envelope())),
        (Value::Int(30), Some(envelope())),
    ]));

    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );
    tester
        .execute(
            input(&[
                ("id", ids(&[20, 30])),
                ("--force", Value::Bool(true)),
                ("--show-messages", Value::Bool(true)),
            ]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(2, receiver.finds().len());
    let display = tester.get_display(false).unwrap();
    assert!(display.contains("Failed Message Details"), "{display}");
    assert!(display.contains("Message with id 20 removed."), "{display}");
    assert!(display.contains("Message with id 30 removed."), "{display}");
}

#[test]
fn testRemoveMessagesFilteredByClassMessage() {
    // `new class extends \stdClass {}`
    let another_class = Arc::new(Plain("stdClass@anonymous"));
    let series = vec![
        Envelope::new(
            std_class(),
            vec![Arc::new(TransportMessageIdStamp::new(Value::Int(10)))],
        ),
        Envelope::new(
            another_class,
            vec![Arc::new(TransportMessageIdStamp::new(Value::Int(20)))],
        ),
        Envelope::new(
            std_class(),
            vec![Arc::new(TransportMessageIdStamp::new(Value::Int(30)))],
        ),
    ];
    let expected_removed_ids = Mutex::new(vec![Value::Int(10), Value::Int(30)].into_iter());
    let receiver = Arc::new(MockReceiver {
        find: {
            let series = series.clone();
            Box::new(move |id| {
                let expected = expected_removed_ids
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .next()
                    .unwrap();
                assert!(id.identical(&expected), "{id:?}");

                series
                    .iter()
                    .find(|envelope| {
                        envelope
                            .last_of::<TransportMessageIdStamp>(TransportMessageIdStamp::CLASS)
                            .is_some_and(|stamp| stamp.get_id().identical(id))
                    })
                    .cloned()
            })
        },
        ..MockReceiver::listing(series)
    });

    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );
    tester
        .execute(
            input(&[
                ("--class-filter", Value::from("stdClass")),
                ("--force", Value::Bool(true)),
                ("--show-messages", Value::Bool(true)),
            ]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(1, receiver.alls().len());
    assert_eq!(2, receiver.finds().len());
    let display = tester.get_display(false).unwrap();
    assert!(
        display.contains("Can you confirm you want to remove 2 messages? (yes/no)"),
        "{display}"
    );
    assert!(display.contains("Failed Message Details"), "{display}");
    assert!(display.contains("Message with id 10 removed."), "{display}");
    assert!(display.contains("Message with id 30 removed."), "{display}");
}

#[test]
fn testCompletingTransport() {
    let receiver = Arc::new(MockReceiver::stub());

    let command = FailedMessagesRemoveCommand::command(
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

#[test]
fn testCompleteId() {
    let receiver = Arc::new(MockReceiver::listing(vec![
        with_id("2ab50dfa1fbf"),
        with_id("78c2da843723"),
    ]));

    let command = FailedMessagesRemoveCommand::command(
        Some("failure_receiver".to_owned()),
        locator(&[("failure_receiver", &receiver)]),
        None,
        None,
    )
    .unwrap();
    let tester = CommandCompletionTester::new(command);

    let suggestions = tester.complete(&[""]).unwrap();

    assert_eq!(1, receiver.alls().len());
    assert_eq!(["2ab50dfa1fbf", "78c2da843723"], suggestions.as_slice());
}

#[test]
fn testCompleteIdWithSpecifiedTransport() {
    let receiver = Arc::new(MockReceiver::listing(vec![
        with_id("2ab50dfa1fbf"),
        with_id("78c2da843723"),
    ]));

    let command = FailedMessagesRemoveCommand::command(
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

    assert_eq!(1, receiver.alls().len());
    assert_eq!(["2ab50dfa1fbf", "78c2da843723"], suggestions.as_slice());
}

#[test]
fn testOptionAllIsSetWithIdsThrows() {
    let receiver = Arc::new(MockReceiver::stub());
    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );

    let e = tester
        .execute(
            input(&[("id", ids(&[20])), ("--all", Value::Bool(true))]),
            ExecuteOptions::default(),
        )
        .unwrap_err();
    assert_eq!(
        "Symfony\\Component\\Console\\Exception\\RuntimeException",
        e.class()
    );
    assert_eq!(
        "You cannot specify message ids when using the \"--all\" option.",
        e.message()
    );
}

#[test]
fn testOptionAllIsSetWithoutForceAsksConfirmation() {
    let receiver = Arc::new(MockReceiver::stub());
    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );

    tester
        .execute(
            input(&[("--all", Value::Bool(true))]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(0, tester.get_status_code().unwrap());
    let display = tester.get_display(false).unwrap();
    assert!(
        display.contains("Do you want to permanently remove all failed messages? (yes/no)"),
        "{display}"
    );
}

#[test]
fn testOptionAllIsSetWithoutForceAsksConfirmationOnMessageCountAwareInterface() {
    // `createMock(DoctrineReceiver::class)`: listable and countable
    let receiver = Arc::new(MockReceiver {
        count: Some(2),
        ..MockReceiver::stub()
    });
    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );

    tester
        .execute(
            input(&[("--all", Value::Bool(true))]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(0, tester.get_status_code().unwrap());
    let display = tester.get_display(false).unwrap();
    assert!(
        display.contains("Do you want to permanently remove all (2) messages? (yes/no)"),
        "{display}"
    );
}

#[test]
fn testOptionAllIsNotSetNorIdsThrows() {
    let receiver = Arc::new(MockReceiver::stub());
    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );

    let e = tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap_err();
    assert_eq!(
        "Symfony\\Component\\Console\\Exception\\RuntimeException",
        e.class()
    );
    assert_eq!(
        "Please specify at least one message id. If you want to remove all failed messages, use the \"--all\" option.",
        e.message()
    );
}

#[test]
fn testRemoveAllMessages() {
    let receiver = Arc::new(MockReceiver::listing(vec![
        envelope(),
        envelope(),
        envelope(),
        envelope(),
    ]));

    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );
    tester
        .execute(
            input(&[
                ("--all", Value::Bool(true)),
                ("--force", Value::Bool(true)),
                ("--show-messages", Value::Bool(true)),
            ]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(1, receiver.alls().len());
    assert_eq!(4, receiver.rejected());
    let display = tester.get_display(false).unwrap();
    assert!(display.contains("Failed Message Details"), "{display}");
    assert!(display.contains("4 messages were removed."), "{display}");
}

/// `new Envelope(new \stdClass(), [new TransportMessageIdStamp('some_id')])`.
fn some_id() -> Envelope {
    Envelope::new(
        std_class(),
        vec![Arc::new(TransportMessageIdStamp::new(Value::from(
            "some_id",
        )))],
    )
}

fn some_id_input() -> Value {
    Value::Array(PhpArray::list([Value::from("some_id")]))
}

#[test]
fn testSuccessMessageGoesToStdout() {
    let receiver = Arc::new(MockReceiver::finding(Some(some_id())));

    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );
    tester.set_capture_stderr_separately(true);
    tester
        .execute(
            input(&[("id", some_id_input()), ("--force", Value::Bool(true))]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_called_with(&[Value::from("some_id")], &receiver.finds());
    let stdout = tester.get_display(false).unwrap();
    let stderr = tester.get_error_output(false).unwrap();

    assert!(
        stdout.contains("Message with id some_id removed"),
        "{stdout}"
    );
    assert!(
        !stderr.contains("Message with id some_id removed"),
        "{stderr}"
    );
}

#[test]
fn testErrorMessageGoesToStderr() {
    let receiver = Arc::new(MockReceiver::finding(None));

    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );
    tester.set_capture_stderr_separately(true);
    tester
        .execute(
            input(&[(
                "id",
                Value::Array(PhpArray::list([Value::from("not_found")])),
            )]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_called_with(&[Value::from("not_found")], &receiver.finds());
    let stdout = tester.get_display(false).unwrap();
    let stderr = tester.get_error_output(false).unwrap();

    assert!(!stdout.contains("[ERROR]"), "{stdout}");
    assert!(
        stderr.contains("The message with id \"not_found\" was not found"),
        "{stderr}"
    );
}

#[test]
fn testNoteMessageGoesToStderr() {
    let receiver = Arc::new(MockReceiver::finding(Some(some_id())));

    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );
    tester.set_inputs(["no"]);
    tester.set_capture_stderr_separately(true);
    tester
        .execute(input(&[("id", some_id_input())]), ExecuteOptions::default())
        .unwrap();

    assert_called_with(&[Value::from("some_id")], &receiver.finds());
    let stdout = tester.get_display(false).unwrap();
    let stderr = tester.get_error_output(false).unwrap();

    assert!(!stdout.contains("[NOTE]"), "{stdout}");
    assert!(
        stderr.contains("Message with id some_id not removed"),
        "{stderr}"
    );
}

/// `createFailedEnvelope($id, $failedAt)`.
fn create_failed_envelope(id: i64, failed_at: &str) -> Envelope {
    listed(std_class(), id, Some(failed_at))
}

/// Runs the command, forced, on a transport that holds `$envelopes`, and
/// expects it to remove `$expectedIds`.
fn remove(
    envelopes: Vec<Envelope>,
    expected_ids: &[i64],
    clock: Option<Arc<dyn PsrClockInterface>>,
    options: &[(&str, &str)],
) -> String {
    let receiver = Arc::new(holding(envelopes, expected_ids));
    let mut tester = CommandTester::new(
        FailedMessagesRemoveCommand::command(
            Some("failure_receiver".to_owned()),
            locator(&[("failure_receiver", &receiver)]),
            None,
            clock,
        )
        .unwrap(),
    );
    let mut options: Vec<(&str, Value)> = options
        .iter()
        .map(|(name, value)| (*name, Value::from(*value)))
        .collect();
    options.push(("--force", Value::Bool(true)));
    tester
        .execute(input(&options), ExecuteOptions::default())
        .unwrap();

    assert_eq!(1, receiver.alls().len());
    assert_eq!(expected_ids.len(), receiver.finds().len());
    assert_eq!(expected_ids.len(), receiver.rejected());
    let display = tester.get_display(false).unwrap();
    for id in expected_ids {
        assert!(
            display.contains(&format!("Message with id {id} removed.")),
            "{display}"
        );
    }
    display
}

fn assert_contains(display: &str, text: &str) {
    assert!(display.contains(text), "{display}");
}

const CONFIRM_ONE: &str = "Can you confirm you want to remove 1 message?";

#[test]
fn testRemoveMessagesFilteredByFailureTime() {
    let display = remove(
        vec![
            create_failed_envelope(10, "2024-05-01 10:00:00"),
            create_failed_envelope(20, "2024-05-02 10:00:00"),
            create_failed_envelope(30, "2024-05-03 10:00:00"),
        ],
        &[20, 30],
        None,
        &[("--failed-after", "2024-05-02 00:00:00")],
    );

    assert_contains(&display, "Can you confirm you want to remove 2 messages?");
}

#[test]
fn testRemoveMessagesFilteredByRelativeFailureTime() {
    remove(
        vec![
            create_failed_envelope(10, "-1 year"),
            create_failed_envelope(20, "-1 minute"),
        ],
        &[20],
        None,
        &[("--failed-after", "-1 hour")],
    );
}

#[test]
fn testRemoveMessagesFilteredByRelativeFailureTimeFollowsTheClock() {
    remove(
        vec![
            create_failed_envelope(10, "2024-05-02 10:00:00 UTC"),
            create_failed_envelope(20, "2024-05-02 11:30:00 UTC"),
        ],
        &[20],
        Some(Arc::new(
            MockClock::new("2024-05-02 12:00:00 UTC", None).unwrap(),
        )),
        &[("--failed-after", "-1 hour")],
    );
}

#[test]
fn testRemoveMessagesFilteredByClassAndFailureTime() {
    let display = remove(
        vec![
            create_failed_envelope(10, "2024-05-02 10:00:00"),
            listed(another_class(), 20, Some("2024-05-02 11:00:00")),
            create_failed_envelope(30, "2024-05-05 10:00:00"),
        ],
        &[10],
        None,
        &[
            ("--class-filter", "stdClass"),
            ("--failed-before", "2024-05-03 00:00:00"),
        ],
    );

    assert_contains(&display, CONFIRM_ONE);
}

#[test]
fn testRemoveExcludesMessagesWithoutRedeliveryStampWhenFilteringByFailureTime() {
    let display = remove(
        vec![
            listed(std_class(), 10, None),
            create_failed_envelope(20, "2024-05-02 10:00:00"),
        ],
        &[20],
        None,
        &[("--failed-after", "2024-05-01 00:00:00")],
    );

    assert_contains(&display, CONFIRM_ONE);
    assert!(
        !display.contains("Message with id 10 removed."),
        "{display}"
    );
}

#[test]
fn testRemoveIncludesMessagesWithoutRedeliveryStampWhenFilteringByClassOnly() {
    remove(
        vec![
            listed(std_class(), 10, None),
            create_failed_envelope(20, "2024-05-02 10:00:00"),
        ],
        &[10, 20],
        None,
        &[("--class-filter", "stdClass")],
    );
}

#[test]
fn testRemoveMessagesFilteredByFailureTimeCanBeAborted() {
    let receiver = Arc::new(MockReceiver::listing(vec![create_failed_envelope(
        10,
        "2024-05-02 10:00:00",
    )]));
    let mut tester = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
    );
    tester.set_inputs(["no"]);
    tester
        .execute(
            input(&[
                ("--failed-after", Value::from("2024-05-01 00:00:00")),
                ("--force", Value::Bool(true)),
            ]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(1, receiver.alls().len());
    assert_eq!(0, receiver.finds().len());
    assert_eq!(0, receiver.rejected());
    assert_eq!(0, tester.get_status_code().unwrap());
    assert_contains(&tester.get_display(false).unwrap(), CONFIRM_ONE);
}

#[test]
fn testRemoveWithForceDoesNotAskForEachFilteredMessage() {
    let display = remove(
        vec![create_failed_envelope(10, "2024-05-02 10:00:00")],
        &[10],
        None,
        &[("--failed-after", "2024-05-01 00:00:00")],
    );

    assert!(
        !display.contains("Do you want to permanently remove this message?"),
        "{display}"
    );
}

/// What the command throws with `$options` on a transport that holds one
/// message.
fn thrown(options: &[(&str, Value)]) -> (String, String) {
    let receiver = Arc::new(MockReceiver::listing(vec![create_failed_envelope(
        10,
        "2024-05-02 10:00:00",
    )]));

    thrown_by(
        &mut command(
            "failure_receiver",
            locator(&[("failure_receiver", &receiver)]),
        ),
        options,
    )
}

#[test]
fn testRemoveWithIdsAndFilterThrows() {
    assert_eq!(
        (RUNTIME_EXCEPTION.to_owned(), IDS_AND_FILTER.to_owned()),
        thrown(&[
            ("id", ids(&[20])),
            ("--failed-after", Value::from("2024-05-01 00:00:00")),
        ])
    );
}

#[test]
fn testRemoveWithFilterMatchingNothingThrows() {
    assert_eq!(
        (
            RUNTIME_EXCEPTION.to_owned(),
            "No failed messages were found with this filter.".to_owned()
        ),
        thrown(&[
            ("--failed-after", Value::from("2024-06-01 00:00:00")),
            ("--force", Value::Bool(true)),
        ])
    );
}

#[test]
fn testRemoveWithUnparsableFailureTimeThrows() {
    assert_eq!(
        (
            INVALID_ARGUMENT_EXCEPTION.to_owned(),
            "The value of the \"--failed-before\" option is not a valid date: \"yesterdayish\"."
                .to_owned()
        ),
        thrown(&[("--failed-before", Value::from("yesterdayish"))])
    );
}

#[test]
fn testExplicitIdsCannotBypassTheClassFilter() {
    let receiver = Arc::new(MockReceiver::finding(Some(envelope())));
    let mut tester = command("failed", locator(&[("failed", &receiver)]));

    assert_eq!(
        (RUNTIME_EXCEPTION.to_owned(), IDS_AND_FILTER.to_owned()),
        thrown_by(
            &mut tester,
            &[
                ("id", ids(&[10])),
                ("--class-filter", Value::from("App\\Message\\Order")),
                ("--force", Value::Bool(true)),
            ],
        )
    );
    assert_eq!(0, receiver.rejected());
}
