//! Port of Symfony\Component\Security\Csrf\TokenStorage\TokenStorageInterface.php
//! and ClearableTokenStorageInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-csrf TokenStorage/TokenStorageInterface.php TokenStorage/ClearableTokenStorageInterface.php

use std::any::Any;
use std::fmt;

use crate::exception::Error;

/// `TokenStorageInterface`: stores CSRF tokens. `Any` gives `instanceof`
/// on a concrete storage.
pub trait TokenStorageInterface: Any + fmt::Debug + Send + Sync {
    /// `getToken($tokenId)`.
    ///
    /// # Errors
    ///
    /// `TokenNotFoundException` when there is no token for the id.
    fn get_token(&self, token_id: &str) -> Result<String, Error>;

    /// `setToken($tokenId, $token)`.
    ///
    /// # Errors
    ///
    /// What the session throws.
    fn set_token(&self, token_id: &str, token: &str) -> Result<(), Error>;

    /// `removeToken($tokenId)`: the removed token, or `None`.
    ///
    /// # Errors
    ///
    /// What the session throws.
    fn remove_token(&self, token_id: &str) -> Result<Option<String>, Error>;

    /// `hasToken($tokenId)`.
    ///
    /// # Errors
    ///
    /// What the session throws.
    fn has_token(&self, token_id: &str) -> Result<bool, Error>;

    /// `$storage instanceof ClearableTokenStorageInterface`.
    fn as_clearable(&self) -> Option<&dyn ClearableTokenStorageInterface> {
        None
    }
}

/// `ClearableTokenStorageInterface`: a storage that can remove all its
/// tokens.
pub trait ClearableTokenStorageInterface: TokenStorageInterface {
    /// `clear()`.
    ///
    /// # Errors
    ///
    /// What the session throws.
    fn clear(&self) -> Result<(), Error>;
}
