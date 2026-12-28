//! Port of Symfony\Component\KeyManagement\Bridge\HashiCorpVault\StaticTokenProvider.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/hashicorp-vault-key-management StaticTokenProvider.php

use std::fmt;

use php2rs_compatibility_tools::value::PhpString;
use symfony_key_management::exception::Result;

use crate::TokenProviderInterface;

/// `final class StaticTokenProvider`: a token that was obtained in
/// another way, such as the one of the DSN. A rejected token stays
/// rejected until it is replaced.
pub struct StaticTokenProvider(PhpString);

impl fmt::Debug for StaticTokenProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // #[\SensitiveParameter] $token
        f.write_str("StaticTokenProvider")
    }
}

impl StaticTokenProvider {
    /// `StaticTokenProvider::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Bridge\\HashiCorpVault\\StaticTokenProvider";

    /// `new StaticTokenProvider($token)`.
    pub fn new(token: impl Into<PhpString>) -> Self {
        Self(token.into())
    }
}

impl TokenProviderInterface for StaticTokenProvider {
    fn get_token(&self) -> Result<PhpString> {
        Ok(self.0.clone())
    }

    /// Nothing is cached, so there is nothing to invalidate.
    fn invalidate_token(&self, _token: &[u8]) {}
}
