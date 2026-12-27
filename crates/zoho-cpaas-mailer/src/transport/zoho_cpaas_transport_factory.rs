//! Port of Symfony\Component\Mailer\Bridge\ZohoCpaas\Transport\ZohoCpaasTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/zoho-cpaas-mailer Transport/ZohoCpaasTransportFactory.php

use std::sync::Arc;

use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::transport_interface::SharedTransport;
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

use super::{Server, ZohoCpaasApiTransport, ZohoCpaasSmtpTransport};

/// `final class ZohoCpaasTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct ZohoCpaasTransportFactory {
    base: AbstractTransportFactory,
}

/// `getSupportedSchemes()`.
const SUPPORTED_SCHEMES: [&str; 4] = [
    "zohocpaas",
    "zohocpaas+api",
    "zohocpaas+smtp",
    "zohocpaas+smtps",
];

impl ZohoCpaasTransportFactory {
    /// `new ZohoCpaasTransportFactory($dispatcher, $client, $logger)`.
    #[must_use]
    pub const fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }
}

impl TransportFactoryInterface for ZohoCpaasTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        let host = Some(dsn.get_host()).filter(|h| *h != "default");

        match dsn.get_scheme() {
            "zohocpaas" | "zohocpaas+api" => Ok(Arc::new(
                ZohoCpaasApiTransport::new(
                    AbstractTransportFactory::get_user(dsn)?,
                    self.base.client.clone(),
                    self.base.dispatcher.clone(),
                    self.base.logger.clone(),
                )?
                .set_host(host)
                .set_port(dsn.get_port(None)),
            )),
            "zohocpaas+smtp" | "zohocpaas+smtps" => {
                let transport = ZohoCpaasSmtpTransport::new(
                    AbstractTransportFactory::get_user(dsn)?,
                    AbstractTransportFactory::get_password(dsn)?,
                    Server {
                        host,
                        port: dsn.get_port(None),
                        tls: (dsn.get_scheme() == "zohocpaas+smtps").then_some(true),
                    },
                    self.base.dispatcher.clone(),
                    self.base.logger.clone(),
                );
                transport.set_require_tls(dsn.get_boolean_option("require_tls", true));
                Ok(Arc::new(transport))
            }
            _ => Err(Error::unsupported_scheme(
                dsn,
                Some("zohocpaas"),
                &SUPPORTED_SCHEMES,
            )),
        }
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SUPPORTED_SCHEMES)
    }
}
