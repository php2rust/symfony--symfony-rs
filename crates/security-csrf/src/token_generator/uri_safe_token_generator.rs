//! Port of Symfony\Component\Security\Csrf\TokenGenerator\UriSafeTokenGenerator.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-csrf TokenGenerator/UriSafeTokenGenerator.php

use super::token_generator_interface::TokenGeneratorInterface;
use crate::exception::Error;
use crate::php::{base64_uri_safe, random_bytes};

/// `UriSafeTokenGenerator`: URI safe base64 of random bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UriSafeTokenGenerator {
    entropy: usize,
}

impl Default for UriSafeTokenGenerator {
    /// `new UriSafeTokenGenerator()`: 256 bits.
    fn default() -> Self {
        Self { entropy: 256 }
    }
}

impl UriSafeTokenGenerator {
    /// `new UriSafeTokenGenerator($entropy)`.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` when the entropy is 7 bits or less.
    pub fn new(entropy: i64) -> Result<Self, Error> {
        if entropy <= 7 {
            return Err(Error::PhpInvalidArgument(
                "Entropy should be greater than 7.".to_owned(),
            ));
        }
        let entropy = usize::try_from(entropy)
            .map_err(|_| Error::PhpInvalidArgument("Entropy is too large.".to_owned()))?;
        Ok(Self { entropy })
    }
}

impl TokenGeneratorInterface for UriSafeTokenGenerator {
    fn generate_token(&self) -> Result<String, Error> {
        // Generate an URI safe base64 encoded string that does not contain "+",
        // "/" or "=" which need to be URL encoded and make URLs unnecessarily
        // longer.
        let bytes = random_bytes(self.entropy / 8)?;

        Ok(base64_uri_safe(&bytes))
    }
}
