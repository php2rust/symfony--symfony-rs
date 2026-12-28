//! Port of Tests/NotifierBundleTest.php.
//!
//! Upstream's `testEveryBridgeHasItsTransportFactoryRegistered` lists the
//! directories of the bridges of a full checkout; here the test reads the
//! crates of the workspace.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Tests/NotifierBundleTest.php

use std::path::Path;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_notifier::bundle::NotifierBundle;
use php2rs_rustfony_notifier::dependency_injection::{
    CHATTER_INTERFACE, NOTIFIER_INTERFACE, RemoveMissingDependenciesPass, TEXTER_INTERFACE,
    TRANSPORT_FACTORY_INTERFACE, register_classes,
};
use php2rs_rustfony_notifier::notifier::ADMIN_RECIPIENTS_PROVIDER_INTERFACE;
use rstest::rstest;
use symfony_bundle_test::{
    assert_equals, container, load as load_extension, reference_id, registry,
};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::compiler::{
    AutowirePass, CompilerPassInterface as _,
    RemoveMissingDependenciesPass as ContainerRemoveMissingDependenciesPass,
};
use symfony_dependency_injection::{ContainerBuilder, Definition, InvalidBehavior, Reference};

const HEADERS: &str = "Symfony\\Component\\Mime\\Header\\Headers";
const TWILIO_REQUEST_PARSER: &str =
    "Symfony\\Component\\Notifier\\Bridge\\Twilio\\Webhook\\TwilioRequestParser";
const REQUEST_PARSER_INTERFACE: &str =
    "Symfony\\Component\\Webhook\\Client\\RequestParserInterface";
const NOTIFIER_WEBHOOK_CONSUMER: &str =
    "Symfony\\Component\\Notifier\\Tests\\NotifierWebhookConsumer";
const NOTIFIER_ADMIN_RECIPIENTS_CONSUMER: &str =
    "Symfony\\Component\\Notifier\\Tests\\NotifierAdminRecipientsConsumer";

/// `self::TRANSPORTS`.
fn transports() -> PhpArray {
    php_array![
        "notification_on_failed_messages" => true,
        "chatter_transports" => php_array!["slack" => "null"],
        "texter_transports" => php_array!["twilio" => "null"],
        "channel_policy" => php_array![
            "low" => php_array!["slack"],
            "high" => php_array!["slack", "twilio"],
        ],
        "admin_recipients" => php_array![
            php_array!["email" => "test@test.de", "phone" => "+490815"],
        ],
    ]
}

/// The installed classes: the component's, those of some bridges and the
/// Webhook component's controller.
pub(crate) fn classes(registry: &mut ClassRegistry) {
    register_classes(registry);
    symfony_bluesky_notifier::dependency_injection::register_classes(registry);
    symfony_fake_chat_notifier::dependency_injection::register_classes(registry);
    symfony_fake_sms_notifier::dependency_injection::register_classes(registry);
    symfony_lox24_notifier::dependency_injection::register_classes(registry);
    symfony_slack_notifier::dependency_injection::register_classes(registry);
    symfony_smsbox_notifier::dependency_injection::register_classes(registry);
    symfony_sweego_notifier::dependency_injection::register_classes(registry);
    symfony_twilio_notifier::dependency_injection::register_classes(registry);
    symfony_vonage_notifier::dependency_injection::register_classes(registry);
    registry.add_class(ClassMetadata::class(
        "Symfony\\Component\\Webhook\\Controller\\WebhookController",
    ));
    let mut target = ParameterMetadata::new("parser", Some(REQUEST_PARSER_INTERFACE));
    target.attributes = vec![AttributeMetadata {
        class: symfony_dependency_injection::attribute::TARGET.to_owned(),
        arguments: php_array!["notifier.twilio"],
    }];
    let consumer = |class, parameters| {
        ClassMetadata::class(class)
            .with_method(MethodMetadata::public("__construct").with_parameters(parameters))
    };
    registry.add_class(consumer(NOTIFIER_WEBHOOK_CONSUMER, vec![target]));
    registry.add_class(consumer(
        NOTIFIER_ADMIN_RECIPIENTS_CONSUMER,
        vec![
            ParameterMetadata::new("notifier", Some(NOTIFIER_INTERFACE)),
            ParameterMetadata::new("adminRecipients", Some(ADMIN_RECIPIENTS_PROVIDER_INTERFACE)),
        ],
    ));
}

