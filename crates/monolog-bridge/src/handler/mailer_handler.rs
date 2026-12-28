//! Port of Symfony\Bridge\Monolog\Handler\MailerHandler.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Handler/MailerHandler.php

use std::sync::Arc;

use monolog::formatter::{FormatterInterface, HtmlFormatter, LineFormatter};
use monolog::handler::{
    AbstractHandler, FormattableHandlerInterface, HandlerInterface, ProcessableHandlerInterface,
};
use monolog::{LevelSpec, LogRecord, SharedFormatter, SharedProcessor};
use php2rs_compatibility_tools::value::{Thrown, Value};
use symfony_mailer::{MailerInterface, SharedMessage};
use symfony_mime::Email;
use symfony_mime::part::Body;

/// `Symfony\Bridge\Monolog\Handler\MailerHandler`.
pub const CLASS: &str = "Symfony\\Bridge\\Monolog\\Handler\\MailerHandler";

/// `MailerHandler::TRUNCATION_MARKER`.
pub const TRUNCATION_MARKER: &str = "[...]";

/// A callable that builds the message from the content and the records.
pub type MessageFactory = Arc<dyn Fn(&str, &[LogRecord]) -> Result<Email, Thrown> + Send + Sync>;

/// `$messageTemplate`: an `Email` to clone, or a callable that builds it
/// (only when a message is sent).
#[derive(Clone)]
pub enum MessageTemplate {
    /// An `Email`.
    Email(Box<Email>),
    /// A callable.
    Callback(MessageFactory),
}

/// The constructor's optional arguments, with upstream's defaults.
#[derive(Debug, Clone)]
pub struct MailerHandlerOptions {
    /// `$level`: `Level::Debug`.
    pub level: LevelSpec,
    /// `$bubble`: `true`.
    pub bubble: bool,
    /// `$subjectMaxLength`: 200; 0 disables the truncation.
    pub subject_max_length: i64,
}

impl Default for MailerHandlerOptions {
    fn default() -> Self {
        Self {
            level: LevelSpec::Level(monolog::Level::Debug),
            bubble: true,
            subject_max_length: 200,
        }
    }
}

/// `MailerHandler`: records sent by e-mail, the subject made from the
/// template's subject and the highest record.
pub struct MailerHandler {
    base: AbstractHandler,
    mailer: Arc<dyn MailerInterface>,
    message_template: MessageTemplate,
    subject_max_length: usize,
}

impl std::fmt::Debug for MailerHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MailerHandler")
            .field("base", &self.base)
            .field("subject_max_length", &self.subject_max_length)
            .finish_non_exhaustive()
    }
}

impl MailerHandler {
    /// `new MailerHandler($mailer, $messageTemplate, $level, $bubble,
    /// $subjectMaxLength)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a negative maximum length or one
    /// shorter than the truncation marker; `Psr\Log\InvalidArgumentException`
    /// for an unknown level.
    pub fn new(
        mailer: Arc<dyn MailerInterface>,
        message_template: MessageTemplate,
        options: MailerHandlerOptions,
    ) -> Result<Self, Thrown> {
        let marker = TRUNCATION_MARKER.len();
        let subject_max_length = usize::try_from(options.subject_max_length)
            .ok()
            .filter(|&length| length == 0 || length >= marker)
            .ok_or_else(|| {
                Thrown::new(
                    "InvalidArgumentException",
                    format!(
                        "The \"$subjectMaxLength\" argument must be 0 (to disable truncation) or at least {marker} (the length of the \"{TRUNCATION_MARKER}\" marker)."
                    ),
                    0,
                )
            })?;
        Ok(Self {
            base: AbstractHandler::new(options.level, options.bubble)?,
            mailer,
            message_template,
            subject_max_length,
        })
    }

    /// `send($content, $records)`.
    fn send(&self, content: &str, records: &[LogRecord]) -> Result<(), Thrown> {
        let message = self.build_message(content, records)?;
        self.mailer
            .send(&SharedMessage::new(message), None)
            .map_err(|e| Thrown::new(e.class().name(), e.message(), 0))
    }

    /// `getSubjectFormatter($format)`.
    fn get_subject_formatter(format: &str) -> LineFormatter {
        LineFormatter::new(Some(format), None)
    }

