//! Port of Symfony\Component\Security\Csrf\TokenStorage\NativeSessionTokenStorage.php.
//!
//! `$_SESSION` and `session_start()` are symfony-http-foundation's PHP
//! session ([`symfony_http_foundation::php_session`]), this thread's.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-csrf TokenStorage/NativeSessionTokenStorage.php

use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_http_foundation::php_session::{
    SessionVar, Status, session_start, session_status, with_session_var,
};

use super::token_storage_interface::{ClearableTokenStorageInterface, TokenStorageInterface};
use crate::exception::Error;

/// `SESSION_NAMESPACE`.
pub const SESSION_NAMESPACE: &str = "_csrf";

/// `NativeSessionTokenStorage`: tokens in `$_SESSION[<namespace>]`.
#[derive(Debug)]
pub struct NativeSessionTokenStorage {
    namespace: String,
    session_started: AtomicBool,
}

impl Default for NativeSessionTokenStorage {
    fn default() -> Self {
        Self::new(None)
    }
}

impl NativeSessionTokenStorage {
    /// `new NativeSessionTokenStorage($namespace)`; the namespace defaults
    /// to [`SESSION_NAMESPACE`].
    pub fn new(namespace: Option<&str>) -> Self {
        Self {
            namespace: namespace.unwrap_or(SESSION_NAMESPACE).to_owned(),
            session_started: AtomicBool::new(false),
        }
    }

    /// `if (!$this->sessionStarted) { $this->startSession(); }`.
    fn ensure_started(&self) -> Result<(), Error> {
        if !self.session_started.load(Ordering::Relaxed) {
            self.start_session()?;
        }
        Ok(())
    }

    /// `startSession()`.
    fn start_session(&self) -> Result<(), Error> {
        if session_status() == Status::None {
            session_start().map_err(|e| Error::Php("Error", e.to_string()))?;
        }
        self.session_started.store(true, Ordering::Relaxed);
        Ok(())
    }

    /// `$_SESSION[$this->namespace][$tokenId]` when it is set (and not
    /// `null`).
    fn isset(&self, token_id: &str) -> Option<Value> {
        let session = with_session_var(|var| var.to_value())?;
        let Value::Array(session) = session else {
            return None;
        };
        let Some(Value::Array(tokens)) = session.get(&Key::from(self.namespace.as_str())) else {
            return None;
        };
        tokens
            .get(&Key::from(token_id))
            .filter(|value| !value.is_null())
            .cloned()
    }

    /// Changes `$_SESSION[$this->namespace]`: `None` when it is not set
    /// or not an array; setting it to `None` unsets it.
    fn with_tokens(&self, f: impl FnOnce(&mut Option<PhpArray>)) {
        with_session_var(|var| {
            let mut session = match var.to_value() {
                Some(Value::Array(session)) => session,
                _ => PhpArray::new(),
            };
            let key = Key::from(self.namespace.as_str());
            let mut tokens = match session.get(&key) {
                Some(Value::Array(tokens)) => Some(tokens.clone()),
                _ => None,
            };
            f(&mut tokens);
            match tokens {
                Some(tokens) => {
                    session.insert(key, Value::from(tokens));
                }
                None => {
                    session.remove(&key);
                }
            }
            *var = SessionVar::from_value(Value::from(session));
        });
    }
}

/// `(string) $value`.
fn string(value: &Value) -> String {
    value
        .to_php_string_or_stringable()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

impl TokenStorageInterface for NativeSessionTokenStorage {
    fn get_token(&self, token_id: &str) -> Result<String, Error> {
        self.ensure_started()?;

        match self.isset(token_id) {
            Some(token) => Ok(string(&token)),
            None => Err(Error::TokenNotFound(format!(
                "The CSRF token with ID {token_id} does not exist."
            ))),
        }
    }

    fn set_token(&self, token_id: &str, token: &str) -> Result<(), Error> {
        self.ensure_started()?;

        self.with_tokens(|tokens| {
            tokens
                .get_or_insert_with(PhpArray::new)
                .insert(Key::from(token_id), Value::from(token));
        });
        Ok(())
    }

    fn has_token(&self, token_id: &str) -> Result<bool, Error> {
        self.ensure_started()?;

        Ok(self.isset(token_id).is_some())
    }

    fn remove_token(&self, token_id: &str) -> Result<Option<String>, Error> {
        self.ensure_started()?;

        let Some(token) = self.isset(token_id) else {
            return Ok(None);
        };
        let token = string(&token);

        self.with_tokens(|tokens| {
            if let Some(array) = tokens {
                array.remove(&Key::from(token_id));
                if array.is_empty() {
                    *tokens = None;
                }
            }
        });

        Ok(Some(token))
    }

    fn as_clearable(&self) -> Option<&dyn ClearableTokenStorageInterface> {
        Some(self)
    }
}

impl ClearableTokenStorageInterface for NativeSessionTokenStorage {
    fn clear(&self) -> Result<(), Error> {
        let key = Key::from(self.namespace.as_str());
        with_session_var(|var| {
            if let Some(Value::Array(mut session)) = var.to_value() {
                session.remove(&key);
                *var = SessionVar::from_value(Value::from(session));
            }
        });
        Ok(())
    }
}
