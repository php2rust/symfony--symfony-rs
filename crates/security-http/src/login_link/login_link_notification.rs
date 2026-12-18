//! Port of Symfony\Component\Security\Http\LoginLink\LoginLinkNotification.php
//! (feature `notifier`): a notification that sends a login link by e-mail
//! or SMS.
//!
//! The e-mail is twig-bridge's `NotificationEmail`. twig-bridge depends on
//! this crate, so it cannot be called from here: the program that has
//! both gives the e-mail with [`use_notification_email`]. Without it,
//! `asEmailMessage()` throws the `LogicException` PHP throws when
//! twig-bridge is not installed.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http LoginLink/LoginLinkNotification.php

use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use symfony_mailer::shared::SharedMessage as MailerMessage;
use symfony_mime::Email;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::message::email_message::EmailMessage;
use symfony_notifier::message::sms_message::SmsMessage;
use symfony_notifier::notification::{Notification, NotificationHooks, SharedNotification};
use symfony_notifier::recipient::RecipientInterface;
use symfony_notifier::{Error, Result};

use super::LoginLinkDetails;

/// `LoginLinkNotification::class`.
pub const CLASS: &str = "Symfony\\Component\\Security\\Http\\LoginLink\\LoginLinkNotification";

/// What a [`NotificationEmailFactory`] gets: the parts of
/// `NotificationEmail::asPublicEmail()->to()->subject()->content()->action()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationEmailParts<'a> {
    pub to: &'a str,
    pub subject: &'a str,
    pub content: &'a str,
    pub action_text: &'a str,
    pub action_url: &'a str,
}

/// Makes twig-bridge's public `NotificationEmail` from its parts.
pub type NotificationEmailFactory =
    Arc<dyn Fn(&NotificationEmailParts<'_>) -> Result<Email> + Send + Sync>;

static NOTIFICATION_EMAIL: RwLock<Option<NotificationEmailFactory>> = RwLock::new(None);

/// Gives `asEmailMessage()` twig-bridge's `NotificationEmail` (PHP:
/// `class_exists(NotificationEmail::class)`).
pub fn use_notification_email(factory: NotificationEmailFactory) {
    *NOTIFICATION_EMAIL
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(factory);
}

/// `new LoginLinkNotification($loginLinkDetails, $subject, $channels)`.
pub fn new(
    login_link_details: LoginLinkDetails,
    subject: &str,
    channels: &[&str],
) -> SharedNotification {
    Arc::new(
        Notification::new(subject, channels)
            .with_hooks(Arc::new(LoginLinkNotification { login_link_details })),
    )
}

/// The methods `LoginLinkNotification` adds to `Notification`.
#[derive(Debug)]
struct LoginLinkNotification {
    login_link_details: LoginLinkDetails,
}

/// `time()`.
fn time() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// `floor($value)` as PHP writes the float: a whole number without
/// fraction.
#[expect(
    clippy::cast_possible_truncation,
    reason = "floor() of a duration in minutes or hours"
)]
fn floor(value: f64) -> i64 {
    value.floor() as i64
}

impl LoginLinkNotification {
    /// `getDefaultContent($target)`, `now` being `time()`.
    #[expect(
        clippy::cast_precision_loss,
        reason = "PHP's `/` of two ints gives a float"
    )]
    fn default_content(&self, target: &str, now: i64) -> String {
        let duration = self.login_link_details.get_expires_at().timestamp() - now;
        let mut duration_string = format!(
            "{} minute{}",
            floor(duration as f64 / 60.0),
            if duration > 60 { "s" } else { "" }
        );
        let hours = duration as f64 / 3600.0;
        if hours >= 1.0 {
            duration_string = format!(
                "{} hour{}",
                floor(hours),
                if hours >= 2.0 { "s" } else { "" }
            );
        }
        format!(
            "Click on the {target} to confirm you want to sign in. This link will expire in {duration_string}."
        )
    }
}

impl NotificationHooks for LoginLinkNotification {
    fn class(&self) -> &str {
        CLASS
    }

    fn as_sms_message(
        &self,
        _notification: &SharedNotification,
        recipient: &dyn RecipientInterface,
        _transport: Option<&str>,
    ) -> Option<Result<Option<SharedMessage>>> {
        let phone = recipient.phone().unwrap_or_default();
        let subject = format!(
            "{} {}",
            self.default_content("link", time()),
            self.login_link_details.get_url()
        );
        Some(
            SmsMessage::new(&phone, &subject, "", None)
                .map(|message| Some(Arc::new(message) as SharedMessage)),
        )
    }

    fn as_email_message(
        &self,
        notification: &SharedNotification,
        recipient: &dyn RecipientInterface,
        _transport: Option<&str>,
    ) -> Option<Result<Option<EmailMessage>>> {
        let factory = NOTIFICATION_EMAIL
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let Some(factory) = factory else {
            return Some(Err(Error::logic(format!(
                "The \"{CLASS}::asEmailMessage()\" method requires symfony/twig-bridge. Try running \"composer require symfony/twig-bridge\"."
            ))));
        };
        let content = notification.get_content();
        let content = if content.is_empty() {
            self.default_content("button below", time())
        } else {
            content
        };
        let email = factory(&NotificationEmailParts {
            to: &recipient.email().unwrap_or_default(),
            subject: &notification.get_subject(),
            content: &content,
            action_text: "Sign in",
            action_url: self.login_link_details.get_url(),
        });
        Some(email.map(|email| Some(EmailMessage::new(MailerMessage::new(email), None))))
    }
}
