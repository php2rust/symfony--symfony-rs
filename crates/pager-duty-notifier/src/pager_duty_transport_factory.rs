//! Port of Symfony\Component\Notifier\Bridge\PagerDuty\PagerDutyTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/pager-duty-notifier PagerDutyTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::PagerDutyTransport;

const SCHEME: &str = "pagerduty";

/// `final class PagerDutyTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct PagerDutyTransportFactory {
    base: AbstractTransportFactory,
}

impl PagerDutyTransportFactory {
    /// `new PagerDutyTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `PagerDutyTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`.
    pub fn create_pager_duty(&self, dsn: &Dsn) -> Result<PagerDutyTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let api_token = AbstractTransportFactory::get_user(dsn)?;
        let host = Self::get_host(dsn)?;

        let transport = PagerDutyTransport::new(
            &api_token,
            self.base.client().cloned(),
            self.base.dispatcher().cloned(),
        )?;
        transport
            .set_host(Some(host))
            .set_port(dsn.get_port(None))
            .set_ssl(AbstractTransportFactory::get_ssl(dsn));
        Ok(transport)
    }

    /// The DSN's host: a `*.pagerduty.com` host is required.
    fn get_host(dsn: &Dsn) -> Result<&str> {
        let host = dsn.get_host();
        if host == "default" {
            return Err(Error::incomplete_dsn(
                "Host is not set.",
                Some("pagerduty://default"),
            ));
        }

        if !host.ends_with(".pagerduty.com") {
            return Err(Error::incomplete_dsn(
                "Host must be in format: \"subdomain.pagerduty.com\".",
                Some(&format!("pagerduty://{host}")),
            ));
        }

        Ok(host)
    }
}

impl TransportFactoryInterface for PagerDutyTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_pager_duty(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
