//! Port of Symfony\Component\Notifier\Bridge\LineBot\LineBotTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/line-bot-notifier LineBotTransportFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::LineBotTransport;

const SCHEME: &str = "linebot";

/// `final class LineBotTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct LineBotTransportFactory {
    base: AbstractTransportFactory,
}

impl LineBotTransportFactory {
    /// `new LineBotTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `LineBotTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`,
    /// `MissingRequiredOptionException`, `InvalidArgumentException`.
    pub fn create_line_bot(&self, dsn: &Dsn) -> Result<LineBotTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let access_token = AbstractTransportFactory::get_user(dsn)?;
        let Value::String(receiver) = dsn.get_required_option("receiver")? else {
            return Err(Error::invalid_argument(
                "The \"receiver\" option must be a string.",
            ));
        };
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        let transport = LineBotTransport::new(
            &access_token,
            &receiver.to_string_lossy(),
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

impl TransportFactoryInterface for LineBotTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_line_bot(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
