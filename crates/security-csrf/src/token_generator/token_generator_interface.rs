//! Port of Symfony\Component\Security\Csrf\TokenGenerator\TokenGeneratorInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-csrf TokenGenerator/TokenGeneratorInterface.php

use std::fmt;

use crate::exception::Error;

/// `TokenGeneratorInterface`: generates CSRF tokens.
pub trait TokenGeneratorInterface: fmt::Debug + Send + Sync {
    /// `generateToken()`: a new token.
    ///
    /// # Errors
    ///
    /// When no random bytes can be read.
    fn generate_token(&self) -> Result<String, Error>;
}
