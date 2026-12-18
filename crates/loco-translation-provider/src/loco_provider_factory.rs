//! Port of Symfony\Component\Translation\Bridge\Loco\LocoProviderFactory.php.
//!
//! The provider's client is the given one in a `RetryableHttpClient` (a
//! `GenericRetryStrategy`, three retries) in a `ScopingHttpClient` for
//! `https://<endpoint>/api/` with the `Authorization: Loco <key>` header.
//! An error of the HTTP client's (a base URI that does not resolve) is
//! the translation component's `\InvalidArgumentException` class here:
//! `create()` returns the component's errors.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/loco-translation-provider LocoProviderFactory.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use psr_log::LoggerInterface;
use symfony_http_client::retry::GenericRetryStrategy;
use symfony_http_client::shared::DynClient;
use symfony_http_client::{HttpClientInterface, RetryableHttpClient, ScopingHttpClient};
use symfony_translation::exception::{Class, Error};
use symfony_translation::loader::LoaderInterface;
use symfony_translation::provider::{
    AbstractProviderFactory, Dsn, ProviderFactoryInterface, ProviderInterface,
    unsupported_scheme_exception,
};
use symfony_translation::translator_bag::TranslatorBagInterface;

use crate::loco_provider::LocoProvider;

const HOST: &str = "localise.biz";

/// `final class LocoProviderFactory extends AbstractProviderFactory`.
pub struct LocoProviderFactory {
    client: Arc<dyn HttpClientInterface>,
    logger: Arc<dyn LoggerInterface>,
    default_locale: String,
    loader: Arc<dyn LoaderInterface>,
    translator_bag: Option<Arc<dyn TranslatorBagInterface>>,
}

impl LocoProviderFactory {
    /// `new LocoProviderFactory($client, $logger, $defaultLocale, $loader,
    /// $translatorBag)`.
    pub fn new(
        client: Arc<dyn HttpClientInterface>,
        logger: Arc<dyn LoggerInterface>,
        default_locale: &str,
        loader: Arc<dyn LoaderInterface>,
        translator_bag: Option<Arc<dyn TranslatorBagInterface>>,
    ) -> Self {
        Self {
            client,
            logger,
            default_locale: default_locale.to_owned(),
            loader,
            translator_bag,
        }
    }

    /// `create($dsn)`, as the factory's own provider class.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException` for another scheme,
    /// `IncompleteDsnException` for a DSN without a user (the API key).
    pub fn create_loco(&self, dsn: &Dsn) -> Result<LocoProvider, Error> {
        if dsn.get_scheme().as_bytes() != b"loco" {
            return Err(unsupported_scheme_exception(
                dsn,
                Some("loco"),
                &self.get_supported_schemes(),
            ));
        }

        let host = dsn.get_host().to_string_lossy();
        let mut endpoint = if host == "default" {
            HOST.to_owned()
        } else {
            host.into_owned()
        };
        if let Some(port) = dsn.get_port(None).filter(|port| *port != 0) {
            endpoint.push(':');
            endpoint.push_str(&port.to_string());
        }
        let restrict_to_status = dsn.get_option("status", Value::Null).to_php_string();

        let client = RetryableHttpClient::new(
            DynClient(Arc::clone(&self.client)),
            Some(Arc::new(GenericRetryStrategy::default())),
            3,
            Some(Arc::clone(&self.logger)),
        );
        let mut authorization = b"Loco ".to_vec();
        authorization.extend_from_slice(self.get_user(dsn)?.as_bytes());
        let mut headers = PhpArray::new();
        headers.insert("Authorization", Value::string(authorization));
        let mut options = PhpArray::new();
        options.insert("headers", Value::Array(headers));
        let client = ScopingHttpClient::for_base_uri(
            client,
            &format!("https://{endpoint}/api/"),
            options,
            None,
        )
        .map_err(|e| {
            Error::new(
                Class::NativeInvalidArgument,
                e.message().as_bytes().to_vec(),
            )
        })?;

        Ok(LocoProvider::new(
            Arc::new(client),
            Arc::clone(&self.loader),
            Arc::clone(&self.logger),
            &self.default_locale,
            &endpoint,
            self.translator_bag.clone(),
            restrict_to_status
                .as_ref()
                .map(|status| String::from_utf8_lossy(status.as_bytes()))
                .as_deref(),
        ))
    }
}

impl AbstractProviderFactory for LocoProviderFactory {
    fn get_supported_schemes(&self) -> Vec<&str> {
        vec!["loco"]
    }
}

impl ProviderFactoryInterface for LocoProviderFactory {
    fn create(&self, dsn: &Dsn) -> Result<Arc<dyn ProviderInterface>, Error> {
        Ok(Arc::new(self.create_loco(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractProviderFactory::supports(self, dsn)
    }
}
