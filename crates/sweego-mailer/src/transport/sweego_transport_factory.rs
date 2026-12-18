//! Port of Symfony\Component\Mailer\Bridge\Sweego\Transport\SweegoTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sweego-mailer Transport/SweegoTransportFactory.php

use std::sync::Arc;

use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::transport_interface::SharedTransport;
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

use super::{SweegoApiTransport, SweegoSmtpTransport};

/// `final class SweegoTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct SweegoTransportFactory {
    base: AbstractTransportFactory,
}

/// `getSupportedSchemes()`.
const SUPPORTED_SCHEMES: [&str; 3] = ["sweego", "sweego+smtp", "sweego+api"];

impl SweegoTransportFactory {
    /// `new SweegoTransportFactory($dispatcher, $client, $logger)`.
    #[must_use]
    pub const fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }
}

impl TransportFactoryInterface for SweegoTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        match dsn.get_scheme() {
            "sweego" | "sweego+smtp" => {
                let port = dsn.get_port(None);
                let user = AbstractTransportFactory::get_user(dsn)?;
                let password = AbstractTransportFactory::get_password(dsn)?;
                Ok(Arc::new(SweegoSmtpTransport::new(
                    dsn.get_host(),
                    // PHP throws a TypeError for a DSN without a port (the
                    // constructor takes an int); 0 is EsmtpTransport's
                    // default port here.
                    port.unwrap_or(0),
                    user,
                    password,
                    self.base.dispatcher.clone(),
                    self.base.logger.clone(),
                )))
            }
            "sweego+api" => {
                let host = Some(dsn.get_host()).filter(|h| *h != "default");
                Ok(Arc::new(
                    SweegoApiTransport::new(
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
                Some("sweego"),
                &SUPPORTED_SCHEMES,
            )),
        }
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SUPPORTED_SCHEMES)
    }
}
