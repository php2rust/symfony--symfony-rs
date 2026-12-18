//! Port of Symfony\Component\Notifier\Tests\Mailer\DummyMailer.php: a
//! mailer that keeps the last message it got (feature `mailer`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Tests/Mailer/DummyMailer.php

use std::sync::Mutex;

use symfony_mailer::{EnvelopeRef, MailerInterface, SharedMessage};

/// `class DummyMailer implements MailerInterface`.
#[derive(Debug, Default)]
pub struct DummyMailer {
    sent_message: Mutex<Option<SharedMessage>>,
}

impl DummyMailer {
    /// `getSentEmail()`.
    ///
    /// # Panics
    ///
    /// When no message was sent (PHP reads an uninitialized property).
    #[must_use]
    pub fn get_sent_email(&self) -> SharedMessage {
        #[expect(clippy::expect_used, reason = "test helper: no message is a test bug")]
        self.sent_message
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
            .expect("a sent message")
    }
}

impl MailerInterface for DummyMailer {
    fn send(
        &self,
        message: &SharedMessage,
        _envelope: Option<&EnvelopeRef>,
    ) -> symfony_mailer::Result<()> {
        *self
            .sent_message
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(message.clone());
        Ok(())
    }
}
