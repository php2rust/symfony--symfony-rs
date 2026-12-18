//! Port of Symfony\Component\Mailer\Bridge\Postal\Transport\PostalTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/postal-mailer Transport/PostalTransportFactory.php

use std::sync::Arc;

use symfony_mailer::exception::{Class, Error, Result};
use symfony_mailer::transport::transport_interface::SharedTransport;
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

use super::PostalApiTransport;

/// `final class PostalTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct PostalTransportFactory {
    base: AbstractTransportFactory,
}

const SUPPORTED_SCHEMES: [&str; 2] = ["postal", "postal+api"];

impl PostalTransportFactory {
    /// `new PostalTransportFactory($dispatcher, $client, $logger)`.
    #[must_use]
    pub const fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }

    /// `getPassword($dsn)`: the password, or the user.
    fn get_password(dsn: &Dsn) -> Result<&str> {
        dsn.get_password()
            .or_else(|| dsn.get_user())
            .ok_or_else(|| Error::new(Class::IncompleteDsn, "Password is not set."))
    }
}

impl TransportFactoryInterface for PostalTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        let scheme = dsn.get_scheme();

        if !SUPPORTED_SCHEMES.contains(&scheme) {
            return Err(Error::unsupported_scheme(
                dsn,
                Some("postal"),
                &SUPPORTED_SCHEMES,
            ));
        }

        let host = dsn.get_host();
        let port = dsn.get_port(None);
        let api_token = Self::get_password(dsn)?;

        Ok(Arc::new(
            PostalApiTransport::new(
                api_token,
                host,
                self.base.client.clone(),
                self.base.dispatcher.clone(),
                self.base.logger.clone(),
            )?
            .set_port(port),
        ))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SUPPORTED_SCHEMES)
    }
}
