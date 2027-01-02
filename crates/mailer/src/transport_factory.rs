//! Port of Symfony\Component\Mailer\Transport.php: builds a transport from
//! a DSN string, with `failover(...)` and `roundrobin(...)` groups.
//!
//! No bridge is ported, so the default factories are the null factory
//! only: the SMTP, sendmail and native factories come with their
//! transports.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, Value};
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
#[cfg(feature = "rate-limiter")]
use symfony_rate_limiter::RateLimiterFactoryInterface;

use crate::exception::{Error, Result};
use crate::transport::abstract_transport_factory::AbstractTransportFactory;
use crate::transport::dsn::Dsn;
use crate::transport::native_transport_factory::NativeTransportFactory;
use crate::transport::null_transport_factory::NullTransportFactory;
use crate::transport::round_robin_transport::{Kind, RoundRobinTransport};
use crate::transport::sendmail_transport_factory::SendmailTransportFactory;
use crate::transport::smtp::EsmtpTransportFactory;
use crate::transport::transport_factory_interface::SharedTransportFactory;
use crate::transport::transport_interface::SharedTransport;
use crate::transport::transports::Transports;

/// The group keywords, in the order upstream tries them.
const KEYWORDS: [(&str, Kind); 2] = [
    ("failover", Kind::Failover),
    ("roundrobin", Kind::RoundRobin),
];

/// What gives the factories of an `iterable` that is no array (a
/// container's `RewindableGenerator`), each time they are walked.
pub type FactoryIterable =
    Arc<dyn Fn() -> Box<dyn Iterator<Item = SharedTransportFactory>> + Send + Sync>;

/// `ContainerInterface $rateLimiterLocator`: the rate limiter of the
/// transport of a name; `None` stands for the `NotFoundExceptionInterface`.
#[cfg(feature = "rate-limiter")]
pub type RateLimiterLocator =
    Arc<dyn Fn(&str) -> Result<Option<Arc<dyn RateLimiterFactoryInterface>>> + Send + Sync>;

/// The `iterable $factories`.
#[derive(Clone)]
enum Factories {
    List(Vec<SharedTransportFactory>),
    Iterable(FactoryIterable),
}

/// `final class Transport`.
#[derive(Clone)]
pub struct Transport {
    factories: Factories,
    #[cfg(feature = "rate-limiter")]
    rate_limiters: Option<RateLimiterLocator>,
}

impl std::fmt::Debug for Transport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut debug = f.debug_struct("Transport");
        match &self.factories {
            Factories::List(list) => debug.field("factories", &list.len()),
            Factories::Iterable(_) => debug.field("factories", &"iterable"),
        };
        debug.finish_non_exhaustive()
    }
}

impl Transport {
    /// `new Transport($factories)`.
    pub fn new(factories: Vec<SharedTransportFactory>) -> Self {
        Self {
            factories: Factories::List(factories),
            #[cfg(feature = "rate-limiter")]
            rate_limiters: None,
        }
    }

    /// The same for an iterable that is walked at each use: a factory is
    /// made only when the factories before it do not support the DSN.
    pub fn with_iterable(factories: FactoryIterable) -> Self {
        Self {
            factories: Factories::Iterable(factories),
            #[cfg(feature = "rate-limiter")]
            rate_limiters: None,
        }
    }

    /// `new Transport($factories, $rateLimiterLocator)`: the rate limiters
    /// of the transports of [`Transport::from_strings`], by name.
    #[cfg(feature = "rate-limiter")]
    #[must_use]
    pub fn with_rate_limiters(mut self, rate_limiters: RateLimiterLocator) -> Self {
        self.rate_limiters = Some(rate_limiters);
        self
    }

