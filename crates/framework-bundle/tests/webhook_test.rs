//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\WebhookTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `Webhook` test
//! case (`functional_app`); `WebhookSenderController` is in
//! `functional_controllers`. The clock is one for all the threads: each
//! test here holds it (`ClockSensitiveTrait::before_test()`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/WebhookTest.php
#![allow(non_snake_case)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_framework_bundle::kernel_browser::KernelBrowserMethods as _;
use php2rs_rustfony_framework_bundle::test::web_test_assertions::{
    assert_response_redirects, assert_response_status_code_same,
};
use php2rs_rustfony_framework_bundle::test::web_test_case::SharedClient;
use symfony_clock::test::ClockSensitiveTrait;
use symfony_remote_event::messenger::ConsumeRemoteEventMessage;

use super::functional_app::{Case, with_test_case};
use super::functional_client::{
    assertion_failure, boot, client, client_of, follow_redirect, request,
};
use super::functional_controllers::{configure_container_program, webhook_sender_program};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\WebhookTest";

const URL: &str = "https://example.com/webhook";

fn with_webhook(name: &str, test: impl FnOnce(&Case)) {
    let _clock = ClockSensitiveTrait::before_test();
    symfony_http_kernel::program::declare(webhook_sender_program());
    with_test_case(CLASS, name, test);
}

/// `$client->sendWebhook('payments', 'payment.succeeded', $payload,
/// $secret)`.
fn send(
    client: &SharedClient,
    payload: PhpArray,
    secret: Option<&str>,
) -> Result<(), symfony_browser_kit::Error> {
    client
        .with_mut(|browser| browser.send_webhook("payments", "payment.succeeded", payload, secret))
        .map(drop)
}

fn assert_status(status: i64) {
    assert_response_status_code_same(status, "", None).expect("assertResponseStatusCodeSame");
}

#[test]
fn testIncomingWebhooksAreSignedAsTheirRoutingEntryExpects() {
    with_webhook("testIncomingAreSigned", |case| {
        let client = client_of(case, "Webhook");
        send(&client, php_array!["amount" => 42], None).expect("sendWebhook");

        assert_status(202);
        let path = client.with_mut(|browser| {
            let request = browser.get_request().expect("getRequest").clone();
            request.with_mut(|request| request.get_path_info().expect("getPathInfo"))
        });
        assert_eq!("/webhook/payments", path.to_string_lossy());
        case.assert_queued_message_count(1, "async", Some(ConsumeRemoteEventMessage::CLASS), "")
            .expect("assertQueuedMessageCount");

        let queued = case
            .get_queued_messages("async")
            .expect("getQueuedMessages");
        let message = queued[0]
            .get_message()
            .downcast_ref::<ConsumeRemoteEventMessage>()
            .expect("ConsumeRemoteEventMessage");
        assert_eq!("payments", message.get_type());
        assert_eq!("payment.succeeded", message.get_event().get_name());
        assert_eq!(
            &php_array!["amount" => 42, "type" => "payment.succeeded"],
            message.get_event().get_payload()
        );
    });
}

#[test]
fn testIncomingWebhooksSignedWithAnotherSecretAreRejected() {
    with_webhook("testIncomingAreRejected", |case| {
        let client = client_of(case, "Webhook");
        let secret = format!(
            "whsec_{}",
            php2rs_compatibility_tools::value::base64::encode(b"not the secret")
        );
        send(&client, php_array!["amount" => 42], Some(&secret)).expect("sendWebhook");

        assert_status(406);
        case.assert_queued_message_count(0, "async", None, "")
            .expect("assertQueuedMessageCount");
    });
}

#[test]
fn testIncomingWebhooksAreTimestampedByTheClock() {
    with_webhook("testIncomingAreTimestamped", |case| {
        let client = client_of(case, "Webhook");
        let clock = ClockSensitiveTrait::mock_time("2026-10-11 12:00:00").expect("mockTime");
        send(&client, PhpArray::new(), None).expect("sendWebhook");

        assert_status(202);
        let timestamp = client.with_mut(|browser| {
            browser
                .get_request()
                .expect("getRequest")
                .with(|request| request.headers().get("Webhook-Timestamp", None))
        });
        assert_eq!(
            Some(clock.now().get_timestamp().to_string()),
            timestamp.map(|t| t.to_string_lossy().into_owned())
        );

        ClockSensitiveTrait::mock_time("+1 hour").expect("mockTime");
        client
            .with_mut(symfony_browser_kit::abstract_browser::AbstractBrowser::reload)
            .expect("reload");

        assert_status(406);
    });
}

