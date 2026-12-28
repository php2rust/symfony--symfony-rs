//! Port of Symfony\Bridge\Monolog\Processor\TokenProcessor.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Processor/TokenProcessor.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use symfony_security_core::authentication::token::storage::token_storage::TokenStorageInterface;
use symfony_security_core::authentication::token::token_interface::TokenRef;

use super::abstract_token_processor::{AbstractTokenProcessor, TokenSource, storage_error};

/// `getKey()` and `getToken()` of `TokenProcessor`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CurrentToken;

impl TokenSource for CurrentToken {
    fn get_key(&self) -> &'static str {
        "token"
    }

    fn get_token(
        &self,
        token_storage: &dyn TokenStorageInterface,
    ) -> Result<Option<TokenRef>, Thrown> {
        token_storage.get_token().map_err(|e| storage_error(&e))
    }
}

/// `TokenProcessor`: the current token in `extra.token`.
pub type TokenProcessor = AbstractTokenProcessor<CurrentToken>;

impl TokenProcessor {
    /// `new TokenProcessor($tokenStorage)`.
    pub fn new(token_storage: Arc<dyn TokenStorageInterface>) -> Self {
        Self::with_source(CurrentToken, token_storage)
    }
}
