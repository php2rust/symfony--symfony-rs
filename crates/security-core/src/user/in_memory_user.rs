//! Port of Symfony\Component\Security\Core\User\InMemoryUser.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core User/InMemoryUser.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};

use super::user_interface::{
    EQUATABLE_INTERFACE, EquatableInterface, PASSWORD_AUTHENTICATED_USER_INTERFACE,
    PasswordAuthenticatedUserInterface, USER_INTERFACE, UserInterface, UserRef,
    register_user_class, user_of,
};
use crate::exception::Error;

/// `InMemoryUser::class`.
pub const IN_MEMORY_USER: &str = "Symfony\\Component\\Security\\Core\\User\\InMemoryUser";

/// `final class InMemoryUser`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InMemoryUser {
    username: String,
    password: Option<String>,
    roles: Vec<String>,
    enabled: bool,
}

impl InMemoryUser {
    /// `new InMemoryUser($username, $password, $roles, $enabled)`.
    pub fn new(
        username: Option<&str>,
        password: Option<&str>,
        roles: Vec<String>,
        enabled: bool,
    ) -> Result<Self, Error> {
        let username = match username {
            Some(username) if !username.is_empty() => username.to_owned(),
            _ => {
                return Err(Error::php(
                    "InvalidArgumentException",
                    "The username cannot be empty.",
                ));
            }
        };
        register_user_class::<Self>();
        Ok(Self {
            username,
            password: password.map(str::to_owned),
            roles,
            enabled,
        })
    }

    /// The user, shared.
    pub fn into_ref(self) -> UserRef {
        Arc::new(self)
    }

    /// `getPassword()`, borrowed.
    pub fn password(&self) -> Option<&str> {
        self.password.as_deref()
    }

    /// `isEnabled()`.
    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }
}

impl UserInterface for InMemoryUser {
    fn get_roles(&self) -> Vec<String> {
        self.roles.clone()
    }

    fn get_user_identifier(&self) -> String {
        self.username.clone()
    }

    fn as_equatable(&self) -> Option<&dyn EquatableInterface> {
        Some(self)
    }

    fn as_password_authenticated(&self) -> Option<&dyn PasswordAuthenticatedUserInterface> {
        Some(self)
    }
}

impl PasswordAuthenticatedUserInterface for InMemoryUser {
    fn get_password(&self) -> Option<String> {
        self.password.clone()
    }
}

impl EquatableInterface for InMemoryUser {
    fn is_equal_to(&self, user: &dyn UserInterface) -> bool {
        let Some(user) = (user as &dyn PhpObject).downcast_ref::<Self>() else {
            return false;
        };

        if self.password() != user.password() {
            return false;
        }

        let current_roles = self.get_roles();
        let new_roles = user.get_roles();
        let intersection = current_roles
            .iter()
            .filter(|role| new_roles.contains(role))
            .count();
        let roles_changed =
            current_roles.len() != new_roles.len() || current_roles.len() != intersection;
        if roles_changed {
            return false;
        }

        if self.get_user_identifier() != user.get_user_identifier() {
            return false;
        }

        self.is_enabled() == user.is_enabled()
    }
}

/// `"\0InMemoryUser\0$name"`: a private property's name in `(array)`.
fn private(name: &str) -> String {
    format!("\0{IN_MEMORY_USER}\0{name}")
}

impl PhpObject for InMemoryUser {
    fn class(&self) -> &'static str {
        IN_MEMORY_USER
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            private("username").as_str(),
            Value::from(self.username.as_str()),
        );
        properties.insert(
            private("password").as_str(),
            self.password.as_deref().map_or(Value::Null, Value::from),
        );
        properties.insert(
            private("roles").as_str(),
            Value::Array(PhpArray::list(
                self.roles.iter().map(|r| Value::from(r.as_str())),
            )),
        );
        properties.insert(private("enabled").as_str(), Value::Bool(self.enabled));
        properties
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(self.username.as_str().into())
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            USER_INTERFACE,
            PASSWORD_AUTHENTICATED_USER_INTERFACE,
            EQUATABLE_INTERFACE,
            "Stringable",
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn methods(&self) -> Vec<String> {
        [
            "__construct",
            "__toString",
            "getRoles",
            "getPassword",
            "getUserIdentifier",
            "isEnabled",
            "isEqualTo",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "__tostring" | "getuseridentifier" => Value::from(self.username.as_str()),
            "getroles" => Value::Array(PhpArray::list(
                self.roles.iter().map(|r| Value::from(r.as_str())),
            )),
            "getpassword" => self.password.as_deref().map_or(Value::Null, Value::from),
            "isenabled" => Value::Bool(self.enabled),
            "isequalto" => {
                let Some(user) = arguments.first().and_then(user_of) else {
                    return Some(Err(Thrown::new(
                        "TypeError",
                        format!(
                            "{IN_MEMORY_USER}::isEqualTo(): Argument #1 ($user) must be of type {USER_INTERFACE}, {} given",
                            arguments
                                .first()
                                .map_or_else(|| "null".to_owned(), Value::debug_type)
                        ),
                        0,
                    )));
                };
                Value::Bool(self.is_equal_to(&*user))
            }
            _ => return None,
        }))
    }
}
