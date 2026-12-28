//! Port of Symfony\Component\Translation\Provider\TranslationProviderCollectionFactory.php:
//! the providers of the `framework.translator.providers` configuration,
//! each made by the first factory that supports its DSN and filtered to
//! its locales and domains.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Provider/TranslationProviderCollectionFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use super::{
    Dsn, FilteringProvider, ProviderFactoryInterface, ProviderInterface,
    TranslationProviderCollection, unsupported_scheme_exception,
};
use crate::exception::{Class, Error};

/// `TranslationProviderCollectionFactory`.
#[derive(Clone)]
pub struct TranslationProviderCollectionFactory {
    factories: Vec<Arc<dyn ProviderFactoryInterface>>,
    enabled_locales: PhpArray,
}

impl std::fmt::Debug for TranslationProviderCollectionFactory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TranslationProviderCollectionFactory")
            .field("enabled_locales", &self.enabled_locales)
            .finish_non_exhaustive()
    }
}

/// `$config[$name]`, `null` when missing.
fn entry<'a>(config: &'a PhpArray, name: &str) -> &'a Value {
    config.get(&Key::from(name)).unwrap_or(&Value::Null)
}

impl TranslationProviderCollectionFactory {
    /// `new TranslationProviderCollectionFactory($factories, $enabledLocales)`.
    pub fn new(
        factories: Vec<Arc<dyn ProviderFactoryInterface>>,
        enabled_locales: PhpArray,
    ) -> Self {
        Self {
            factories,
            enabled_locales,
        }
    }

    /// `fromConfig($config)`: by name, each `['dsn' => ..., 'locales' =>
    /// [...], 'domains' => [...]]`; empty locales are the enabled ones.
    ///
    /// # Errors
    ///
    /// An invalid DSN, or one no factory supports.
    #[expect(
        clippy::wrong_self_convention,
        reason = "upstream's method name, which uses the factories"
    )]
    pub fn from_config(&self, config: &PhpArray) -> Result<TranslationProviderCollection, Error> {
        let mut providers = Vec::new();
        for (name, current) in config.iter() {
            let current = current.as_array().cloned().unwrap_or_default();
            let dsn = entry(&current, "dsn").to_php_string().ok_or_else(|| {
                Error::new(
                    Class::TypeError,
                    "Symfony\\Component\\Translation\\Provider\\Dsn::__construct(): Argument #1 ($dsn) must be of type string",
                )
            })?;
            let locales = match entry(&current, "locales") {
                Value::Array(locales) if !locales.is_empty() => locales.clone(),
                _ => self.enabled_locales.clone(),
            };
            let domains = match entry(&current, "domains") {
                Value::Array(domains) if !domains.is_empty() => domains.clone(),
                _ => PhpArray::new(),
            };
            let provider = self.from_dsn_object(&Dsn::new(dsn)?, &locales, domains)?;
            providers.push((name.clone(), provider));
        }
        Ok(TranslationProviderCollection::new(providers))
    }

    /// `fromDsnObject($dsn, $locales, $domains)`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException` when no factory supports the DSN, or
    /// the factory's error.
    #[expect(
        clippy::wrong_self_convention,
        reason = "upstream's method name, which uses the factories"
    )]
    pub fn from_dsn_object(
        &self,
        dsn: &Dsn,
        locales: &PhpArray,
        domains: PhpArray,
    ) -> Result<Arc<dyn ProviderInterface>, Error> {
        for factory in &self.factories {
            if factory.supports(dsn) {
                return Ok(Arc::new(FilteringProvider::new(
                    factory.create(dsn)?,
                    locales,
                    domains,
                )));
            }
        }
        Err(unsupported_scheme_exception(dsn, None, &[]))
    }
}
