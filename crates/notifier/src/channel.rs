//! Port of symfony/notifier Channel: `ChannelInterface`,
//! `ChannelPolicyInterface`, `ChannelPolicy`, `AbstractChannel` and the
//! channels.
//!
//! The chat, SMS, push and desktop channels differ only in the message
//! they make: one type, [`MessageChannel`], with a [`Kind`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Channel/ChannelInterface.php Channel/ChannelPolicyInterface.php Channel/ChannelPolicy.php Channel/AbstractChannel.php Channel/ChatChannel.php Channel/SmsChannel.php Channel/PushChannel.php Channel/DesktopChannel.php

#[cfg(feature = "http-foundation")]
pub mod browser_channel;
#[cfg(feature = "http-foundation")]
pub use browser_channel::BrowserChannel;
#[cfg(feature = "mailer")]
pub mod email_channel;
use std::any::Any;
use std::sync::Arc;

#[cfg(feature = "mailer")]
pub use email_channel::EmailChannel;

use crate::bus::SharedBus;
use crate::message::{ChatMessage, DesktopMessage, PushMessage, SharedMessage, SmsMessage};
use crate::notification::{Notification, SharedNotification};
use crate::recipient::RecipientInterface;
use crate::transport::SharedTransport;
use crate::{Error, Result};

/// `ChannelInterface`.
pub trait ChannelInterface: Any + Send + Sync {
    /// `$channel::class`.
    fn class(&self) -> &str;

    /// `notify($notification, $recipient, $transportName)`.
    ///
    /// # Errors
    ///
    /// What the transport or the bus throws.
    fn notify(
        &self,
        notification: &SharedNotification,
        recipient: &dyn RecipientInterface,
        transport_name: Option<&str>,
    ) -> Result<()>;

    /// `supports($notification, $recipient)`.
    fn supports(&self, notification: &Notification, recipient: &dyn RecipientInterface) -> bool;
}

/// A shared channel.
pub type SharedChannel = Arc<dyn ChannelInterface>;

/// `ChannelPolicyInterface`.
pub trait ChannelPolicyInterface: Send + Sync {
    /// `getChannels($importance)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an importance without channels.
    fn get_channels(&self, importance: &str) -> Result<Vec<String>>;
}

/// `final class ChannelPolicy implements ChannelPolicyInterface`.
#[derive(Debug, Clone, Default)]
pub struct ChannelPolicy {
    policy: Vec<(String, Vec<String>)>,
}

impl ChannelPolicy {
    /// `ChannelPolicy::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Channel\\ChannelPolicy";

    /// `new ChannelPolicy($policy)`.
    pub fn new(policy: Vec<(String, Vec<String>)>) -> Self {
        Self { policy }
    }
}

impl ChannelPolicyInterface for ChannelPolicy {
    fn get_channels(&self, importance: &str) -> Result<Vec<String>> {
        self.policy
            .iter()
            .find(|(i, _)| i == importance)
            .map(|(_, channels)| channels.clone())
            .ok_or_else(|| {
                Error::invalid_argument(format!(
                    "Importance \"{importance}\" is not defined in the Policy."
                ))
            })
    }
}

/// Which channel class a [`MessageChannel`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `ChatChannel`.
    Chat,
    /// `SmsChannel`.
    Sms,
    /// `PushChannel`.
    Push,
    /// `DesktopChannel`.
    Desktop,
}

impl Kind {
    /// The class name.
    pub fn class(self) -> &'static str {
        match self {
            Self::Chat => "Symfony\\Component\\Notifier\\Channel\\ChatChannel",
            Self::Sms => "Symfony\\Component\\Notifier\\Channel\\SmsChannel",
            Self::Push => "Symfony\\Component\\Notifier\\Channel\\PushChannel",
            Self::Desktop => "Symfony\\Component\\Notifier\\Channel\\DesktopChannel",
        }
    }
}

/// `abstract class AbstractChannel`: a transport or a bus.
#[derive(Clone)]
pub struct AbstractChannel {
    transport: Option<SharedTransport>,
    bus: Option<SharedBus>,
}

impl AbstractChannel {
    /// `__construct($transport, $bus)` of the channel class `class`.
    ///
    /// # Errors
    ///
    /// `LogicException` when both are `None`.
    pub fn new(
        class: &str,
        transport: Option<SharedTransport>,
        bus: Option<SharedBus>,
    ) -> Result<Self> {
        if transport.is_none() && bus.is_none() {
            return Err(Error::logic(format!(
                "\"{class}\" needs a Transport or a Bus but both cannot be \"null\"."
            )));
        }
        Ok(Self { transport, bus })
    }

