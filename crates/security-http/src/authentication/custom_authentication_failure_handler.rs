//! Port of Symfony\Component\Security\Http\Authentication\CustomAuthenticationFailureHandler.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authentication/CustomAuthenticationFailureHandler.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;

use super::AuthenticationFailureHandlerInterface;

/// `class CustomAuthenticationFailureHandler implements
/// AuthenticationFailureHandlerInterface`: an application's handler,
/// given the firewall's options when it takes them.
pub struct CustomAuthenticationFailureHandler {
    handler: Arc<dyn AuthenticationFailureHandlerInterface>,
    options: PhpArray,
}

impl CustomAuthenticationFailureHandler {
    /// `CustomAuthenticationFailureHandler::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Security\\Http\\Authentication\\CustomAuthenticationFailureHandler";

    /// `new CustomAuthenticationFailureHandler($handler, $options)`:
    /// `setOptions()` is called on a handler that has it, each time that
    /// an authentication fails (the handler can be shared by firewalls).
    pub fn new(handler: Arc<dyn AuthenticationFailureHandlerInterface>, options: PhpArray) -> Self {
        Self { handler, options }
    }
}

impl AuthenticationFailureHandlerInterface for CustomAuthenticationFailureHandler {
    fn on_authentication_failure(
        &self,
        request: &RequestHandle,
        exception: &Error,
    ) -> Result<ResponseHandle, Throwable> {
        self.handler.set_options(&self.options);
        self.handler.on_authentication_failure(request, exception)
    }
}
