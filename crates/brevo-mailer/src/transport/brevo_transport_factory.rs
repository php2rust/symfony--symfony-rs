//! Port of Symfony\Component\Mailer\Bridge\Brevo\Transport\BrevoTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/brevo-mailer Transport/BrevoTransportFactory.php

use std::sync::Arc;

use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::transport_interface::SharedTransport;
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

use super::{BrevoApiTransport, BrevoSmtpTransport};

/// `final class BrevoTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct BrevoTransportFactory {
    base: AbstractTransportFactory,
}

/// `getSupportedSchemes()`.
const SUPPORTED_SCHEMES: [&str; 3] = ["brevo", "brevo+smtp", "brevo+api"];

impl BrevoTransportFactory {
    /// `new BrevoTransportFactory($dispatcher, $client, $logger)`.
    #[must_use]
    pub const fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }
}

impl TransportFactoryInterface for BrevoTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        if !SUPPORTED_SCHEMES.contains(&dsn.get_scheme()) {
            return Err(Error::unsupported_scheme(
                dsn,
                Some("brevo"),
                &SUPPORTED_SCHEMES,
            ));
        }

        if "brevo+api" == dsn.get_scheme() {
            let host = Some(dsn.get_host()).filter(|h| *h != "default");
            return Ok(Arc::new(
                BrevoApiTransport::new(
                    AbstractTransportFactory::get_user(dsn)?,
                    self.base.client.clone(),
                    self.base.dispatcher.clone(),
                    self.base.logger.clone(),
                )?
                .set_host(host)
                .set_port(dsn.get_port(None)),
            ));
        }

        let transport = BrevoSmtpTransport::new(
            AbstractTransportFactory::get_user(dsn)?,
            AbstractTransportFactory::get_password(dsn)?,
            self.base.dispatcher.clone(),
            self.base.logger.clone(),
            dsn.get_port(None),
        );
        transport.set_require_tls(dsn.get_boolean_option("require_tls", true));

        Ok(Arc::new(transport))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SUPPORTED_SCHEMES)
    }
}
