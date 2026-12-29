//! Port of Symfony\Component\Notifier\Bridge\JoliNotif\JoliNotifTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/joli-notif-notifier JoliNotifTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::JoliNotifTransport;
use crate::jolinotif::DefaultNotifier;

const SCHEME_NAME: &str = "jolinotif";

/// `final class JoliNotifTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct JoliNotifTransportFactory {
    base: AbstractTransportFactory,
}

impl JoliNotifTransportFactory {
    /// `new JoliNotifTransportFactory($dispatcher)`. The HTTP client of the
    /// parent class is not used.
    #[must_use]
    pub fn new(dispatcher: Option<Arc<dyn EventDispatcherInterface>>) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, None),
        }
    }

    /// `create($dsn)` as a `JoliNotifTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`.
    pub fn create_joli_notif(&self, dsn: &Dsn) -> Result<JoliNotifTransport> {
        if dsn.get_scheme() != SCHEME_NAME {
            return Err(Error::unsupported_scheme(
                dsn,
                Some(SCHEME_NAME),
                &[SCHEME_NAME],
            ));
        }

        let transport = JoliNotifTransport::new(
            Arc::new(DefaultNotifier::default()),
            self.base.dispatcher().cloned(),
        );
        transport.set_host(Some(dsn.get_host()));
        transport.set_port(dsn.get_port(None));
        Ok(transport)
    }
}

impl TransportFactoryInterface for JoliNotifTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_joli_notif(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME_NAME])
    }
}
