//! Port of Symfony\Component\Ldap\Security\CheckLdapCredentialsListener.php:
//! checks the password of a passport with an [`LdapBadge`] by binding to
//! the directory as the user.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ldap Security/CheckLdapCredentialsListener.php

use std::fmt;
use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::PhpArray;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};
use symfony_password_hasher::{
    Class as HasherClass, Error as HasherError, HasherSubject, PasswordHasherFactoryInterface,
    PasswordHasherInterface,
};
use symfony_security_core::Error;
use symfony_security_core::exception::Class as SecurityClass;
use symfony_security_http::authenticator::passport::credentials::{
    PasswordCredentials, password_credentials,
};
use symfony_security_http::event::CheckPassportEvent;
use symfony_security_http::event_listener::listener_call::{event_as, thrown};

use super::ldap_badge::{CLASS as LDAP_BADGE, LdapBadge};
use super::ldap_user::LdapUser;
use super::ldap_user_provider::security_error;
use crate::exception::{Class, Error as LdapError};
use crate::ldap_interface::{ESCAPE_DN, ESCAPE_FILTER, LdapInterface};

/// `CheckLdapCredentialsListener::class`.
pub const CLASS: &str = "Symfony\\Component\\Ldap\\Security\\CheckLdapCredentialsListener";

const PASSWORD_AUTHENTICATED_USER: &str =
    "Symfony\\Component\\Security\\Core\\User\\PasswordAuthenticatedUserInterface";

/// The `Psr\Container\ContainerInterface` of the LDAP services, by id.
pub trait LdapLocator: Send + Sync {
    /// `has($id)`.
    fn has(&self, id: &str) -> bool;

    /// `get($id)`.
    ///
    /// # Errors
    ///
    /// What the container throws.
    fn get(&self, id: &str) -> Result<Arc<dyn LdapInterface>, Error>;
}

/// A factory of an LDAP service.
pub type LdapFactory = Arc<dyn Fn() -> Arc<dyn LdapInterface> + Send + Sync>;

/// A locator of factories (`ServiceLocatorTrait`).
#[derive(Clone, Default)]
pub struct ServiceLocator {
    factories: Vec<(String, LdapFactory)>,
}

impl fmt::Debug for ServiceLocator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(self.factories.iter().map(|(id, _)| id))
            .finish()
    }
}

impl ServiceLocator {
    /// A locator of these factories.
    pub fn new(factories: Vec<(String, LdapFactory)>) -> Self {
        Self { factories }
    }
}

impl LdapLocator for ServiceLocator {
    fn has(&self, id: &str) -> bool {
        self.factories.iter().any(|(name, _)| name == id)
    }

    fn get(&self, id: &str) -> Result<Arc<dyn LdapInterface>, Error> {
        self.factories
            .iter()
            .find(|(name, _)| name == id)
            .map(|(_, factory)| factory())
            .ok_or_else(|| {
                Error::php(
                    "Symfony\\Component\\DependencyInjection\\Exception\\ServiceNotFoundException",
                    format!("Service \"{id}\" not found: the container inside \"{CLASS}\" is a smaller service locator."),
                )
            })
    }
}

/// What the `try` block of `onCheckPassport()` throws.
enum Thrown {
    Ldap(LdapError),
    Security(Error),
}

impl From<LdapError> for Thrown {
    fn from(error: LdapError) -> Self {
        Self::Ldap(error)
    }
}

/// `class CheckLdapCredentialsListener implements EventSubscriberInterface`.
pub struct CheckLdapCredentialsListener {
    ldap_locator: Arc<dyn LdapLocator>,
    hasher_factory: Option<Arc<dyn PasswordHasherFactoryInterface>>,
    user_class: String,
    /// `None` when the factory has no hasher for the class.
    hasher: OnceLock<Option<Arc<dyn PasswordHasherInterface>>>,
}

impl fmt::Debug for CheckLdapCredentialsListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CheckLdapCredentialsListener")
            .finish_non_exhaustive()
    }
}

fn hasher_error(error: &HasherError) -> Error {
    Error::php(error.class().name(), error.message())
}

/// PHP's truthiness of a string.
fn truthy(text: &str) -> bool {
    !text.is_empty() && text != "0"
}

impl CheckLdapCredentialsListener {
    /// `new CheckLdapCredentialsListener($ldapLocator)`.
    pub fn new(ldap_locator: Arc<dyn LdapLocator>) -> Self {
        Self {
            ldap_locator,
            hasher_factory: None,
            user_class: PASSWORD_AUTHENTICATED_USER.to_owned(),
            hasher: OnceLock::new(),
        }
    }

    /// The `$hasherFactory` and `$userClass` arguments: when an LDAP login
    /// fails and the badge is for LDAP users only, the presented password is
    /// hashed with the hasher of this class (by default
    /// `PasswordAuthenticatedUserInterface`), so that LDAP users take as
    /// long to reject as the users of other providers.
    #[must_use]
    pub fn with_hasher_factory(
        mut self,
        hasher_factory: Arc<dyn PasswordHasherFactoryInterface>,
        user_class: Option<&str>,
    ) -> Self {
        self.hasher_factory = Some(hasher_factory);
        if let Some(user_class) = user_class {
            user_class.clone_into(&mut self.user_class);
        }
        self
    }

