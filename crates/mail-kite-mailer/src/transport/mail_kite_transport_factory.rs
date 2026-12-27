//! Port of Symfony\Component\Mailer\Bridge\MailKite\Transport\MailKiteTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mail-kite-mailer Transport/MailKiteTransportFactory.php

use std::sync::Arc;

use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::transport_interface::SharedTransport;
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

use super::{MailKiteApiTransport, MailKiteSmtpTransport};

/// `final class MailKiteTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct MailKiteTransportFactory {
    base: AbstractTransportFactory,
}

/// `getSupportedSchemes()`.
const SUPPORTED_SCHEMES: [&str; 4] = [
    "mailkite",
    "mailkite+api",
    "mailkite+smtp",
    "mailkite+smtps",
];

impl MailKiteTransportFactory {
    /// `new MailKiteTransportFactory($dispatcher, $client, $logger)`.
    #[must_use]
    pub const fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }
}

impl TransportFactoryInterface for MailKiteTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        match dsn.get_scheme() {
            "mailkite+api" => {
                let host = Some(dsn.get_host()).filter(|h| *h != "default");
                Ok(Arc::new(
                    MailKiteApiTransport::new(
                        AbstractTransportFactory::get_user(dsn)?,
                        self.base.client.clone(),
                        self.base.dispatcher.clone(),
                        self.base.logger.clone(),
                    )?
                    .set_host(host)
                    .set_port(dsn.get_port(None)),
                ))
            }
            "mailkite" | "mailkite+smtp" | "mailkite+smtps" => {
                let transport = MailKiteSmtpTransport::new(
                    AbstractTransportFactory::get_user(dsn)?,
                    dsn.get_scheme() == "mailkite+smtps",
                    self.base.dispatcher.clone(),
                    self.base.logger.clone(),
                );
                transport.set_require_tls(dsn.get_boolean_option("require_tls", true));
                Ok(Arc::new(transport))
            }
            _ => Err(Error::unsupported_scheme(
                dsn,
                Some("mailkite"),
                &SUPPORTED_SCHEMES,
            )),
        }
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SUPPORTED_SCHEMES)
    }
}
