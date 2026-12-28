//! Port of Symfony\Component\Security\Core\Authentication\RememberMe\InMemoryTokenProvider.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authentication/RememberMe/InMemoryTokenProvider.php

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::datetime::DateTimeImmutable;

use super::{PersistentToken, PersistentTokenRef, TokenProviderInterface};
use crate::exception::{Class, Error};

/// `final class InMemoryTokenProvider`: keeps tokens for the life of the
/// object only (meant for testing).
#[derive(Debug, Default)]
pub struct InMemoryTokenProvider {
    tokens: Mutex<HashMap<String, PersistentTokenRef>>,
}

impl InMemoryTokenProvider {
    /// `new InMemoryTokenProvider()`.
    pub fn new() -> Self {
        Self::default()
    }

    fn tokens(&self) -> std::sync::MutexGuard<'_, HashMap<String, PersistentTokenRef>> {
        self.tokens.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn not_found() -> Error {
    Error::new(Class::TokenNotFound, "No token found.")
}

impl TokenProviderInterface for InMemoryTokenProvider {
    fn load_token_by_series(&self, series: &str) -> Result<PersistentTokenRef, Error> {
        self.tokens().get(series).cloned().ok_or_else(not_found)
    }

    fn update_token(
        &self,
        series: &str,
        token_value: &str,
        last_used: &DateTimeImmutable,
    ) -> Result<(), Error> {
        let mut tokens = self.tokens();
        let Some(old) = tokens.get(series) else {
            return Err(not_found());
        };
        let token =
            PersistentToken::new(old.get_user_identifier(), series, token_value, last_used)?;
        tokens.insert(series.to_owned(), Arc::new(token));
        Ok(())
    }

    fn delete_token_by_series(&self, series: &str) -> Result<(), Error> {
        self.tokens().remove(series);
        Ok(())
    }

    fn create_new_token(&self, token: PersistentTokenRef) -> Result<(), Error> {
        self.tokens().insert(token.get_series().to_owned(), token);
        Ok(())
    }
}
