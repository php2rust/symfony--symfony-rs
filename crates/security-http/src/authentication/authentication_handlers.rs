//! Port of Symfony\Component\Security\Http\Authentication\AuthenticationSuccessHandlerInterface.php
//! and AuthenticationFailureHandlerInterface.php: what an interactive
//! login does after it succeeded or failed.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authentication/AuthenticationSuccessHandlerInterface.php Authentication/AuthenticationFailureHandlerInterface.php

use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;

/// `interface AuthenticationSuccessHandlerInterface`.
pub trait AuthenticationSuccessHandlerInterface: Send + Sync {
    /// `onAuthenticationSuccess($request, $token)`: usually a redirect.
    ///
    /// # Errors
    ///
    /// What the handler throws.
    fn on_authentication_success(
        &self,
        request: &RequestHandle,
        token: &TokenRef,
    ) -> Result<Option<ResponseHandle>, Throwable>;
}

/// `interface AuthenticationFailureHandlerInterface`.
pub trait AuthenticationFailureHandlerInterface: Send + Sync {
    /// `onAuthenticationFailure($request, $exception)`: usually a redirect
    /// to the login form.
    ///
    /// # Errors
    ///
    /// What the handler throws.
    fn on_authentication_failure(
        &self,
        request: &RequestHandle,
        exception: &Error,
    ) -> Result<ResponseHandle, Throwable>;
}
