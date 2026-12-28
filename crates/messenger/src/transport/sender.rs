//! Port of Symfony\Component\Messenger\Transport\Sender\SenderInterface.php,
//! SendersLocatorInterface.php and SendersLocator.php, and of the
//! `#[AsMessage]` attribute's `transport`: which senders get a message.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Transport/Sender/SenderInterface.php Transport/Sender/BatchSenderInterface.php Transport/Sender/SendersLocatorInterface.php Transport/Sender/SendersLocator.php Attribute/AsMessage.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Key;

use super::outbox_sender::OutboxSender;
use crate::Envelope;
use crate::container::ContainerInterface;
use crate::exception::{ExceptionClass, MessengerException, Result};
use crate::handler::{HandlersLocator, MessageClass};
use crate::stamp::TransportNamesStamp;

/// `SenderInterface`.
pub trait SenderInterface: Send + Sync {
    /// `send($envelope)`.
    ///
    /// # Errors
    ///
    /// What the transport throws (an `ExceptionInterface`).
    fn send(&self, envelope: Envelope) -> Result<Envelope>;

    /// `$sender::class`.
    fn class(&self) -> String;

    /// `$sender instanceof BatchSenderInterface`, as one.
    fn as_batch_sender(&self) -> Option<&dyn BatchSenderInterface> {
        None
    }

    /// `$sender instanceof OutboxSender`, as one.
    fn as_outbox_sender(&self) -> Option<&OutboxSender> {
        None
    }
}

/// Envelopes by their key in a batch.
pub type KeyedEnvelopes = Vec<(Key, Envelope)>;

/// `BatchSenderInterface`: a sender that sends several envelopes with as
/// few requests as its transport allows.
pub trait BatchSenderInterface: SenderInterface {
    /// `sendBatch($envelopes)`: the sent envelopes keep the keys of the
    /// given ones.
    ///
    /// # Errors
    ///
    /// A `BatchSendFailedException` when some envelopes could not be sent,
    /// another `ExceptionInterface` when none was sent.
    fn send_batch(&self, envelopes: KeyedEnvelopes) -> Result<KeyedEnvelopes>;
}

/// A shared sender.
pub type Sender = Arc<dyn SenderInterface>;

/// The senders by alias, as `iterator_to_array()` keeps them: a later
/// alias replaces the sender of an earlier one in its place.
pub type Senders = Vec<(String, Sender)>;

/// `SendersLocatorInterface`.
pub trait SendersLocatorInterface: Send + Sync {
    /// `getSenders($envelope)`.
    ///
    /// # Errors
    ///
    /// A `RuntimeException` for an alias the container does not have.
    fn get_senders(&self, envelope: &Envelope) -> Result<Senders>;
}

/// `#[AsMessage(transport: ..., serializedTypeName: ...)]`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AsMessage {
    /// `transport`: `null`, a name or a list.
    pub transport: Vec<String>,
    pub serialized_type_name: Option<String>,
    /// `serializedTypeNameAliases`: other serialized type names that also
    /// decode to this message.
    pub serialized_type_name_aliases: Vec<String>,
}

/// The `#[AsMessage]` attributes of classes and interfaces, as PHP's
/// reflection reads them (in declaration order).
#[derive(Debug, Clone, Default)]
pub struct AsMessageMap(pub Vec<(String, Vec<AsMessage>)>);

impl AsMessageMap {
    fn of(&self, class: &str) -> &[AsMessage] {
        self.0
            .iter()
            .find(|(c, _)| c == class)
            .map_or(&[], |(_, list)| list.as_slice())
    }

    /// The transports that the attributes of `class` itself name.
    pub fn transports(&self, class: &str) -> Vec<String> {
        self.of(class)
            .iter()
            .flat_map(|as_message| as_message.transport.iter().cloned())
            .collect()
    }
}

