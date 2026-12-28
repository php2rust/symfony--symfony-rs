//! Port of Symfony\Component\Notifier\Bridge\AmazonSns\AmazonSnsTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amazon-sns-notifier AmazonSnsTransportFactory.php

use std::sync::Arc;

use async_aws_core::configuration::Configuration;
use async_aws_sns::SnsClient;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::AmazonSnsTransport;

const SCHEME: &str = "sns";

/// `final class AmazonSnsTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct AmazonSnsTransportFactory {
    base: AbstractTransportFactory,
}

impl AmazonSnsTransportFactory {
    /// `new AmazonSnsTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as an `AmazonSnsTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, or what `new SnsClient()` throws.
    pub fn create_amazon_sns(&self, dsn: &Dsn) -> Result<AmazonSnsTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);
        // "sslmode=disable" is the legacy spelling of the "ssl=false" option
        let ssl = AbstractTransportFactory::get_ssl(dsn)
            .unwrap_or_else(|| dsn.get_option("sslmode", Value::Null) != Value::from("disable"));
        let protocol = if ssl { "https" } else { "http" };

        let mut options = PhpArray::new();
        if let Some(host) = host {
            let port_suffix = match port {
                Some(port) if port != 0 => format!(":{port}"),
                _ => String::new(),
            };
            options.insert(
                "endpoint",
                Value::from(format!("{protocol}://{host}{port_suffix}")),
            );
        }

        if let Some(user) = dsn.get_user().filter(|u| !u.is_empty() && *u != "0") {
            options.insert("accessKeyId", Value::from(user));
            options.insert(
                "accessKeySecret",
                dsn.get_password().map_or(Value::Null, Value::from),
            );
        }

        let region = dsn.get_option("region", Value::Null);
        if region.is_truthy() {
            options.insert("region", region);
        }

        let profile = dsn.get_option("profile", Value::Null);
        if profile.is_truthy() {
            options.insert("profile", profile);
        }

        let aws = |e: async_aws_core::exception::Error| {
            Error::other(
                vec![
                    e.class().to_owned(),
                    "AsyncAws\\Core\\Exception\\Exception".to_owned(),
                    "Throwable".to_owned(),
                ],
                e.get_message(),
            )
            .with_previous(Arc::new(e))
        };
        let client = self.base.client().cloned();
        let sns_client = SnsClient::new(
            Configuration::create(&options).map_err(aws)?,
            None,
            client.clone(),
            None,
        )
        .map_err(aws)?;

        let transport = AmazonSnsTransport::new(
            Arc::new(sns_client),
            client,
            self.base.dispatcher().cloned(),
        );
        transport.set_host(host).set_port(port);
        Ok(transport)
    }
}

impl TransportFactoryInterface for AmazonSnsTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_amazon_sns(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
