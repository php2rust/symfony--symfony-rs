//! Port of Symfony\Component\Mailer\Transport\Transports.php: named
//! transports; a message's `X-Transport` header picks one (and is
//! removed), else the first is used.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/Transports.php

use std::fmt;

use crate::exception::{Error, Result};
use crate::sent_message::SentMessage;
use crate::shared::{EnvelopeRef, SharedMessage};
use crate::transport::transport_interface::{SharedTransport, TransportInterface};

/// `final class Transports implements TransportInterface`.
pub struct Transports {
    transports: Vec<(String, SharedTransport)>,
}

impl fmt::Debug for Transports {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Transports({self})")
    }
}

impl Transports {
    /// `Transports::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Mailer\\Transport\\Transports";

    /// `new Transports($transports)`: by name, the first the default (a
    /// name given again replaces the transport in its place).
    ///
    /// # Errors
    ///
    /// The `LogicException` for no transport.
    pub fn new(transports: impl IntoIterator<Item = (String, SharedTransport)>) -> Result<Self> {
        let mut list: Vec<(String, SharedTransport)> = Vec::new();
        for (name, transport) in transports {
            match list.iter_mut().find(|(n, _)| *n == name) {
                Some(entry) => entry.1 = transport,
                None => list.push((name, transport)),
            }
        }
        if list.is_empty() {
            return Err(Error::logic(format!(
                "\"{}\" must have at least one transport configured.",
                Self::CLASS
            )));
        }
        Ok(Self { transports: list })
    }

    /// `close()`: stops the SMTP transports, which reconnect on the next
    /// message.
    ///
    /// # Errors
    ///
    /// What the first `stop()` that fails throws.
    pub fn close(&self) -> Result<()> {
        self.transports
            .iter()
            .try_for_each(|(_, transport)| transport.stop_connection())
    }
}

impl TransportInterface for Transports {
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        // the default is the first transport given
        let default = &self.transports[0].1;
        let header = message
            .with_headers(|headers| {
                headers
                    .get_header_body("X-Transport")
                    .map(|body| match body {
                        symfony_mime::header::HeaderBody::Text(text) => {
                            String::from_utf8_lossy(&text).into_owned()
                        }
                        _ => String::new(),
                    })
            })
            .flatten();
        let Some(transport) = header else {
            return default.send(message, envelope);
        };
        message.with_headers_mut(|headers| headers.remove("X-Transport"));
        let Some((_, selected)) = self.transports.iter().find(|(n, _)| *n == transport) else {
            let names: Vec<&str> = self.transports.iter().map(|(n, _)| n.as_str()).collect();
            return Err(Error::invalid_argument(format!(
                "The \"{transport}\" transport does not exist (available transports: \"{}\").",
                names.join("\", \"")
            )));
        };
        selected.send(message, envelope).inspect_err(|_| {
            message.with_headers_mut(|headers| {
                let _ = headers.add_text_header("X-Transport", transport.as_bytes());
            });
        })
    }
}

impl fmt::Display for Transports {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = self.transports.iter().map(|(n, _)| n.as_str()).collect();
        write!(f, "[{}]", names.join(","))
    }
}
