//! Booted kernels whose container creates the services of `NotifierBundle`:
//! the notifier, its channels, and the transport factories and the request
//! parsers of the bridges.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_notifier::bundle::NotifierBundle;
use php2rs_rustfony_notifier::dependency_injection::{
    NOTIFIER_INTERFACE, TRANSPORT_FACTORY_INTERFACE, notifier_of,
};
use php2rs_rustfony_notifier::notification::Notification;
use symfony_bundle_test::{TestKernel, assert_instance_of, get, public_aliases, registry};
use symfony_dependency_injection::logger_object::NULL_LOGGER;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::request_stack_object::{CLASS as REQUEST_STACK, RequestStackObject};
use symfony_mailer::dependency_injection::{TRANSPORTS, TransportObject};
use symfony_mailer::transport::NullTransport;

use crate::notifier_bundle_test::classes;

const CHANNEL_INTERFACE: &str = "Symfony\\Component\\Notifier\\Channel\\ChannelInterface";
const CHATTER_INTERFACE: &str = "Symfony\\Component\\Notifier\\ChatterInterface";
const TEXTER_INTERFACE: &str = "Symfony\\Component\\Notifier\\TexterInterface";
const REQUEST_PARSER_INTERFACE: &str =
    "Symfony\\Component\\Webhook\\Client\\RequestParserInterface";

const CHANNELS: [&str; 6] = ["browser", "chat", "desktop", "email", "push", "sms"];
const FACTORIES: [&str; 10] = [
    "bluesky",
    "fake-chat",
    "fake-sms",
    "lox24",
    "null",
    "slack",
    "smsbox",
    "sweego",
    "twilio",
    "vonage",
];
const PARSERS: [&str; 5] = ["lox24", "smsbox", "sweego", "twilio", "vonage"];

#[test]
fn test_the_container_creates_the_services() {
    let registry = registry(|registry| {
        classes(registry);
        symfony_dependency_injection::logger_object::register_classes(registry);
        symfony_mailer::dependency_injection::register_classes(registry);
        symfony_dependency_injection::bundle_support::service::add_class(
            registry,
            REQUEST_STACK,
            &[],
            |_| Ok(RequestStackObject::value(RequestStack::default())),
        );
        symfony_dependency_injection::bundle_support::service::add_class(
            registry,
            "App\\MailerTransports",
            &[],
            |_| {
                Ok(TransportObject::value(
                    TRANSPORTS,
                    Arc::new(NullTransport::default()),
                ))
            },
        );
    });
    let kernel = TestKernel::new("App\\Kernel", &registry, || {
        [Arc::new(NotifierBundle::bundle()) as _]
    })
    .with_configuration(|container| {
        container.extension(
            "notifier",
            php_array![
                "chatter_transports" => php_array!["chat" => "null://null"],
                "texter_transports" => php_array!["text" => "null://null"],
                "channel_policy" => php_array!["low" => php_array!["chat"]],
                "admin_recipients" => php_array![php_array!["email" => "admin@example.org"]],
            ],
            false,
        )?;
        let services = container.services()?;
        services.set(Some("request_stack"), Some(REQUEST_STACK))?;
        services.set(Some("logger"), Some(NULL_LOGGER))?;
        services.set(Some("mailer.transports"), Some("App\\MailerTransports"))?;
        services
            .set(
                Some("mailer.envelope_listener"),
                Some("Symfony\\Component\\Mailer\\EventListener\\EnvelopeListener"),
            )?
            .args(php_array!["sender@example.org"])?;
        public_aliases(
            container,
            &[
                ("test.notifier", "notifier"),
                ("test.chatter", "chatter"),
                ("test.texter", "texter"),
            ],
        )?;
        let aliases = CHANNELS
            .map(|name| format!("notifier.channel.{name}"))
            .into_iter()
            .chain(FACTORIES.map(|name| format!("notifier.transport_factory.{name}")))
            .chain(PARSERS.map(|name| format!("notifier.webhook.request_parser.{name}")));
        for id in aliases {
            public_aliases(container, &[(&format!("test.{id}"), &id)])?;
        }
        Ok(())
    })
    .boot();

    let assert_services = |interface: &str, prefix: &str, names: &[&str]| {
        for name in names {
            assert_instance_of(interface, &get(&kernel, &format!("test.{prefix}{name}")));
        }
    };
    assert_services(NOTIFIER_INTERFACE, "", &["notifier"]);
    assert_services(CHATTER_INTERFACE, "", &["chatter"]);
    assert_services(TEXTER_INTERFACE, "", &["texter"]);
    assert_services(CHANNEL_INTERFACE, "notifier.channel.", &CHANNELS);
    assert_services(
        TRANSPORT_FACTORY_INTERFACE,
        "notifier.transport_factory.",
        &FACTORIES,
    );
    assert_services(
        REQUEST_PARSER_INTERFACE,
        "notifier.webhook.request_parser.",
        &PARSERS,
    );

    // the notifier sends through the chat channel of the policy
    let notifier = notifier_of(&get(&kernel, "test.notifier")).expect("a notifier");
    let notification = Arc::new(Notification::new("Hello", &[]));
    notification.importance("low");
    notifier.send(&(notification as _), &[]).unwrap();
}