    /// `$this->transport->send($message)`, or `$this->bus->dispatch($message)`
    /// when there is a bus.
    ///
    /// # Errors
    ///
    /// What the transport or the bus throws.
    pub fn send(&self, message: &SharedMessage) -> Result<()> {
        if let Some(bus) = &self.bus {
            return bus.dispatch(message);
        }
        match &self.transport {
            Some(transport) => transport.send(message).map(|_| ()),
            None => Ok(()),
        }
    }
}

/// `ChatChannel`, `SmsChannel`, `PushChannel` and `DesktopChannel`.
#[derive(Clone)]
pub struct MessageChannel {
    kind: Kind,
    base: AbstractChannel,
}

impl std::fmt::Debug for MessageChannel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.kind.class())
    }
}

impl MessageChannel {
    /// `new ChatChannel($transport, $bus)` (and the others).
    ///
    /// # Errors
    ///
    /// `LogicException` when both are `None`.
    pub fn new(
        kind: Kind,
        transport: Option<SharedTransport>,
        bus: Option<SharedBus>,
    ) -> Result<Self> {
        Ok(Self {
            kind,
            base: AbstractChannel::new(kind.class(), transport, bus)?,
        })
    }

    /// The class.
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// The message the notification gives (its `as*Message()`), or the
    /// message's `fromNotification()`.
    fn message(
        &self,
        notification: &SharedNotification,
        recipient: &dyn RecipientInterface,
        transport_name: Option<&str>,
    ) -> Result<SharedMessage> {
        let hooks = notification.hooks();
        let from_hooks = hooks.and_then(|h| match self.kind {
            Kind::Chat => h.as_chat_message(notification, recipient, transport_name),
            Kind::Sms => h.as_sms_message(notification, recipient, transport_name),
            Kind::Push => h.as_push_message(notification, recipient, transport_name),
            Kind::Desktop => h.as_desktop_message(notification, recipient, transport_name),
        });
        if let Some(message) = from_hooks.transpose()?.flatten() {
            if let Some(name) = transport_name {
                set_transport(&message, name)?;
            }
            return Ok(message);
        }
        let message: SharedMessage = match self.kind {
            Kind::Chat => {
                let message = ChatMessage::from_notification(notification);
                if transport_name.is_some() {
                    message.set_transport(transport_name);
                }
                Arc::new(message)
            }
            Kind::Sms => {
                let message = SmsMessage::from_notification(notification, recipient)?;
                if transport_name.is_some() {
                    message.set_transport(transport_name);
                }
                Arc::new(message)
            }
            Kind::Push => {
                let message = PushMessage::from_notification(notification);
                if transport_name.is_some() {
                    message.set_transport(transport_name);
                }
                Arc::new(message)
            }
            Kind::Desktop => {
                let message = DesktopMessage::from_notification(notification);
                if let Some(name) = transport_name {
                    message.set_transport(name);
                }
                Arc::new(message)
            }
        };
        Ok(message)
    }
}

/// `$message->transport($transportName)` of a message a notification
/// made.
fn set_transport(message: &SharedMessage, name: &str) -> Result<()> {
    if let Some(m) = message.downcast_ref::<ChatMessage>() {
        m.set_transport(Some(name));
    } else if let Some(m) = message.downcast_ref::<SmsMessage>() {
        m.set_transport(Some(name));
    } else if let Some(m) = message.downcast_ref::<PushMessage>() {
        m.set_transport(Some(name));
    } else if let Some(m) = message.downcast_ref::<DesktopMessage>() {
        m.set_transport(name);
    } else {
        return Err(Error::other(
            vec!["Error".to_owned(), "Throwable".to_owned()],
            format!("Call to undefined method {}::transport()", message.class()),
        ));
    }
    Ok(())
}

impl ChannelInterface for MessageChannel {
    fn class(&self) -> &str {
        self.kind.class()
    }

    fn notify(
        &self,
        notification: &SharedNotification,
        recipient: &dyn RecipientInterface,
        transport_name: Option<&str>,
    ) -> Result<()> {
        let message = self.message(notification, recipient, transport_name)?;
        self.base.send(&message)
    }

    fn supports(&self, _notification: &Notification, recipient: &dyn RecipientInterface) -> bool {
        match self.kind {
            Kind::Sms => recipient.phone().is_some(),
            _ => true,
        }
    }
}
