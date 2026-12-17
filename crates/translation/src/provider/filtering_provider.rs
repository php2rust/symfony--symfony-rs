//! Port of Symfony\Component\Translation\Provider\FilteringProvider.php: a
//! provider that reads only the configured locales and domains.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Provider/FilteringProvider.php

use std::sync::Arc;

use php_value::{PhpArray, PhpString, Thrown, Value};

use super::ProviderInterface;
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
        let domains = if self.domains.is_empty() {
            domains.clone()
        } else {
            array_intersect(&self.domains, domains)
        };
        let locales = array_intersect(&self.locales, locales);
        self.provider.read(&domains, &locales)
    }

    fn delete(&self, translator_bag: &dyn TranslatorBagInterface) -> Result<(), Thrown> {
        self.provider.delete(translator_bag)
    }

    fn filtering_domains(&self) -> Option<PhpArray> {
        Some(self.domains.clone())
    }
}
