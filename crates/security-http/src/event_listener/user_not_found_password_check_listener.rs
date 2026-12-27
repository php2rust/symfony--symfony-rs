//! Port of Symfony\Component\Security\Http\EventListener\UserNotFoundPasswordCheckListener.php:
//! hashes the presented password when the user is not found, so that an
//! unknown user takes as long to reject as a wrong password.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http EventListener/UserNotFoundPasswordCheckListener.php

use std::sync::{Arc, OnceLock};

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};
use symfony_password_hasher::hasher::password_hasher_factory_interface::{
    HasherSubject, PasswordHasherFactoryInterface,
};
use symfony_password_hasher::password_hasher_interface::PasswordHasherInterface;
use symfony_security_core::Error;

use super::listener_call::{event_as, thrown};
use super::password_timing::hasher_error;
use super::user_checker_listener::LDAP_BADGE;
use crate::authenticator::passport::badge::BadgeInterface;
use crate::authenticator::passport::credentials::{PasswordCredentials, password_credentials};
use crate::event::CheckPassportEvent;

/// `UserNotFoundPasswordCheckListener::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\UserNotFoundPasswordCheckListener";

/// `final class UserNotFoundPasswordCheckListener implements
/// EventSubscriberInterface`.
pub struct UserNotFoundPasswordCheckListener {
    hasher_factory: Arc<dyn PasswordHasherFactoryInterface>,
    user_class: String,
    hash_ldap_passwords: bool,
    /// `false`: no hasher is configured for the class.
    hasher: OnceLock<Option<Arc<dyn PasswordHasherInterface>>>,
}

impl UserNotFoundPasswordCheckListener {
    /// `new UserNotFoundPasswordCheckListener($hasherFactory, $userClass,
    /// $hashLdapPasswords)`: whether to also hash the password of LDAP
    /// logins, as needed when some users are not checked by the LDAP
    /// server.
    pub fn new(
        hasher_factory: Arc<dyn PasswordHasherFactoryInterface>,
        user_class: impl Into<String>,
        hash_ldap_passwords: bool,
    ) -> Self {
        Self {
            hasher_factory,
            user_class: user_class.into(),
            hash_ldap_passwords,
            hasher: OnceLock::new(),
        }
    }

    /// `checkPassport($event)`.
    ///
    /// # Errors
    ///
    /// `UserNotFoundException`, or what loading the user or the hasher
    /// throws.
    pub fn check_passport(&self, event: &mut CheckPassportEvent) -> Result<(), Error> {
        let passport = event.get_passport();
        if !self.hash_ldap_passwords && passport.has_badge(LDAP_BADGE) {
            return Ok(());
        }
        let Some(badge) = passport.badge::<PasswordCredentials>(password_credentials::CLASS) else {
            return Ok(());
        };
        if badge.is_resolved() || badge.get_password()?.is_empty() {
            return Ok(());
        }

        match passport.get_user() {
            Err(e) if e.is_a("UserNotFoundException") => {
                self.hash_password(&badge.get_password()?)?;

                Err(e)
            }
            user => user.map(|_| ()),
        }
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            CheckPassportEvent::CLASS,
            Subscription::Prioritized("checkPassport", 257),
        )]
    }

    /// `hashPassword($password)`.
    fn hash_password(&self, password: &str) -> Result<(), Error> {
        let hasher = if let Some(hasher) = self.hasher.get() {
            hasher.clone()
        } else {
            let hasher = match self
                .hasher_factory
                .get_password_hasher(HasherSubject::name(&self.user_class))
            {
                Ok(hasher) => Some(hasher),
                Err(e) if e.is_runtime() => None,
                Err(e) => return Err(hasher_error(&e)),
            };
            self.hasher.get_or_init(|| hasher).clone()
        };

        match hasher.map(|hasher| hasher.hash(password, None)) {
            // verify() doesn't hash passwords that are too long either
            Some(Err(e))
                if *e.class() != symfony_password_hasher::exception::Class::InvalidPassword =>
            {
                Err(hasher_error(&e))
            }
            _ => Ok(()),
        }
    }
}

impl Callable for UserNotFoundPasswordCheckListener {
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

impl EventSubscriber for UserNotFoundPasswordCheckListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
