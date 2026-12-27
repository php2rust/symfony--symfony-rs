//! Port of Symfony\Bundle\FrameworkBundle\Test\MailerAssertionsTrait.php:
//! the assertions a `KernelTestCase` makes on the messages the
//! `mailer.message_logger_listener` service logged.
//!
//! The constraints are symfony/mailer's (`Test/Constraint/`) and
//! symfony/mime's (`Test/Constraint/`), here on [`Constraint`]. A failed
//! assertion is PHPUnit's `ExpectationFailedException`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Test/MailerAssertionsTrait.php

use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_mailer::SharedMessage;
use symfony_mailer::dependency_injection::message_logger_listener_of;
use symfony_mailer::event::{MessageEvent, MessageEvents};
use symfony_mailer::test::constraint::{Constraint as MailerConstraint, EmailCount, EmailIsQueued};
use symfony_mime::message::AnyMessage;
use symfony_mime::test::constraint::{
    Constraint as MimeConstraintTrait, EmailAddressContains, EmailAttachmentCount, EmailHasHeader,
    EmailHeaderSame, EmailHtmlBodyContains, EmailSubjectContains, EmailTextBodyContains,
};

use super::kernel_test_case::{KernelTestCase, KernelTestCaseHooks};
use super::phpunit::{AssertionError, Constraint, Exported, LogicalNot, assert_that, fail};

/// The failure without a mailer.
const NO_MAILER: &str = "A client must have Mailer enabled to make email assertions. Did you forget to require symfony/mailer?";

impl Exported for MessageEvents {
    fn export(&self) -> String {
        format!("{} Object (...)", Self::CLASS)
    }
}

impl Exported for MessageEvent {
    fn export(&self) -> String {
        format!("{} Object (...)", Self::CLASS)
    }
}

impl Exported for AnyMessage {
    fn export(&self) -> String {
        let class = match self {
            Self::Raw(_) => symfony_mime::raw_message::RawMessage::CLASS,
            Self::Message(_) => "Symfony\\Component\\Mime\\Message",
            Self::Email(_) => "Symfony\\Component\\Mime\\Email",
        };
        format!("{class} Object (...)")
    }
}

/// [`EmailCount`] as a PHPUnit constraint.
struct Count(EmailCount);

impl Constraint<MessageEvents> for Count {
    fn to_string(&mut self) -> String {
        self.0.to_string()
    }

    fn matches(&mut self, other: &mut MessageEvents) -> Result<bool, AssertionError> {
        Ok(self.0.matches(other))
    }

    fn failure_description(&mut self, other: &mut MessageEvents) -> Result<String, AssertionError> {
        Ok(self.0.failure_description(other))
    }
}

/// [`EmailIsQueued`] as a PHPUnit constraint.
struct Queued;

impl Constraint<MessageEvent> for Queued {
    fn to_string(&mut self) -> String {
        EmailIsQueued.to_string()
    }

    fn matches(&mut self, other: &mut MessageEvent) -> Result<bool, AssertionError> {
        Ok(EmailIsQueued.matches(other))
    }

    fn failure_description(&mut self, other: &mut MessageEvent) -> Result<String, AssertionError> {
        Ok(EmailIsQueued.failure_description(other))
    }
}

/// A mime constraint as a PHPUnit constraint.
struct Mime<C>(C);

/// A mime constraint's exception as what an assertion throws.
fn mime_error(error: symfony_mime::test::constraint::Error) -> AssertionError {
    match error {
        symfony_mime::test::constraint::Error::ExpectationFailed(message) => {
            AssertionError::expectation_failed(message)
        }
        other => AssertionError::Thrown(Box::new(other)),
    }
}

impl<C: MimeConstraintTrait> Constraint<AnyMessage> for Mime<C> {
    fn to_string(&mut self) -> String {
        self.0.to_string()
    }

    fn matches(&mut self, other: &mut AnyMessage) -> Result<bool, AssertionError> {
        self.0.matches(other).map_err(mime_error)
    }

    fn failure_description(&mut self, other: &mut AnyMessage) -> Result<String, AssertionError> {
        self.0.failure_description(other).map_err(mime_error)
    }
}

/// `assertThat($email, $constraint, $message)` on a shared message.
fn assert_message(
    email: &SharedMessage,
    constraint: &mut dyn Constraint<AnyMessage>,
    message: &str,
) -> Result<(), AssertionError> {
    let mut locked = email.lock();
    assert_that(&mut *locked, constraint, message)
}

