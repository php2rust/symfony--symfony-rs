//! Port of Symfony\Component\Mailer\Bridge\PufferPost\Transport\PufferPostTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/puffer-post-mailer Transport/PufferPostTransportFactory.php

use std::sync::Arc;

use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::transport_interface::SharedTransport;
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

use super::PufferPostApiTransport;

/// `final class PufferPostTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct PufferPostTransportFactory {
    base: AbstractTransportFactory,
}

/// `getSupportedSchemes()`.
const SUPPORTED_SCHEMES: [&str; 2] = ["pufferpost", "pufferpost+api"];

impl PufferPostTransportFactory {
    /// `new PufferPostTransportFactory($dispatcher, $client, $logger)`.
    #[must_use]
    pub const fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }
}

impl TransportFactoryInterface for PufferPostTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        match dsn.get_scheme() {
            "pufferpost" | "pufferpost+api" => {
                let host = Some(dsn.get_host()).filter(|h| *h != "default");
                Ok(Arc::new(
                    PufferPostApiTransport::new(
                        AbstractTransportFactory::get_user(dsn)?,
                        self.base.client.clone(),
                        self.base.dispatcher.clone(),
                        self.base.logger.clone(),
                    )?
                    .set_host(host)
                    .set_port(dsn.get_port(None)),
                ))
            }
            _ => Err(Error::unsupported_scheme(
                dsn,
                Some("pufferpost"),
                &SUPPORTED_SCHEMES,
            )),
        }
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SUPPORTED_SCHEMES)
    }
}
