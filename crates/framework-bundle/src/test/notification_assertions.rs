//! Port of Symfony\Bundle\FrameworkBundle\Test\NotificationAssertionsTrait.php:
//! the assertions a `KernelTestCase` makes on the notifications the
//! `notifier.notification_logger_listener` service logged.
//!
//! The constraints are symfony/notifier's (`Test/Constraint/`), here on
//! [`Constraint`]. A failed assertion is PHPUnit's
//! `ExpectationFailedException`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Test/NotificationAssertionsTrait.php

use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_notifier::dependency_injection::notification_logger_listener_of;
use symfony_notifier::event::{MessageEvent, NotificationEvents};
use symfony_notifier::message::{MessageInterface, SharedMessage};
use symfony_notifier::test::constraint::{
    Constraint as NotifierConstraint, NotificationCount, NotificationIsQueued,
    NotificationSubjectContains, NotificationTransportIsEqual,
};

use super::kernel_test_case::{KernelTestCase, KernelTestCaseHooks};
use super::phpunit::{AssertionError, Constraint, Exported, LogicalNot, assert_that, fail};

/// The failure without a notifier.
const NO_NOTIFIER: &str = "A client must have Notifier enabled to make notifications assertions. Did you forget to require symfony/notifier?";

impl Exported for NotificationEvents {
    fn export(&self) -> String {
        "Symfony\\Component\\Notifier\\Event\\NotificationEvents Object (...)".to_owned()
    }
}

impl Exported for MessageEvent {
    fn export(&self) -> String {
        format!("{} Object (...)", Self::CLASS)
    }
}

/// A shared message as the value of an assertion.
struct Held(SharedMessage);

impl Exported for Held {
    fn export(&self) -> String {
        format!("{} Object (...)", self.0.class())
    }
}

/// A notifier constraint on the events or on one event, as a PHPUnit
/// constraint.
struct Notifier<C>(C);

impl<T: Exported, C: NotifierConstraint<T>> Constraint<T> for Notifier<C> {
    fn to_string(&mut self) -> String {
        self.0.to_string()
    }

    fn matches(&mut self, other: &mut T) -> Result<bool, AssertionError> {
        Ok(self.0.matches(other))
    }

    fn failure_description(&mut self, other: &mut T) -> Result<String, AssertionError> {
        Ok(self.0.failure_description(other))
    }
}

/// A notifier constraint on a message, as a PHPUnit constraint.
struct OnMessage<C>(C);

impl<C: NotifierConstraint<dyn MessageInterface>> Constraint<Held> for OnMessage<C> {
    fn to_string(&mut self) -> String {
        self.0.to_string()
    }

    fn matches(&mut self, other: &mut Held) -> Result<bool, AssertionError> {
        Ok(self.0.matches(&*other.0))
    }

    fn failure_description(&mut self, other: &mut Held) -> Result<String, AssertionError> {
        Ok(self.0.failure_description(&*other.0))
    }
}

/// `assertThat($notification, $constraint, $message)`.
fn assert_message(
    notification: &SharedMessage,
    constraint: &mut dyn Constraint<Held>,
    message: &str,
) -> Result<(), AssertionError> {
    assert_that(&mut Held(notification.clone()), constraint, message)
}

impl<H: KernelTestCaseHooks> KernelTestCase<H> {
    /// `getNotificationEvents()`.
    ///
    /// # Errors
    ///
    /// The container has no `notifier.notification_logger_listener`
    /// (PHPUnit's `fail()`), or getting it throws.
    pub fn get_notification_events(&self) -> Result<NotificationEvents, AssertionError> {
        let found = self
            .with_test_container(|container| {
                let id = "notifier.notification_logger_listener";
                if !container.has(id)? {
                    return Ok(None);
                }
                let listener = container.get(id, InvalidBehavior::Exception)?;
                let mut listeners = container.get_kept_state(id);
                listeners.extend(listener);
                Ok(Some(listeners))
            })
            .map_err(|e| AssertionError::Thrown(Box::new(e)))?;
        match found {
            Some(listeners) => {
                let mut events = NotificationEvents::new();
                for listener in listeners.iter().filter_map(notification_logger_listener_of) {
                    for event in listener.get_events().get_events(None) {
                        events.add(event);
                    }
                }
                Ok(events)
            }
            None => fail(NO_NOTIFIER),
        }
    }

    /// `assertNotificationCount($count, $transportName, $message)`.
    ///
    /// # Errors
    ///
    /// The count differs, or the events cannot be read.
    pub fn assert_notification_count(
        &self,
        count: usize,
        transport_name: Option<&str>,
        message: &str,
    ) -> Result<(), AssertionError> {
        let mut events = self.get_notification_events()?;
        assert_that(
            &mut events,
            &mut Notifier(NotificationCount::new(count, transport_name, false)),
            message,
        )
    }

