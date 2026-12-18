//! Port of Symfony\Bundle\SecurityBundle\RememberMe\DecoratedRememberMeHandler.php:
//! a remember-me handler that forwards to the one it decorates. The
//! remember-me factory registers it, and
//! `ReplaceDecoratedRememberMeHandlerPass` replaces it with the decorated
//! definition.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle RememberMe/DecoratedRememberMeHandler.php

use std::sync::Arc;

use symfony_security_core::Error;
use symfony_security_core::user::UserRef;
use symfony_security_http::remember_me::{RememberMeDetails, RememberMeHandlerInterface};

/// `final class DecoratedRememberMeHandler implements
/// RememberMeHandlerInterface`.
pub struct DecoratedRememberMeHandler {
    handler: Arc<dyn RememberMeHandlerInterface>,
}

impl DecoratedRememberMeHandler {
    /// `DecoratedRememberMeHandler::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bundle\\SecurityBundle\\RememberMe\\DecoratedRememberMeHandler";

    /// `new DecoratedRememberMeHandler($handler)`.
    #[must_use]
    pub fn new(handler: Arc<dyn RememberMeHandlerInterface>) -> Self {
        Self { handler }
    }
}

impl RememberMeHandlerInterface for DecoratedRememberMeHandler {
    fn create_remember_me_cookie(&self, user: &UserRef) -> Result<(), Error> {
        self.handler.create_remember_me_cookie(user)
    }

    fn consume_remember_me_cookie(
        &self,
        remember_me_details: &RememberMeDetails,
    ) -> Result<UserRef, Error> {
        self.handler.consume_remember_me_cookie(remember_me_details)
    }

    fn clear_remember_me_cookie(&self) -> Result<(), Error> {
        self.handler.clear_remember_me_cookie()
    }
}