/// The container that the bundle's extension loaded.
fn loaded(
    config: PhpArray,
    debug: bool,
    classes: impl FnOnce(&mut ClassRegistry),
) -> ContainerBuilder {
    let container = container(
        &registry(classes),
        &php_array!["kernel.debug" => debug, "kernel.bundles" => PhpArray::new()],
    )
    .unwrap();
    load_extension(
        &NotifierBundle::bundle(),
        &[Value::Array(config)],
        container,
    )
    .unwrap_or_else(|e| panic!("load(): {}: {}", e.class(), e.message()))
}

/// `load($config, $neighbours, $debug)`.
fn load_with(config: PhpArray, neighbours: &[&str], debug: bool) -> ContainerBuilder {
    let mut container = loaded(config, debug, classes);

    if neighbours.contains(&"mailer") {
        container
            .register("mailer.envelope_listener", None)
            .unwrap()
            .set_arguments(php_array!["sender@example.org"]);
    }

    if neighbours.contains(&"messenger") {
        container.register("app.message_bus", None).unwrap();
        let _ = container
            .set_alias("messenger.default_bus", "app.message_bus")
            .unwrap();
    }

    for (id, name) in [("profiler", "profiler"), ("test.client", "test")] {
        if neighbours.contains(&name) {
            container.register(id, None).unwrap();
        }
    }

    ContainerRemoveMissingDependenciesPass
        .process(&mut container)
        .unwrap();
    RemoveMissingDependenciesPass::new()
        .process(&mut container)
        .unwrap();

    container
}

/// `load($config, $neighbours)`.
fn load(config: PhpArray, neighbours: &[&str]) -> ContainerBuilder {
    load_with(config, neighbours, false)
}

/// `$container->getDefinition($id)->getArgument($index)`.
#[track_caller]
fn argument(container: &ContainerBuilder, id: &str, index: i64) -> Value {
    container
        .get_definition(id)
        .unwrap()
        .argument(index)
        .unwrap_or_else(|e| panic!("{id}: {}", e.message()))
}

#[test]
fn testTheChannelsAndTransportsAreRegistered() {
    let container = load(transports(), &["mailer", "messenger"]);

    for id in [
        "notifier",
        "chatter",
        "texter",
        "notifier.channel.chat",
        "notifier.channel.email",
        "notifier.channel.sms",
        "notifier.channel_policy",
    ] {
        assert!(container.has_definition(id), "{id}");
    }
    assert!(
        container
            .get_definition("notifier.failed_message_listener")
            .unwrap()
            .has_tag("kernel.event_subscriber")
    );
}

#[test]
fn testTheEmailChannelIsWiredWithTheMailerEnvelopeSender() {
    let container = load(transports(), &["mailer", "messenger"]);

    assert_eq!(
        Value::from("sender@example.org"),
        argument(&container, "notifier.channel.email", 2)
    );
}

#[rstest]
#[case::from_header(None, php_array![
    "From" => php_array!["Conferences <noreply@conferences.example>"],
], Some("Conferences <noreply@conferences.example>"))]
#[case::header_name_is_case_insensitive(None, php_array![
    "X-Foo" => "bar",
    "from" => php_array!["noreply@conferences.example"],
], Some("noreply@conferences.example"))]
#[case::envelope_sender_wins(Some("sender@example.org"), php_array!["From" => php_array!["noreply@conferences.example"]], Some("sender@example.org"))]
#[case::several_from_addresses(None, php_array![
    "From" => php_array!["a@conferences.example", "b@conferences.example"],
], None)]
#[case::no_from_header(None, php_array!["X-Foo" => "bar"], None)]
#[case::no_headers(None, PhpArray::new(), None)]
fn testTheEmailChannelFallsBackToTheFromHeaderOfTheMailer(
    #[case] envelope_sender: Option<&str>,
    #[case] headers: PhpArray,
    #[case] expected_sender: Option<&str>,
) {
    let nullable = |sender: Option<&str>| sender.map_or(Value::Null, Value::from);
    let mut container = loaded(transports(), false, classes);
    container
        .register("mailer.envelope_listener", None)
        .unwrap()
        .set_arguments(php_array![nullable(envelope_sender)]);

    if !headers.is_empty() {
        let definition = Definition::new(Some(HEADERS), PhpArray::new());
        for (name, value) in headers.iter() {
            definition
                .add_method_call(
                    "addHeader",
                    php_array![name.to_value(), value.clone()],
                    false,
                )
                .unwrap();
        }
        container
            .register("mailer.message_listener", None)
            .unwrap()
            .set_arguments(php_array![definition]);
    }

    RemoveMissingDependenciesPass::new()
        .process(&mut container)
        .unwrap();

    assert_eq!(
        nullable(expected_sender),
        argument(&container, "notifier.channel.email", 2)
    );
}