#[test]
fn testSendWebhookRequiresTheWebhookComponent() {
    with_webhook("testSendRequiresTheComponent", |case| {
        let client = client(
            case,
            &php_array!["test_case" => "Webhook", "root_config" => "disabled.yml"],
        );
        let error = send(&client, PhpArray::new(), None).expect_err("LogicException");
        assert!(
            error.to_string().contains("\"Symfony\\Bundle\\FrameworkBundle\\KernelBrowser::sendWebhook\" requires the Webhook component to be enabled. Try running \"composer require symfony/webhook\"."),
            "{error}"
        );
    });
}

#[test]
fn testSendWebhookRequiresTheWebhookRoutes() {
    with_webhook("testSendRequiresTheRoutes", |case| {
        symfony_http_kernel::program::declare(configure_container_program());
        let client = client_of(case, "ConfigureContainer");
        let error = send(&client, PhpArray::new(), None).expect_err("LogicException");
        assert!(
            error.to_string().contains("\"Symfony\\Bundle\\FrameworkBundle\\KernelBrowser::sendWebhook\" requires the \"_webhook_controller\" route. Did you forget to import \"@FrameworkBundle/Resources/config/routing/webhook.php"),
            "{error}"
        );
    });
}

#[test]
fn testSentWebhooksCanBeAsserted() {
    with_webhook("testSentCanBeAsserted", |case| {
        let client = client_of(case, "Webhook");
        request(&client, "GET", "/webhook-sender/send/order.paid");

        let count = |count, url| {
            case.assert_webhook_count(count, url, "")
                .expect("assertWebhookCount");
        };
        count(1, None);
        count(1, Some(URL));
        count(0, Some("https://example.org/webhook"));
        let sent = |event, payload: Option<&PhpArray>| {
            case.assert_webhook_sent(URL, event, payload, "")
                .expect("assertWebhookSent");
        };
        sent(None, None);
        sent(Some("order.paid"), None);
        sent(Some("order.paid"), Some(&php_array!["order" => 42]));
        let not_sent = |url, event, payload: Option<&PhpArray>| {
            case.assert_webhook_not_sent(url, event, payload, "")
                .expect("assertWebhookNotSent");
        };
        not_sent("https://example.org/webhook", None, None);
        not_sent(URL, Some("order.refunded"), None);
        not_sent(URL, Some("order.paid"), Some(&php_array!["order" => 43]));

        let webhooks = case.get_sent_webhooks(None).expect("getSentWebhooks");
        assert_eq!(1, webhooks.len());
        assert_eq!("order-42", webhooks[0].get_event().get_id());
    });
}

#[test]
fn testAssertWebhookSentListsTheWebhooksSentToTheUrl() {
    with_webhook("testAssertListsTheSent", |case| {
        let client = client_of(case, "Webhook");
        request(&client, "GET", "/webhook-sender/send/order.paid");

        let failure =
            assertion_failure(case.assert_webhook_sent(URL, Some("order.refunded"), None, ""));
        assert!(
            failure.contains("Failed asserting that a webhook with event \"order.refunded\" was sent to \"https://example.com/webhook\". Webhooks sent to this URL: \"order.paid\" with payload {\"order\":42}."),
            "{failure}"
        );
    });
}

#[test]
fn testWebhookAssertionsRequireTheWebhookComponent() {
    with_webhook("testAssertionsRequireTheComponent", |case| {
        boot(
            case,
            &php_array!["test_case" => "Webhook", "root_config" => "disabled.yml"],
        );
        assert_eq!(
            "The Webhook component must be enabled with an HTTP client to make webhook assertions. Did you forget to require symfony/webhook or symfony/http-client?",
            assertion_failure(case.assert_webhook_count(0, None, ""))
        );
    });
}

#[test]
fn testWebhooksSentBeforeARebootAreKept() {
    with_webhook("testSentAreKept", |case| {
        let client = client_of(case, "Webhook");
        request(&client, "GET", "/webhook-sender/send/order.paid");
        assert_response_redirects(Some("/webhook-sender/sent"), None, "", None)
            .expect("assertResponseRedirects");
        follow_redirect(&client);
        request(&client, "GET", "/webhook-sender/send/order.refunded");

        let webhooks = case.get_sent_webhooks(None).expect("getSentWebhooks");
        let names: Vec<&str> = webhooks
            .iter()
            .map(|webhook| webhook.get_event().get_name())
            .collect();
        assert_eq!(["order.paid", "order.refunded"].as_slice(), names);
    });
}

#[test]
fn testWebhooksSentByAWorkerAreSeen() {
    with_webhook("testSentByAWorker", |case| {
        let client = client_of(case, "Webhook");
        request(&client, "GET", "/webhook-sender/dispatch/order.paid");

        case.assert_webhook_count(0, None, "")
            .expect("assertWebhookCount");

        case.consume_queued_messages(Some("async"), None)
            .expect("consumeQueuedMessages");

        case.assert_webhook_sent(
            URL,
            Some("order.paid"),
            Some(&php_array!["order" => 42]),
            "",
        )
        .expect("assertWebhookSent");
    });
}
