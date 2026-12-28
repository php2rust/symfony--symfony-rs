//! Port of Symfony\Component\Security\Core\Authentication\RememberMe\PersistentToken.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authentication/RememberMe/PersistentToken.php

use php2rs_compatibility_tools::value::datetime::DateTimeImmutable;

use super::PersistentTokenInterface;
use crate::exception::Error;

/// `final class PersistentToken`.
#[derive(Clone, PartialEq, Eq)]
pub struct PersistentToken {
    user_identifier: String,
    series: String,
    token_value: String,
    last_used: DateTimeImmutable,
}

/// `#[\SensitiveParameter]`: the token value is not shown.
impl std::fmt::Debug for PersistentToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PersistentToken")
            .field("user_identifier", &self.user_identifier)
            .field("series", &self.series)
            .field("last_used", &self.last_used)
            .finish_non_exhaustive()
    }
}

impl PersistentToken {
    /// `new PersistentToken($userIdentifier, $series, $tokenValue,
    /// $lastUsed)`.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for an empty identifier, or a series or
    /// token value that PHP reads as false (`''` or `'0'`).
    pub fn new(
        user_identifier: &str,
        series: &str,
        token_value: &str,
        last_used: &DateTimeImmutable,
    ) -> Result<Self, Error> {
        let falsy = |s: &str| s.is_empty() || s == "0";
        if user_identifier.is_empty() {
            return Err(invalid("$userIdentifier must not be empty."));
        }
        if falsy(series) {
            return Err(invalid("$series must not be empty."));
        }
        if falsy(token_value) {
            return Err(invalid("$tokenValue must not be empty."));
        }

        Ok(Self {
            user_identifier: user_identifier.to_owned(),
            series: series.to_owned(),
            token_value: token_value.to_owned(),
            last_used: last_used.clone(),
        })
    }
}

fn invalid(message: &str) -> Error {
    Error::php("InvalidArgumentException", message)
}

impl PersistentTokenInterface for PersistentToken {
    fn get_series(&self) -> &str {
        &self.series
    }

    fn get_token_value(&self) -> &str {
        &self.token_value
    }

    fn get_last_used(&self) -> DateTimeImmutable {
        self.last_used.clone()
    }

    fn get_user_identifier(&self) -> &str {
        &self.user_identifier
    }
}
