//! Port of Symfony\Component\Security\Http\Session\SessionAuthenticationStrategy.php
//! and SessionAuthenticationStrategyInterface.php: on login, the session
//! is kept, migrated (a new id, as protection against session fixation)
//! or invalidated.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Session/SessionAuthenticationStrategy.php Session/SessionAuthenticationStrategyInterface.php

use std::sync::Arc;

use symfony_http_foundation::php_session::{Status, session_status};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_csrf::token_storage::token_storage_interface::ClearableTokenStorageInterface;

/// `interface SessionAuthenticationStrategyInterface`.
pub trait SessionAuthenticationStrategyInterface: Send + Sync {
    /// `onAuthentication($request, $token)`: called when a user is
    /// authenticated, to change the session.
    ///
    /// # Errors
    ///
    /// What the session throws, or a `\RuntimeException` for an unknown
    /// strategy.
    fn on_authentication(&self, request: &RequestHandle, token: &TokenRef)
    -> Result<(), Throwable>;
}

/// `class SessionAuthenticationStrategy`.
pub struct SessionAuthenticationStrategy {
    strategy: String,
    csrf_token_storage: Option<Arc<dyn ClearableTokenStorageInterface>>,
}

impl SessionAuthenticationStrategy {
    /// `SessionAuthenticationStrategy::NONE`.
    pub const NONE: &'static str = "none";
    /// `SessionAuthenticationStrategy::MIGRATE`.
    pub const MIGRATE: &'static str = "migrate";
    /// `SessionAuthenticationStrategy::INVALIDATE`.
    pub const INVALIDATE: &'static str = "invalidate";

    /// `new SessionAuthenticationStrategy($strategy, $csrfTokenStorage)`:
    /// the CSRF token storage is cleared on migration only.
    pub fn new(
        strategy: impl Into<String>,
        csrf_token_storage: Option<Arc<dyn ClearableTokenStorageInterface>>,
    ) -> Self {
        let strategy = strategy.into();
        let csrf_token_storage = if strategy == Self::MIGRATE {
            csrf_token_storage
        } else {
            None
        };
        Self {
            strategy,
            csrf_token_storage,
        }
    }
}

fn boxed(e: impl std::error::Error + Send + Sync + 'static) -> Throwable {
    Arc::new(e)
}

/// The session of a request that is not `_stateless`; `None` when it is.
/// The caller uses the session after the request is released, because the
/// first use makes the session listener read the request.
pub(crate) fn stateful_session(
    request: &RequestHandle,
) -> Result<Option<Arc<dyn SessionInterface>>, Throwable> {
    request.with_mut(|request| {
        let stateless = request
            .attributes()
            .get_boolean("_stateless", false)
            .map_err(boxed)?;
        if stateless {
            return Ok(None);
        }
        request.get_session().map(Some).map_err(boxed)
    })
}

/// `getOpenSession($request)`.
fn open_session(request: &RequestHandle) -> Result<Arc<dyn SessionInterface>, Throwable> {
    let session = request.with_mut(Request::get_session).map_err(boxed)?;

    // The native storage can only regenerate the id of a session that PHP has open
    if session_status() != Status::Active {
        session.start().map_err(boxed)?;
    }

    Ok(session)
}

impl SessionAuthenticationStrategyInterface for SessionAuthenticationStrategy {
    fn on_authentication(
        &self,
        request: &RequestHandle,
        _token: &TokenRef,
    ) -> Result<(), Throwable> {
        match self.strategy.as_str() {
            Self::NONE => Ok(()),
            Self::MIGRATE => {
                open_session(request)?.migrate(true, None).map_err(boxed)?;
                if let Some(csrf_token_storage) = &self.csrf_token_storage {
                    csrf_token_storage.clear().map_err(boxed)?;
                }

                Ok(())
            }
            Self::INVALIDATE => {
                open_session(request)?.invalidate(None).map_err(boxed)?;

                Ok(())
            }
            strategy => Err(PhpException::new(
                PhpClass::RuntimeException,
                format!("Invalid session authentication strategy \"{strategy}\"."),
            )
            .throwable()),
        }
    }
}
