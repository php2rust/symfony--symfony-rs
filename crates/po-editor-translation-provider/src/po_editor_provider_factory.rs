//! Port of Symfony\Component\Translation\Bridge\PoEditor\PoEditorProviderFactory.php.
//!
//! The provider's client is the given one scoped to `https://<host>/v2/`
//! with the project id and the API key in the body of each `POST` request,
//! for the URLs under that base only (a download URL elsewhere gets no
//! token). An error of the HTTP client's (a base URI that does not
//! resolve) is the translation component's `\InvalidArgumentException`
//! class here: `create()` returns the component's errors.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/po-editor-translation-provider PoEditorProviderFactory.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_http_client::HttpClientInterface;
use symfony_translation::exception::{Class, Error};
use symfony_translation::loader::LoaderInterface;
use symfony_translation::provider::{
    AbstractProviderFactory, Dsn, ProviderFactoryInterface, ProviderInterface,
    unsupported_scheme_exception,
};

use crate::po_editor_http_client::PoEditorHttpClient;
use crate::po_editor_provider::PoEditorProvider;

const HOST: &str = "api.poeditor.com";

/// `final class PoEditorProviderFactory extends AbstractProviderFactory`.
pub struct PoEditorProviderFactory {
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

impl PoEditorProviderFactory {
    /// `new PoEditorProviderFactory($client, $logger, $defaultLocale,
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
    pub fn create_po_editor(&self, dsn: &Dsn) -> Result<PoEditorProvider, Error> {
        if dsn.get_scheme().as_bytes() != b"poeditor" {
            return Err(unsupported_scheme_exception(
                dsn,
                Some("poeditor"),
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

        let client = PoEditorHttpClient::create(
            Arc::clone(&self.client),
            &format!("https://{endpoint}/v2/"),
            self.get_password(dsn)?.as_bytes(),
            self.get_user(dsn)?.as_bytes(),
        )
        .map_err(|e| invalid_argument(&e))?;

        Ok(PoEditorProvider::new(
            Arc::new(client),
            Arc::clone(&self.loader),
            Arc::clone(&self.logger),
            &self.default_locale,
            &endpoint,
        ))
    }
}

impl AbstractProviderFactory for PoEditorProviderFactory {
    fn get_supported_schemes(&self) -> Vec<&str> {
        vec!["poeditor"]
    }
}

impl ProviderFactoryInterface for PoEditorProviderFactory {
    fn create(&self, dsn: &Dsn) -> Result<Arc<dyn ProviderInterface>, Error> {
        Ok(Arc::new(self.create_po_editor(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractProviderFactory::supports(self, dsn)
    }
}
