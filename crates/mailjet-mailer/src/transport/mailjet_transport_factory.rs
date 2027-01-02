//! Port of Symfony\Component\Mailer\Bridge\Mailjet\Transport\MailjetTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailjet-mailer Transport/MailjetTransportFactory.php

use std::sync::Arc;

use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::transport_interface::SharedTransport;
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

use super::{MailjetApiTransport, MailjetSmtpTransport};

/// `class MailjetTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct MailjetTransportFactory {
    base: AbstractTransportFactory,
}

/// `getSupportedSchemes()`.
const SUPPORTED_SCHEMES: [&str; 4] = ["mailjet", "mailjet+api", "mailjet+smtp", "mailjet+smtps"];

impl MailjetTransportFactory {
    /// `new MailjetTransportFactory($dispatcher, $client, $logger)`.
    #[must_use]
    pub const fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }
}

impl TransportFactoryInterface for MailjetTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        let scheme = dsn.get_scheme();
        let user = AbstractTransportFactory::get_user(dsn)?;
        let password = AbstractTransportFactory::get_password(dsn)?;
        let host = Some(dsn.get_host()).filter(|h| *h != "default");
        let sandbox = dsn.get_boolean_option("sandbox", false);

        if "mailjet+api" == scheme {
            return Ok(Arc::new(
                MailjetApiTransport::new(
                    user,
                    password,
                    self.base.client.clone(),
                    self.base.dispatcher.clone(),
                    self.base.logger.clone(),
                    sandbox,
                )?
                .set_host(host)
                .set_port(dsn.get_port(None)),
            ));
        }

        if ["mailjet+smtp", "mailjet+smtps", "mailjet"].contains(&scheme) {
            let transport = MailjetSmtpTransport::new(
                user,
                password,
                self.base.dispatcher.clone(),
                self.base.logger.clone(),
            );
            transport.set_require_tls(dsn.get_boolean_option("require_tls", true));
            return Ok(Arc::new(transport));
        }

        Err(Error::unsupported_scheme(
            dsn,
            Some("mailjet"),
            &SUPPORTED_SCHEMES,
        ))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SUPPORTED_SCHEMES)
    }
}
