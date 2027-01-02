//! A security user as the user object of symfony/password-hasher: the
//! password hasher factory picks a hasher by the user's class, its parents
//! and interfaces, as PHP's `instanceof` does. Used by security-http's
//! listeners and the `UserPassword` validator.
//!
//! Upstream: none

use std::sync::{Mutex, PoisonError};

use symfony_password_hasher::user::{
    LegacyPasswordAuthenticatedUserInterface, PasswordAuthenticatedUserInterface, PhpClass,
    UserObject,
};

use super::UserRef;
use super::user_interface::{self, LEGACY_PASSWORD_AUTHENTICATED_USER_INTERFACE, USER_INTERFACE};

/// `PasswordAuthenticatedUserInterface::class`.
pub const PASSWORD_AUTHENTICATED_USER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\User\\PasswordAuthenticatedUserInterface";

/// Class names, kept for the program's life: `PhpClass` borrows them.
static CLASS_NAMES: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

fn class_name(name: &str) -> &'static str {
    let mut names = CLASS_NAMES.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(interned) = names.iter().find(|n| **n == name) {
        return interned;
    }
    let interned: &'static str = Box::leak(name.to_owned().into_boxed_str());
    names.push(interned);
    interned
}

/// A user that is a `PasswordAuthenticatedUserInterface`.
pub struct PasswordUser {
    user: UserRef,
    class: &'static str,
    parents: Vec<&'static str>,
}

impl PasswordUser {
    /// The user, when it is a `PasswordAuthenticatedUserInterface`.
    pub fn of(user: &UserRef) -> Option<Self> {
        let password_authenticated = user.as_password_authenticated()?;
        let mut parents = vec![PASSWORD_AUTHENTICATED_USER_INTERFACE, USER_INTERFACE];
        if password_authenticated.as_legacy().is_some() {
            parents.push(LEGACY_PASSWORD_AUTHENTICATED_USER_INTERFACE);
        }
        if let Some(info) = user.class_info() {
            parents.extend(info.parents.iter().map(|p| class_name(p)));
            parents.extend(info.interfaces.iter().map(|i| class_name(i)));
        }
        Some(Self {
            user: user.clone(),
            class: class_name(user.class()),
            parents,
        })
    }
}

impl PasswordUser {
    /// `$user->getPassword()`.
    pub fn get_password_of_user(&self) -> Option<String> {
        PasswordAuthenticatedUserInterface::get_password(self)
    }

    /// `$user instanceof LegacyPasswordAuthenticatedUserInterface ? $user->getSalt() : null`.
    pub fn get_salt_of_user(&self) -> Option<String> {
        self.legacy()?.get_salt()
    }

    fn legacy(&self) -> Option<&dyn user_interface::LegacyPasswordAuthenticatedUserInterface> {
        self.user.as_password_authenticated()?.as_legacy()
    }
}

impl UserObject for PasswordUser {
    fn php_class(&self) -> PhpClass<'_> {
        PhpClass::new(self.class, &self.parents)
    }

    /// A PHP object knows its own parents and interfaces.
    fn instance_of(&self, class: &str) -> bool {
        self.php_class().instance_of(class)
            || self
                .user
                .object()
                .is_some_and(|object| object.instance_of(class))
    }
}

impl PasswordAuthenticatedUserInterface for PasswordUser {
    fn get_password(&self) -> Option<String> {
        self.user
            .as_password_authenticated()
            .and_then(user_interface::PasswordAuthenticatedUserInterface::get_password)
    }

    fn as_legacy(&self) -> Option<&dyn LegacyPasswordAuthenticatedUserInterface> {
        self.legacy()
            .map(|_| self as &dyn LegacyPasswordAuthenticatedUserInterface)
    }
}

impl LegacyPasswordAuthenticatedUserInterface for PasswordUser {
    fn get_salt(&self) -> Option<String> {
        self.get_salt_of_user()
    }
}
