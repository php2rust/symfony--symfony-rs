//! Port of Symfony\Component\Mailer\Bridge\Mailgun\Transport\MailgunTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailgun-mailer Transport/MailgunTransportFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::api_support::text;
use symfony_mailer::transport::transport_interface::SharedTransport;
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

use super::{MailgunApiTransport, MailgunHttpTransport, MailgunSmtpTransport};

/// `final class MailgunTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct MailgunTransportFactory {
    base: AbstractTransportFactory,
}

/// `getSupportedSchemes()`.
const SUPPORTED_SCHEMES: [&str; 5] = [
    "mailgun",
    "mailgun+api",
    "mailgun+https",
    "mailgun+smtp",
    "mailgun+smtps",
];

impl MailgunTransportFactory {
    /// `new MailgunTransportFactory($dispatcher, $client, $logger)`.
    #[must_use]
    pub const fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }
}

impl TransportFactoryInterface for MailgunTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        let scheme = dsn.get_scheme();
        let user = AbstractTransportFactory::get_user(dsn)?;
        let password = AbstractTransportFactory::get_password(dsn)?;
        let region = match dsn.get_option("region", Value::Null) {
            Value::Null => None,
            region => Some(text(&region)),
        };
        let host = Some(dsn.get_host()).filter(|h| *h != "default");
        let port = dsn.get_port(None);

        if "mailgun+api" == scheme {
            return Ok(Arc::new(
                MailgunApiTransport::new(
                    user,
                    password,
                    region.as_deref(),
                    self.base.client.clone(),
                    self.base.dispatcher.clone(),
                    self.base.logger.clone(),
                )?
                .set_host(host)
                .set_port(port),
            ));
        }

        if "mailgun+https" == scheme || "mailgun" == scheme {
            return Ok(Arc::new(
                MailgunHttpTransport::new(
                    user,
                    password,
                    region.as_deref(),
                    self.base.client.clone(),
                    self.base.dispatcher.clone(),
                    self.base.logger.clone(),
                )?
                .set_host(host)
                .set_port(port),
            ));
        }

        if "mailgun+smtp" == scheme || "mailgun+smtps" == scheme {
            let transport = MailgunSmtpTransport::new(
                user,
                password,
                region.as_deref(),
                self.base.dispatcher.clone(),
                self.base.logger.clone(),
            );
            transport.set_require_tls(dsn.get_boolean_option("require_tls", true));
            return Ok(Arc::new(transport));
        }

        Err(Error::unsupported_scheme(
            dsn,
            Some("mailgun"),
            &SUPPORTED_SCHEMES,
        ))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SUPPORTED_SCHEMES)
    }
}
