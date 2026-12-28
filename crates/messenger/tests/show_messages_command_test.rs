//! Upstream: symfony/messenger Tests/Command/ShowMessagesCommandTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::command::{FailureTransports, ShowMessagesCommand};
use php2rs_rustfony_messenger::container::ServiceMap;
use php2rs_rustfony_messenger::transport::in_memory::InMemoryTransport;
use php2rs_rustfony_messenger::transport::receiver::ReceiverInterface;
use php2rs_rustfony_messenger::transport::sender::SenderInterface as _;
use symfony_console::env::putenv;
use symfony_console::output::output::VERBOSITY_VERY_VERBOSE;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use crate::failed_messages_show_command_test::{
    MockReceiver, assert_called_with, input, listed, locator, run_by_symfony_cli, thrown_by,
};
use crate::php_serializer_test::dummy_message;
use crate::support::{DUMMY_MESSAGE, std_class};

/// `COLUMNS`, for the test's duration: each test has its own thread.
fn set_up() {
    putenv("COLUMNS", Some("120"));
}

fn tester(receivers: FailureTransports, names: &[&str]) -> CommandTester {
    set_up();
    let names = names.iter().map(|name| (*name).to_owned()).collect();
    CommandTester::new(ShowMessagesCommand::command(receivers, names, None).unwrap())
}

/// A tester whose `async` transport is `$receiver`.
fn tester_of(receiver: &Arc<MockReceiver>) -> CommandTester {
    tester(locator(&[("async", receiver)]), &[])
}

/// Runs the command on the `async` transport with `$options`: the display.
fn show(tester: &mut CommandTester, options: &[(&str, Value)]) -> String {
    let mut entries = vec![("transport", Value::from("async"))];
    entries.extend_from_slice(options);
    tester
        .execute(input(&entries), ExecuteOptions::default())
        .unwrap();
    tester.get_display(true).unwrap()
}

fn hello() -> Object {
    dummy_message("Hello")
}

fn both() -> Vec<Envelope> {
    vec![listed(std_class(), 15, None), listed(hello(), 16, None)]
}

fn class_filter() -> (&'static str, Value) {
    ("--class-filter", Value::from(DUMMY_MESSAGE))
}

#[track_caller]
fn assert_contains(display: &str, text: &str) {
    assert!(display.contains(text), "{text}: {display}");
}

#[track_caller]
fn assert_not_contains(display: &str, text: &str) {
    assert!(!display.contains(text), "{text}: {display}");
}

#[test]
fn testListMessages() {
    run_by_symfony_cli();
    let receiver = Arc::new(MockReceiver::listing(both()));

    let mut tester = tester(locator(&[("async", &receiver)]), &["async"]);
    let display = show(&mut tester, &[]);

    assert_eq!(vec![Some(50)], receiver.alls());
    assert_contains(&display, "15   stdClass");
    assert_contains(&display, &format!("16   {DUMMY_MESSAGE}"));
    assert_contains(
        &display,
        "Run symfony console messenger:show async {id} -vv to see message details.",
    );
}

#[test]
fn testListMessagesReturnsNoMessagesFound() {
    let receiver = Arc::new(MockReceiver::stub());

    let display = show(&mut tester_of(&receiver), &[]);

    assert_eq!(vec![Some(50)], receiver.alls());
    assert_contains(&display, "[OK] No pending messages were found.");
}

#[test]
fn testListMessagesReturnsPaginatedMessages() {
    let receiver = Arc::new(MockReceiver::listing(vec![listed(std_class(), 15, None)]));

    let display = show(&mut tester_of(&receiver), &[("--max", Value::Int(1))]);

    assert_eq!(vec![Some(1)], receiver.alls());
    assert_contains(&display, "Showing first 1 messages.");
}

#[test]
fn testListMessagesReturnsFilteredByClassMessage() {
    let receiver = Arc::new(MockReceiver::listing(both()));

    let display = show(&mut tester_of(&receiver), &[class_filter()]);

    assert_eq!(vec![None], receiver.alls());
    assert_contains(
        &display,
        &format!("Displaying only '{DUMMY_MESSAGE}' messages"),
    );
    assert_contains(&display, &format!("16   {DUMMY_MESSAGE}"));
    assert_contains(&display, "Showing 1 message(s).");
    assert_not_contains(&display, "stdClass");
}

