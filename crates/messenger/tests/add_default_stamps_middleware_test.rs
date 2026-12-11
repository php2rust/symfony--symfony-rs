//! Upstream: symfony/messenger Tests/Middleware/AddDefaultStampsMiddlewareTest.php Tests/Fixtures/DefaultStampsProviderDummyMessage.php

use std::sync::Arc;

use php_value::value::PhpObject;
use php_value::{PhpArray, Value};
use symfony_messenger::Envelope;
use symfony_messenger::message::{
    DefaultStampsProviderInterface, register_default_stamps_provider,
};
use symfony_messenger::middleware::{AddDefaultStampsMiddleware, MiddlewareInterface};
use symfony_messenger::stamp::{DelayStamp, Stamp};

use crate::support::{DUMMY_MESSAGE_INTERFACE, get_stack_mock};

pub(crate) const CLASS: &str =
    "Symfony\\Component\\Messenger\\Tests\\Fixtures\\DefaultStampsProviderDummyMessage";

/// `DefaultStampsProviderDummyMessage`.
#[derive(Debug)]
pub(crate) struct DefaultStampsProviderDummyMessage {
    pub(crate) message: String,
}

impl PhpObject for DefaultStampsProviderDummyMessage {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            format!("\0{CLASS}\0message"),
            Value::from(self.message.as_str()),
        );
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            DUMMY_MESSAGE_INTERFACE,
            "Symfony\\Component\\Messenger\\Message\\DefaultStampsProviderInterface",
        ]
        .contains(&class)
    }
}

impl DefaultStampsProviderInterface for DefaultStampsProviderDummyMessage {
    fn get_default_stamps(&self) -> Vec<Stamp> {
        vec![Arc::new(DelayStamp::new(1))]
    }
}

fn message() -> php_value::Object {
    register_default_stamps_provider::<DefaultStampsProviderDummyMessage>();
    Arc::new(DefaultStampsProviderDummyMessage {
        message: String::new(),
    })
}

fn delay_of(envelope: &Envelope) -> Option<i64> {
    envelope
        .last_of::<DelayStamp>(DelayStamp::CLASS)
        .map(|stamp| stamp.get_delay())
}

#[test]
fn testSelfStampableStampsMiddleware() {
    let envelope = Envelope::new(message(), Vec::new());

    let decorator = AddDefaultStampsMiddleware::new();

    let (stack, _) = get_stack_mock(true);
    let envelope = decorator.handle(envelope, stack.as_ref()).unwrap();

    assert_eq!(Some(1), delay_of(&envelope));
}

#[test]
fn testSelfStampableStampsMiddlewareIfStampExists() {
    let envelope = Envelope::new(message(), vec![Arc::new(DelayStamp::new(5))]);

    let decorator = AddDefaultStampsMiddleware::new();

    let (stack, _) = get_stack_mock(true);
    let envelope = decorator.handle(envelope, stack.as_ref()).unwrap();

    assert_eq!(Some(5), delay_of(&envelope));
}
