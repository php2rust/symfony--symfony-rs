//! `Symfony\Component\Mime\Test\Constraint`, and [`Constraint`]: what these
//! classes use of PHPUnit's `Constraint` (`evaluate()`, which fails with
//! "Failed asserting that ...").
//!
//! Upstream: none

mod email_address_contains;
mod email_attachment_count;
mod email_has_header;
mod email_header_same;
mod email_html_body_contains;
mod email_subject_contains;
mod email_text_body_contains;

use std::fmt;

pub use email_address_contains::EmailAddressContains;
pub use email_attachment_count::EmailAttachmentCount;
pub use email_has_header::EmailHasHeader;
pub use email_header_same::EmailHeaderSame;
pub use email_html_body_contains::EmailHtmlBodyContains;
pub use email_subject_contains::EmailSubjectContains;
pub use email_text_body_contains::EmailTextBodyContains;

use crate::header::Headers;
use crate::message::AnyMessage;
use crate::part::Body;

/// What `evaluate()` throws.
#[derive(Debug)]
pub enum Error {
    /// PHPUnit's `ExpectationFailedException`, with its message.
    ExpectationFailed(String),
    /// PHP's `\LogicException`, with its message: the message is of a
    /// class the constraint cannot test.
    Logic(String),
    /// PHP's `\TypeError` or `\Error`, with its message: a value of the
    /// wrong type (a stream body in `str_contains()`, a missing header).
    Type(String),
    /// An exception of the component.
    Thrown(crate::exception::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ExpectationFailed(message) | Self::Logic(message) | Self::Type(message) => {
                f.write_str(message)
            }
            Self::Thrown(error) => fmt::Display::fmt(error, f),
        }
    }
}

impl std::error::Error for Error {}

impl From<crate::exception::Error> for Error {
    fn from(error: crate::exception::Error) -> Self {
        Self::Thrown(error)
    }
}

/// A PHPUnit constraint on a message.
pub trait Constraint {
    /// `toString()`.
    fn to_string(&self) -> String;

    /// `matches($message)`.
    ///
    /// # Errors
    ///
    /// The message is of a class the constraint cannot test, or a method
    /// it calls failed.
    fn matches(&self, message: &AnyMessage) -> Result<bool, Error>;

    /// `failureDescription($message)`.
    ///
    /// # Errors
    ///
    /// A method it calls failed.
    fn failure_description(&self, message: &AnyMessage) -> Result<String, Error>;

    /// `evaluate($message, $description, $returnResult)`: with
    /// `return_result`, whether it matches; else `Ok(true)` or
    /// [`Error::ExpectationFailed`].
    ///
    /// # Errors
    ///
    /// `message` does not match (without `return_result`), or `matches()`
    /// threw.
    fn evaluate(
        &self,
        message: &AnyMessage,
        description: &str,
        return_result: bool,
    ) -> Result<bool, Error> {
        let success = self.matches(message)?;
        if return_result || success {
            return Ok(success);
        }
        let mut text = format!(
            "Failed asserting that {}.",
            self.failure_description(message)?
        );
        if !description.is_empty() {
            text = format!("{description}\n{text}");
        }
        Err(Error::ExpectationFailed(text))
    }
}

/// `$message->getHeaders()`, which a `RawMessage` does not have.
fn headers(message: &AnyMessage) -> Result<&Headers, Error> {
    match message {
        AnyMessage::Message(m) => Ok(m.get_headers()),
        AnyMessage::Email(e) => Ok(e.get_headers()),
        AnyMessage::Raw(_) => Err(Error::Type(format!(
            "Call to undefined method {}::getHeaders()",
            crate::raw_message::RawMessage::CLASS
        ))),
    }
}

/// `str_contains($body, $text)` of `getTextBody()` or `getHtmlBody()`:
/// `null` reads as `""`; a stream is a `TypeError`.
fn body_contains(body: Option<&Body>, text: &str) -> Result<bool, Error> {
    match body {
        None => Ok(text.is_empty()),
        Some(Body::String(bytes)) => Ok(text.is_empty()
            || bytes
                .windows(text.len())
                .any(|w| w == text.as_bytes())),
        Some(Body::Stream(_)) => Err(Error::Type(
            "str_contains(): Argument #1 ($haystack) must be of type string, resource given"
                .to_owned(),
        )),
        Some(Body::File(_)) => Err(Error::Type(
            "str_contains(): Argument #1 ($haystack) must be of type string, Symfony\\Component\\Mime\\Part\\File given"
                .to_owned(),
        )),
    }
}