/// `createInMemoryTransport($otherMessages, $dummyMessages)`, as `async`.
fn create_in_memory_transport(other_messages: usize, dummy_messages: usize) -> CommandTester {
    let transport = InMemoryTransport::new(None, None);
    for i in 0..other_messages + dummy_messages {
        let message = if i < other_messages {
            std_class()
        } else {
            hello()
        };
        transport.send(Envelope::new(message, Vec::new())).unwrap();
    }
    let mut receivers: ServiceMap<dyn ReceiverInterface> = ServiceMap::default();
    receivers.set("async", Arc::new(transport));
    tester(Arc::new(receivers), &[])
}

#[test]
fn testListMessagesAppliesMaxAfterClassFilter() {
    let display = show(
        &mut create_in_memory_transport(10, 3),
        &[class_filter(), ("--max", Value::Int(2))],
    );

    assert_contains(&display, &format!("11   {DUMMY_MESSAGE}"));
    assert_contains(&display, &format!("12   {DUMMY_MESSAGE}"));
    assert_not_contains(&display, "13   ");
    assert_contains(&display, "Showing first 2 messages.");
}

#[test]
fn testListMessagesDoesNotReadTheReceiverWhenMaxSelectsNoMatchingMessage() {
    for max in [0, -1] {
        let receiver = Arc::new(MockReceiver::stub());

        let display = show(
            &mut tester_of(&receiver),
            &[class_filter(), ("--max", Value::Int(max))],
        );

        assert_eq!(0, receiver.alls().len());
        assert_contains(&display, "[OK] No pending messages were found.");
    }
}

#[test]
fn testMaxIsPassedToTheReceiverWithoutClassFilter() {
    // provideMaxWithoutClassFilter()
    let stats = [("--stats", Value::Bool(true))];
    for (options, max, expected) in [
        (&[][..], 2, "17   stdClass"),
        (&[][..], -1, "17   stdClass"),
        (&stats[..], 2, "stdClass   3"),
    ] {
        let receiver = Arc::new(MockReceiver::listing(
            [15, 16, 17]
                .map(|id| listed(std_class(), id, None))
                .to_vec(),
        ));
        let mut entries = vec![("--max", Value::Int(max))];
        entries.extend_from_slice(options);

        let display = show(&mut tester_of(&receiver), &entries);

        assert_eq!(vec![Some(max)], receiver.alls());
        assert_contains(&display, expected);
    }
}

/// Runs `--stats` with `$options`: what `all()` received, and the display.
fn stats(envelopes: Vec<Envelope>, options: &[(&str, Value)]) -> (Vec<Option<i64>>, String) {
    let receiver = Arc::new(MockReceiver::listing(envelopes));
    let mut entries = vec![("--stats", Value::Bool(true))];
    entries.extend_from_slice(options);
    let display = show(&mut tester_of(&receiver), &entries);

    (receiver.alls(), display)
}

#[test]
fn testStatsIgnoresDefaultMaxAndCountsAllMessages() {
    let envelope = listed(std_class(), 15, None);

    let (alls, display) = stats(vec![envelope.clone(), envelope.clone(), envelope], &[]);

    assert_eq!(vec![None], alls);
    assert_contains(&display, "stdClass   3");
}

#[test]
fn testStatsHonorsExplicitMax() {
    let (alls, display) = stats(
        vec![listed(std_class(), 15, None)],
        &[("--max", Value::Int(10))],
    );

    assert_eq!(vec![Some(10)], alls);
    assert_contains(&display, "stdClass   1");
}

#[test]
fn testStatsAppliesClassFilter() {
    let (alls, display) = stats(both(), &[class_filter()]);

    assert_eq!(vec![None], alls);
    assert_contains(&display, &format!("{DUMMY_MESSAGE}   1"));
    assert_not_contains(&display, "stdClass");
}

#[test]
fn testStatsAppliesMaxAfterClassFilter() {
    let display = show(
        &mut create_in_memory_transport(10, 3),
        &[
            ("--stats", Value::Bool(true)),
            class_filter(),
            ("--max", Value::Int(2)),
        ],
    );

    assert_contains(&display, &format!("{DUMMY_MESSAGE}   2"));
    assert_not_contains(&display, "stdClass");
}

