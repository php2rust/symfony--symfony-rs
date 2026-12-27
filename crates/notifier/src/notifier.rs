//! Port of symfony/notifier Notifier.php, NotifierInterface.php and
//! AdminRecipientsProviderInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Notifier.php NotifierInterface.php AdminRecipientsProviderInterface.php

use std::sync::{Arc, Mutex, PoisonError};

use crate::channel::{ChannelPolicy, ChannelPolicyInterface, Kind, MessageChannel, SharedChannel};
use crate::notification::SharedNotification;
use crate::recipient::{NoRecipient, RecipientInterface, SharedRecipient};
use crate::{Error, Result};

/// `AdminRecipientsProviderInterface`: provides the recipients that
/// administrative notifications are sent to.
pub trait AdminRecipientsProviderInterface: Send + Sync {
    /// `getAdminRecipients()`.
    fn get_admin_recipients(&self) -> Vec<SharedRecipient>;
}

/// `AdminRecipientsProviderInterface::class`.
pub const ADMIN_RECIPIENTS_PROVIDER_INTERFACE: &str =
    "Symfony\\Component\\Notifier\\AdminRecipientsProviderInterface";

/// `NotifierInterface`: sends notifications to recipients through channels
/// such as email, chat or SMS.
pub trait NotifierInterface: Send + Sync {
    /// `send($notification, ...$recipients)`.
    ///
    /// # Errors
    ///
    /// What the channels throw.
    fn send(&self, notification: &SharedNotification, recipients: &[SharedRecipient])
    -> Result<()>;

    /// The notifier as an `AdminRecipientsProviderInterface`, when the
    /// class implements it (`instanceof`).
    fn as_admin_recipients_provider(&self) -> Option<&dyn AdminRecipientsProviderInterface> {
        None
    }

    /// `getAdminRecipients()`, or `None` when the class has no such method
    /// (`method_exists()`). A class that has the method without
    /// `AdminRecipientsProviderInterface` is deprecated.
    fn get_admin_recipients(&self) -> Option<Vec<SharedRecipient>> {
        self.as_admin_recipients_provider()
            .map(AdminRecipientsProviderInterface::get_admin_recipients)
    }

    /// `get_debug_type($notifier)`: the name of an anonymous class for a
    /// notifier that has none.
    #[expect(
        clippy::unnecessary_literal_bound,
        reason = "an implementation can give a name that it holds"
    )]
    fn class_name(&self) -> &str {
        "Symfony\\Component\\Notifier\\NotifierInterface@anonymous"
    }
}

/// A service locator of channels (`ContainerInterface`).
pub trait ChannelLocator: Send + Sync {
    /// `has($name)`.
    fn has(&self, name: &str) -> bool;

    /// `get($name)`.
    ///
    /// # Errors
    ///
    /// What the container throws.
    fn get(&self, name: &str) -> Result<SharedChannel>;
}

/// `ChannelInterface[]|ContainerInterface $channels`.
#[derive(Clone)]
pub enum Channels {
    /// An array of channels by name.
    Map(Vec<(String, SharedChannel)>),
    /// A container.
    Locator(Arc<dyn ChannelLocator>),
}

/// `final class Notifier implements NotifierInterface,
/// AdminRecipientsProviderInterface`.
pub struct Notifier {
    channels: Channels,
    policy: Option<Arc<dyn ChannelPolicyInterface>>,
    admin_recipients: Mutex<Vec<SharedRecipient>>,
}

impl Notifier {
    /// `Notifier::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Notifier";

    /// `new Notifier($channels, $policy)`.
    pub fn new(channels: Channels, policy: Option<Arc<dyn ChannelPolicyInterface>>) -> Self {
        Self {
            channels,
            policy,
            admin_recipients: Mutex::new(Vec::new()),
        }
    }

    /// `addAdminRecipient($recipient)`.
    pub fn add_admin_recipient(&self, recipient: SharedRecipient) {
        self.admin_recipients
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(recipient);
    }

