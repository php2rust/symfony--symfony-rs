//! Port of Symfony\Component\Translation\Bridge\Crowdin\CrowdinProviderFactory.php.
//!
//! The provider's client is the given one in a `RetryableHttpClient` (a
//! `GenericRetryStrategy` for 429, three retries) scoped to
//! `https://<host>/api/v2/projects/<project id>/` with the API token as
//! bearer, for the URLs under `https://<host>/api/v2/`. An error of the
//! HTTP client's (a base URI that does not resolve) is the translation
//! component's `\InvalidArgumentException` class here: `create()` returns
//! the component's errors.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/crowdin-translation-provider CrowdinProviderFactory.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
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

/// `(int) $string`: the leading digits (with a sign), `0` without any.
fn leading_int(bytes: &[u8]) -> i64 {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_start();
    let (sign, digits) = match text.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, text.strip_prefix('+').unwrap_or(text)),
    };
    let digits: String = digits.chars().take_while(char::is_ascii_digit).collect();
    digits.parse::<i64>().map_or(0, |n| sign * n)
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

        let mut status_codes = PhpArray::new();
        let _ = status_codes.push(Value::Int(429));
        let strategy = GenericRetryStrategy::new(status_codes, 1000, 2.0, 0, 0.1)
            .map_err(|e| invalid_argument(&e))?;
        let client = RetryableHttpClient::new(
            DynClient(Arc::clone(&self.client)),
            Some(Arc::new(strategy)),
            3,
            Some(Arc::clone(&self.logger)),
        );
        let project_id = leading_int(self.get_user(dsn)?.as_bytes());
        let mut options = PhpArray::new();
        options.insert("auth_bearer", Value::String(self.get_password(dsn)?));
        let regexp = String::from_utf8_lossy(&php_pcre::preg_quote(
            format!("https://{endpoint}/api/v2/").as_bytes(),
            None,
        ))
        .into_owned();
        let client = ScopingHttpClient::for_base_uri(
            client,
            &format!("https://{endpoint}/api/v2/projects/{project_id}/"),
            options,
            Some(regexp),
        )
        .map_err(|e| invalid_argument(&e))?;

        Ok(CrowdinProvider::new(
            Arc::new(client),
            Arc::clone(&self.loader),
            Arc::clone(&self.logger),
            self.xliff_file_dumper.clone(),
            &self.default_locale,
            &endpoint,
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
