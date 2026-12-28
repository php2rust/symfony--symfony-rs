//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\NotificationTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `Notifier`
//! test case (`functional_app`); `NotificationController` and the
//! `MercureBundle` stand-in are in `functional_notifier`. PHP recorded the
//! events and the messages with symfony/messenger installed
//! (`data/functional/Notifier.json`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/NotificationTest.php
#![allow(non_snake_case)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_framework_bundle::test::notification_assertions::{
    assert_notification_is_not_queued, assert_notification_subject_contains,
    assert_notification_subject_not_contains, assert_notification_transport_is_equal,
    assert_notification_transport_is_not_equal,
};
use php2rs_rustfony_framework_bundle::test::web_test_assertions::assert_response_redirects;
use php2rs_rustfony_framework_bundle::test::web_test_case::SharedClient;
use serde_json::Value as Json;
use symfony_browser_kit::abstract_browser::RequestOptions;

use super::functional_app::{Case, data, with_test_case};
use super::functional_client::{client, follow_redirect, request};
use super::functional_notifier::notification_controller_program;

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\NotificationTest";

#[test]
fn testNotifierAssertion() {
    symfony_http_kernel::program::declare(notification_controller_program());
    with_test_case(CLASS, "testNotifierAssertion", |case| {
        let client = case
            .create_client(
                &php_array!["test_case" => "Notifier", "root_config" => "config.yml", "debug" => true],
                &PhpArray::new(),
            )
            .expect("createClient");
        client.with_mut(|browser| {
            browser
                .request("GET", "/send_notification", RequestOptions::default())
                .expect("request");
        });

        case.assert_notification_count(3, None, "")
            .expect("assertNotificationCount");
        let (first, second, third) = (0, 1, 2);
        let event = |index| {
            case.get_notifier_event(index, None)
                .expect("getNotifierEvent")
                .expect("an event")
        };
        assert_notification_is_not_queued(&event(first), "")
            .expect("assertNotificationIsNotQueued");
        assert_notification_is_not_queued(&event(second), "")
            .expect("assertNotificationIsNotQueued");

        let message = |index| {
            case.get_notifier_message(index, None)
                .expect("getNotifierMessage")
                .expect("a message")
        };
        let notification = message(first);
        assert_notification_subject_contains(&notification, "Hello World!", "")
            .expect("assertNotificationSubjectContains");
        assert_notification_subject_not_contains(&notification, "New urgent notification", "")
            .expect("assertNotificationSubjectNotContains");
        assert_notification_transport_is_equal(&notification, Some("slack"), "")
            .expect("assertNotificationTransportIsEqual");
        assert_notification_transport_is_not_equal(&notification, Some("mercure"), "")
            .expect("assertNotificationTransportIsNotEqual");

        let notification = message(second);
        assert_notification_subject_contains(&notification, "New urgent notification", "")
            .expect("assertNotificationSubjectContains");
        assert_notification_subject_not_contains(&notification, "Hello World!", "")
            .expect("assertNotificationSubjectNotContains");
        assert_notification_transport_is_equal(&notification, Some("mercure"), "")
            .expect("assertNotificationTransportIsEqual");
        assert_notification_transport_is_not_equal(&notification, Some("slack"), "")
            .expect("assertNotificationTransportIsNotEqual");

        let notification = message(third);
        assert_notification_subject_contains(&notification, "Hello World!", "")
            .expect("assertNotificationSubjectContains");
        assert_notification_transport_is_equal(&notification, None, "")
            .expect("assertNotificationTransportIsEqual");

        // What PHP recorded: the events' flags and the messages.
        let recorded =
            &data("Notifier").expect("recorded")["kernels"]["config.yml debug"]["notifier_runs"];
        let events = case.get_notifier_events(None).expect("getNotifierEvents");
        let seen: Vec<Json> = events
            .iter()
            .map(|e| {
                serde_json::json!({
                    "queued": e.is_queued(),
                    "message_class": php2rs_compatibility_tools::value::PhpObject::class(&**e.get_message()),
                })
            })
            .collect();
        assert_eq!(recorded["events"], Json::from(seen));
        let messages: Vec<Json> = case
            .get_notifier_messages(None)
            .expect("getNotifierMessages")
            .iter()
            .map(|m| {
                serde_json::json!({
                    "class": php2rs_compatibility_tools::value::PhpObject::class(&**m),
                    "subject": m.subject(),
                    "transport": m.transport(),
                })
            })
            .collect();
        assert_eq!(recorded["messages"], Json::from(messages));
    });
}

/// A test with the controller's program and a client.
fn with_client(name: &str, test: impl FnOnce(&Case, &SharedClient)) {
    symfony_http_kernel::program::declare(notification_controller_program());
    with_test_case(CLASS, name, |case| {
        let options =
            php_array!["test_case" => "Notifier", "root_config" => "config.yml", "debug" => true];
        test(case, &client(case, &options));
    });
}

/// `array_map(static fn (MessageInterface $message) =>
/// $message->getSubject(), $this->getNotifierMessages())`.
fn subjects(case: &Case) -> Vec<String> {
    case.get_notifier_messages(None)
        .expect("getNotifierMessages")
        .iter()
        .map(|message| message.subject())
        .collect()
}

fn assert_count(case: &Case, count: usize) {
    case.assert_notification_count(count, None, "")
        .expect("assertNotificationCount");
}

#[test]
fn testNotificationsSentBeforeARebootAreKept() {
    with_client("testSentAreKept", |case, client| {
        request(client, "GET", "/send_notification/Foo");
        assert_response_redirects(Some("/notification_sent"), None, "", None)
            .expect("assertResponseRedirects");
        follow_redirect(client);

        assert_count(case, 1);
        let message = case
            .get_notifier_message(0, None)
            .expect("getNotifierMessage")
            .expect("a message");
        assert_notification_subject_contains(&message, "Foo", "")
            .expect("assertNotificationSubjectContains");
    });
}

#[test]
fn testNotificationsSentBeforeARebootAreListedBeforeTheNewOnes() {
    with_client("testSentAreListed", |case, client| {
        request(client, "GET", "/send_notification/Foo");
        request(client, "GET", "/send_notification/Bar");

        assert_count(case, 2);
        assert_eq!(["Foo", "Bar"].as_slice(), subjects(case));
    });
}

#[test]
fn testNotificationsAreKeptWhenRebootIsDisabled() {
    with_client("testKeptWithoutReboot", |case, client| {
        client.with_mut(|browser| browser.client_mut().disable_reboot());
        request(client, "GET", "/send_notification/Foo");
        follow_redirect(client);
        request(client, "GET", "/send_notification/Bar");

        assert_count(case, 2);
        assert_eq!(["Foo", "Bar"].as_slice(), subjects(case));
    });
}
