//! Port of Symfony\Component\Mailer\Bridge\Infobip\Transport\InfobipTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/infobip-mailer Transport/InfobipTransportFactory.php

use std::sync::Arc;

use symfony_mailer::exception::{Class, Error, Result};
use symfony_mailer::transport::transport_interface::SharedTransport;
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

use super::{InfobipApiTransport, InfobipSmtpTransport};

/// `final class InfobipTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct InfobipTransportFactory {
    base: AbstractTransportFactory,
}

/// `getSupportedSchemes()`.
const SUPPORTED_SCHEMES: [&str; 4] = ["infobip", "infobip+api", "infobip+smtp", "infobip+smtps"];

impl InfobipTransportFactory {
    /// `new InfobipTransportFactory($dispatcher, $client, $logger)`.
    #[must_use]
    pub const fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }
}

impl TransportFactoryInterface for InfobipTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        let schema = dsn.get_scheme();
        let api_key = AbstractTransportFactory::get_user(dsn)?;

        if "infobip+api" == schema {
            let host = dsn.get_host();
            if "default" == host {
                return Err(Error::new(
                    Class::IncompleteDsn,
                    "Infobip mailer for API DSN must contain a host.",
                ));
            }

            return Ok(Arc::new(
                InfobipApiTransport::new(
                    api_key,
                    self.base.client.clone(),
                    self.base.dispatcher.clone(),
                    self.base.logger.clone(),
                )?
                .set_host(Some(host))
                .set_port(dsn.get_port(None)),
            ));
        }

        if ["infobip+smtp", "infobip+smtps", "infobip"].contains(&schema) {
            let transport = InfobipSmtpTransport::new(
                api_key,
                self.base.dispatcher.clone(),
                self.base.logger.clone(),
            );
            transport.set_require_tls(dsn.get_boolean_option("require_tls", true));
            return Ok(Arc::new(transport));
        }

        Err(Error::unsupported_scheme(
            dsn,
            Some("infobip"),
            &SUPPORTED_SCHEMES,
        ))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SUPPORTED_SCHEMES)
    }
}