#[test]
fn testTheEmailChannelIsDroppedWithoutAMailer() {
    let container = load(transports(), &["messenger"]);

    assert!(!container.has_definition("notifier.channel.email"));
}

#[test]
fn testTheFailedMessageListenerStaysUnsubscribedWithoutAMessageBus() {
    let container = load(transports(), &["mailer"]);

    assert!(
        !container
            .get_definition("notifier.failed_message_listener")
            .unwrap()
            .has_tag("kernel.event_subscriber")
    );
}

#[test]
fn testTheChannelsDropTheirTransportWhenABusIsRegistered() {
    let container = load(transports(), &["mailer", "messenger"]);

    for channel in [
        "notifier.channel.chat",
        "notifier.channel.email",
        "notifier.channel.sms",
    ] {
        assert_eq!(Value::Null, argument(&container, channel, 0), "{channel}");
    }
}

#[test]
fn testTheChannelsKeepTheirTransportWithoutABus() {
    let container = load(transports(), &["mailer"]);

    assert_ne!(
        Value::Null,
        argument(&container, "notifier.channel.chat", 0)
    );
}

#[test]
fn testNamesWithDashesAreNotNormalized() {
    let container = load(
        php_array![
            "chatter_transports" => php_array!["my-chatter" => "null"],
            "texter_transports" => php_array!["my-texter" => "null"],
            "channel_policy" => php_array!["very-high" => php_array!["chat"]],
        ],
        &[],
    );

    for (id, name) in [
        ("chatter.transports", "my-chatter"),
        ("texter.transports", "my-texter"),
        ("notifier.channel_policy", "very-high"),
    ] {
        let value = argument(&container, id, 0);
        let names = value.as_array().expect("an array").keys();
        assert!(names.eq([&Key::from(name)]), "{id}");
    }
}

#[test]
fn testNoTransportsLeavesTheChatterAndTexterUnregistered() {
    let container = load(PhpArray::new(), &[]);

    assert!(container.has_definition("notifier"));
    assert!(!container.has_definition("chatter"));
    assert!(!container.has_alias(CHATTER_INTERFACE));
    assert!(!container.has_definition("texter"));
    assert!(!container.has_alias(TEXTER_INTERFACE));
}

#[test]
fn testADisabledMessageBusLeavesTheChannelsWithoutOne() {
    let mut config = transports();
    config.union(&php_array!["message_bus" => false]);
    let container = load(config, &["mailer", "messenger"]);

    for id in [
        "chatter",
        "texter",
        "notifier.channel.chat",
        "notifier.channel.email",
        "notifier.channel.sms",
    ] {
        assert_eq!(Value::Null, argument(&container, id, 1), "{id}");
    }

    for channel in ["chat", "email", "sms", "push", "desktop"] {
        let id = format!("notifier.channel.{channel}");
        assert_ne!(Value::Null, argument(&container, &id, 0), "{id}");
    }
}

#[test]
fn testASpecificMessageBusIsInjectedInTheChannels() {
    let mut config = transports();
    config.union(&php_array!["message_bus" => "app.another_bus"]);
    let container = load(config, &["mailer", "messenger"]);

    let bus = Value::from(Reference::new("app.another_bus"));
    for id in [
        "chatter",
        "texter",
        "notifier.channel.chat",
        "notifier.channel.email",
        "notifier.channel.sms",
    ] {
        assert_equals(&bus, &argument(&container, id, 1), id);
    }
}

#[test]
fn testEveryBridgeHasItsTransportFactoryRegistered() {
    // `Bridge/`: the crates `<bridge>-notifier` of the workspace
    let crates = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the directory of the crates");
    let mut bridges = Vec::new();
    for entry in std::fs::read_dir(crates).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().into_owned();
        let Some(bridge) = name.strip_suffix("-notifier") else {
            continue;
        };
        let source = crates.join(&name).join("src/dependency_injection.rs");
        let source = std::fs::read_to_string(source)
            .unwrap_or_else(|e| panic!("{name} has no dependency_injection.rs: {e}"));
        let factory = source
            .split('"')
            .find(|text| text.ends_with("TransportFactory"))
            .unwrap_or_else(|| panic!("{name} has no transport factory"))
            .replace("\\\\", "\\");
        bridges.push((bridge.to_owned(), factory));
    }
    assert_ne!(0, bridges.len());

    let factories = bridges.iter().map(|(_, factory)| factory.clone());
    let container = loaded(transports(), false, |registry| {
        register_classes(registry);
        for factory in factories {
            registry.add_class(
                ClassMetadata::class(&factory).with_interfaces(&[TRANSPORT_FACTORY_INTERFACE]),
            );
        }
    });

    for (bridge, factory) in &bridges {
        let service = format!("notifier.transport_factory.{bridge}");
        assert!(
            container.has_definition(&service),
            "Did you forget to add the \"{bridge}\" transport factory to `CLASS_TO_SERVICES`?"
        );
        assert_eq!(
            Some(factory.as_str()),
            container
                .get_definition(&service)
                .unwrap()
                .class()
                .as_deref()
        );
    }
}

