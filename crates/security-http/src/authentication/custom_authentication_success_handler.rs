//! Port of Symfony\Component\Security\Http\Authentication\CustomAuthenticationSuccessHandler.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authentication/CustomAuthenticationSuccessHandler.php

use std::sync::Arc;

use php_value::PhpArray;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::authentication::token::TokenRef;

use super::AuthenticationSuccessHandlerInterface;

/// `class CustomAuthenticationSuccessHandler implements
/// AuthenticationSuccessHandlerInterface`: an application's handler,
/// given the firewall's options and name when it takes them.
pub struct CustomAuthenticationSuccessHandler {
    handler: Arc<dyn AuthenticationSuccessHandlerInterface>,
}

impl CustomAuthenticationSuccessHandler {
    /// `CustomAuthenticationSuccessHandler::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Security\\Http\\Authentication\\CustomAuthenticationSuccessHandler";

    /// `new CustomAuthenticationSuccessHandler($handler, $options,
    /// $firewallName)`: `setOptions()` and `setFirewallName()` are called
    /// on a handler that has them.
    pub fn new(
        handler: Arc<dyn AuthenticationSuccessHandlerInterface>,
        options: &PhpArray,
        firewall_name: &str,
    ) -> Self {
        handler.set_options(options);
        handler.set_firewall_name(firewall_name);
        Self { handler }
    }
}

impl AuthenticationSuccessHandlerInterface for CustomAuthenticationSuccessHandler {
    fn on_authentication_success(
        &self,
        request: &RequestHandle,
        token: &TokenRef,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        self.handler.on_authentication_success(request, token)
    }
}