impl<H: KernelTestCaseHooks> KernelTestCase<H> {
    /// `getMessageMailerEvents()`.
    ///
    /// # Errors
    ///
    /// The container has no `mailer.message_logger_listener` (PHPUnit's
    /// `fail()`), or getting it throws.
    pub fn get_message_mailer_events(&self) -> Result<MessageEvents, AssertionError> {
        let found = self
            .with_test_container(|container| {
                let id = "mailer.message_logger_listener";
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
                let mut events = MessageEvents::new();
                for listener in listeners.iter().filter_map(message_logger_listener_of) {
                    for event in listener.get_events().get_events(None) {
                        events.add(event.clone());
                    }
                }
                Ok(events)
            }
            None => fail(NO_MAILER),
        }
    }

    /// `assertEmailCount($count, $transport, $message)`.
    ///
    /// # Errors
    ///
    /// The count differs, or the events cannot be read.
    pub fn assert_email_count(
        &self,
        count: i64,
        transport: Option<&str>,
        message: &str,
    ) -> Result<(), AssertionError> {
        let mut events = self.get_message_mailer_events()?;
        assert_that(
            &mut events,
            &mut Count(EmailCount::new(count, transport, false)),
            message,
        )
    }

    /// `assertQueuedEmailCount($count, $transport, $message)`.
    ///
    /// # Errors
    ///
    /// The count differs, or the events cannot be read.
    pub fn assert_queued_email_count(
        &self,
        count: i64,
        transport: Option<&str>,
        message: &str,
    ) -> Result<(), AssertionError> {
        let mut events = self.get_message_mailer_events()?;
        assert_that(
            &mut events,
            &mut Count(EmailCount::new(count, transport, true)),
            message,
        )
    }

    /// `getMailerEvents($transport)`.
    ///
    /// # Errors
    ///
    /// The events cannot be read.
    pub fn get_mailer_events(
        &self,
        transport: Option<&str>,
    ) -> Result<Vec<MessageEvent>, AssertionError> {
        Ok(self
            .get_message_mailer_events()?
            .get_events(transport)
            .into_iter()
            .cloned()
            .collect())
    }

    /// `getMailerEvent($index, $transport)`.
    ///
    /// # Errors
    ///
    /// The events cannot be read.
    pub fn get_mailer_event(
        &self,
        index: usize,
        transport: Option<&str>,
    ) -> Result<Option<MessageEvent>, AssertionError> {
        Ok(self.get_mailer_events(transport)?.into_iter().nth(index))
    }

    /// `getMailerMessages($transport)`.
    ///
    /// # Errors
    ///
    /// The events cannot be read.
    pub fn get_mailer_messages(
        &self,
        transport: Option<&str>,
    ) -> Result<Vec<SharedMessage>, AssertionError> {
        Ok(self.get_message_mailer_events()?.get_messages(transport))
    }

    /// `getMailerMessage($index, $transport)`.
    ///
    /// # Errors
    ///
    /// The events cannot be read.
    pub fn get_mailer_message(
        &self,
        index: usize,
        transport: Option<&str>,
    ) -> Result<Option<SharedMessage>, AssertionError> {
        Ok(self.get_mailer_messages(transport)?.into_iter().nth(index))
    }
}

/// `assertEmailIsQueued($event, $message)`.
///
/// # Errors
///
/// The event's message is not queued.
pub fn assert_email_is_queued(event: &MessageEvent, message: &str) -> Result<(), AssertionError> {
    assert_that(&mut event.clone(), &mut Queued, message)
}

/// `assertEmailIsNotQueued($event, $message)`.
///
/// # Errors
///
/// The event's message is queued.
pub fn assert_email_is_not_queued(
    event: &MessageEvent,
    message: &str,
) -> Result<(), AssertionError> {
    assert_that(&mut event.clone(), &mut LogicalNot::new(Queued), message)
}

/// `assertEmailAttachmentCount($email, $count, $message)`.
///
/// # Errors
///
/// The count differs, or the message is no email.
pub fn assert_email_attachment_count(
    email: &SharedMessage,
    count: i64,
    message: &str,
) -> Result<(), AssertionError> {
    assert_message(email, &mut Mime(EmailAttachmentCount::new(count)), message)
}

/// `assertEmailTextBodyContains($email, $text, $message)`.
///
/// # Errors
///
/// The text body does not contain `text`.
pub fn assert_email_text_body_contains(
    email: &SharedMessage,
    text: &str,
    message: &str,
) -> Result<(), AssertionError> {
    assert_message(email, &mut Mime(EmailTextBodyContains::new(text)), message)
}

