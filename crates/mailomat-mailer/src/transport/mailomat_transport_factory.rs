//! Port of Symfony\Component\Mailer\Bridge\Mailomat\Transport\MailomatTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailomat-mailer Transport/MailomatTransportFactory.php

use std::sync::Arc;

use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::transport_interface::SharedTransport;
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

use super::{MailomatApiTransport, MailomatSmtpTransport};

/// `final class MailomatTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct MailomatTransportFactory {
    base: AbstractTransportFactory,
}

/// `getSupportedSchemes()`.
const SUPPORTED_SCHEMES: [&str; 4] = [
    "mailomat",
    "mailomat+api",
    "mailomat+smtp",
    "mailomat+smtps",
];

impl MailomatTransportFactory {
    /// `new MailomatTransportFactory($dispatcher, $client, $logger)`.
    #[must_use]
    pub const fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }
}

impl TransportFactoryInterface for MailomatTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        let schema = dsn.get_scheme();

        if "mailomat+api" == schema {
            let host = Some(dsn.get_host()).filter(|h| *h != "default");
            let port = dsn.get_port(None);

            return Ok(Arc::new(
                MailomatApiTransport::new(
                    AbstractTransportFactory::get_user(dsn)?,
                    self.base.client.clone(),
                    self.base.dispatcher.clone(),
                    self.base.logger.clone(),
                )?
                .set_host(host)
                .set_port(port),
            ));
        }

        if ["mailomat+smtp", "mailomat+smtps", "mailomat"].contains(&schema) {
            // PHP throws a TypeError for a DSN without a user or password
            // (the constructor takes strings); they are '' here.
            let transport = MailomatSmtpTransport::new(
                dsn.get_user().unwrap_or_default(),
                dsn.get_password().unwrap_or_default(),
                self.base.dispatcher.clone(),
                self.base.logger.clone(),
            );
            transport.set_require_tls(dsn.get_boolean_option("require_tls", true));
            return Ok(Arc::new(transport));
        }

        Err(Error::unsupported_scheme(
            dsn,
            Some("mailomat"),
            &SUPPORTED_SCHEMES,
        ))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SUPPORTED_SCHEMES)
    }
}
