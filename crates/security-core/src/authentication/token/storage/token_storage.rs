//! Port of Symfony\Component\Security\Core\Authentication\Token\Storage\TokenStorage.php
//! and `TokenStorageInterface`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authentication/Token/Storage/TokenStorage.php Authentication/Token/Storage/TokenStorageInterface.php

use std::sync::{Mutex, PoisonError};

use crate::authentication::token::TokenRef;
use crate::exception::Error;

/// `interface TokenStorageInterface`.
///
/// Reading or setting the token can throw: the initializer of a
/// [`TokenStorage`] runs first, and what it throws comes out of the call
/// as in PHP.
pub trait TokenStorageInterface: Send + Sync {
    /// `getToken()`.
    ///
    /// # Errors
    ///
    /// What the storage's initializer throws.
    fn get_token(&self) -> Result<Option<TokenRef>, Error>;

    /// `setToken($token)`.
    ///
    /// # Errors
    ///
    /// What the storage's initializer throws.
    fn set_token(&self, token: Option<TokenRef>) -> Result<(), Error>;
}

/// A `setInitializer()` callable: what it throws comes out of the
/// `getToken()` that calls it.
pub type Initializer = Box<dyn FnOnce() -> Result<(), Error> + Send>;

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
        // `setToken(null)` runs no initializer, so it cannot fail.
        *self
            .initializer
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
        *self.token.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

impl TokenStorageInterface for TokenStorage {
    fn get_token(&self) -> Result<Option<TokenRef>, Error> {
        let initializer = self
            .initializer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(initializer) = initializer {
            initializer()?;
        }

        Ok(self
            .token
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone())
    }

    fn set_token(&self, token: Option<TokenRef>) -> Result<(), Error> {
        if token.is_some() {
            // ensure any initializer is called
            self.get_token()?;
        }

        *self
            .initializer
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
        *self.token.lock().unwrap_or_else(PoisonError::into_inner) = token;
        Ok(())
    }
}

/// What reads the token storage a PHP value holds: the code that makes
/// token storage services registers it ([`register_token_storage_of`]).
pub type TokenStorageOf = fn(
    &php2rs_compatibility_tools::value::Value,
) -> Option<std::sync::Arc<dyn TokenStorageInterface>>;

static TOKEN_STORAGE_OF: std::sync::RwLock<Vec<TokenStorageOf>> =
    std::sync::RwLock::new(Vec::new());

/// Registers `of`, which [`token_storage_of`] asks.
pub fn register_token_storage_of(of: TokenStorageOf) {
    let mut readers = TOKEN_STORAGE_OF
        .write()
        .unwrap_or_else(PoisonError::into_inner);
    if !readers.iter().any(|r| std::ptr::fn_addr_eq(*r, of)) {
        readers.push(of);
    }
}

/// The token storage a PHP value holds (`$tokenStorage instanceof
/// TokenStorageInterface`), as a registered reader gives it.
pub fn token_storage_of(
    value: &php2rs_compatibility_tools::value::Value,
) -> Option<std::sync::Arc<dyn TokenStorageInterface>> {
    if let Some(object) = value
        .as_object()
        .and_then(|object| object.downcast_ref::<TokenStorageObject>())
    {
        return Some(std::sync::Arc::clone(&object.storage));
    }
    TOKEN_STORAGE_OF
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find_map(|of| of(value))
}

/// `TokenStorageInterface::class`.
pub const TOKEN_STORAGE_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorageInterface";

/// Any token storage as a PHP object (`$storage instanceof
/// TokenStorageInterface`), for code that keeps services as PHP values
/// (a container, a controller's service locator).
pub struct TokenStorageObject {
    class: String,
    storage: std::sync::Arc<dyn TokenStorageInterface>,
}

impl std::fmt::Debug for TokenStorageObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TokenStorageObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl TokenStorageObject {
    /// `storage` as an object of `class`.
    #[must_use]
    pub fn value(
        class: impl Into<String>,
        storage: std::sync::Arc<dyn TokenStorageInterface>,
    ) -> php2rs_compatibility_tools::value::Value {
        php2rs_compatibility_tools::value::Value::new_object(Self {
            class: class.into(),
            storage,
        })
    }
}

impl php2rs_compatibility_tools::value::PhpObject for TokenStorageObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> php2rs_compatibility_tools::value::PhpArray {
        php2rs_compatibility_tools::value::PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(TOKEN_STORAGE_INTERFACE)
            || class.eq_ignore_ascii_case(&self.class)
    }
}
