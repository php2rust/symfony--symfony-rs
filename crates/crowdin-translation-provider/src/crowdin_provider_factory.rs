//! Port of Symfony\Component\Translation\Bridge\Crowdin\CrowdinProviderFactory.php.
//!
//! The provider's client is the given one in a `RetryableHttpClient` (a
//! default `GenericRetryStrategy`, three retries) scoped to
//! `https://<host>/api/v2/` with the API token as bearer. An error of the
//! HTTP client's (a base URI that does not resolve) is the translation
//! component's `\InvalidArgumentException` class here: `create()` returns
//! the component's errors.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/crowdin-translation-provider CrowdinProviderFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_log::LoggerInterface;
use symfony_http_client::retry::GenericRetryStrategy;
use symfony_http_client::shared::DynClient;
use symfony_http_client::{HttpClientInterface, RetryableHttpClient, ScopingHttpClient};
use symfony_translation::dumper::XliffFileDumper;
use symfony_translation::exception::{Class, Error};
use symfony_translation::loader::LoaderInterface;
use symfony_translation::provider::{
    AbstractProviderFactory, Dsn, ProviderFactoryInterface, ProviderInterface,
    unsupported_scheme_exception,
};

use crate::crowdin_provider::CrowdinProvider;

const HOST: &str = "api.crowdin.com";

/// `final class CrowdinProviderFactory extends AbstractProviderFactory`.
pub struct CrowdinProviderFactory {
    client: Arc<dyn HttpClientInterface>,
    logger: Arc<dyn LoggerInterface>,
    default_locale: String,
    loader: Arc<dyn LoaderInterface>,
    xliff_file_dumper: XliffFileDumper,
}

fn invalid_argument(e: &symfony_http_client::Exception) -> Error {
    Error::new(
        Class::NativeInvalidArgument,
        e.message().as_bytes().to_vec(),
    )
}

impl CrowdinProviderFactory {
    /// `new CrowdinProviderFactory($client, $logger, $defaultLocale,
    /// $loader, $xliffFileDumper)`.
    pub fn new(
        client: Arc<dyn HttpClientInterface>,
        logger: Arc<dyn LoggerInterface>,
        default_locale: &str,
        loader: Arc<dyn LoaderInterface>,
        xliff_file_dumper: XliffFileDumper,
    ) -> Self {
        Self {
            client,
            logger,
            default_locale: default_locale.to_owned(),
            loader,
            xliff_file_dumper,
        }
    }

    /// `create($dsn)`, as the factory's own provider class.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException` for another scheme,
    /// `IncompleteDsnException` for a DSN without a user (the project id)
    /// or a password (the API token).
    pub fn create_crowdin(&self, dsn: &Dsn) -> Result<CrowdinProvider, Error> {
        if dsn.get_scheme().as_bytes() != b"crowdin" {
            return Err(unsupported_scheme_exception(
                dsn,
                Some("crowdin"),
                &self.get_supported_schemes(),
            ));
        }

        // preg_replace('/(^|\.)default$/', '\1'.self::HOST, $host)
        let host = dsn.get_host().to_string_lossy().into_owned();
        let mut endpoint = if host == "default" {
            HOST.to_owned()
        } else if let Some(prefix) = host.strip_suffix(".default") {
            format!("{prefix}.{HOST}")
        } else {
            host
        };
        if let Some(port) = dsn.get_port(None).filter(|port| *port != 0) {
            endpoint.push(':');
            endpoint.push_str(&port.to_string());
        }

        let client = RetryableHttpClient::new(
            DynClient(Arc::clone(&self.client)),
            Some(Arc::new(GenericRetryStrategy::default())),
            3,
            Some(Arc::clone(&self.logger)),
        );
        let mut options = PhpArray::new();
        options.insert("auth_bearer", Value::String(self.get_password(dsn)?));
        let client = ScopingHttpClient::for_base_uri(
            client,
            &format!("https://{endpoint}/api/v2/"),
            options,
            None,
        )
        .map_err(|e| invalid_argument(&e))?;

        Ok(CrowdinProvider::new(
            Arc::new(client),
            Arc::clone(&self.loader),
            Arc::clone(&self.logger),
            self.xliff_file_dumper.clone(),
            &self.default_locale,
            &endpoint,
            &self.get_user(dsn)?.to_string_lossy(),
        ))
    }
}

impl AbstractProviderFactory for CrowdinProviderFactory {
    fn get_supported_schemes(&self) -> Vec<&str> {
        vec!["crowdin"]
    }
}

impl ProviderFactoryInterface for CrowdinProviderFactory {
    fn create(&self, dsn: &Dsn) -> Result<Arc<dyn ProviderInterface>, Error> {
        Ok(Arc::new(self.create_crowdin(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractProviderFactory::supports(self, dsn)
    }
}
