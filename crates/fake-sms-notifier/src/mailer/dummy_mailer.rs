//! Port of Symfony\Component\Notifier\Bridge\FakeSms\Mailer\DummyMailer: a
//! mailer that keeps the last message it got.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/fake-sms-notifier Mailer/DummyMailer.php

use std::sync::{Mutex, PoisonError};

use symfony_mailer::{EnvelopeRef, MailerInterface, SharedMessage};

/// `class DummyMailer implements MailerInterface`.
#[derive(Debug, Default)]
pub struct DummyMailer {
    sent_email: Mutex<Option<SharedMessage>>,
}

impl DummyMailer {
    /// `$sentEmail`: the last message, or `None`.
    #[must_use]
    pub fn sent_email(&self) -> Option<SharedMessage> {
        self.sent_email
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl MailerInterface for DummyMailer {
    fn send(
        &self,
        message: &SharedMessage,
        _envelope: Option<&EnvelopeRef>,
    ) -> symfony_mailer::Result<()> {
        *self
            .sent_email
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(message.clone());
        Ok(())
    }
}