    /// `assertQueuedNotificationCount($count, $transportName, $message)`.
    ///
    /// # Errors
    ///
    /// The count differs, or the events cannot be read.
    pub fn assert_queued_notification_count(
        &self,
        count: usize,
        transport_name: Option<&str>,
        message: &str,
    ) -> Result<(), AssertionError> {
        let mut events = self.get_notification_events()?;
        assert_that(
            &mut events,
            &mut Notifier(NotificationCount::new(count, transport_name, true)),
            message,
        )
    }

    /// `getNotifierEvents($transportName)`.
    ///
    /// # Errors
    ///
    /// The events cannot be read.
    pub fn get_notifier_events(
        &self,
        transport_name: Option<&str>,
    ) -> Result<Vec<MessageEvent>, AssertionError> {
        Ok(self.get_notification_events()?.get_events(transport_name))
    }

    /// `getNotifierEvent($index, $transportName)`.
    ///
    /// # Errors
    ///
    /// The events cannot be read.
    pub fn get_notifier_event(
        &self,
        index: usize,
        transport_name: Option<&str>,
    ) -> Result<Option<MessageEvent>, AssertionError> {
        Ok(self
            .get_notifier_events(transport_name)?
            .into_iter()
            .nth(index))
    }

    /// `getNotifierMessages($transportName)`.
    ///
    /// # Errors
    ///
    /// The events cannot be read.
    pub fn get_notifier_messages(
        &self,
        transport_name: Option<&str>,
    ) -> Result<Vec<SharedMessage>, AssertionError> {
        Ok(self.get_notification_events()?.get_messages(transport_name))
    }

    /// `getNotifierMessage($index, $transportName)`.
    ///
    /// # Errors
    ///
    /// The events cannot be read.
    pub fn get_notifier_message(
        &self,
        index: usize,
        transport_name: Option<&str>,
    ) -> Result<Option<SharedMessage>, AssertionError> {
        Ok(self
            .get_notifier_messages(transport_name)?
            .into_iter()
            .nth(index))
    }
}

/// `assertNotificationIsQueued($event, $message)`.
///
/// # Errors
///
/// The event's message is not queued.
pub fn assert_notification_is_queued(
    event: &MessageEvent,
    message: &str,
) -> Result<(), AssertionError> {
    assert_that(
        &mut event.clone(),
        &mut Notifier(NotificationIsQueued),
        message,
    )
}

/// `assertNotificationIsNotQueued($event, $message)`.
///
/// # Errors
///
/// The event's message is queued.
pub fn assert_notification_is_not_queued(
    event: &MessageEvent,
    message: &str,
) -> Result<(), AssertionError> {
    assert_that(
        &mut event.clone(),
        &mut LogicalNot::new(Notifier(NotificationIsQueued)),
        message,
    )
}

/// `assertNotificationSubjectContains($notification, $text, $message)`.
///
/// # Errors
///
/// The subject does not contain `text`.
pub fn assert_notification_subject_contains(
    notification: &SharedMessage,
    text: &str,
    message: &str,
) -> Result<(), AssertionError> {
    assert_message(
        notification,
        &mut OnMessage(NotificationSubjectContains::new(text)),
        message,
    )
}

/// `assertNotificationSubjectNotContains($notification, $text,
/// $message)`.
///
/// # Errors
///
/// The subject contains `text`.
pub fn assert_notification_subject_not_contains(
    notification: &SharedMessage,
    text: &str,
    message: &str,
) -> Result<(), AssertionError> {
    assert_message(
        notification,
        &mut LogicalNot::new(OnMessage(NotificationSubjectContains::new(text))),
        message,
    )
}

/// `assertNotificationTransportIsEqual($notification, $transportName,
/// $message)`.
///
/// # Errors
///
/// The transport differs.
pub fn assert_notification_transport_is_equal(
    notification: &SharedMessage,
    transport_name: Option<&str>,
    message: &str,
) -> Result<(), AssertionError> {
    assert_message(
        notification,
        &mut OnMessage(NotificationTransportIsEqual::new(transport_name)),
        message,
    )
}

/// `assertNotificationTransportIsNotEqual($notification, $transportName,
/// $message)`.
///
/// # Errors
///
/// The transport is the same.
pub fn assert_notification_transport_is_not_equal(
    notification: &SharedMessage,
    transport_name: Option<&str>,
    message: &str,
) -> Result<(), AssertionError> {
    assert_message(
        notification,
        &mut LogicalNot::new(OnMessage(NotificationTransportIsEqual::new(transport_name))),
        message,
    )
}
