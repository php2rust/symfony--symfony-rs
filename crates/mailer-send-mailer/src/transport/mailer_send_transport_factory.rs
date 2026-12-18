//! Port of Symfony\Component\Mailer\Bridge\MailerSend\Transport\MailerSendTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer-send-mailer Transport/MailerSendTransportFactory.php

use std::sync::Arc;

use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::transport_interface::SharedTransport;
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

use super::{MailerSendApiTransport, MailerSendSmtpTransport};

/// `final class MailerSendTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct MailerSendTransportFactory {
    base: AbstractTransportFactory,
}

/// `getSupportedSchemes()`.
const SUPPORTED_SCHEMES: [&str; 3] = ["mailersend", "mailersend+smtp", "mailersend+api"];

impl MailerSendTransportFactory {
    /// `new MailerSendTransportFactory($dispatcher, $client, $logger)`.
    #[must_use]
    pub const fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }
}

impl TransportFactoryInterface for MailerSendTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        match dsn.get_scheme() {
            "mailersend+api" => {
                let host = Some(dsn.get_host()).filter(|h| *h != "default");
                Ok(Arc::new(
                    MailerSendApiTransport::new(
                        AbstractTransportFactory::get_user(dsn)?,
                        self.base.client.clone(),
                        self.base.dispatcher.clone(),
                        self.base.logger.clone(),
                    )?
                    .set_host(host)
                    .set_port(dsn.get_port(None)),
                ))
            }
            "mailersend" | "mailersend+smtp" => {
                let transport = MailerSendSmtpTransport::new(
                    AbstractTransportFactory::get_user(dsn)?,
                    AbstractTransportFactory::get_password(dsn)?,
                    self.base.dispatcher.clone(),
                    self.base.logger.clone(),
                );
                transport.set_require_tls(dsn.get_boolean_option("require_tls", true));
                Ok(Arc::new(transport))
            }
            _ => Err(Error::unsupported_scheme(
                dsn,
                Some("mailersend"),
                &SUPPORTED_SCHEMES,
            )),
        }
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SUPPORTED_SCHEMES)
    }
}
