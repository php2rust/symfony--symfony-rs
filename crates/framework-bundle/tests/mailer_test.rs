//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\MailerTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `Mailer` test
//! case (`functional_app`); `EmailController` is in
//! `functional_email_controller`. PHP recorded the envelope and the
//! events with symfony/messenger installed (`data/functional/Mailer.json`):
//! The `FrameworkBundle` `FullStack` class is not declared, so the test takes
//! its queued branch, as upstream's own run does.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/MailerTest.php
#![allow(non_snake_case)]

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_framework_bundle::kernel_browser::KernelBrowserMethods as _;
use php2rs_rustfony_framework_bundle::test::mailer_assertions::{
    assert_email_address_contains, assert_email_address_not_contains,
    assert_email_attachment_count, assert_email_has_header, assert_email_header_not_same,
    assert_email_header_same, assert_email_html_body_contains, assert_email_html_body_not_contains,
    assert_email_is_not_queued, assert_email_is_queued, assert_email_subject_contains,
    assert_email_subject_not_contains, assert_email_text_body_contains,
    assert_email_text_body_not_contains,
};
use php2rs_rustfony_framework_bundle::test::web_test_assertions::assert_response_redirects;
use php2rs_rustfony_framework_bundle::test::web_test_case::SharedClient;
use serde_json::Value as Json;
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::logger_object::logger_of;
use symfony_event_dispatcher::dependency_injection::dispatcher_of;
use symfony_mailer::transport::abstract_transport::AbstractTransport;
use symfony_mailer::transport::transport_interface::TransportInterface;
use symfony_mailer::{EnvelopeRef, Mailer, MailerInterface, SentMessage, SharedMessage};
use symfony_mime::AnyMessage;
use symfony_mime::address::Address;
use symfony_mime::email::Email;
use symfony_mime::part::Body;

use super::functional_app::{Case, data, with_test_case};
use super::functional_client::{boot, client, follow_redirect, request};
use super::functional_email_controller::email_controller_program;

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\MailerTest";

/// What PHP recorded with the root config `key`.
/// The recipients and the sender that the test transport saw.
type Seen = (Vec<Address>, Address);

fn recorded(key: &str) -> &'static Json {
    &data("Mailer").expect("recorded")["kernels"][key]["mailer_runs"]
}

/// The test's anonymous `AbstractTransport`: `doSend()` calls
/// `on_do_send`.
struct TestTransport {
    base: AbstractTransport,
    on_do_send: Box<dyn Fn(&SentMessage) + Send + Sync>,
}

impl fmt::Display for TestTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("dummy://local")
    }
}

impl TransportInterface for TestTransport {
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> symfony_mailer::Result<Option<SentMessage>> {
        self.base
            .send(&self.to_string(), message, envelope, |sent| {
                (self.on_do_send)(sent);
                Ok(())
            })
    }
}

#[test]
fn testEnvelopeListener() {
    with_test_case(CLASS, "testEnvelopeListener", |case| {
        case.boot_kernel(&php_array!["test_case" => "Mailer"])
            .expect("bootKernel");

        // The envelope `onDoSend` saw: [recipients], sender.
        let seen: Arc<Mutex<Option<Seen>>> = Arc::new(Mutex::new(None));
        let on_do_send = {
            let seen = Arc::clone(&seen);
            move |message: &SentMessage| {
                let envelope = message.get_envelope().lock();
                *seen.lock().unwrap_or_else(PoisonError::into_inner) = Some((
                    envelope.get_recipients(),
                    envelope.get_sender().expect("getSender"),
                ));
            }
        };

        let (event_dispatcher, logger) = case
            .with_test_container(|container| {
                let dispatcher = container.get(
                    "Symfony\\Component\\EventDispatcher\\EventDispatcherInterface",
                    InvalidBehavior::Exception,
                )?;
                let logger = container.get("logger", InvalidBehavior::Exception)?;
                Ok((dispatcher, logger))
            })
            .expect("getContainer");
        let event_dispatcher = event_dispatcher
            .as_ref()
            .and_then(dispatcher_of)
            .expect("an event dispatcher");
        let logger = logger.as_ref().and_then(logger_of).expect("a logger");

        let test_transport = TestTransport {
            base: AbstractTransport::new(Some(event_dispatcher), Some(logger)),
            on_do_send: Box::new(on_do_send),
        };

        let mailer = Mailer::new(Arc::new(test_transport));

        let mut message = Email::new(None, None);
        message.subject("Test subject").expect("subject");
        message
            .text(Some(Body::from("Hello world")), "utf-8")
            .expect("text");
        message.from(["from@example.org"]).expect("from");
        message.to(["to@example.org"]).expect("to");

        mailer
            .send(&SharedMessage::from(message), None)
            .expect("send");

        let (recipients, sender) = seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .expect("doSend() was called");
        assert_eq!(
            vec![Address::new("redirected@example.org", "").expect("address")],
            recipients
        );
        assert_eq!(b"sender@example.org".as_slice(), sender.get_address());

        let recorded = recorded("config.yml");
        assert_eq!(
            recorded["recipients"],
            Json::from(
                recipients
                    .iter()
                    .map(
                        |a| String::from_utf8_lossy(&a.to_string().expect("toString")).into_owned()
                    )
                    .collect::<Vec<_>>()
            )
        );
        assert_eq!(
            recorded["sender"].as_str().map(str::as_bytes),
            Some(sender.to_string().expect("toString").as_slice())
        );
    });
}

