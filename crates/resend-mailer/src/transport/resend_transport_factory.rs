//! Port of Symfony\Component\Mailer\Bridge\Resend\Transport\ResendTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/resend-mailer Transport/ResendTransportFactory.php

use std::sync::Arc;

use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::transport_interface::SharedTransport;
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

use super::{ResendApiTransport, ResendSmtpTransport};

/// `final class ResendTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct ResendTransportFactory {
    base: AbstractTransportFactory,
}

/// `getSupportedSchemes()`.
const SUPPORTED_SCHEMES: [&str; 3] = ["resend", "resend+smtp", "resend+api"];

impl ResendTransportFactory {
    /// `new ResendTransportFactory($dispatcher, $client, $logger)`.
    #[must_use]
    pub const fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }
}

impl TransportFactoryInterface for ResendTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        match dsn.get_scheme() {
            "resend" | "resend+smtp" => Ok(Arc::new(ResendSmtpTransport::new(
                AbstractTransportFactory::get_password(dsn)?,
                self.base.dispatcher.clone(),
                self.base.logger.clone(),
            ))),
            "resend+api" => {
                let host = Some(dsn.get_host()).filter(|h| *h != "default");
                Ok(Arc::new(
                    ResendApiTransport::new(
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
                Some("resend"),
                &SUPPORTED_SCHEMES,
            )),
        }
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SUPPORTED_SCHEMES)
    }
}