/// Shows the message 15 of the `async` transport, `$envelope`.
fn show_message(envelope: Option<Envelope>, options: ExecuteOptions) -> Result<String, String> {
    let receiver = Arc::new(MockReceiver::finding(envelope));
    let mut tester = tester_of(&receiver);
    let result = tester.execute(
        input(&[("transport", Value::from("async")), ("id", Value::Int(15))]),
        options,
    );

    assert_called_with(&[Value::Int(15)], &receiver.finds());
    result
        .map(|_| tester.get_display(true).unwrap())
        .map_err(|e| e.message().to_owned())
}

#[test]
fn testShowMessage() {
    let display = show_message(Some(listed(hello(), 15, None)), ExecuteOptions::default()).unwrap();

    assert_contains(&display, "Message Details");
    assert_contains(&display, &format!("Class        {DUMMY_MESSAGE}"));
    assert_contains(&display, "Message Id   15");
    assert_contains(
        &display,
        "Re-run command with -vv to see more message details.",
    );
}

#[test]
fn testShowMessageDumpsTheMessageWhenVeryVerbose() {
    let display = show_message(
        Some(listed(hello(), 15, None)),
        ExecuteOptions {
            verbosity: Some(VERBOSITY_VERY_VERBOSE),
            ..ExecuteOptions::default()
        },
    )
    .unwrap();

    assert_contains(&display, "Message Details");
    assert_contains(&display, "-message: \"Hello\"");
}

#[test]
fn testThrowsWhenMessageIsNotFound() {
    assert_eq!(
        Err("The message \"15\" was not found.".to_owned()),
        show_message(None, ExecuteOptions::default())
    );
}

#[test]
fn testThrowsWhenTransportDoesNotExist() {
    let (_, message) = thrown_by(
        &mut tester(locator(&[]), &["async", "failed"]),
        &[("transport", Value::from("nope"))],
    );

    assert_eq!(
        "The \"nope\" transport does not exist. Valid transports are: async, failed.",
        message
    );
}

#[test]
fn testThrowsWhenReceiverIsNotListable() {
    let receiver = Arc::new(MockReceiver {
        listable: false,
        ..MockReceiver::stub()
    });

    let (_, message) = thrown_by(
        &mut tester_of(&receiver),
        &[("transport", Value::from("async"))],
    );

    assert_eq!(
        "The \"async\" transport does not support listing or showing specific messages.",
        message
    );
}

#[test]
fn testThrowsWhenNoTransportIsGiven() {
    let (_, message) = thrown_by(&mut tester(locator(&[]), &[]), &[]);

    assert_eq!("Please pass the name of the transport to inspect.", message);
}

/// What the command throws for a message id with `$option`.
fn id_combined_with(option: (&str, Value)) -> String {
    thrown_by(
        &mut tester(locator(&[]), &[]),
        &[
            ("transport", Value::from("async")),
            ("id", Value::Int(15)),
            option,
        ],
    )
    .1
}

const ID_AND_OPTIONS: &str =
    "You cannot specify a message id when using the \"--stats\" or \"--class-filter\" options.";

#[test]
fn testThrowsWhenIdIsCombinedWithStats() {
    assert_eq!(
        ID_AND_OPTIONS,
        id_combined_with(("--stats", Value::Bool(true)))
    );
}

#[test]
fn testThrowsWhenIdIsCombinedWithClassFilter() {
    assert_eq!(
        ID_AND_OPTIONS,
        id_combined_with(("--class-filter", Value::from("App\\Message\\SendEmail")))
    );
}

#[test]
fn testChooseTransportInteractively() {
    let receiver = Arc::new(MockReceiver::stub());
    let mut tester = tester(locator(&[("async", &receiver)]), &["async", "failed"]);
    tester.set_inputs(["0"]);
    tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap();

    assert_eq!(vec![Some(50)], receiver.alls());
    let display = tester.get_display(true).unwrap();
    assert_contains(&display, "Which transport do you want to inspect?");
    assert_contains(&display, "[OK] No pending messages were found.");
}

#[test]
fn testCompleteTransport() {
    let tester = CommandCompletionTester::new(
        ShowMessagesCommand::command(
            locator(&[]),
            vec!["async".to_owned(), "failed".to_owned()],
            None,
        )
        .unwrap(),
    );

    assert_eq!(
        ["async", "failed"],
        tester.complete(&[""]).unwrap().as_slice()
    );
}