#[test]
fn testMailerAssertions() {
    symfony_http_kernel::program::declare(email_controller_program());
    with_test_case(CLASS, "testMailerAssertions", |case| {
        let client = case
            .create_client(
                &php_array!["test_case" => "Mailer", "root_config" => "config.yml", "debug" => true],
                &PhpArray::new(),
            )
            .expect("createClient");
        client.with_mut(|browser| {
            browser
                .request("GET", "/send_email", RequestOptions::default())
                .expect("request");
        });

        case.assert_email_count(2, None, "")
            .expect("assertEmailCount");
        // `!class_exists(FullStack::class)`: FrameworkBundle is not the
        // full stack here (see the module documentation).
        case.assert_queued_email_count(2, None, "")
            .expect("assertQueuedEmailCount");
        let (first_sent, second_sent) = (1, 3);
        let event = |index| {
            case.get_mailer_event(index, None)
                .expect("getMailerEvent")
                .expect("an event")
        };
        assert_email_is_queued(&event(0), "").expect("assertEmailIsQueued");
        assert_email_is_queued(&event(2), "").expect("assertEmailIsQueued");
        assert_email_is_not_queued(&event(first_sent), "").expect("assertEmailIsNotQueued");
        assert_email_is_not_queued(&event(second_sent), "").expect("assertEmailIsNotQueued");

        // queued and sent emails are reported by two events but by a single message
        let message = |index| {
            case.get_mailer_message(index, None)
                .expect("getMailerMessage")
                .expect("a message")
        };
        let email = message(0);
        assert_email_has_header(&email, "To", "").expect("assertEmailHasHeader");
        assert_email_header_same(&email, "To", "fabien@symfony.com", "")
            .expect("assertEmailHeaderSame");
        assert_email_header_not_same(&email, "To", "helene@symfony.com", "")
            .expect("assertEmailHeaderNotSame");
        assert_email_text_body_contains(&email, "Bar", "").expect("assertEmailTextBodyContains");
        assert_email_text_body_not_contains(&email, "Foo", "")
            .expect("assertEmailTextBodyNotContains");
        assert_email_html_body_contains(&email, "Foo", "").expect("assertEmailHtmlBodyContains");
        assert_email_html_body_not_contains(&email, "Bar", "")
            .expect("assertEmailHtmlBodyNotContains");
        assert_email_attachment_count(&email, 1, "").expect("assertEmailAttachmentCount");
        assert_email_address_not_contains(&email, "To", "thomas@symfony.com", "")
            .expect("assertEmailAddressNotContains");

        let email = message(1);
        assert_email_subject_contains(&email, "Foo", "").expect("assertEmailSubjectContains");
        assert_email_subject_not_contains(&email, "Bar", "")
            .expect("assertEmailSubjectNotContains");
        assert_email_address_contains(&email, "To", "fabien@symfony.com", "")
            .expect("assertEmailAddressContains");
        assert_email_address_contains(&email, "To", "thomas@symfony.com", "")
            .expect("assertEmailAddressContains");
        assert_email_address_contains(&email, "Reply-To", "me@symfony.com", "")
            .expect("assertEmailAddressContains");
        assert_email_address_not_contains(&email, "To", "helene@symfony.com", "")
            .expect("assertEmailAddressNotContains");
        assert_email_address_not_contains(&email, "Reply-To", "helene@symfony.com", "")
            .expect("assertEmailAddressNotContains");

        // What PHP recorded: the events' transports and flags.
        let recorded = recorded("config.yml debug");
        let events = case.get_mailer_events(None).expect("getMailerEvents");
        let flags: Vec<Json> = events
            .iter()
            .map(|e| {
                Json::from(vec![
                    Json::from(e.is_queued()),
                    Json::from(e.get_transport()),
                ])
            })
            .collect();
        let expected: Vec<Json> = recorded["events"]
            .as_array()
            .expect("events")
            .iter()
            .map(|e| Json::from(vec![e["queued"].clone(), e["transport"].clone()]))
            .collect();
        assert_eq!(expected, flags);
        assert_eq!(
            recorded["messages"].as_array().map(Vec::len),
            Some(
                case.get_mailer_messages(None)
                    .expect("getMailerMessages")
                    .len()
            )
        );
    });
}

