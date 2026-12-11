//! Port of Symfony\Component\Security\Csrf\CsrfTokenManagerInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-csrf CsrfTokenManagerInterface.php

use std::fmt;
use std::sync::Arc;

use crate::csrf_token::CsrfToken;
use crate::exception::Error;

/// `CsrfTokenManagerInterface`: generates and validates CSRF tokens.
pub trait CsrfTokenManagerInterface: fmt::Debug + Send + Sync {
    /// `getToken($tokenId)`: the token of the id, generated when there is
    /// none.
    ///
    /// # Errors
    ///
    /// What the storage or the generator throws.
    fn get_token(&self, token_id: &str) -> Result<CsrfToken, Error>;

    /// `refreshToken($tokenId)`: a new token for the id.
    ///
    /// # Errors
    ///
    /// What the storage or the generator throws.
    fn refresh_token(&self, token_id: &str) -> Result<CsrfToken, Error>;

    /// `removeToken($tokenId)`: the removed token, or `None`.
    ///
    /// # Errors
    ///
    /// What the storage throws.
    fn remove_token(&self, token_id: &str) -> Result<Option<String>, Error>;

    /// `isTokenValid($token)`.
    ///
    /// # Errors
    ///
    /// What the storage throws.
    fn is_token_valid(&self, token: &CsrfToken) -> Result<bool, Error>;

    /// The PHP class of the manager (`$manager::class`).
    fn class(&self) -> &'static str {
        crate::values::CSRF_TOKEN_MANAGER_INTERFACE
    }
}

/// A shared token manager, as services pass one.
pub type CsrfTokenManagerRef = Arc<dyn CsrfTokenManagerInterface>;