    /// `buildMessage($content, $records)`.
    fn build_message(&self, content: &str, records: &[LogRecord]) -> Result<Email, Thrown> {
        let mut message = match &self.message_template {
            MessageTemplate::Email(email) => (**email).clone(),
            MessageTemplate::Callback(factory) => factory(content, records)?,
        };

        if let Some(record) = Self::get_highest_record(records) {
            let format = message
                .get_subject()
                .map_or_default(|subject| String::from_utf8_lossy(&subject).into_owned());
            let subject = Self::get_subject_formatter(&format).format(record)?;
            let mut subject = value_string(&subject);
            if self.subject_max_length > 0 && subject.chars().count() > self.subject_max_length {
                let keep = self.subject_max_length - TRUNCATION_MARKER.len();
                subject = subject.chars().take(keep).collect::<String>() + TRUNCATION_MARKER;
            }
            message.subject(subject).map_err(|e| mime_error(&e))?;
        }

        let body = Some(Body::String(content.as_bytes().to_vec()));
        let is_html = self
            .get_formatter()?
            .as_any()
            .is_some_and(<dyn std::any::Any>::is::<HtmlFormatter>);
        if is_html {
            let charset = message.get_html_charset().unwrap_or("utf-8").to_owned();
            message.html(body, &charset).map_err(|e| mime_error(&e))?;
        } else {
            let charset = message.get_text_charset().unwrap_or("utf-8").to_owned();
            message.text(body, &charset).map_err(|e| mime_error(&e))?;
        }

        Ok(message)
    }

    /// `getHighestRecord($records)`: the first record of the highest level.
    fn get_highest_record(records: &[LogRecord]) -> Option<&LogRecord> {
        let mut highest_record: Option<&LogRecord> = None;
        for record in records {
            if highest_record.is_none_or(|highest| highest.level.is_lower_than(record.level)) {
                highest_record = Some(record);
            }
        }
        highest_record
    }
}

/// `(string) $value`.
fn value_string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| String::from_utf8_lossy(s.as_bytes()).into_owned())
}

/// A symfony/mime exception as a PHP exception.
fn mime_error(e: &symfony_mime::Error) -> Thrown {
    Thrown::new(e.class_name(), e.message(), 0)
}

impl HandlerInterface for MailerHandler {
    fn is_handling(&self, record: &LogRecord) -> bool {
        self.base.is_handling(record)
    }

    /// `AbstractProcessingHandler::handle()` with `write()`.
    fn handle(&self, record: LogRecord) -> Result<bool, Thrown> {
        if !self.is_handling(&record) {
            return Ok(false);
        }
        let mut record = self.base.process_record(record)?;
        record.formatted = self.get_formatter()?.format(&record)?;
        let content = value_string(&record.formatted);
        self.send(&content, std::slice::from_ref(&record))?;
        Ok(!self.base.get_bubble())
    }

    fn handle_batch(&self, records: Vec<LogRecord>) -> Result<(), Thrown> {
        let level = self.base.get_level();
        let mut messages = Vec::new();
        for record in records {
            if record.level.is_lower_than(level) {
                continue;
            }
            messages.push(self.base.process_record(record)?);
        }

        if !messages.is_empty() {
            let content = value_string(&self.get_formatter()?.format_batch(&messages)?);
            self.send(&content, &messages)?;
        }
        Ok(())
    }

    fn class(&self) -> String {
        CLASS.to_owned()
    }

    fn as_processable(&self) -> Option<&dyn ProcessableHandlerInterface> {
        Some(self)
    }

    fn as_formattable(&self) -> Option<&dyn FormattableHandlerInterface> {
        Some(self)
    }
}

impl ProcessableHandlerInterface for MailerHandler {
    fn push_processor(&self, processor: SharedProcessor) {
        self.base.push_processor(processor);
    }

    fn pop_processor(&self) -> Result<SharedProcessor, Thrown> {
        self.base.pop_processor()
    }
}

impl FormattableHandlerInterface for MailerHandler {
    fn set_formatter(&self, formatter: SharedFormatter) -> Result<(), Thrown> {
        self.base.set_formatter(formatter);
        Ok(())
    }

    /// `getFormatter()`: `AbstractProcessingHandler`'s default, a
    /// `LineFormatter`.
    fn get_formatter(&self) -> Result<SharedFormatter, Thrown> {
        self.base
            .get_formatter(|| Ok(Arc::new(LineFormatter::default()) as SharedFormatter))
    }
}
