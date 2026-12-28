//! Port of Symfony\Component\Security\Http\EventListener\RefreshedUserCheckerListener.php:
//! runs the user checker on a user that is reloaded from the session, and
//! deauthenticates the token of a user it refuses.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http EventListener/RefreshedUserCheckerListener.php

use std::sync::Arc;

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, Throwable, UndefinedMethod,
};
use symfony_security_core::Error;
use symfony_security_core::authentication::token::SwitchUserToken;
use symfony_security_core::user::user_checker_interface::UserCheckerInterface;

use super::listener_call::{event_as, thrown};
use crate::event::CheckRefreshedUserEvent;

/// `RefreshedUserCheckerListener::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\RefreshedUserCheckerListener";

/// `final class RefreshedUserCheckerListener`.
pub struct RefreshedUserCheckerListener {
    user_checker: Arc<dyn UserCheckerInterface>,
}

impl RefreshedUserCheckerListener {
    /// `new RefreshedUserCheckerListener($userChecker)`.
    pub fn new(user_checker: Arc<dyn UserCheckerInterface>) -> Self {
        Self { user_checker }
    }

    /// `__invoke($event)`.
    ///
    /// # Errors
    ///
    /// What the user checker throws, an `AuthenticationException` aside.
    pub fn invoke(&self, event: &mut CheckRefreshedUserEvent) -> Result<(), Error> {
        match self.check(event) {
            Err(e) if e.is_authentication_exception() => {
                event.set_user_changed(true, Some(e));

                Ok(())
            }
            checked => checked,
        }
    }

    fn check(&self, event: &CheckRefreshedUserEvent) -> Result<(), Error> {
        let token = event.get_token();
        // when impersonating, mirror SwitchUserListener, which only runs the
        // post-auth checks
        let is_impersonating = (&**token as &dyn php2rs_compatibility_tools::value::PhpObject)
            .downcast_ref::<SwitchUserToken>()
            .is_some();
        if !is_impersonating {
            self.user_checker
                .check_pre_auth(event.get_refreshed_user())?;
        }

        self.user_checker
            .check_post_auth(event.get_refreshed_user(), Some(token))
    }
}

impl Callable for RefreshedUserCheckerListener {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        match method {
            "__invoke" => self
                .invoke(event_as(
                    event,
                    CLASS,
                    method,
                    CheckRefreshedUserEvent::CLASS,
                )?)
                .map_err(thrown),
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}
