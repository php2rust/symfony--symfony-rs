//! Port of Symfony\Component\Translation\Provider\TranslationProviderCollection.php:
//! the configured providers, by name.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Provider/TranslationProviderCollection.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpString};

use super::ProviderInterface;
use crate::exception::{Class, Error};

/// `TranslationProviderCollection`.
#[derive(Debug, Clone, Default)]
pub struct TranslationProviderCollection {
    /// `$this->providers`: by name (an array key).
    providers: Vec<(Key, Arc<dyn ProviderInterface>)>,
}

impl TranslationProviderCollection {
    /// `new TranslationProviderCollection($providers)`: an array or a
    /// generator, by name; a later provider of the same name replaces the
    /// earlier one in its place.
    pub fn new(providers: impl IntoIterator<Item = (Key, Arc<dyn ProviderInterface>)>) -> Self {
        let mut collection = Self::default();
        for (name, provider) in providers {
            match collection.providers.iter_mut().find(|(n, _)| *n == name) {
                Some(slot) => slot.1 = provider,
                None => collection.providers.push((name, provider)),
            }
        }
        collection
    }

    /// `__toString()`: `[name,name]`.
    pub fn to_php_string(&self) -> PhpString {
        let mut text = b"[".to_vec();
        for (i, (name, _)) in self.providers.iter().enumerate() {
            if i > 0 {
                text.push(b',');
            }
            text.extend_from_slice(&name.bytes());
        }
        text.push(b']');
        PhpString::from(text)
    }

    /// `has($name)`.
    pub fn has(&self, name: &str) -> bool {
        let name = Key::from_bytes(name.as_bytes());
        self.providers.iter().any(|(n, _)| *n == name)
    }

    /// `get($name)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a name the collection does not have.
    pub fn get(&self, name: &str) -> Result<Arc<dyn ProviderInterface>, Error> {
        let key = Key::from_bytes(name.as_bytes());
        self.providers
            .iter()
            .find(|(n, _)| *n == key)
            .map(|(_, provider)| provider.clone())
            .ok_or_else(|| {
                Error::new(
                    Class::InvalidArgument,
                    format!(
                        "Provider \"{name}\" not found. Available: \"{}\".",
                        self.to_php_string().to_string_lossy()
                    ),
                )
            })
    }

    /// `keys()`.
    pub fn keys(&self) -> Vec<Key> {
        self.providers
            .iter()
            .map(|(name, _)| name.clone())
            .collect()
    }
}
