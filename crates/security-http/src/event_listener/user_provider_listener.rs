//! Port of Symfony\Component\Security\Http\EventListener\UserProviderListener.php:
//! gives the user badge the firewall's user provider as loader when it
//! has none.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http EventListener/UserProviderListener.php

use std::sync::Arc;

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, Throwable, UndefinedMethod,
};
use symfony_security_core::user::user_provider_interface::UserProviderInterface;

use super::listener_call::event_as;
use crate::authenticator::passport::badge::{UserBadge, user_badge};
use crate::event::CheckPassportEvent;

/// `UserProviderListener::class`.
pub const CLASS: &str = "Symfony\\Component\\Security\\Http\\EventListener\\UserProviderListener";

/// `class UserProviderListener`.
pub struct UserProviderListener {
    user_provider: Arc<dyn UserProviderInterface>,
}

impl UserProviderListener {
    /// `new UserProviderListener($userProvider)`.
    pub fn new(user_provider: Arc<dyn UserProviderInterface>) -> Self {
        Self { user_provider }
    }

    /// `checkPassport($event)`.
    pub fn check_passport(&self, event: &mut CheckPassportEvent) {
        let passport = event.get_passport();
        let Some(badge) = passport.badge::<UserBadge>(user_badge::CLASS) else {
            return;
        };

        if badge.get_user_loader().is_some() {
            return;
        }

        badge.set_user_loader_provider(Arc::clone(&self.user_provider));
    }
}

impl Callable for UserProviderListener {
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
            "checkPassport" => {
                self.check_passport(event_as(event, CLASS, method, CheckPassportEvent::CLASS)?);
                Ok(())
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}
