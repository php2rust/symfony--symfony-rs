//! Port of Symfony\Component\Mailer\Bridge\MailPace\Transport\MailPaceTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mail-pace-mailer Transport/MailPaceTransportFactory.php

use std::sync::Arc;

use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::transport_interface::SharedTransport;
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

use super::{MailPaceApiTransport, MailPaceSmtpTransport};

/// `final class MailPaceTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct MailPaceTransportFactory {
    base: AbstractTransportFactory,
}

/// `getSupportedSchemes()`.
const SUPPORTED_SCHEMES: [&str; 4] = [
    "mailpace",
    "mailpace+api",
    "mailpace+smtp",
    "mailpace+smtps",
];

impl MailPaceTransportFactory {
    /// `new MailPaceTransportFactory($dispatcher, $client, $logger)`.
    #[must_use]
    pub const fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }
}

impl TransportFactoryInterface for MailPaceTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        let scheme = dsn.get_scheme();

        if "mailpace+api" == scheme {
            let host = Some(dsn.get_host()).filter(|h| *h != "default");
            let port = dsn.get_port(None);

            return Ok(Arc::new(
                MailPaceApiTransport::new(
                    AbstractTransportFactory::get_user(dsn)?,
                    self.base.client.clone(),
                    self.base.dispatcher.clone(),
                    self.base.logger.clone(),
                )?
                .set_host(host)
                .set_port(port),
            ));
        }

        if ["mailpace+smtp", "mailpace+smtps", "mailpace"].contains(&scheme) {
            let transport = MailPaceSmtpTransport::new(
                AbstractTransportFactory::get_user(dsn)?,
                self.base.dispatcher.clone(),
                self.base.logger.clone(),
            );
            transport.set_require_tls(dsn.get_boolean_option("require_tls", true));
            return Ok(Arc::new(transport));
        }

        Err(Error::unsupported_scheme(
            dsn,
            Some("mailpace"),
            &SUPPORTED_SCHEMES,
        ))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SUPPORTED_SCHEMES)
    }
}
