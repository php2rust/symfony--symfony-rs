//! Port of Symfony\Component\Mailer\Bridge\Cloudflare\Transport\CloudflareTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cloudflare-mailer Transport/CloudflareTransportFactory.php

use std::sync::Arc;

use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::transport_interface::SharedTransport;
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

use super::{CloudflareApiTransport, CloudflareSmtpTransport};

/// `final class CloudflareTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct CloudflareTransportFactory {
    base: AbstractTransportFactory,
}

/// `getSupportedSchemes()`.
const SUPPORTED_SCHEMES: [&str; 3] = ["cloudflare", "cloudflare+api", "cloudflare+smtp"];

impl CloudflareTransportFactory {
    /// `new CloudflareTransportFactory($dispatcher, $client, $logger)`.
    #[must_use]
    pub const fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }
}

impl TransportFactoryInterface for CloudflareTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        match dsn.get_scheme() {
            "cloudflare+api" | "cloudflare" => {
                let host = Some(dsn.get_host()).filter(|h| *h != "default");
                Ok(Arc::new(
                    CloudflareApiTransport::new(
                        AbstractTransportFactory::get_user(dsn)?,
                        AbstractTransportFactory::get_password(dsn)?,
                        self.base.client.clone(),
                        self.base.dispatcher.clone(),
                        self.base.logger.clone(),
                    )?
                    .set_host(host)
                    .set_port(dsn.get_port(None)),
                ))
            }
            "cloudflare+smtp" => Ok(Arc::new(CloudflareSmtpTransport::new(
                AbstractTransportFactory::get_password(dsn)?,
                self.base.dispatcher.clone(),
                self.base.logger.clone(),
            ))),
            _ => Err(Error::unsupported_scheme(
                dsn,
                Some("cloudflare"),
                &SUPPORTED_SCHEMES,
            )),
        }
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SUPPORTED_SCHEMES)
    }
}
