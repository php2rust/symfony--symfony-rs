//! Upstream: symfony/joli-notif-notifier Tests/JoliNotifTransportTest.php

use std::sync::Arc;

use php2rs_rustfony_joli_notif_notifier::jolinotif::DefaultNotifier;
use php2rs_rustfony_joli_notif_notifier::{JoliNotifOptions, JoliNotifTransport};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::messages::{chat, desktop, dummy};
use symfony_notifier::test::transport_test_case as test_case;

fn create_transport() -> JoliNotifTransport {
    JoliNotifTransport::new(Arc::new(DefaultNotifier::default()), None)
}

#[test]
fn testToString() {
    test_case::to_string("jolinotif://localhost", &create_transport());
}

#[test]
fn testSupportedMessages() {
    let options = JoliNotifOptions::default().set_icon_path("/path/to/notification/icon");
    let message = desktop(
        "Worker Status",
        "Task#2 has finished successfully",
        Some(Arc::new(options)),
    );
    test_case::supported_messages(&message, &create_transport());
}

#[rstest]
#[case::d0(chat("Hello!"))]
#[case::d1(dummy())]
fn testUnsupportedMessages(#[case] message: SharedMessage) {
    test_case::unsupported_messages(&message, &create_transport());
}

#[rstest]
#[case::d0(chat("Hello!"))]
#[case::d1(dummy())]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
) {
    test_case::unsupported_messages_throw(&message, &create_transport());
}

#[test]
fn testCanSetCustomHost() {
    test_case::can_set_custom_host(&create_transport());
}

#[test]
fn testCanSetCustomPort() {
    test_case::can_set_custom_port(&create_transport());
}

#[test]
fn testCanSetCustomHostAndPort() {
    test_case::can_set_custom_host_and_port(&create_transport());
}
