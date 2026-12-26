//! Port of
//! Symfony\Component\Mailer\EventListener\SmimeCertificateRepositoryInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer EventListener/SmimeCertificateRepositoryInterface.php

use crate::exception::Result;

/// `interface SmimeCertificateRepositoryInterface`.
pub trait SmimeCertificateRepositoryInterface: Send + Sync {
    /// `findCertificatePathFor($email)`: the path to the certificate, or
    /// `None` when there is none.
    ///
    /// # Errors
    ///
    /// What the repository throws.
    fn find_certificate_path_for(&self, email: &str) -> Result<Option<String>>;
}
