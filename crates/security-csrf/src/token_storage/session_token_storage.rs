//! Port of Symfony\Component\Security\Csrf\TokenStorage\SessionTokenStorage.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-csrf TokenStorage/SessionTokenStorage.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::session::session_interface::SessionInterface;

use super::token_storage_interface::{ClearableTokenStorageInterface, TokenStorageInterface};
use crate::exception::Error;

/// `SESSION_NAMESPACE`.
pub const SESSION_NAMESPACE: &str = "_csrf";

/// `SessionTokenStorage`: tokens in the session of the request stack,
/// under `<namespace>/<token id>`.
#[derive(Debug, Clone)]
pub struct SessionTokenStorage {
    request_stack: RequestStack,
    namespace: String,
}

impl SessionTokenStorage {
    /// `new SessionTokenStorage($requestStack, $namespace)`; the namespace
    /// defaults to [`SESSION_NAMESPACE`].
    pub fn new(request_stack: RequestStack, namespace: Option<&str>) -> Self {
        Self {
            request_stack,
            namespace: namespace.unwrap_or(SESSION_NAMESPACE).to_owned(),
        }
    }

    /// `getSession()`.
    fn get_session(&self) -> Result<Arc<dyn SessionInterface>, Error> {
        Ok(self.request_stack.get_session()?)
    }

    /// The session, started.
    fn started_session(&self) -> Result<Arc<dyn SessionInterface>, Error> {
        let session = self.get_session()?;
        if !session.is_started() {
            session.start()?;
        }
        Ok(session)
    }

    fn key(&self, token_id: &str) -> String {
        format!("{}/{token_id}", self.namespace)
    }
}

/// `(string) $value`.
fn string(value: &Value) -> String {
    value
        .to_php_string_or_stringable()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

impl TokenStorageInterface for SessionTokenStorage {
    fn get_token(&self, token_id: &str) -> Result<String, Error> {
        let session = self.started_session()?;

        if !session.has(&self.key(token_id))? {
            return Err(Error::TokenNotFound(format!(
                "The CSRF token with ID {token_id} does not exist."
            )));
        }

        Ok(string(&session.get(&self.key(token_id), Value::Null)?))
    }

    fn set_token(&self, token_id: &str, token: &str) -> Result<(), Error> {
        let session = self.started_session()?;

        Ok(session.set(&self.key(token_id), Value::from(token))?)
    }

    fn has_token(&self, token_id: &str) -> Result<bool, Error> {
        let session = self.started_session()?;

        Ok(session.has(&self.key(token_id))?)
    }

    fn remove_token(&self, token_id: &str) -> Result<Option<String>, Error> {
        let session = self.started_session()?;

        let removed = session.remove(&self.key(token_id))?;
        Ok(match removed {
            Value::Null => None,
            value => Some(string(&value)),
        })
    }

    fn as_clearable(&self) -> Option<&dyn ClearableTokenStorageInterface> {
        Some(self)
    }
}

impl ClearableTokenStorageInterface for SessionTokenStorage {
    fn clear(&self) -> Result<(), Error> {
        let session = self.get_session()?;
        let prefix = format!("{}/", self.namespace);
        for (key, _) in session.all()?.iter() {
            let key = String::from_utf8_lossy(&key.bytes()).into_owned();
            if key.starts_with(&prefix) {
                session.remove(&key)?;
            }
        }
        Ok(())
    }
}
