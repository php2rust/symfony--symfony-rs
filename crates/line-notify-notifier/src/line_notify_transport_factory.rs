//! Port of Symfony\Component\Notifier\Bridge\LineNotify\LineNotifyTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/line-notify-notifier LineNotifyTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::LineNotifyTransport;

const SCHEME: &str = "linenotify";

/// `final class LineNotifyTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct LineNotifyTransportFactory {
    base: AbstractTransportFactory,
}

impl LineNotifyTransportFactory {
    /// `new LineNotifyTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `LineNotifyTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`.
    pub fn create_line_notify(&self, dsn: &Dsn) -> Result<LineNotifyTransport> {
        symfony_deprecation_contracts::trigger_deprecation(
            b"symfony/line-notify-notifier",
            b"8.2",
            b"The \"symfony/line-notify-notifier\" package is deprecated as LINE Notify was shut down, use \"symfony/line-bot-notifier\" instead.",
        );

        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let token = AbstractTransportFactory::get_user(dsn)?;
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        let transport = LineNotifyTransport::new(
            &token,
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

impl TransportFactoryInterface for LineNotifyTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_line_notify(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
