//! Port of Symfony\Component\Mailer\Bridge\MicrosoftGraph\Transport\MicrosoftGraphTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/microsoft-graph-mailer Transport/MicrosoftGraphTransportFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_http_client::HttpClient;
use symfony_mailer::exception::{Class, Error, Result};
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::api_support::text;
use symfony_mailer::transport::transport_interface::SharedTransport;
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

use super::MicrosoftGraphApiTransport;
use crate::token_manager::TokenManager;

/// `class MicrosoftGraphTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct MicrosoftGraphTransportFactory {
    base: AbstractTransportFactory,
}

/// `getSupportedSchemes()`.
const SUPPORTED_SCHEMES: [&str; 1] = ["microsoftgraph+api"];

/// `preg_match('#^https?://#', $endpoint)`.
fn has_scheme(endpoint: &str) -> bool {
    endpoint.starts_with("http://") || endpoint.starts_with("https://")
}

impl MicrosoftGraphTransportFactory {
    /// `new MicrosoftGraphTransportFactory($dispatcher, $client, $logger)`.
    #[must_use]
    pub const fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }

    /// `$this->client`, the default client when the factory has none.
    fn client(&self) -> Result<SharedHttpClient> {
        if let Some(client) = &self.base.client {
            return Ok(client.clone());
        }
        let client = HttpClient::create(PhpArray::new(), 6, 50).map_err(|error| {
            Error::new(
                Class::Other(vec![error.class()]),
                error.message().to_string_lossy(),
            )
        })?;
        Ok(Arc::new(client))
    }
}

impl TransportFactoryInterface for MicrosoftGraphTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        if "microsoftgraph+api" != dsn.get_scheme() {
            return Err(Error::unsupported_scheme(
                dsn,
                Some("microsoft graph api"),
                &SUPPORTED_SCHEMES,
            ));
        }

        let tenant_id = dsn.get_option("tenantId", Value::Null);
        if tenant_id.is_null() {
            return Err(Error::new(
                Class::IncompleteDsn,
                "Transport \"microsoftgraph+api\" requires the \"tenant\" option.",
            ));
        }
        let tenant_id = text(&tenant_id);

        let mut graph_endpoint = dsn.get_host().to_owned();
        let mut auth_endpoint = match dsn.get_option("authEndpoint", Value::Null) {
            Value::Null => None,
            value => Some(text(&value)),
        };
        if "default" == graph_endpoint {
            "graph.microsoft.com".clone_into(&mut graph_endpoint);
            if auth_endpoint.is_none() {
                auth_endpoint = Some("login.microsoftonline.com".to_owned());
            }
        }

        let Some(auth_endpoint) = auth_endpoint else {
            return Err(Error::new(
                Class::IncompleteDsn,
                "Transport \"microsoftgraph+api\" requires the \"authEndpoint\" option when not using the default graph endpoint.",
            ));
        };

        if has_scheme(&auth_endpoint) {
            return Err(Error::invalid_argument(
                "Auth endpoint needs to be provided without \"http(s)://\".",
            ));
        }
        if has_scheme(&graph_endpoint) {
            return Err(Error::invalid_argument(
                "Graph endpoint needs to be provided without \"http(s)://\".",
            ));
        }

        let client = self.client()?;
        let token_manager = TokenManager::new(
            &graph_endpoint,
            &auth_endpoint,
            &tenant_id,
            AbstractTransportFactory::get_user(dsn)?,
            AbstractTransportFactory::get_password(dsn)?,
            client.clone(),
        );

        Ok(Arc::new(MicrosoftGraphApiTransport::new(
            graph_endpoint,
            Arc::new(token_manager),
            dsn.get_boolean_option("noSave", false),
            Some(client),
            self.base.dispatcher.clone(),
            self.base.logger.clone(),
        )?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SUPPORTED_SCHEMES)
    }
}
