//! `$hasherFactory->getPasswordHasher($user)->hash($password)` for the time
//! it takes: `CheckCredentialsListener`, `UserCheckerListener` and
//! `UserNotFoundPasswordCheckListener` hash the presented password of a
//! login that fails before the password is checked, so that it takes as
//! long to reject as the others.
//!
//! Upstream: none

use symfony_password_hasher::exception::Error as HasherError;
use symfony_password_hasher::hasher::password_hasher_factory_interface::{
    HasherSubject, PasswordHasherFactoryInterface,
};
use symfony_security_core::Error;

/// Hashes the password. No hasher for the user and a password that is too
/// long to be hashed (`\RuntimeException`) are ignored.
pub(super) fn hash(
    hasher_factory: &dyn PasswordHasherFactoryInterface,
    user: HasherSubject<'_>,
    password: &str,
) -> Result<(), Error> {
    let hashed = hasher_factory
        .get_password_hasher(user)
        .and_then(|hasher| hasher.hash(password, None));
    match hashed {
        Err(e) if !e.is_runtime() => Err(hasher_error(&e)),
        _ => Ok(()),
    }
}

/// A password hasher's error as the one of its class.
pub(super) fn hasher_error(e: &HasherError) -> Error {
    Error::php(e.class().name(), e.message())
}
