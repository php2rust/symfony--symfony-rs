//! Port of symfony/notifier Transport/Transports.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Transport/Transports.php

use super::transport_interface::{SharedTransport, TransportInterface};
use crate::message::{MessageInterface, SentMessage, SharedMessage};
use crate::{Error, Result};

/// `final class Transports implements TransportInterface`: named
/// transports, in their order.
#[derive(Clone, Default)]
pub struct Transports {
    transports: Vec<(String, SharedTransport)>,
}

impl std::fmt::Debug for Transports {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&TransportInterface::to_string(self))
    }
}

impl Transports {
    /// `Transports::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Transport\\Transports";

    /// `new Transports($transports)`: a later name replaces an earlier one
    /// in its place.
    pub fn new(transports: impl IntoIterator<Item = (String, SharedTransport)>) -> Self {
        let mut list: Vec<(String, SharedTransport)> = Vec::new();
        for (name, transport) in transports {
            match list.iter_mut().find(|(n, _)| *n == name) {
                Some(entry) => entry.1 = transport,
                None => list.push((name, transport)),
            }
        }
        Self { transports: list }
    }

    /// The transports by name.
    pub fn transports(&self) -> &[(String, SharedTransport)] {
        &self.transports
    }

    fn names(&self) -> String {
        self.transports
            .iter()
            .map(|(n, _)| n.as_str())
            .collect::<Vec<_>>()
            .join("\", \"")
    }
}

impl TransportInterface for Transports {
    fn send(&self, message: &SharedMessage) -> Result<Option<SentMessage>> {
        let Some(name) = message.transport().filter(|t| !t.is_empty() && t != "0") else {
            for (_, transport) in &self.transports {
                if transport.supports(message.as_ref()) {
                    return transport.send(message);
                }
            }
            return Err(Error::logic(format!(
                "None of the available transports support the given message (available transports: \"{}\").",
                self.names()
            )));
        };
        let Some((_, transport)) = self.transports.iter().find(|(n, _)| *n == name) else {
            return Err(Error::invalid_argument(format!(
                "The \"{name}\" transport does not exist (available transports: \"{}\").",
                self.names()
            )));
        };
        if !transport.supports(message.as_ref()) {
            return Err(Error::logic(format!(
                "The \"{name}\" transport does not support the given message."
            )));
        }
        transport.send(message)
    }

    fn supports(&self, message: &dyn MessageInterface) -> bool {
        self.transports.iter().any(|(_, t)| t.supports(message))
    }

    fn to_string(&self) -> String {
        format!(
            "[{}]",
            self.transports
                .iter()
                .map(|(n, _)| n.as_str())
                .collect::<Vec<_>>()
                .join(",")
        )
    }
}
