//! Port of symfony/notifier Recipient: `RecipientInterface`, its email
//! and SMS interfaces, `Recipient` and `NoRecipient`.
//!
//! A recipient is a PHP object; `email()` and `phone()` are `None` when
//! the recipient does not implement `EmailRecipientInterface` or
//! `SmsRecipientInterface`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Recipient/RecipientInterface.php Recipient/EmailRecipientInterface.php Recipient/SmsRecipientInterface.php Recipient/EmailRecipientTrait.php Recipient/SmsRecipientTrait.php Recipient/Recipient.php Recipient/NoRecipient.php

use std::any::Any;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use crate::{Error, Result};

/// `RecipientInterface`.
pub trait RecipientInterface: Any + Send + Sync + fmt::Debug {
    /// `$recipient::class`.
    fn class(&self) -> &str;

    /// `getEmail()` of an `EmailRecipientInterface`.
    fn email(&self) -> Option<String> {
        None
    }

    /// `getPhone()` of a `SmsRecipientInterface`.
    fn phone(&self) -> Option<String> {
        None
    }
}

/// A shared recipient.
pub type SharedRecipient = Arc<dyn RecipientInterface>;

/// `class NoRecipient implements RecipientInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoRecipient;

impl NoRecipient {
    /// `NoRecipient::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Recipient\\NoRecipient";
}

impl RecipientInterface for NoRecipient {
    fn class(&self) -> &str {
        Self::CLASS
    }
}

/// `class Recipient implements EmailRecipientInterface, SmsRecipientInterface`.
#[derive(Debug)]
pub struct Recipient {
    contact: Mutex<(String, String)>,
}

impl Recipient {
    /// `Recipient::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Recipient\\Recipient";

    /// `new Recipient($email, $phone)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when both are empty.
    pub fn new(email: &str, phone: &str) -> Result<Self> {
        if email.is_empty() && phone.is_empty() {
            return Err(Error::invalid_argument(format!(
                "\"{}\" needs an email or a phone but both cannot be empty.",
                Self::CLASS
            )));
        }
        Ok(Self {
            contact: Mutex::new((email.to_owned(), phone.to_owned())),
        })
    }

    /// `email($email)`.
    pub fn set_email(&self, email: &str) -> &Self {
        email.clone_into(
            &mut self
                .contact
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .0,
        );
        self
    }

    /// `phone($phone)`.
    pub fn set_phone(&self, phone: &str) -> &Self {
        phone.clone_into(
            &mut self
                .contact
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .1,
        );
        self
    }

    /// `getEmail()`.
    pub fn get_email(&self) -> String {
        self.contact
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .0
            .clone()
    }

    /// `getPhone()`.
    pub fn get_phone(&self) -> String {
        self.contact
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .1
            .clone()
    }
}

impl RecipientInterface for Recipient {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn email(&self) -> Option<String> {
        Some(self.get_email())
    }

    fn phone(&self) -> Option<String> {
        Some(self.get_phone())
    }
}
