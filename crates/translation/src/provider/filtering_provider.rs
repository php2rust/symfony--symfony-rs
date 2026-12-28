//! Port of Symfony\Component\Translation\Provider\FilteringProvider.php: a
//! provider that reads only the configured locales and domains.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Provider/FilteringProvider.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};

use super::ProviderInterface;
use crate::message_catalogue::MessageCatalogue;
use crate::translator_bag::{TranslatorBag, TranslatorBagInterface};

/// `FilteringProvider`.
#[derive(Debug, Clone)]
pub struct FilteringProvider {
    provider: Arc<dyn ProviderInterface>,
    locales: PhpArray,
    domains: PhpArray,
}

/// `array_intersect($values, $with)`: the values whose string is one of
/// `$with`'s, keys kept.
fn array_intersect(values: &PhpArray, with: &PhpArray) -> PhpArray {
    let strings: Vec<Option<PhpString>> = with.values().map(Value::to_php_string).collect();
    values
        .iter()
        .filter(|(_, value)| strings.contains(&value.to_php_string()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

/// The configured values among the asked ones: all of them when none is
/// asked, and what is asked when none is configured.
fn restrict(configured: &PhpArray, asked: &PhpArray) -> PhpArray {
    if configured.is_empty() {
        asked.clone()
    } else if asked.is_empty() {
        configured.clone()
    } else {
        array_intersect(configured, asked)
    }
}

impl FilteringProvider {
    /// The class name.
    pub const CLASS: &'static str = "Symfony\\Component\\Translation\\Provider\\FilteringProvider";

    /// `new FilteringProvider($provider, $locales, $domains)`: the empty
    /// locales are left out (`array_filter()`).
    pub fn new(
        provider: Arc<dyn ProviderInterface>,
        locales: &PhpArray,
        domains: PhpArray,
    ) -> Self {
        Self {
            provider,
            locales: locales
                .iter()
                .filter(|(_, locale)| locale.is_truthy())
                .map(|(key, locale)| (key.clone(), locale.clone()))
                .collect(),
            domains,
        }
    }

    /// `getDomains()`.
    pub const fn get_domains(&self) -> &PhpArray {
        &self.domains
    }

    /// The provider it decorates.
    pub fn inner(&self) -> &Arc<dyn ProviderInterface> {
        &self.provider
    }
}

impl ProviderInterface for FilteringProvider {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn to_php_string(&self) -> PhpString {
        self.provider.to_php_string()
    }

    fn write(&self, translator_bag: &dyn TranslatorBagInterface) -> Result<(), Thrown> {
        self.provider.write(translator_bag)
    }

    fn read(&self, domains: &PhpArray, locales: &PhpArray) -> Result<Arc<TranslatorBag>, Thrown> {
        let locales = restrict(&self.locales, locales);
        if locales.is_empty() && !self.locales.is_empty() {
            return Ok(Arc::new(TranslatorBag::new()));
        }

        let domains = restrict(&self.domains, domains);
        if domains.is_empty() && !self.domains.is_empty() {
            let translator_bag = TranslatorBag::new();
            for locale in locales.values() {
                let locale = locale.to_php_string().unwrap_or_default();
                translator_bag
                    .add_catalogue(MessageCatalogue::new(locale.as_bytes(), PhpArray::new()))
                    .map_err(|e| e.to_thrown())?;
            }
            return Ok(Arc::new(translator_bag));
        }

        self.provider.read(&domains, &locales)
    }

    fn delete(&self, translator_bag: &dyn TranslatorBagInterface) -> Result<(), Thrown> {
        self.provider.delete(translator_bag)
    }

    fn filtering_domains(&self) -> Option<PhpArray> {
        Some(self.domains.clone())
    }
}
