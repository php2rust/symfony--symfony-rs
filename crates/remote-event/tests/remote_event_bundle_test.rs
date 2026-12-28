//! Port of RemoteEventBundleTest.php.
//!
//! Upstream: symfony/remote-event Tests/RemoteEventBundleTest.php Tests/Fixtures/TestConsumer.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_remote_event::attribute::AsRemoteEventConsumer;
use php2rs_rustfony_remote_event::bundle::{RemoteEventBundle, services};
use php2rs_rustfony_remote_event::consumer::{CONSUMER_INTERFACE, Consumer};
use php2rs_rustfony_remote_event::messenger::{
    ConsumeRemoteEventHandler, ConsumeRemoteEventMessage,
};
use php2rs_rustfony_remote_event::{ConsumerInterface, Event, RemoteEvent, Result};
use symfony_bundle_test::{TestKernel, assert_instance_of, get, load, public_aliases, registry};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::class_metadata::{AttributeMetadata, ClassMetadata};

const TEST_CONSUMER: &str = "Symfony\\Component\\RemoteEvent\\Tests\\Fixtures\\TestConsumer";

/// `class TestConsumer implements ConsumerInterface`.
#[derive(Default)]
struct TestConsumer {
    events: Mutex<Vec<Event>>,
}

impl ConsumerInterface for TestConsumer {
    fn consume(&self, event: &Event) -> Result<()> {
        self.events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(event.clone());
        Ok(())
    }
}

#[test]
fn testConsumersAreWiredToTheMessengerHandler() {
    let consumer = Arc::new(TestConsumer::default());
    let registry = registry(|registry| {
        services::register_classes(registry);
        let consumer = Arc::clone(&consumer);
        let mut class = ClassMetadata::class(TEST_CONSUMER)
            .with_interfaces(&[CONSUMER_INTERFACE])
            .with_constructor(move |_| {
                Ok(Value::new_object(Consumer::new(
                    TEST_CONSUMER,
                    Arc::clone(&consumer) as Arc<dyn ConsumerInterface>,
                )))
            });
        class.attributes.push(AttributeMetadata {
            class: AsRemoteEventConsumer::CLASS.to_owned(),
            arguments: php_array!["test"],
        });
        registry.add_class(class);
    });
    let kernel = TestKernel::new(
        "Symfony\\Component\\RemoteEvent\\Tests\\TestRemoteEventKernel",
        &registry,
        || [Arc::new(RemoteEventBundle::bundle()) as _],
    )
    .with_configuration(|container| {
        let _ = container
            .services()?
            .set(Some("test.consumer"), Some(TEST_CONSUMER))?
            .autoconfigure(true)?
            .public();
        public_aliases(
            container,
            &[(
                "test.remote_event.messenger.handler",
                "remote_event.messenger.handler",
            )],
        )
    })
    .boot();

    let handler = get(&kernel, "test.remote_event.messenger.handler");
    assert_instance_of(ConsumeRemoteEventHandler::CLASS, &handler);

    let event = RemoteEvent::new("name", "id", php_array!["payload"]);
    handler
        .as_object()
        .unwrap()
        .call_method(
            "__invoke",
            &[Value::new_object(ConsumeRemoteEventMessage::new(
                "test",
                event.clone(),
            ))],
        )
        .unwrap()
        .unwrap();

    assert_instance_of(TEST_CONSUMER, &get(&kernel, "test.consumer"));
    assert_eq!(
        vec![Event::Remote(event)],
        *consumer
            .events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    );
}

#[test]
fn testTheHandlerIsNotRegisteredWhenDisabled() {
    let container = load(
        &RemoteEventBundle::bundle(),
        &[Value::Array(php_array!["enabled" => false])],
        ContainerBuilder::new(),
    )
    .unwrap();

    assert!(!container.has_definition("remote_event.messenger.handler"));
}
