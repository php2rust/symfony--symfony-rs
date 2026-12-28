//! Port of Symfony\Component\Mailer\Bridge\Scaleway\Transport\ScalewayTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scaleway-mailer Transport/ScalewayTransportFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::api_support::text;
use symfony_mailer::transport::transport_interface::SharedTransport;
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

use super::{ScalewayApiTransport, ScalewaySmtpTransport};

/// `final class ScalewayTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct ScalewayTransportFactory {
    base: AbstractTransportFactory,
}

/// `getSupportedSchemes()`.
const SUPPORTED_SCHEMES: [&str; 4] = [
    "scaleway",
    "scaleway+api",
    "scaleway+smtp",
    "scaleway+smtps",
];

impl ScalewayTransportFactory {
    /// `new ScalewayTransportFactory($dispatcher, $client, $logger)`.
    #[must_use]
    pub const fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }
}

impl TransportFactoryInterface for ScalewayTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        let scheme = dsn.get_scheme();
        let project_id = AbstractTransportFactory::get_user(dsn)?;
        let token = AbstractTransportFactory::get_password(dsn)?;

        if "scaleway+api" == scheme || "scaleway" == scheme {
            let host = Some(dsn.get_host()).filter(|h| *h != "default");
            let port = dsn.get_port(None);
            let region = match dsn.get_option("region", Value::Null) {
                Value::Null => None,
                region => Some(text(&region)),
            };

            return Ok(Arc::new(
                ScalewayApiTransport::new(
                    project_id,
                    token,
                    region,
                    self.base.client.clone(),
                    self.base.dispatcher.clone(),
                    self.base.logger.clone(),
                )?
                .set_host(host)
                .set_port(port),
            ));
        }

        if "scaleway+smtp" == scheme || "scaleway+smtps" == scheme {
            return Ok(Arc::new(ScalewaySmtpTransport::new(
                project_id,
                token,
                self.base.dispatcher.clone(),
                self.base.logger.clone(),
            )));
        }

        Err(Error::unsupported_scheme(
            dsn,
            Some("scaleway"),
            &SUPPORTED_SCHEMES,
        ))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SUPPORTED_SCHEMES)
    }
}