    /// `hashPassword()`.
    fn hash_password(&self, ldap_badge: &LdapBadge, password: &str) -> Result<(), Error> {
        let Some(factory) = self
            .hasher_factory
            .as_ref()
            .filter(|_| ldap_badge.is_ldap_users_only())
        else {
            return Ok(());
        };
        let hasher = if let Some(hasher) = self.hasher.get() {
            hasher
        } else {
            let hasher = match factory.get_password_hasher(HasherSubject::name(&self.user_class)) {
                Ok(hasher) => Some(hasher),
                Err(e) if e.class().is_runtime() => None,
                Err(e) => return Err(hasher_error(&e)),
            };
            self.hasher.get_or_init(|| hasher)
        };
        match hasher.as_ref().map(|hasher| hasher.hash(password, None)) {
            // the password is too long to be hashed, as when verify() rejects it
            Some(Err(e)) if *e.class() != HasherClass::InvalidPassword => Err(hasher_error(&e)),
            _ => Ok(()),
        }
    }

    /// `onCheckPassport($event)`.
    ///
    /// # Errors
    ///
    /// `\LogicException` for a passport or service that does not fit,
    /// `BadCredentialsException` for a wrong password, what the LDAP
    /// service throws otherwise.
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    pub fn on_check_passport(&self, event: &mut CheckPassportEvent) -> Result<(), Error> {
        let authenticator = event.get_authenticator();
        let passport = event.get_passport();
        let Some(ldap_badge) = passport.badge::<LdapBadge>(LDAP_BADGE) else {
            return Ok(());
        };
        if symfony_security_http::authenticator::passport::badge::BadgeInterface::is_resolved(
            &*ldap_badge,
        ) {
            return Ok(());
        }
        let Some(password_credentials) =
            passport.badge::<PasswordCredentials>(password_credentials::CLASS)
        else {
            return Err(Error::php(
                "LogicException",
                format!(
                    "LDAP authentication requires a passport containing password credentials, authenticator \"{}\" does not fulfill these requirements.",
                    authenticator.class()
                ),
            ));
        };
        if symfony_security_http::authenticator::passport::badge::BadgeInterface::is_resolved(
            &*password_credentials,
        ) {
            return Err(Error::php(
                "LogicException",
                "LDAP authentication password verification cannot be completed because something else has already resolved the PasswordCredentials.",
            ));
        }
        if ldap_badge.is_ldap_users_only() && LdapUser::of(&passport.get_user()?).is_none() {
            // the user comes from another provider of the chain, leave the password credentials
            // for CheckCredentialsListener while still reporting that this listener has run
            ldap_badge.mark_resolved();
            return Ok(());
        }
        let service_id = ldap_badge.get_ldap_service_id();
        if !self.ldap_locator.has(service_id) {
            return Err(Error::php(
                "LogicException",
                format!(
                    "Cannot check credentials using the \"{service_id}\" ldap service, as such service is not found. Did you maybe forget to add the \"ldap\" service tag to this service?"
                ),
            ));
        }
        let presented_password = password_credentials.get_password()?;
        if presented_password.is_empty() {
            return Err(Error::new(
                SecurityClass::BadCredentials,
                "The presented password cannot be empty.",
            ));
        }
        let user = passport.get_user()?;
        let ldap = self.ldap_locator.get(service_id)?;
        let identifier = user.get_user_identifier();
        let checked = (|| -> Result<(), Thrown> {
            let dn = if truthy(ldap_badge.get_query_string()) {
                if ldap_badge.get_search_dn().is_empty()
                    || ldap_badge.get_search_password().is_empty()
                {
                    return Err(Thrown::Security(Error::new(
                        SecurityClass::Logic,
                        "Using the \"query_string\" config without using a \"search_dn\" and a \"search_password\" is not supported.",
                    )));
                }
                match ldap.bind(
                    Some(ldap_badge.get_search_dn()),
                    Some(ldap_badge.get_search_password()),
                ) {
                    Err(e) if e.is_a(&Class::InvalidCredentials.name()) => {
                        return Err(LdapError::empty(Class::InvalidSearchCredentials).into());
                    }
                    other => other?,
                }
                let identifier = ldap.escape(&identifier, "", ESCAPE_FILTER);
                let query = ldap_badge
                    .get_query_string()
                    .replace("{user_identifier}", &identifier);
                let result = ldap
                    .query(ldap_badge.get_dn_string(), &query, &PhpArray::new())?
                    .execute()?;
                if result.count()? != 1 {
                    self.hash_password(&ldap_badge, &presented_password)
                        .map_err(Thrown::Security)?;
                    return Err(Thrown::Security(Error::new(
                        SecurityClass::BadCredentials,
                        "The presented user identifier is invalid.",
                    )));
                }
                result
                    .offset_get(0)?
                    .map_or_default(|entry| entry.get_dn().to_owned())
            } else {
                let identifier = ldap.escape(&identifier, "", ESCAPE_DN);
                ldap_badge
                    .get_dn_string()
                    .replace("{user_identifier}", &identifier)
            };
            ldap.bind(Some(&dn), Some(&presented_password))?;
            Ok(())
        })();
        match checked {
            Ok(()) => {}
            // InvalidSearchCredentialsException is one too.
            Err(Thrown::Ldap(e)) if e.is_a(&Class::InvalidCredentials.name()) => {
                self.hash_password(&ldap_badge, &presented_password)?;
                return Err(Error::new(
                    SecurityClass::BadCredentials,
                    "The presented password is invalid.",
                ));
            }
            Err(Thrown::Ldap(e)) => return Err(security_error(&e)),
            Err(Thrown::Security(e)) => return Err(e),
        }
        password_credentials.mark_resolved();
        ldap_badge.mark_resolved();
        Ok(())
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            CheckPassportEvent::CLASS,
            Subscription::Prioritized("onCheckPassport", 144),
        )]
    }
}

impl Callable for CheckLdapCredentialsListener {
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
            "onCheckPassport" => self
                .on_check_passport(event_as(event, CLASS, method, CheckPassportEvent::CLASS)?)
                .map_err(thrown),
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for CheckLdapCredentialsListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
