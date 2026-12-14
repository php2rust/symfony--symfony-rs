//! Port of symfony/notifier Transport.php: the DSN builder.
//!
//! No bridge is ported: the default factories are `NullTransportFactory`
//! only (upstream adds each bridge factory whose class exists).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Transport.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;

use crate::transport::{
    Dsn, NullTransportFactory, RoundRobinTransport, SharedTransport, TransportFactoryInterface,
    Transports, failover_transport,
};
use crate::{Error, Result};

/// A shared factory.
pub type SharedFactory = Arc<dyn TransportFactoryInterface>;

/// `final class Transport`.
#[derive(Clone)]
pub struct Transport {
    factories: Vec<SharedFactory>,
}

impl std::fmt::Debug for Transport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Transport")
            .field("factories", &self.factories.len())
            .finish()
    }
}

/// `preg_split('/\s++<separator>\s++/', $dsn)`: the parts around a
/// separator with whitespace on both sides.
fn split(dsn: &str, separator: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut rest = dsn;
    let mut start = 0;
    loop {
        let Some(at) = rest[start..].find(separator).map(|i| i + start) else {
            parts.push(rest.to_owned());
            return parts;
        };
        let before = rest[..at].trim_end_matches(|c: char| c.is_ascii_whitespace());
        let after_start = at + separator.len();
        let after = rest[after_start..].trim_start_matches(|c: char| c.is_ascii_whitespace());
        let has_before = before.len() < at;
        let has_after = after.len() < rest.len() - after_start;
        if has_before && has_after {
            parts.push(before.to_owned());
            rest = after;
            start = 0;
        } else {
            start = after_start;
        }
    }
}

impl Transport {
    /// `Transport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Transport";

    /// `new Transport($factories)`.
    pub fn new(factories: Vec<SharedFactory>) -> Self {
        Self { factories }
    }

    /// `getDefaultFactories($dispatcher, $client)`.
    pub fn default_factories(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Vec<SharedFactory> {
        vec![Arc::new(NullTransportFactory::new(dispatcher))]
    }

    /// `Transport::fromDsn($dsn, $dispatcher, $client)`.
    ///
    /// # Errors
    ///
    /// What `fromString()` throws.
    pub fn from_dsn(
        dsn: &str,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<SharedTransport> {
        Self::new(Self::default_factories(dispatcher)).from_string(dsn)
    }

    /// `Transport::fromDsns($dsns, $dispatcher, $client)`.
    ///
    /// # Errors
    ///
    /// What `fromStrings()` throws.
    pub fn from_dsns(
        dsns: &[(String, String)],
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Transports> {
        Self::new(Self::default_factories(dispatcher)).from_strings(dsns)
    }

    /// `fromStrings($dsns)`.
    ///
    /// # Errors
    ///
    /// What `fromString()` throws.
    #[expect(clippy::wrong_self_convention, reason = "upstream's method name")]
    pub fn from_strings(&self, dsns: &[(String, String)]) -> Result<Transports> {
        let mut transports = Vec::new();
        for (name, dsn) in dsns {
            transports.push((name.clone(), self.from_string(dsn)?));
        }
        Ok(Transports::new(transports))
    }

    /// `fromString($dsn)`: `a || b` is a failover, `a && b` a round robin.
    ///
    /// # Errors
    ///
    /// What the DSN and the factories throw.
    #[expect(clippy::wrong_self_convention, reason = "upstream's method name")]
    pub fn from_string(&self, dsn: &str) -> Result<SharedTransport> {
        let dsns = split(dsn, "||");
        if dsns.len() > 1 {
            return Ok(Arc::new(failover_transport(
                self.create_from_dsns(&dsns)?,
                None,
            )?));
        }
        let dsns = split(dsn, "&&");
        if dsns.len() > 1 {
            return Ok(Arc::new(RoundRobinTransport::new(
                self.create_from_dsns(&dsns)?,
                None,
            )?));
        }
        self.from_dsn_object(&Dsn::new(dsn)?)
    }

    /// `fromDsnObject($dsn)`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException` when no factory supports the DSN.
    #[expect(clippy::wrong_self_convention, reason = "upstream's method name")]
    pub fn from_dsn_object(&self, dsn: &Dsn) -> Result<SharedTransport> {
        for factory in &self.factories {
            if factory.supports(dsn) {
                return factory.create(dsn);
            }
        }
        Err(Error::unsupported_scheme(dsn, None, &[]))
    }

    fn create_from_dsns(&self, dsns: &[String]) -> Result<Vec<SharedTransport>> {
        dsns.iter()
            .map(|dsn| self.from_dsn_object(&Dsn::new(dsn)?))
            .collect()
    }
}
