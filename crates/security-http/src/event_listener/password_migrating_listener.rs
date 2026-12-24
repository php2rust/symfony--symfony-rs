//! Port of Symfony\Component\Security\Http\EventListener\PasswordMigratingListener.php:
//! after a login, hashes the password again when its hash needs it, and
//! gives the new hash to the password upgrader.
//!
//! The upgrader is the badge's, else the provider of the user badge's
//! loader (`[$provider, 'loadUserByIdentifier']` or
//! `$provider->loadUserByIdentifier(...)`, see
//! [`UserBadge::set_user_loader_provider`]). A Rust closure has no
//! `$this`, so another loader gives no upgrader.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http EventListener/PasswordMigratingListener.php

use std::sync::Arc;

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};
use symfony_password_hasher::hasher::password_hasher_factory_interface::{
    HasherSubject, PasswordHasherFactoryInterface,
};
use symfony_security_core::Error;

use super::listener_call::{event_as, thrown};
use super::password_user::PasswordUser;
use crate::authenticator::passport::badge::{
    PasswordUpgradeBadge, UserBadge, password_upgrade_badge, user_badge,
};
use crate::event::LoginSuccessEvent;

/// `PasswordMigratingListener::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\PasswordMigratingListener";

/// `class PasswordMigratingListener implements EventSubscriberInterface`.
pub struct PasswordMigratingListener {
    hasher_factory: Arc<dyn PasswordHasherFactoryInterface>,
}

fn runtime(e: &impl std::fmt::Display) -> Error {
    Error::php("RuntimeException", e.to_string())
}

impl PasswordMigratingListener {
    /// `new PasswordMigratingListener($hasherFactory)`.
    pub fn new(hasher_factory: Arc<dyn PasswordHasherFactoryInterface>) -> Self {
        Self { hasher_factory }
    }

    /// `onLoginSuccess($event)`.
    ///
    /// # Errors
    ///
    /// What loading the user, the hasher or the upgrader throws.
    pub fn on_login_success(&self, event: &mut LoginSuccessEvent) -> Result<(), Error> {
        let passport = event.get_passport();
        let Some(badge) = passport.badge::<PasswordUpgradeBadge>(password_upgrade_badge::CLASS)
        else {
            return Ok(());
        };
        let plaintext_password = badge.get_and_erase_plaintext_password()?;

        if plaintext_password.is_empty() {
            return Ok(());
        }

        let user = passport.get_user()?;
        let Some(password_user) = PasswordUser::of(&user) else {
            return Ok(());
        };
        let Some(password) = password_user.get_password_of_user() else {
            return Ok(());
        };

        let password_hasher = self
            .hasher_factory
            .get_password_hasher(HasherSubject::Object(&password_user))
            .map_err(|e| runtime(&e))?;
        if !password_hasher.needs_rehash(&password) {
            return Ok(());
        }

        let provider = if badge.get_password_upgrader().is_some() {
            None
        } else {
            let Some(user_badge) = passport.badge::<UserBadge>(user_badge::CLASS) else {
                return Ok(());
            };
            let Some(provider) = user_badge.get_user_loader_provider() else {
                return Ok(());
            };
            if provider.as_password_upgrader().is_none() {
                return Ok(());
            }
            Some(provider)
        };

        let new_hashed_password = password_hasher
            .hash(
                &plaintext_password,
                password_user.get_salt_of_user().as_deref(),
            )
            .map_err(|e| runtime(&e))?;
        match (badge.get_password_upgrader(), &provider) {
            (Some(password_upgrader), _) => {
                password_upgrader.upgrade_password(&user, &new_hashed_password)
            }
            (None, Some(provider)) => match provider.as_password_upgrader() {
                Some(password_upgrader) => {
                    password_upgrader.upgrade_password(&user, &new_hashed_password)
                }
                None => Ok(()),
            },
            (None, None) => Ok(()),
        }
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            LoginSuccessEvent::CLASS,
            Subscription::Method("onLoginSuccess"),
        )]
    }
}

impl Callable for PasswordMigratingListener {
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
            "onLoginSuccess" => self
                .on_login_success(event_as(event, CLASS, method, LoginSuccessEvent::CLASS)?)
                .map_err(thrown),
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for PasswordMigratingListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
