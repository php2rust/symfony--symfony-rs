//! Port of Symfony\Component\Translation\Bridge\Lokalise\LokaliseProviderFactory.php.
//!
//! The provider's client is the given one scoped to
//! `https://<host>/api2/projects/<project id>/` with the API key as the
//! `X-Api-Token` header, for the URLs under that base only (a download
//! URL elsewhere gets no token). An error of the HTTP client's (a base URI
//! that does not resolve) is the translation component's
//! `\InvalidArgumentException` class here: `create()` returns the
//! component's errors.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/lokalise-translation-provider LokaliseProviderFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_log::LoggerInterface;
use symfony_http_client::shared::DynClient;
use symfony_http_client::{HttpClientInterface, ScopingHttpClient};
use symfony_translation::exception::{Class, Error};
use symfony_translation::loader::LoaderInterface;
use symfony_translation::provider::{
    AbstractProviderFactory, Dsn, ProviderFactoryInterface, ProviderInterface,
    unsupported_scheme_exception,
};

use crate::lokalise_provider::LokaliseProvider;

const HOST: &str = "api.lokalise.com";

/// `final class LokaliseProviderFactory extends AbstractProviderFactory`.
pub struct LokaliseProviderFactory {
    client: Arc<dyn HttpClientInterface>,
    logger: Arc<dyn LoggerInterface>,
    default_locale: String,
    loader: Arc<dyn LoaderInterface>,
}

fn invalid_argument(e: &symfony_http_client::Exception) -> Error {
    Error::new(
        Class::NativeInvalidArgument,
        e.message().as_bytes().to_vec(),
    )
}

impl LokaliseProviderFactory {
    /// `new LokaliseProviderFactory($client, $logger, $defaultLocale,
    /// $loader)`.
    pub fn new(
        client: Arc<dyn HttpClientInterface>,
        logger: Arc<dyn LoggerInterface>,
        default_locale: &str,
        loader: Arc<dyn LoaderInterface>,
    ) -> Self {
        Self {
            client,
            logger,
            default_locale: default_locale.to_owned(),
            loader,
        }
    }

    /// `create($dsn)`, as the factory's own provider class.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException` for another scheme,
    /// `IncompleteDsnException` for a DSN without a user (the project id)
    /// or a password (the API key).
    pub fn create_lokalise(&self, dsn: &Dsn) -> Result<LokaliseProvider, Error> {
        if dsn.get_scheme().as_bytes() != b"lokalise" {
            return Err(unsupported_scheme_exception(
                dsn,
                Some("lokalise"),
                &self.get_supported_schemes(),
            ));
        }

        let host = dsn.get_host().to_string_lossy().into_owned();
        let mut endpoint = if host == "default" {
            HOST.to_owned()
        } else {
            host
        };
        if let Some(port) = dsn.get_port(None).filter(|port| *port != 0) {
            endpoint.push(':');
            endpoint.push_str(&port.to_string());
        }

        let user = self.get_user(dsn)?;
        let mut headers = PhpArray::new();
        headers.insert("X-Api-Token", Value::String(self.get_password(dsn)?));
        let mut options = PhpArray::new();
        options.insert("headers", Value::Array(headers));
        let client = ScopingHttpClient::for_base_uri(
            DynClient(Arc::clone(&self.client)),
            &format!(
                "https://{endpoint}/api2/projects/{}/",
                String::from_utf8_lossy(user.as_bytes())
            ),
            options,
            None,
        )
        .map_err(|e| invalid_argument(&e))?;

        Ok(LokaliseProvider::new(
            Arc::new(client),
            Arc::clone(&self.loader),
            Arc::clone(&self.logger),
            &self.default_locale,
            &endpoint,
        ))
    }
}

impl AbstractProviderFactory for LokaliseProviderFactory {
    fn get_supported_schemes(&self) -> Vec<&str> {
        vec!["lokalise"]
    }
}

impl ProviderFactoryInterface for LokaliseProviderFactory {
    fn create(&self, dsn: &Dsn) -> Result<Arc<dyn ProviderInterface>, Error> {
        Ok(Arc::new(self.create_lokalise(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractProviderFactory::supports(self, dsn)
    }
}
