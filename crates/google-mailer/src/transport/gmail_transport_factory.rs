//! Port of Symfony\Component\Mailer\Bridge\Google\Transport\GmailTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/google-mailer Transport/GmailTransportFactory.php

use std::sync::Arc;

use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::transport_interface::SharedTransport;
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

use super::GmailSmtpTransport;

/// `final class GmailTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct GmailTransportFactory {
    base: AbstractTransportFactory,
}

/// `getSupportedSchemes()`.
const SUPPORTED_SCHEMES: [&str; 3] = ["gmail", "gmail+smtp", "gmail+smtps"];

impl GmailTransportFactory {
    /// `new GmailTransportFactory($dispatcher, $client, $logger)`.
    #[must_use]
    pub const fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }
}

impl TransportFactoryInterface for GmailTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        if SUPPORTED_SCHEMES.contains(&dsn.get_scheme()) {
            return Ok(Arc::new(GmailSmtpTransport::new(
                AbstractTransportFactory::get_user(dsn)?,
                AbstractTransportFactory::get_password(dsn)?,
                self.base.dispatcher.clone(),
                self.base.logger.clone(),
            )));
        }

        Err(Error::unsupported_scheme(
            dsn,
            Some("gmail"),
            &SUPPORTED_SCHEMES,
        ))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SUPPORTED_SCHEMES)
    }
}
