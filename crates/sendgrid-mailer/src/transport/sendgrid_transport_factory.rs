//! Port of Symfony\Component\Mailer\Bridge\Sendgrid\Transport\SendgridTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sendgrid-mailer Transport/SendgridTransportFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::api_support::text;
use symfony_mailer::transport::transport_interface::SharedTransport;
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

use super::{SendgridApiTransport, SendgridSmtpTransport};

/// `final class SendgridTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct SendgridTransportFactory {
    base: AbstractTransportFactory,
}

/// `getSupportedSchemes()`.
const SUPPORTED_SCHEMES: [&str; 4] = [
    "sendgrid",
    "sendgrid+api",
    "sendgrid+smtp",
    "sendgrid+smtps",
];

impl SendgridTransportFactory {
    /// `new SendgridTransportFactory($dispatcher, $client, $logger)`.
    #[must_use]
    pub const fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }
}

impl TransportFactoryInterface for SendgridTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        let scheme = dsn.get_scheme();
        let key = AbstractTransportFactory::get_user(dsn)?;
        let region = match dsn.get_option("region", Value::Null) {
            Value::Null => None,
            region => Some(text(&region)),
        };

        if "sendgrid+api" == scheme {
            let host = Some(dsn.get_host()).filter(|h| *h != "default");
            let port = dsn.get_port(None);
            return Ok(Arc::new(
                SendgridApiTransport::new(
                    key,
                    self.base.client.clone(),
                    self.base.dispatcher.clone(),
                    self.base.logger.clone(),
                    region,
                )?
                .set_host(host)
                .set_port(port),
            ));
        }

        if "sendgrid+smtp" == scheme || "sendgrid+smtps" == scheme || "sendgrid" == scheme {
            return Ok(Arc::new(SendgridSmtpTransport::new(
                key,
                self.base.dispatcher.clone(),
                self.base.logger.clone(),
                region.as_deref(),
            )));
        }

        Err(Error::unsupported_scheme(
            dsn,
            Some("sendgrid"),
            &SUPPORTED_SCHEMES,
        ))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SUPPORTED_SCHEMES)
    }
}