/// `['test_case' => 'Mailer', 'root_config' => 'config.yml', 'debug' =>
/// true]`.
fn debug_options() -> PhpArray {
    php_array!["test_case" => "Mailer", "root_config" => "config.yml", "debug" => true]
}

/// A test with the controller's program and a client.
fn with_client(name: &str, test: impl FnOnce(&Case, &SharedClient)) {
    symfony_http_kernel::program::declare(email_controller_program());
    with_test_case(CLASS, name, |case| {
        test(case, &client(case, &debug_options()));
    });
}

/// `array_map(static fn (Email $email) => $email->getSubject(),
/// $this->getMailerMessages())`.
fn subjects(case: &Case) -> Vec<String> {
    case.get_mailer_messages(None)
        .expect("getMailerMessages")
        .iter()
        .map(|message| {
            let AnyMessage::Email(email) = &*message.lock() else {
                panic!("an Email expected");
            };
            let subject = email.get_subject().unwrap_or_default();
            String::from_utf8_lossy(&subject).into_owned()
        })
        .collect()
}

fn assert_count(case: &Case, count: i64) {
    case.assert_email_count(count, None, "")
        .expect("assertEmailCount");
}

#[test]
fn testEmailsSentBeforeARebootAreKept() {
    with_client("testSentAreKept", |case, client| {
        request(client, "GET", "/send_email/Foo");
        assert_response_redirects(Some("/email_sent"), None, "", None)
            .expect("assertResponseRedirects");
        follow_redirect(client);

        assert_count(case, 1);
        case.assert_queued_email_count(1, None, "")
            .expect("assertQueuedEmailCount");
        let message = case
            .get_mailer_message(0, None)
            .expect("getMailerMessage")
            .expect("a message");
        assert_email_subject_contains(&message, "Foo", "").expect("assertEmailSubjectContains");
    });
}

#[test]
fn testEmailsSentBeforeARebootAreListedBeforeTheNewOnes() {
    with_client("testSentAreListed", |case, client| {
        request(client, "GET", "/send_email/Foo");
        request(client, "GET", "/send_email/Bar");

        assert_count(case, 2);
        assert_eq!(["Foo", "Bar"].as_slice(), subjects(case));
    });
}

#[test]
fn testEmailsAreKeptWhenRebootIsDisabled() {
    with_client("testKeptWithoutReboot", |case, client| {
        client.with_mut(|browser| browser.client_mut().disable_reboot());
        request(client, "GET", "/send_email/Foo");
        follow_redirect(client);
        request(client, "GET", "/send_email/Bar");

        assert_count(case, 2);
        assert_eq!(["Foo", "Bar"].as_slice(), subjects(case));
    });
}

#[test]
fn testKeptEmailsDoNotOutliveTheKernel() {
    with_client("testKeptDoNotOutlive", |case, client| {
        request(client, "GET", "/send_email/Foo");
        follow_redirect(client);
        case.ensure_kernel_shutdown().expect("ensureKernelShutdown");
        boot(case, &debug_options());

        assert_count(case, 0);
    });
}

#[rstest::rstest]
#[case::no_reboot(false)]
#[case::reboot(true)]
fn testEmailsAreKeptWhenTheKernelBootsBetweenRequests(#[case] reboot: bool) {
    with_client("testKeptWhenBooted", |case, client| {
        if !reboot {
            client.with_mut(|browser| browser.client_mut().disable_reboot());
        }

        let mut expected = Vec::new();
        for subject in ["Foo", "Bar", "Baz"] {
            request(client, "GET", &format!("/send_email/{subject}"));
            expected.push(subject);
            assert_eq!(expected, subjects(case));

            let kernel = client.with_mut(|browser| browser.get_kernel());
            kernel.boot().expect("boot");
            kernel.boot().expect("boot");

            assert_eq!(expected, subjects(case));
        }

        follow_redirect(client);

        assert_count(case, 3);
        assert_eq!(expected, subjects(case));
    });
}
