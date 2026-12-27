//! Port of
//! Symfony\Component\Mailer\EventListener\PgpPublicKeyRepositoryInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer EventListener/PgpPublicKeyRepositoryInterface.php

use crate::exception::Result;

/// `interface PgpPublicKeyRepositoryInterface`: the PGP public keys that
/// messages are encrypted with.
pub trait PgpPublicKeyRepositoryInterface: Send + Sync {
    /// `findPublicKeyPathFor($email)`: the path to a file with exactly one
    /// key, with a user ID for `$email`, or `None` when there is none.
    ///
    /// # Errors
    ///
    /// What the repository throws.
    fn find_public_key_path_for(&self, email: &str) -> Result<Option<String>>;
}
