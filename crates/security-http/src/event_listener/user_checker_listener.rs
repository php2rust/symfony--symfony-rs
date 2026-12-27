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
use symfony_password_hasher::hasher::password_hasher_factory_interface::{
    HasherSubject, PasswordHasherFactoryInterface,
};
use symfony_security_core::Error;
use symfony_security_core::event::AuthenticationSuccessEvent;
use symfony_security_core::user::UserRef;
use symfony_security_core::user::user_checker_interface::UserCheckerInterface;

use super::listener_call::{event_as, thrown};
use super::password_timing;
use super::password_user::PasswordUser;
use crate::authenticator::passport::Passport;
use crate::authenticator::passport::badge::{BadgeInterface, pre_authenticated_user_badge};
use crate::authenticator::passport::credentials::{PasswordCredentials, password_credentials};
use crate::event::CheckPassportEvent;

/// `UserCheckerListener::class`.
pub const CLASS: &str = "Symfony\\Component\\Security\\Http\\EventListener\\UserCheckerListener";

/// `Symfony\Component\Ldap\Security\LdapBadge`.
pub(super) const LDAP_BADGE: &str = "Symfony\\Component\\Ldap\\Security\\LdapBadge";

/// `class UserCheckerListener implements EventSubscriberInterface`.
pub struct UserCheckerListener {
    user_checker: Arc<dyn UserCheckerInterface>,
    hasher_factory: Option<Arc<dyn PasswordHasherFactoryInterface>>,
    hash_ldap_passwords: bool,
}

impl UserCheckerListener {
    /// `new UserCheckerListener($userChecker, $hasherFactory,
    /// $hashLdapPasswords)`: with a hasher factory, the password of a user
    /// that the checker refuses is hashed, so that it takes as long to
    /// reject as a wrong password. `hash_ldap_passwords` also hashes the
    /// password of LDAP logins, as needed when some users are not checked
    /// by the LDAP server.
    pub fn new(
        user_checker: Arc<dyn UserCheckerInterface>,
        hasher_factory: Option<Arc<dyn PasswordHasherFactoryInterface>>,
        hash_ldap_passwords: bool,
    ) -> Self {
        Self {
            user_checker,
            hasher_factory,
            hash_ldap_passwords,
        }
    }

    /// `hashPassword($passport, $user)`.
    fn hash_password(&self, passport: &Passport, user: &UserRef) -> Result<(), Error> {
        let (Some(hasher_factory), Some(password_user)) =
            (&self.hasher_factory, PasswordUser::of(user))
        else {
            return Ok(());
        };
        if !self.hash_ldap_passwords && passport.has_badge(LDAP_BADGE) {
            return Ok(());
        }

        let Some(badge) = passport.badge::<PasswordCredentials>(password_credentials::CLASS) else {
            return Ok(());
        };
        if badge.is_resolved() {
            return Ok(());
        }
        let password = badge.get_password()?;
        if password.is_empty() {
            return Ok(());
        }

        password_timing::hash(
            &**hasher_factory,
            HasherSubject::Object(&password_user),
            &password,
        )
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

        let user = passport.get_user()?;

        match self.user_checker.check_pre_auth(&user) {
            Err(e) if e.is_authentication_exception() => {
                self.hash_password(passport, &user)?;

                Err(e)
            }
            checked => checked,
        }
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