/// `assertEmailTextBodyNotContains($email, $text, $message)`.
///
/// # Errors
///
/// The text body contains `text`.
pub fn assert_email_text_body_not_contains(
    email: &SharedMessage,
    text: &str,
    message: &str,
) -> Result<(), AssertionError> {
    assert_message(
        email,
        &mut LogicalNot::new(Mime(EmailTextBodyContains::new(text))),
        message,
    )
}

/// `assertEmailHtmlBodyContains($email, $text, $message)`.
///
/// # Errors
///
/// The HTML body does not contain `text`.
pub fn assert_email_html_body_contains(
    email: &SharedMessage,
    text: &str,
    message: &str,
) -> Result<(), AssertionError> {
    assert_message(email, &mut Mime(EmailHtmlBodyContains::new(text)), message)
}

/// `assertEmailHtmlBodyNotContains($email, $text, $message)`.
///
/// # Errors
///
/// The HTML body contains `text`.
pub fn assert_email_html_body_not_contains(
    email: &SharedMessage,
    text: &str,
    message: &str,
) -> Result<(), AssertionError> {
    assert_message(
        email,
        &mut LogicalNot::new(Mime(EmailHtmlBodyContains::new(text))),
        message,
    )
}

/// `assertEmailHasHeader($email, $headerName, $message)`.
///
/// # Errors
///
/// The message has no such header.
pub fn assert_email_has_header(
    email: &SharedMessage,
    header_name: &str,
    message: &str,
) -> Result<(), AssertionError> {
    assert_message(email, &mut Mime(EmailHasHeader::new(header_name)), message)
}

/// `assertEmailNotHasHeader($email, $headerName, $message)`.
///
/// # Errors
///
/// The message has such a header.
pub fn assert_email_not_has_header(
    email: &SharedMessage,
    header_name: &str,
    message: &str,
) -> Result<(), AssertionError> {
    assert_message(
        email,
        &mut LogicalNot::new(Mime(EmailHasHeader::new(header_name))),
        message,
    )
}

/// `assertEmailHeaderSame($email, $headerName, $expectedValue,
/// $message)`.
///
/// # Errors
///
/// The header's value differs.
pub fn assert_email_header_same(
    email: &SharedMessage,
    header_name: &str,
    expected_value: &str,
    message: &str,
) -> Result<(), AssertionError> {
    assert_message(
        email,
        &mut Mime(EmailHeaderSame::new(header_name, expected_value)),
        message,
    )
}

/// `assertEmailHeaderNotSame($email, $headerName, $expectedValue,
/// $message)`.
///
/// # Errors
///
/// The header's value is the same.
pub fn assert_email_header_not_same(
    email: &SharedMessage,
    header_name: &str,
    expected_value: &str,
    message: &str,
) -> Result<(), AssertionError> {
    assert_message(
        email,
        &mut LogicalNot::new(Mime(EmailHeaderSame::new(header_name, expected_value))),
        message,
    )
}

/// `assertEmailAddressContains($email, $headerName, $expectedValue,
/// $message)`.
///
/// # Errors
///
/// The header has no such address.
pub fn assert_email_address_contains(
    email: &SharedMessage,
    header_name: &str,
    expected_value: &str,
    message: &str,
) -> Result<(), AssertionError> {
    assert_message(
        email,
        &mut Mime(EmailAddressContains::new(header_name, expected_value)),
        message,
    )
}

/// `assertEmailAddressNotContains($email, $headerName, $expectedValue,
/// $message)`.
///
/// # Errors
///
/// The header has such an address.
pub fn assert_email_address_not_contains(
    email: &SharedMessage,
    header_name: &str,
    expected_value: &str,
    message: &str,
) -> Result<(), AssertionError> {
    assert_message(
        email,
        &mut LogicalNot::new(Mime(EmailAddressContains::new(header_name, expected_value))),
        message,
    )
}

/// `assertEmailSubjectContains($email, $expectedValue, $message)`.
///
/// # Errors
///
/// The subject does not contain `expected_value`.
pub fn assert_email_subject_contains(
    email: &SharedMessage,
    expected_value: &str,
    message: &str,
) -> Result<(), AssertionError> {
    assert_message(
        email,
        &mut Mime(EmailSubjectContains::new(expected_value)),
        message,
    )
}

/// `assertEmailSubjectNotContains($email, $expectedValue, $message)`.
///
/// # Errors
///
/// The subject contains `expected_value`.
pub fn assert_email_subject_not_contains(
    email: &SharedMessage,
    expected_value: &str,
    message: &str,
) -> Result<(), AssertionError> {
    assert_message(
        email,
        &mut LogicalNot::new(Mime(EmailSubjectContains::new(expected_value))),
        message,
    )
}
