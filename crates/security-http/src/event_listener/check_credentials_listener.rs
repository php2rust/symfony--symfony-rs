//! Port of Symfony\Component\Security\Http\EventListener\CheckCredentialsListener.php:
//! checks the passport's password (with the password hasher) or custom
//! credentials.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http EventListener/CheckCredentialsListener.php

use std::sync::Arc;

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};
use symfony_password_hasher::hasher::password_hasher_factory_interface::{
    HasherSubject, PasswordHasherFactoryInterface,
};
use symfony_security_core::Error;
use symfony_security_core::exception::Class;

use super::listener_call::{event_as, thrown};
use super::password_timing;
use super::password_user::{PASSWORD_AUTHENTICATED_USER_INTERFACE, PasswordUser};
use crate::authenticator::passport::badge::{
    BadgeInterface, PasswordUpgradeBadge, password_upgrade_badge,
};
use crate::authenticator::passport::credentials::{
    CustomCredentials, PasswordCredentials, custom_credentials, password_credentials,
};
use crate::event::CheckPassportEvent;

/// `CheckCredentialsListener::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\CheckCredentialsListener";

/// `class CheckCredentialsListener implements EventSubscriberInterface`.
pub struct CheckCredentialsListener {
    hasher_factory: Arc<dyn PasswordHasherFactoryInterface>,
}

impl CheckCredentialsListener {
    /// `new CheckCredentialsListener($hasherFactory)`.
    pub fn new(hasher_factory: Arc<dyn PasswordHasherFactoryInterface>) -> Self {
        Self { hasher_factory }
    }

    /// `checkPassport($event)`.
    ///
    /// # Errors
    ///
    /// `BadCredentialsException` for a wrong password or failing custom
    /// credentials, `\LogicException` for a user without a password, or
    /// what loading the user throws.
    pub fn check_passport(&self, event: &mut CheckPassportEvent) -> Result<(), Error> {
        let passport = event.get_passport();
        if let Some(badge) = passport.badge::<PasswordCredentials>(password_credentials::CLASS) {
            // Use the password hasher to validate the credentials
            let user = passport.get_user()?;

            let Some(password_user) = PasswordUser::of(&user) else {
                return Err(Error::php(
                    "LogicException",
                    format!(
                        "Class \"{}\" must implement \"{PASSWORD_AUTHENTICATED_USER_INTERFACE}\" for using password-based authentication.",
                        user.class()
                    ),
                ));
            };

            if badge.is_resolved() {
                return Ok(());
            }

            let presented_password = badge.get_password()?;
            if presented_password.is_empty() {
                return Err(Error::new(
                    Class::BadCredentials,
                    "The presented password cannot be empty.",
                ));
            }

            let Some(password) = password_user.get_password_of_user() else {
                // hash the presented password anyway, so that users without
                // a password take as long to reject as the others
                password_timing::hash(
                    &*self.hasher_factory,
                    HasherSubject::Object(&password_user),
                    &presented_password,
                )?;

                return Err(Error::new(
                    Class::BadCredentials,
                    "The presented password is invalid.",
                ));
            };

            let hasher = self
                .hasher_factory
                .get_password_hasher(HasherSubject::Object(&password_user))
                .map_err(|e| Error::php("RuntimeException", e.to_string()))?;
            let valid = hasher
                .verify(
                    &password,
                    &presented_password,
                    password_user.get_salt_of_user().as_deref(),
                )
                .map_err(|e| Error::php("RuntimeException", e.to_string()))?;
            if !valid {
                return Err(Error::new(
                    Class::BadCredentials,
                    "The presented password is invalid.",
                ));
            }

            badge.mark_resolved();

            if !passport.has_badge(password_upgrade_badge::CLASS) {
                passport.add_badge(
                    Arc::new(PasswordUpgradeBadge::new(presented_password, None)),
                    None,
                );
            }

            return Ok(());
        }

        if let Some(badge) = passport.badge::<CustomCredentials>(custom_credentials::CLASS) {
            if badge.is_resolved() {
                return Ok(());
            }

            let user = passport.get_user()?;
            badge.execute_custom_checker(&user)?;
        }

        Ok(())
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            CheckPassportEvent::CLASS,
            Subscription::Method("checkPassport"),
        )]
    }
}

impl Callable for CheckCredentialsListener {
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
            "checkPassport" => self
                .check_passport(event_as(event, CLASS, method, CheckPassportEvent::CLASS)?)
                .map_err(thrown),
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for CheckCredentialsListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
