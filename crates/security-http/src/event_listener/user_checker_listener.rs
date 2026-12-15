//! Port of Symfony\Component\Security\Http\EventListener\UserCheckerListener.php:
//! runs the user checker before the credentials are checked and after the
//! authentication succeeded.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http EventListener/UserCheckerListener.php

use std::sync::Arc;

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};
use symfony_security_core::Error;
use symfony_security_core::event::AuthenticationSuccessEvent;
use symfony_security_core::user::user_checker_interface::UserCheckerInterface;

use super::listener_call::{event_as, thrown};
use crate::authenticator::passport::badge::pre_authenticated_user_badge;
use crate::event::CheckPassportEvent;

/// `UserCheckerListener::class`.
pub const CLASS: &str = "Symfony\\Component\\Security\\Http\\EventListener\\UserCheckerListener";

/// `class UserCheckerListener implements EventSubscriberInterface`.
pub struct UserCheckerListener {
    user_checker: Arc<dyn UserCheckerInterface>,
}

impl UserCheckerListener {
    /// `new UserCheckerListener($userChecker)`.
    pub fn new(user_checker: Arc<dyn UserCheckerInterface>) -> Self {
        Self { user_checker }
    }

    /// `preCheckCredentials($event)`.
    ///
    /// # Errors
    ///
    /// What the user checker throws, or what loading the user throws.
    pub fn pre_check_credentials(&self, event: &mut CheckPassportEvent) -> Result<(), Error> {
        let passport = event.get_passport();
        if passport.has_badge(pre_authenticated_user_badge::CLASS) {
            return Ok(());
        }

        self.user_checker.check_pre_auth(&passport.get_user()?)
    }

    /// `postCheckCredentials($event)`.
    ///
    /// # Errors
    ///
    /// What the user checker throws.
    pub fn post_check_credentials(&self, event: &AuthenticationSuccessEvent) -> Result<(), Error> {
        let token = event.get_authentication_token();
        let Some(user) = token.get_user() else {
            return Ok(());
        };

        self.user_checker.check_post_auth(&user, Some(token))
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![
            (
                CheckPassportEvent::CLASS,
                Subscription::Prioritized("preCheckCredentials", 256),
            ),
            (
                AuthenticationSuccessEvent::CLASS,
                Subscription::Prioritized("postCheckCredentials", 256),
            ),
        ]
    }
}

impl Callable for UserCheckerListener {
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
            "preCheckCredentials" => self
                .pre_check_credentials(event_as(event, CLASS, method, CheckPassportEvent::CLASS)?)
                .map_err(thrown),
            "postCheckCredentials" => self
                .post_check_credentials(event_as(
                    event,
                    CLASS,
                    method,
                    AuthenticationSuccessEvent::CLASS,
                )?)
                .map_err(thrown),
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for UserCheckerListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
