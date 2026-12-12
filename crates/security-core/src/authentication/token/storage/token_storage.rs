//! Port of Symfony\Component\Security\Core\Authentication\Token\Storage\TokenStorage.php
//! and `TokenStorageInterface`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authentication/Token/Storage/TokenStorage.php Authentication/Token/Storage/TokenStorageInterface.php

use std::sync::{Mutex, PoisonError};

use crate::authentication::token::TokenRef;

/// `interface TokenStorageInterface`.
pub trait TokenStorageInterface: Send + Sync {
    /// `getToken()`.
    fn get_token(&self) -> Option<TokenRef>;

    /// `setToken($token)`.
    fn set_token(&self, token: Option<TokenRef>);
}

/// A `setInitializer()` callable.
pub type Initializer = Box<dyn FnOnce() + Send>;

/// `class TokenStorage`.
#[derive(Default)]
pub struct TokenStorage {
    token: Mutex<Option<TokenRef>>,
    initializer: Mutex<Option<Initializer>>,
}

impl std::fmt::Debug for TokenStorage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TokenStorage")
            .field("token", &self.token)
            .finish_non_exhaustive()
    }
}

impl TokenStorage {
    /// `new TokenStorage()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `setInitializer($initializer)`.
    pub fn set_initializer(&self, initializer: Option<Initializer>) {
        *self
            .initializer
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = initializer;
    }

    /// `reset()`.
    pub fn reset(&self) {
        self.set_token(None);
    }
}

impl TokenStorageInterface for TokenStorage {
    fn get_token(&self) -> Option<TokenRef> {
        let initializer = self
            .initializer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(initializer) = initializer {
            initializer();
        }

        self.token
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn set_token(&self, token: Option<TokenRef>) {
        if token.is_some() {
            // ensure any initializer is called
            self.get_token();
        }

        *self
            .initializer
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
        *self.token.lock().unwrap_or_else(PoisonError::into_inner) = token;
    }
}
