//! Port of
//! Symfony\Component\Mailer\EventListener\InMemoryPgpPublicKeyRepository.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer EventListener/InMemoryPgpPublicKeyRepository.php

use std::collections::HashMap;

use crate::event_listener::PgpPublicKeyRepositoryInterface;
use crate::exception::Result;

/// `final class InMemoryPgpPublicKeyRepository`: PGP public keys from a map
/// of e-mail addresses (the case does not matter) to file paths.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InMemoryPgpPublicKeyRepository {
    public_keys: HashMap<String, String>,
}

impl InMemoryPgpPublicKeyRepository {
    /// `InMemoryPgpPublicKeyRepository::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Mailer\\EventListener\\InMemoryPgpPublicKeyRepository";

    /// `new InMemoryPgpPublicKeyRepository($publicKeys)`: the file paths by address.
    pub fn new<K: Into<String>, V: Into<String>>(
        public_keys: impl IntoIterator<Item = (K, V)>,
    ) -> Self {
        Self {
            public_keys: public_keys
                .into_iter()
                .map(|(email, path)| (email.into().to_ascii_lowercase(), path.into()))
                .collect(),
        }
    }
}

impl PgpPublicKeyRepositoryInterface for InMemoryPgpPublicKeyRepository {
    fn find_public_key_path_for(&self, email: &str) -> Result<Option<String>> {
        Ok(self.public_keys.get(&email.to_ascii_lowercase()).cloned())
    }
}
