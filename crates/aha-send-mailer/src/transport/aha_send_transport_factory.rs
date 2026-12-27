//! Port of Symfony\Component\Mailer\Bridge\AhaSend\Transport\AhaSendTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/aha-send-mailer Transport/AhaSendTransportFactory.php

use std::sync::Arc;

use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::transport_interface::SharedTransport;
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

use super::{AhaSendApiTransport, AhaSendSmtpTransport};

/// `final class AhaSendTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct AhaSendTransportFactory {
    base: AbstractTransportFactory,
}

/// `getSupportedSchemes()`.
const SUPPORTED_SCHEMES: [&str; 3] = ["ahasend", "ahasend+api", "ahasend+smtp"];

impl AhaSendTransportFactory {
    /// `new AhaSendTransportFactory($dispatcher, $client, $logger)`.
    #[must_use]
    pub const fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }
}

impl TransportFactoryInterface for AhaSendTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        let scheme = dsn.get_scheme();
        let user = AbstractTransportFactory::get_user(dsn)?;

        if "ahasend+api" == scheme {
            // the account id of the v2 API
            let account_id = AbstractTransportFactory::get_password(dsn).ok();
            let host = Some(dsn.get_host()).filter(|h| *h != "default");
            let port = dsn.get_port(None);

            return Ok(Arc::new(
                AhaSendApiTransport::new(
                    user,
                    self.base.client.clone(),
                    self.base.dispatcher.clone(),
                    self.base.logger.clone(),
                    account_id,
                )?
                .set_host(host)
                .set_port(port),
            ));
        }

        if "ahasend+smtp" == scheme || "ahasend" == scheme {
            let password = AbstractTransportFactory::get_password(dsn)?;
            let transport = AhaSendSmtpTransport::new(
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
            Some("ahasend"),
            &SUPPORTED_SCHEMES,
        ))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SUPPORTED_SCHEMES)
    }
}
