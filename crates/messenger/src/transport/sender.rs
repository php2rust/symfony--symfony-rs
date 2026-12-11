//! Port of Symfony\Component\Messenger\Transport\Sender\SenderInterface.php,
//! SendersLocatorInterface.php and SendersLocator.php, and of the
//! `#[AsMessage]` attribute's `transport`: which senders get a message.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Transport/Sender/SenderInterface.php Transport/Sender/SendersLocatorInterface.php Transport/Sender/SendersLocator.php Attribute/AsMessage.php

use std::sync::Arc;

use crate::Envelope;
use crate::container::ContainerInterface;
use crate::exception::{ExceptionClass, MessengerException, Result};
use crate::handler::HandlersLocator;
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

    /// `getTransportNamesFromAttribute()`.
    fn get_transport_names_from_attribute(&self, envelope: &Envelope) -> Vec<String> {
        let message = envelope.get_message();
        let mut classes = vec![message.class().to_owned()];
        if let Some(info) = message.class_info() {
            for class in info.parents.iter().chain(&info.interfaces) {
                if !classes.contains(class) {
                    classes.push(class.clone());
                }
            }
        }
        classes
            .iter()
            .flat_map(|class| self.attributes.of(class))
            .flat_map(|as_message| as_message.transport.iter().cloned())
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

        let mut seen: Vec<&str> = Vec::new();
        for r#type in HandlersLocator::list_types(envelope) {
            if r#type.ends_with('*') && !seen.is_empty() {
                // the '*' acts as a fallback, if other senders already matched
                // with previous types, skip the senders bound to the fallback
                continue;
            }
            let Some((_, aliases)) = self.senders_map.iter().find(|(t, _)| *t == r#type) else {
                continue;
            };
            for sender_alias in aliases {
                if !seen.contains(&sender_alias.as_str()) {
                    seen.push(sender_alias);
                    self.get_sender_from_alias(sender_alias, &mut senders)?;
                }
            }
        }

        // Let the configuration-driven map upper override message attributes,
        // this allows environment-specific configuration overriding hardcoded
        // transport name.
        if !seen.is_empty() {
            return Ok(senders);
        }

        for sender_alias in self.get_transport_names_from_attribute(envelope) {
            self.get_sender_from_alias(&sender_alias, &mut senders)?;
        }
        Ok(senders)
    }
}
