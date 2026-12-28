//! Port of Symfony\Component\Security\Http\Authentication\AuthenticationSuccessHandlerInterface.php
//! and AuthenticationFailureHandlerInterface.php: what an interactive
//! login does after it succeeded or failed.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authentication/AuthenticationSuccessHandlerInterface.php Authentication/AuthenticationFailureHandlerInterface.php

use php2rs_compatibility_tools::value::PhpArray;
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

    /// `setOptions($options)`, for a handler that has the method
    /// (`CustomAuthenticationSuccessHandler` checks it with
    /// `method_exists()`): a handler without it does nothing.
    fn set_options(&self, options: &PhpArray) {
        let _ = options;
    }

    /// `setFirewallName($firewallName)`, for a handler that has the
    /// method: a handler without it does nothing.
    fn set_firewall_name(&self, firewall_name: &str) {
        let _ = firewall_name;
    }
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

    /// `setOptions($options)`, for a handler that has the method
    /// (`CustomAuthenticationFailureHandler` checks it with
    /// `method_exists()`): a handler without it does nothing.
    fn set_options(&self, options: &PhpArray) {
        let _ = options;
    }
}
