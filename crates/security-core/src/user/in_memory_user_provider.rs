//! Port of Symfony\Component\Security\Core\User\InMemoryUserProvider.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core User/InMemoryUserProvider.php

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};

use super::in_memory_user::{IN_MEMORY_USER, InMemoryUser};
use super::user_interface::{UserInterface, UserRef};
use super::user_provider_interface::UserProviderInterface;
use crate::exception::{Class, Error};

/// `class InMemoryUserProvider`.
#[derive(Debug, Default)]
pub struct InMemoryUserProvider {
    users: Mutex<HashMap<String, InMemoryUser>>,
}

impl InMemoryUserProvider {
    /// `new InMemoryUserProvider($users)`: `username => ['password' =>
    /// ..., 'enabled' => ..., 'roles' => [...]]`.
    pub fn new(users: &PhpArray) -> Result<Self, Error> {
        let provider = Self::default();
        for (username, attributes) in users.iter() {
            let attribute = |name: &str| match attributes {
                Value::Array(attributes) => attributes.get(&name.into()).cloned(),
                _ => None,
            };
            let password = match attribute("password") {
                None | Some(Value::Null) => None,
                Some(password) => Some(
                    php2rs_compatibility_tools::value::ops::to_string(&password)?
                        .to_string_lossy()
                        .into_owned(),
                ),
            };
            let enabled = attribute("enabled").is_none_or(|enabled| enabled.is_truthy());
            let roles = match attribute("roles") {
                Some(Value::Array(roles)) => roles
                    .values()
                    .map(|role| {
                        php2rs_compatibility_tools::value::ops::to_string(role)
                            .map(|r| r.to_string_lossy().into_owned())
                    })
                    .collect::<Result<Vec<_>, _>>()?,
                _ => Vec::new(),
            };
            let username = String::from_utf8_lossy(&username.bytes()).into_owned();
            let user = InMemoryUser::new(Some(&username), password.as_deref(), roles, enabled)?;

            provider.create_user(&(std::sync::Arc::new(user) as UserRef))?;
        }
        Ok(provider)
    }

    /// `createUser($user)`.
    pub fn create_user(&self, user: &UserRef) -> Result<(), Error> {
        let Some(user) = (&**user as &dyn PhpObject).downcast_ref::<InMemoryUser>() else {
            return Err(unsupported(&**user));
        };

        let user_identifier = user.get_user_identifier().to_lowercase();
        let mut users = self.users.lock().unwrap_or_else(PoisonError::into_inner);
        if users.contains_key(&user_identifier) {
            return Err(Error::php(
                "LogicException",
                "Another user with the same username already exists.",
            ));
        }

        users.insert(user_identifier, user.clone());
        Ok(())
    }

    fn get_user(&self, username: &str) -> Result<InMemoryUser, Error> {
        self.users
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&username.to_lowercase())
            .cloned()
            .ok_or_else(|| {
                Error::new(
                    Class::UserNotFound(Some(username.to_owned())),
                    format!("Username \"{username}\" does not exist."),
                )
            })
    }
}

/// `new UnsupportedUserException(sprintf('Instances of "%s" are not
/// supported.', get_debug_type($user)))`.
fn unsupported(user: &dyn UserInterface) -> Error {
    Error::new(
        Class::UnsupportedUser,
        format!("Instances of \"{}\" are not supported.", user.class()),
    )
}

/// A copy of a stored user, as a new object.
fn copy(user: &InMemoryUser) -> Result<UserRef, Error> {
    InMemoryUser::new(
        Some(&user.get_user_identifier()),
        user.password(),
        user.get_roles(),
        user.is_enabled(),
    )
    .map(InMemoryUser::into_ref)
}

impl UserProviderInterface for InMemoryUserProvider {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Security\\Core\\User\\InMemoryUserProvider"
    }

    fn load_user_by_identifier(&self, identifier: &str) -> Result<UserRef, Error> {
        copy(&self.get_user(identifier)?)
    }

    fn refresh_user(&self, user: &UserRef) -> Result<UserRef, Error> {
        if (&**user as &dyn PhpObject)
            .downcast_ref::<InMemoryUser>()
            .is_none()
        {
            return Err(unsupported(&**user));
        }

        copy(&self.get_user(&user.get_user_identifier())?)
    }

    fn supports_class(&self, class: &str) -> bool {
        IN_MEMORY_USER == class
    }
}
