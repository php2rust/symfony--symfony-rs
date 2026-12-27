//! Port of Symfony\Component\Mailer\Bridge\TurboSmtp\Transport\TurboSmtpTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/turbo-smtp-mailer Transport/TurboSmtpTransportFactory.php

use std::sync::Arc;

use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::transport_interface::SharedTransport;
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

use super::{TurboSmtpApiTransport, TurboSmtpSmtpTransport};

/// `final class TurboSmtpTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct TurboSmtpTransportFactory {
    base: AbstractTransportFactory,
}

/// `getSupportedSchemes()`.
const SUPPORTED_SCHEMES: [&str; 3] = ["turbosmtp", "turbosmtp+api", "turbosmtp+smtp"];

impl TurboSmtpTransportFactory {
    /// `new TurboSmtpTransportFactory($dispatcher, $client, $logger)`.
    #[must_use]
    pub const fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }
}

impl TransportFactoryInterface for TurboSmtpTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        let user = AbstractTransportFactory::get_user(dsn)?;
        let password = AbstractTransportFactory::get_password(dsn)?;

        match dsn.get_scheme() {
            "turbosmtp+api" => {
                let host = Some(dsn.get_host()).filter(|h| *h != "default");
                Ok(Arc::new(
                    TurboSmtpApiTransport::new(
                        user,
                        password,
                        self.base.client.clone(),
                        self.base.dispatcher.clone(),
                        self.base.logger.clone(),
                    )?
                    .set_host(host)
                    .set_port(dsn.get_port(None)),
                ))
            }
            "turbosmtp+smtp" | "turbosmtp" => {
                let host = Some(dsn.get_host()).filter(|h| *h != "default");
                let transport = TurboSmtpSmtpTransport::new(
                    host.unwrap_or("pro.turbo-smtp.com"),
                    user,
                    password,
                    self.base.dispatcher.clone(),
                    self.base.logger.clone(),
                );
                transport.set_require_tls(dsn.get_boolean_option("require_tls", true));
                Ok(Arc::new(transport))
            }
            _ => Err(Error::unsupported_scheme(
                dsn,
                Some("turbosmtp"),
                &SUPPORTED_SCHEMES,
            )),
        }
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SUPPORTED_SCHEMES)
    }
}
