//! Port of Symfony\Bridge\Monolog\Processor\SwitchUserTokenProcessor.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Processor/SwitchUserTokenProcessor.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use symfony_security_core::authentication::token::storage::token_storage::TokenStorageInterface;
use symfony_security_core::authentication::token::switch_user_token::SwitchUserToken;
use symfony_security_core::authentication::token::token_interface::TokenRef;

use super::abstract_token_processor::{AbstractTokenProcessor, TokenSource, storage_error};

/// `getKey()` and `getToken()` of `SwitchUserTokenProcessor`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ImpersonatorToken;

impl TokenSource for ImpersonatorToken {
    fn get_key(&self) -> &'static str {
        "impersonator_token"
    }

    fn get_token(
        &self,
        token_storage: &dyn TokenStorageInterface,
    ) -> Result<Option<TokenRef>, Thrown> {
        let token = token_storage.get_token().map_err(|e| storage_error(&e))?;
        Ok(token.and_then(|token| {
            let any: &dyn Any = token.as_ref();
            any.downcast_ref::<SwitchUserToken>()
                .map(|token| Arc::clone(token.get_original_token()))
        }))
    }
}

/// `SwitchUserTokenProcessor`: the impersonator's token in
/// `extra.impersonator_token`.
pub type SwitchUserTokenProcessor = AbstractTokenProcessor<ImpersonatorToken>;

impl SwitchUserTokenProcessor {
    /// `new SwitchUserTokenProcessor($tokenStorage)`.
    pub fn new(token_storage: Arc<dyn TokenStorageInterface>) -> Self {
        Self::with_source(ImpersonatorToken, token_storage)
    }
}
