//! Port of Symfony\Component\Mailer\Bridge\Mailchimp\Transport\MandrillTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailchimp-mailer Transport/MandrillTransportFactory.php

use std::sync::Arc;

use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::transport_interface::SharedTransport;
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

use super::{MandrillApiTransport, MandrillHttpTransport, MandrillSmtpTransport};

/// `final class MandrillTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct MandrillTransportFactory {
    base: AbstractTransportFactory,
}

/// `getSupportedSchemes()`.
const SUPPORTED_SCHEMES: [&str; 5] = [
    "mandrill",
    "mandrill+api",
    "mandrill+https",
    "mandrill+smtp",
    "mandrill+smtps",
];

impl MandrillTransportFactory {
    /// `new MandrillTransportFactory($dispatcher, $client, $logger)`.
    #[must_use]
    pub const fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }
}

impl TransportFactoryInterface for MandrillTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        let scheme = dsn.get_scheme();
        let user = AbstractTransportFactory::get_user(dsn)?;
        let host = Some(dsn.get_host()).filter(|h| *h != "default");
        let port = dsn.get_port(None);

        if "mandrill+api" == scheme {
            return Ok(Arc::new(
                MandrillApiTransport::new(
                    user,
                    self.base.client.clone(),
                    self.base.dispatcher.clone(),
                    self.base.logger.clone(),
                )?
                .set_host(host)
                .set_port(port),
            ));
        }

        if "mandrill+https" == scheme || "mandrill" == scheme {
            return Ok(Arc::new(
                MandrillHttpTransport::new(
                    user,
                    self.base.client.clone(),
                    self.base.dispatcher.clone(),
                    self.base.logger.clone(),
                )?
                .set_host(host)
                .set_port(port),
            ));
        }

        if "mandrill+smtp" == scheme || "mandrill+smtps" == scheme {
            let password = AbstractTransportFactory::get_password(dsn)?;
            let transport = MandrillSmtpTransport::new(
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
            Some("mandrill"),
            &SUPPORTED_SCHEMES,
        ))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SUPPORTED_SCHEMES)
    }
}
