//! Port of Symfony\Component\Security\Http\Event\CheckRefreshedUserEvent.php:
//! dispatched when a user restored from the session was reloaded from its
//! user provider, to decide whether the token should be deauthenticated.
//!
//! The verdict of the built-in comparison (password, roles and identifier)
//! is in the event at the start, so a listener can add its own reason to
//! deauthenticate, or clear one it does not want to act on. Listeners run
//! on every request of a stateful firewall: keep them cheap and free of
//! side effects.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Event/CheckRefreshedUserEvent.php

use symfony_event_dispatcher::{Event, EventObject};
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::user::UserRef;

/// `final class CheckRefreshedUserEvent extends Event`.
#[derive(Clone)]
pub struct CheckRefreshedUserEvent {
    parent: Event,
    token: TokenRef,
    original_user: UserRef,
    refreshed_user: UserRef,
    user_changed: bool,
    exception: Option<Error>,
}

impl CheckRefreshedUserEvent {
    /// `CheckRefreshedUserEvent::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Security\\Http\\Event\\CheckRefreshedUserEvent";

    /// `new CheckRefreshedUserEvent($token, $originalUser, $refreshedUser,
    /// $userChanged)`.
    pub fn new(
        token: TokenRef,
        original_user: UserRef,
        refreshed_user: UserRef,
        user_changed: bool,
    ) -> Self {
        Self {
            parent: Event::new(),
            token,
            original_user,
            refreshed_user,
            user_changed,
            exception: None,
        }
    }

    /// `getToken()`.
    pub fn get_token(&self) -> &TokenRef {
        &self.token
    }

    /// `getOriginalUser()`: the user as it was stored in the session.
    pub fn get_original_user(&self) -> &UserRef {
        &self.original_user
    }

    /// `getRefreshedUser()`: the user as the user provider just reloaded
    /// it.
    pub fn get_refreshed_user(&self) -> &UserRef {
        &self.refreshed_user
    }

    /// `isUserChanged()`.
    pub const fn is_user_changed(&self) -> bool {
        self.user_changed
    }

    /// `setUserChanged($changed, $exception)`: deauthenticates the token,
    /// or keeps it authenticated despite what a previous listener or the
    /// built-in comparison decided. The exception is the reason to
    /// deauthenticate, which the listeners of `TokenDeauthenticatedEvent`
    /// get.
    pub fn set_user_changed(&mut self, changed: bool, exception: Option<Error>) {
        self.user_changed = changed;
        if !changed {
            self.exception = None;
        } else if exception.is_some() {
            self.exception = exception;
        }
    }

    /// `getException()`.
    pub const fn get_exception(&self) -> Option<&Error> {
        self.exception.as_ref()
    }

    /// `stopPropagation()`.
    pub fn stop_propagation(&mut self) {
        self.parent.stop_propagation();
    }
}

impl EventObject for CheckRefreshedUserEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.parent.is_propagation_stopped()
    }
}
