//! Port of Symfony\Component\Mailer\Bridge\Mailtrap\Transport\MailtrapTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailtrap-mailer Transport/MailtrapTransportFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::transport_interface::SharedTransport;
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

use super::{MailtrapApiTransport, MailtrapSmtpTransport};

/// `final class MailtrapTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct MailtrapTransportFactory {
    base: AbstractTransportFactory,
}

/// `getSupportedSchemes()`.
const SUPPORTED_SCHEMES: [&str; 5] = [
    "mailtrap",
    "mailtrap+api",
    "mailtrap+sandbox",
    "mailtrap+smtp",
    "mailtrap+smtps",
];

impl MailtrapTransportFactory {
    /// `new MailtrapTransportFactory($dispatcher, $client, $logger)`.
    #[must_use]
    pub const fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }
}

impl TransportFactoryInterface for MailtrapTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        let scheme = dsn.get_scheme();
        let user = AbstractTransportFactory::get_user(dsn)?;

        if "mailtrap+api" == scheme || "mailtrap+sandbox" == scheme {
            let host = Some(dsn.get_host()).filter(|h| *h != "default");
            let port = dsn.get_port(None);
            // the ?int $inboxId parameter coerces the option's string
            let inbox_id = if "mailtrap+sandbox" == scheme {
                match dsn.get_option("inboxId", Value::Null) {
                    Value::Null => None,
                    inbox_id => Some(php2rs_compatibility_tools::value::ops::to_int(&inbox_id)),
                }
            } else {
                None
            };
            return Ok(Arc::new(
                MailtrapApiTransport::new(
                    user,
                    self.base.client.clone(),
                    self.base.dispatcher.clone(),
                    self.base.logger.clone(),
                    inbox_id,
                )?
                .set_host(host)
                .set_port(port),
            ));
        }

        if "mailtrap+smtp" == scheme || "mailtrap+smtps" == scheme || "mailtrap" == scheme {
            let transport = MailtrapSmtpTransport::new(
                user,
                self.base.dispatcher.clone(),
                self.base.logger.clone(),
            );
            transport.set_require_tls(dsn.get_boolean_option("require_tls", true));
            return Ok(Arc::new(transport));
        }

        Err(Error::unsupported_scheme(
            dsn,
            Some("mailtrap"),
            &SUPPORTED_SCHEMES,
        ))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SUPPORTED_SCHEMES)
    }
}
