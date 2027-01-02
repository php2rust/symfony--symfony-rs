//! Port of
//! Symfony\Component\Mailer\EventListener\InMemorySmimeCertificateRepository.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer EventListener/InMemorySmimeCertificateRepository.php

use std::collections::HashMap;

use crate::event_listener::SmimeCertificateRepositoryInterface;
use crate::exception::Result;

/// `final class InMemorySmimeCertificateRepository`: S/MIME certificates from a map
/// of e-mail addresses (the case does not matter) to file paths.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InMemorySmimeCertificateRepository {
    certificates: HashMap<String, String>,
}

impl InMemorySmimeCertificateRepository {
    /// `InMemorySmimeCertificateRepository::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Mailer\\EventListener\\InMemorySmimeCertificateRepository";

    /// `new InMemorySmimeCertificateRepository($certificates)`: the file paths by address.
    pub fn new<K: Into<String>, V: Into<String>>(
        certificates: impl IntoIterator<Item = (K, V)>,
    ) -> Self {
        Self {
            certificates: certificates
                .into_iter()
                .map(|(email, path)| (email.into().to_ascii_lowercase(), path.into()))
                .collect(),
        }
    }
}

impl SmimeCertificateRepositoryInterface for InMemorySmimeCertificateRepository {
    fn find_certificate_path_for(&self, email: &str) -> Result<Option<String>> {
        Ok(self.certificates.get(&email.to_ascii_lowercase()).cloned())
    }
}
