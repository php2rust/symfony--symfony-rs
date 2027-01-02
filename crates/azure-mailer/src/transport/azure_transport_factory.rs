//! Port of Symfony\Component\Mailer\Bridge\Azure\Transport\AzureTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/azure-mailer Transport/AzureTransportFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_mailer::exception::{Error, Result};
use symfony_mailer::transport::api_support::text;
use symfony_mailer::transport::transport_interface::SharedTransport;
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

use super::AzureApiTransport;

/// `final class AzureTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct AzureTransportFactory {
    base: AbstractTransportFactory,
}

/// `getSupportedSchemes()`.
const SUPPORTED_SCHEMES: [&str; 2] = ["azure", "azure+api"];

impl AzureTransportFactory {
    /// `new AzureTransportFactory($dispatcher, $client, $logger)`.
    #[must_use]
    pub const fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }
}

impl TransportFactoryInterface for AzureTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        let scheme = dsn.get_scheme();

        if !["azure+api", "azure"].contains(&scheme) {
            return Err(Error::unsupported_scheme(
                dsn,
                Some("azure"),
                &SUPPORTED_SCHEMES,
            ));
        }

        let user = AbstractTransportFactory::get_user(dsn)?; // resourceName
        let password = AbstractTransportFactory::get_password(dsn)?; // apiKey
        let host = Some(dsn.get_host()).filter(|h| *h != "default");
        let api_version = text(&dsn.get_option("api_version", Value::from("2023-03-31")));
        let disable_tracking = dsn
            .get_option("disable_tracking", Value::Bool(false))
            .is_truthy();

        Ok(Arc::new(
            AzureApiTransport::new(
                password,
                user,
                disable_tracking,
                api_version,
                self.base.client.clone(),
                self.base.dispatcher.clone(),
                self.base.logger.clone(),
            )?
            .set_host(host)
            .set_port(dsn.get_port(None)),
        ))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SUPPORTED_SCHEMES)
    }
}