/// `SendersLocator`.
pub struct SendersLocator {
    senders_map: Vec<(String, Vec<String>)>,
    locator: Arc<dyn ContainerInterface<dyn SenderInterface>>,
    attributes: AsMessageMap,
}

impl std::fmt::Debug for SendersLocator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SendersLocator")
            .field("senders_map", &self.senders_map)
            .finish_non_exhaustive()
    }
}

/// `$array[$key] = $value` on an ordered list.
fn insert(senders: &mut Senders, alias: String, sender: Sender) {
    match senders.iter_mut().find(|(a, _)| *a == alias) {
        Some((_, slot)) => *slot = sender,
        None => senders.push((alias, sender)),
    }
}

impl SendersLocator {
    /// `new SendersLocator($sendersMap, $sendersLocator)`: aliases by type
    /// (class, interface, `Ns\*` or `*`).
    pub fn new(
        senders_map: Vec<(String, Vec<String>)>,
        senders_locator: Arc<dyn ContainerInterface<dyn SenderInterface>>,
    ) -> Self {
        Self {
            senders_map,
            locator: senders_locator,
            attributes: AsMessageMap::default(),
        }
    }

    /// The same, reading `#[AsMessage]` from `attributes`.
    #[must_use]
    pub fn with_attributes(mut self, attributes: AsMessageMap) -> Self {
        self.attributes = attributes;
        self
    }

    /// `getSenderAliases($messageClass, $sendersMap)`: the aliases that
    /// `senders_map` gives to the types of the class; without one, the
    /// transports of the `#[AsMessage]` attributes.
    pub fn get_sender_aliases(
        message_class: &MessageClass,
        senders_map: &[(String, Vec<String>)],
        attributes: &AsMessageMap,
    ) -> Vec<String> {
        let mut sender_aliases: Vec<String> = Vec::new();
        for r#type in HandlersLocator::list_types_for_class(message_class) {
            if r#type.ends_with('*') && !sender_aliases.is_empty() {
                // the '*' acts as a fallback, if other senders already matched
                // with previous types, skip the senders bound to the fallback
                continue;
            }
            let Some((_, aliases)) = senders_map.iter().find(|(t, _)| *t == r#type) else {
                continue;
            };
            for sender_alias in aliases {
                if !sender_aliases.contains(sender_alias) {
                    sender_aliases.push(sender_alias.clone());
                }
            }
        }

        // Let the configuration-driven map override message attributes. This allows
        // environment-specific configuration to override hardcoded transport names.
        if !sender_aliases.is_empty() {
            return sender_aliases;
        }

        // getTransportNamesFromAttribute($messageClass)
        message_class
            .hierarchy()
            .iter()
            .flat_map(|class| attributes.transports(class))
            .collect()
    }

    /// `getSenderFromAlias()`.
    fn get_sender_from_alias(&self, sender_alias: &str, senders: &mut Senders) -> Result<()> {
        let Some(sender) = self
            .locator
            .get(sender_alias)
            .filter(|_| self.locator.has(sender_alias))
        else {
            return Err(MessengerException::new(
                ExceptionClass::Runtime,
                format!("Invalid senders configuration: sender \"{sender_alias}\" is not in the senders locator."),
            )
            .into());
        };
        insert(senders, sender_alias.to_owned(), sender);
        Ok(())
    }
}

impl SendersLocatorInterface for SendersLocator {
    fn get_senders(&self, envelope: &Envelope) -> Result<Senders> {
        let mut senders = Senders::new();
        if let Some(stamp) = envelope.last_of::<TransportNamesStamp>(TransportNamesStamp::CLASS) {
            for sender_alias in stamp.get_transport_names() {
                self.get_sender_from_alias(sender_alias, &mut senders)?;
            }
            return Ok(senders);
        }

        let class = MessageClass::of(envelope.get_message());
        for sender_alias in Self::get_sender_aliases(&class, &self.senders_map, &self.attributes) {
            self.get_sender_from_alias(&sender_alias, &mut senders)?;
        }
        Ok(senders)
    }
}
