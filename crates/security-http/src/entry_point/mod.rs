//! Port of Symfony\Component\Security\Http\EntryPoint\AuthenticationEntryPointInterface.php
//! and EntryPoint\Exception\NotAnEntryPointException.php: what starts the
//! authentication of a request that needs it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http EntryPoint/AuthenticationEntryPointInterface.php EntryPoint/Exception/NotAnEntryPointException.php

use std::fmt;

use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;

/// `interface AuthenticationEntryPointInterface`.
pub trait AuthenticationEntryPointInterface: Send + Sync {
    /// `start($request, $authException)`: a response that asks the user
    /// to start authentication (a redirect to a login form, a 401...).
    ///
    /// # Errors
    ///
    /// [`NotAnEntryPointException`] for an authenticator that is not an
    /// entry point, or what the entry point throws.
    fn start(
        &self,
        request: &RequestHandle,
        auth_exception: Option<&Error>,
    ) -> Result<Response, Throwable>;
}

/// `NotAnEntryPointException::class`.
pub const NOT_AN_ENTRY_POINT_EXCEPTION: &str =
    "Symfony\\Component\\Security\\Http\\EntryPoint\\Exception\\NotAnEntryPointException";

/// `class NotAnEntryPointException extends \RuntimeException`: thrown by
/// an authenticator that is not an entry point.
#[derive(Debug, Clone, Default)]
pub struct NotAnEntryPointException {
    /// `getMessage()`.
    pub message: String,
}

impl fmt::Display for NotAnEntryPointException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for NotAnEntryPointException {}