    fn channel(&self, name: &str) -> Result<Option<SharedChannel>> {
        match &self.channels {
            Channels::Map(map) => Ok(map.iter().find(|(n, _)| n == name).map(|(_, c)| c.clone())),
            Channels::Locator(locator) => {
                if locator.has(name) {
                    locator.get(name).map(Some)
                } else {
                    Ok(None)
                }
            }
        }
    }

    /// The first part of `getChannels($notification, $recipient)`: the
    /// channel names.
    fn channel_names(
        &self,
        notification: &SharedNotification,
        recipient: &dyn RecipientInterface,
    ) -> Result<Vec<String>> {
        let mut channels = notification.get_channels(recipient);
        if channels.is_empty() {
            let error_prefix = format!(
                "Unable to determine which channels to use to send the \"{}\" notification",
                notification.class()
            );
            let error = "you should either pass channels in the constructor, override its \"getChannels()\" method";
            let Some(policy) = &self.policy else {
                return Err(Error::logic(format!(
                    "{error_prefix}; {error}, or configure a \"{}\".",
                    ChannelPolicy::CLASS
                )));
            };
            // The policy's InvalidArgumentException goes up as it is.
            channels = policy.get_channels(&notification.get_importance())?;
            if channels.is_empty() {
                return Err(Error::logic(format!(
                    "{error_prefix}; the \"{}\" returns no channels for importance \"{}\"; {error}.",
                    ChannelPolicy::CLASS,
                    notification.get_importance()
                )));
            }
        }

        Ok(channels)
    }

    /// One step of the `getChannels()` generator: the channel of
    /// `channel_name` and its transport name.
    fn resolve(
        &self,
        channel_name: String,
        notification: &SharedNotification,
        recipient: &dyn RecipientInterface,
    ) -> Result<(SharedChannel, Option<String>)> {
        {
            let (name, transport_name) = match channel_name.split_once('/') {
                Some((name, transport)) => (name.to_owned(), Some(transport.to_owned())),
                None => (channel_name, None),
            };
            let Some(channel) = self.channel(&name)? else {
                return Err(Error::logic(format!(
                    "The \"{name}\" channel does not exist."
                )));
            };
            let is_sms = (&*channel as &dyn std::any::Any)
                .downcast_ref::<MessageChannel>()
                .is_some_and(|c| c.kind() == Kind::Sms);
            let no_recipient = (recipient as &dyn std::any::Any).is::<NoRecipient>();
            if is_sms && no_recipient {
                return Err(Error::logic(format!(
                    "The \"{name}\" channel needs a Recipient."
                )));
            }
            if !channel.supports(notification, recipient) {
                return Err(Error::logic(format!(
                    "The \"{name}\" channel is not supported."
                )));
            }
            Ok((channel, transport_name))
        }
    }
}

impl NotifierInterface for Notifier {
    fn send(
        &self,
        notification: &SharedNotification,
        recipients: &[SharedRecipient],
    ) -> Result<()> {
        let no_recipient: [SharedRecipient; 1] = [Arc::new(NoRecipient)];
        let recipients = if recipients.is_empty() {
            &no_recipient[..]
        } else {
            recipients
        };
        for recipient in recipients {
            // PHP's generator checks one channel and notifies it before it
            // checks the next one.
            for channel_name in self.channel_names(notification, &**recipient)? {
                let (channel, transport_name) =
                    self.resolve(channel_name, notification, &**recipient)?;
                channel.notify(notification, &**recipient, transport_name.as_deref())?;
            }
        }
        Ok(())
    }

    fn as_admin_recipients_provider(&self) -> Option<&dyn AdminRecipientsProviderInterface> {
        Some(self)
    }

    fn class_name(&self) -> &str {
        Self::CLASS
    }
}

impl AdminRecipientsProviderInterface for Notifier {
    fn get_admin_recipients(&self) -> Vec<SharedRecipient> {
        self.admin_recipients
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}