    /// `Transport::fromDsn($dsn, $dispatcher, $client, $logger)`.
    ///
    /// # Errors
    ///
    /// What [`Transport::from_string`] throws.
    pub fn from_dsn(
        dsn: &str,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Result<SharedTransport> {
        Self::new(Self::get_default_factories(dispatcher, logger)).from_string(dsn)
    }

    /// `Transport::fromDsns($dsns, $dispatcher, $client, $logger)`.
    ///
    /// # Errors
    ///
    /// What [`Transport::from_strings`] throws.
    pub fn from_dsns(
        dsns: Vec<(String, String)>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Result<Transports> {
        Self::new(Self::get_default_factories(dispatcher, logger)).from_strings(dsns)
    }

    /// `fromStrings($dsns)`: a transport by name.
    ///
    /// # Errors
    ///
    /// What [`Transport::from_string`] and `new Transports()` throw.
    #[expect(clippy::wrong_self_convention, reason = "upstream's method name")]
    pub fn from_strings(&self, dsns: Vec<(String, String)>) -> Result<Transports> {
        let mut transports = Vec::with_capacity(dsns.len());
        for (name, dsn) in dsns {
            #[cfg(feature = "rate-limiter")]
            let transport = {
                let rate_limiter = match &self.rate_limiters {
                    Some(locator) => locator(&name)?,
                    None => None,
                };
                self.from_string_with_rate_limiter(&dsn, rate_limiter)?
            };
            #[cfg(not(feature = "rate-limiter"))]
            let transport = self.from_string(&dsn)?;
            transports.push((name, transport));
        }
        Transports::new(transports)
    }

    /// `fromString($dsn)`.
    ///
    /// # Errors
    ///
    /// The `InvalidArgumentException` for an invalid DSN or text after it,
    /// and what the factories throw.
    #[expect(clippy::wrong_self_convention, reason = "upstream's method name")]
    pub fn from_string(&self, dsn: &str) -> Result<SharedTransport> {
        let (transport, offset) = self.parse_dsn(dsn.as_bytes(), 0)?;
        if offset != dsn.len() {
            return Err(Error::invalid_argument(
                "The mailer DSN has some garbage at the end.",
            ));
        }
        Ok(transport)
    }

    /// `fromString($dsn, $rateLimiter)`: the rate limiter is for a
    /// transport that extends `AbstractTransport`; another one (a failover
    /// group) ignores it.
    ///
    /// # Errors
    ///
    /// What [`Transport::from_string`] throws.
    #[cfg(feature = "rate-limiter")]
    #[expect(clippy::wrong_self_convention, reason = "upstream's method name")]
    pub fn from_string_with_rate_limiter(
        &self,
        dsn: &str,
        rate_limiter: Option<Arc<dyn RateLimiterFactoryInterface>>,
    ) -> Result<SharedTransport> {
        let transport = self.from_string(dsn)?;
        if let Some(rate_limiter) = rate_limiter {
            transport.set_rate_limiter_factory(rate_limiter);
        }
        Ok(transport)
    }

    /// `parseDsn($dsn, $offset)`: the transport and the offset after it.
    fn parse_dsn(&self, dsn: &[u8], offset: usize) -> Result<(SharedTransport, usize)> {
        let mut offset = offset;
        for (name, kind) in KEYWORDS {
            let keyword = format!("{name}(");
            if dsn
                .get(offset..)
                .is_some_and(|rest| rest.starts_with(keyword.as_bytes()))
            {
                offset += keyword.len() - 1;
                // preg_match('{\(([^()]|(?R))*\)}A', ...): a balanced group
                if !balanced_group_at(dsn, offset) {
                    continue;
                }
                offset += 1;
                let mut args = Vec::new();
                loop {
                    let (arg, next) = self.parse_dsn(dsn, offset)?;
                    offset = next;
                    args.push(arg);
                    if offset == dsn.len() {
                        break;
                    }
                    offset += 1;
                    if dsn[offset - 1] == b')' {
                        break;
                    }
                }
                // substr($dsn, $offset + 1, strcspn($dsn, ' )', $offset + 1))
                let options = dsn.get(offset + 1..).unwrap_or_default();
                let end = options
                    .iter()
                    .position(|b| matches!(b, b' ' | b')'))
                    .unwrap_or(options.len());
                let query = php2rs_compatibility_tools::value::vars::parse_str(&options[..end]);
                let period = query
                    .get(&Key::from("retry_period"))
                    .cloned()
                    .unwrap_or(Value::Null);
                let transport = if period.is_truthy() {
                    // (int) $period; 'retry_period='.$period ("Array" for
                    // an array)
                    let length = period
                        .to_php_string()
                        .map_or("Array".len(), |text| text.len());
                    let transport = Self::group(
                        kind,
                        args,
                        Some(php2rs_compatibility_tools::value::ops::to_int(&period)),
                    )?;
                    (transport, offset + "retry_period=".len() + length + 1)
                } else {
                    (Self::group(kind, args, None)?, offset)
                };
                return Ok(transport);
            }
        }

        // preg_match('{(\w+)\(}A', ...)
        let word = dsn
            .get(offset..)
            .unwrap_or_default()
            .iter()
            .take_while(|b| b.is_ascii_alphanumeric() || **b == b'_')
            .count();
        if word > 0 && dsn.get(offset + word) == Some(&b'(') {
            let names: Vec<&str> = KEYWORDS.iter().map(|(name, _)| *name).collect();
            return Err(Error::invalid_argument(format!(
                "The \"{}\" keyword is not valid (valid ones are \"{}\"), ",
                String::from_utf8_lossy(&dsn[offset..offset + word]),
                names.join("\", \"")
            )));
        }

        // strcspn($dsn, ' )', $offset)
        let rest = dsn.get(offset..).unwrap_or_default();
        let pos = rest
            .iter()
            .take_while(|b| **b != b' ' && **b != b')')
            .count();
        if pos > 0 {
            let part = String::from_utf8_lossy(&rest[..pos]);
            return Ok((
                self.from_dsn_object(&Dsn::from_string(&part)?)?,
                offset + pos,
            ));
        }
        let part = String::from_utf8_lossy(rest);
        Ok((self.from_dsn_object(&Dsn::from_string(&part)?)?, dsn.len()))
    }

    fn group(
        kind: Kind,
        args: Vec<SharedTransport>,
        period: Option<i64>,
    ) -> Result<SharedTransport> {
        Ok(Arc::new(match kind {
            Kind::Failover => RoundRobinTransport::failover(args, period, None)?,
            Kind::RoundRobin => RoundRobinTransport::new(args, period, None)?,
        }))
    }

    /// `fromDsnObject($dsn)`: the transport of the first factory that
    /// supports the DSN.
    ///
    /// # Errors
    ///
    /// The `UnsupportedSchemeException` when no factory supports it, and
    /// what the factory throws.
    #[expect(clippy::wrong_self_convention, reason = "upstream's method name")]
    pub fn from_dsn_object(&self, dsn: &Dsn) -> Result<SharedTransport> {
        let factories: Box<dyn Iterator<Item = SharedTransportFactory>> = match &self.factories {
            Factories::List(list) => Box::new(list.clone().into_iter()),
            Factories::Iterable(iterable) => iterable(),
        };
        for factory in factories {
            if factory.supports(dsn) {
                return factory.create(dsn);
            }
        }
        Err(Error::unsupported_scheme(dsn, None, &[]))
    }

    /// `Transport::getDefaultFactories($dispatcher, $client, $logger)`.
    pub fn get_default_factories(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Vec<SharedTransportFactory> {
        let base = AbstractTransportFactory::new(dispatcher, logger);
        vec![
            Arc::new(NullTransportFactory::new(base.clone())),
            Arc::new(SendmailTransportFactory::new(base.clone())),
            Arc::new(EsmtpTransportFactory::new(base.clone())),
            Arc::new(NativeTransportFactory::new(base)),
        ]
    }
}

/// Whether a parenthesized group with balanced parentheses starts at
/// `offset`.
fn balanced_group_at(dsn: &[u8], offset: usize) -> bool {
    if dsn.get(offset) != Some(&b'(') {
        return false;
    }
    let mut depth = 0usize;
    for &byte in &dsn[offset..] {
        match byte {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}
