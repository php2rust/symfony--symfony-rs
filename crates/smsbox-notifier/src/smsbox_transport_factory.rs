//! Port of Symfony\Component\Notifier\Bridge\Smsbox\SmsboxTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/smsbox-notifier SmsboxTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::text;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::SmsboxTransport;
use crate::enums::{Mode, Strategy};

const SCHEME: &str = "smsbox";

/// `final class SmsboxTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct SmsboxTransportFactory {
    base: AbstractTransportFactory,
}

impl SmsboxTransportFactory {
    /// `new SmsboxTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `SmsboxTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`,
    /// `MissingRequiredOptionException`; PHP's `ValueError` or
    /// `TypeError` for an unknown mode or strategy.
    pub fn create_smsbox(&self, dsn: &Dsn) -> Result<SmsboxTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let api_key = AbstractTransportFactory::get_user(dsn)?;
        let mode = Mode::from_value(&text(&dsn.get_required_option("mode")?))?;
        let strategy = Strategy::from_value(&dsn.get_required_option("strategy")?)?;
        let sender = if Mode::Expert == mode {
            Some(text(&dsn.get_required_option("sender")?))
        } else {
            dsn.get_string_option("sender")
        };

        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        let transport = SmsboxTransport::new(
            &api_key,
            mode,
            strategy,
            sender.as_deref(),
            self.base.client().cloned(),
            self.base.dispatcher().cloned(),
        )?;
        transport
            .set_host(host)
            .set_port(port)
            .set_ssl(AbstractTransportFactory::get_ssl(dsn));
        Ok(transport)
    }
}

impl TransportFactoryInterface for SmsboxTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_smsbox(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