#[test]
fn testTheNotificationLoggerListenerIsResettable() {
    let container = load(transports(), &["mailer", "messenger", "test"]);

    // Otherwise a worker keeps every notification it ever sent, and the
    // collector reports the ones from previous messages.
    assert_eq!(
        php_array![php_array!["method" => "reset"]],
        container
            .get_definition("notifier.notification_logger_listener")
            .unwrap()
            .tag("kernel.reset")
    );
}

// Nothing consumes the retained notifications, so the listener is dropped.
#[rstest]
#[case::neither_profiler_nor_test(&[], false, false)]
// The profiler consumes them, but only while it is collecting.
#[case::profiler_only(&["profiler"], true, true)]
// The assertions read the listener directly, so it must always collect.
#[case::test_only(&["test"], true, false)]
#[case::profiler_and_test(&["profiler", "test"], true, false)]
fn testTheNotificationLoggerListenerIsRegisteredOnlyForItsConsumers(
    #[case] neighbours: &[&str],
    #[case] expected_registered: bool,
    #[case] expected_gated: bool,
) {
    let container = load(
        transports(),
        &[&["mailer", "messenger"], neighbours].concat(),
    );

    let id = "notifier.notification_logger_listener";
    assert_eq!(expected_registered, container.has_definition(id));

    if !expected_registered {
        return;
    }

    let expected = if expected_gated {
        php_array![Reference::with_behavior(
            "profiler.is_disabled_state_checker",
            InvalidBehavior::Null
        )]
    } else {
        PhpArray::new()
    };
    assert_equals(
        &expected.into(),
        &container.get_definition(id).unwrap().arguments().into(),
        id,
    );
}

#[test]
fn testTheWebhookRequestParsersAreAutowiredByTarget() {
    let mut container = load(PhpArray::new(), &[]);
    container
        .register("test.consumer", Some(NOTIFIER_WEBHOOK_CONSUMER))
        .unwrap()
        .set_autowired(true);

    AutowirePass::new(true).process(&mut container).unwrap();

    let parser = reference_id(&argument(&container, "test.consumer", 0));
    assert_eq!(
        Some(TWILIO_REQUEST_PARSER),
        container
            .find_definition(&parser)
            .unwrap()
            .class()
            .as_deref()
    );
    assert!(
        container
            .get_alias(TWILIO_REQUEST_PARSER)
            .unwrap()
            .is_deprecated()
    );
}

#[test]
fn testTheWebhookRequestParsersAreGivenTheClock() {
    let container = load(PhpArray::new(), &[]);
    let clock = Value::from(Reference::with_behavior("clock", InvalidBehavior::Null));

    for provider in ["sweego", "vonage"] {
        let id = format!("notifier.webhook.request_parser.{provider}");
        assert_equals(&clock, &argument(&container, &id, 0), provider);
    }
}

#[test]
fn testTheAdminRecipientsProviderIsAutowiredToTheNotifier() {
    let mut container = load(transports(), &[]);
    container
        .register("test.consumer", Some(NOTIFIER_ADMIN_RECIPIENTS_CONSUMER))
        .unwrap()
        .set_autowired(true);

    AutowirePass::new(true).process(&mut container).unwrap();

    let expected = container.get_definition("notifier").unwrap().to_value();
    for index in [0, 1] {
        let id = reference_id(&argument(&container, "test.consumer", index));
        assert_eq!(expected, container.find_definition(&id).unwrap().to_value());
    }
}

#[rstest]
#[case(false)]
#[case(true)]
fn testTheDataCollectorIsDroppedWithoutAProfiler(#[case] debug: bool) {
    let neighbours = ["mailer", "messenger", "profiler"];
    assert!(
        !load_with(transports(), &neighbours[..2], debug).has_definition("notifier.data_collector")
    );
    assert!(load_with(transports(), &neighbours, debug).has_definition("notifier.data_collector"));
}
