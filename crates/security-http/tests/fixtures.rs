//! Port of the fixture `Tests/Fixtures/CustomUser.php`.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{PhpArray, PhpObject, Value};
use symfony_security_core::user::user_interface::{
    PASSWORD_AUTHENTICATED_USER_INTERFACE, PasswordAuthenticatedUserInterface, USER_INTERFACE,
    UserInterface, UserRef, register_user_class,
};

/// `CustomUser::class`.
pub const CUSTOM_USER: &str = "Symfony\\Component\\Security\\Http\\Tests\\Fixtures\\CustomUser";

/// `final class CustomUser implements UserInterface,
/// PasswordAuthenticatedUserInterface`.
#[derive(Debug, Clone)]
pub struct CustomUser {
    pub username: String,
    pub roles: Vec<String>,
    pub password: Option<String>,
    pub hash_password: Option<bool>,
}

impl CustomUser {
    /// `new CustomUser($username, $roles, $password, $hashPassword)`.
    pub fn new_ref(
        username: &str,
        roles: &[&str],
        password: Option<&str>,
        hash_password: Option<bool>,
    ) -> UserRef {
        register_user_class::<Self>();
        Arc::new(Self {
            username: username.to_owned(),
            roles: roles.iter().map(|r| (*r).to_owned()).collect(),
            password: password.map(str::to_owned),
            hash_password,
        })
    }
}

impl PhpObject for CustomUser {
    fn class(&self) -> &str {
        CUSTOM_USER
    }

    fn properties(&self) -> PhpArray {
        let private = |name: &str| format!("\0{CUSTOM_USER}\0{name}");
        let mut properties = PhpArray::new();
        properties.insert(
            private("username").as_str(),
            Value::from(self.username.as_str()),
        );
        properties.insert(
            private("roles").as_str(),
            Value::Array(PhpArray::list(
                self.roles.iter().map(|r| Value::from(r.as_str())),
            )),
        );
        properties.insert(
            private("password").as_str(),
            self.password.as_deref().map_or(Value::Null, Value::from),
        );
        properties.insert(
            private("hashPassword").as_str(),
            self.hash_password.map_or(Value::Null, Value::Bool),
        );
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            CUSTOM_USER,
            USER_INTERFACE,
            PASSWORD_AUTHENTICATED_USER_INTERFACE,
        ]
        .contains(&class)
    }
}

impl UserInterface for CustomUser {
    fn get_roles(&self) -> Vec<String> {
        self.roles.clone()
    }

    fn get_user_identifier(&self) -> String {
        self.username.clone()
    }

    fn as_password_authenticated(&self) -> Option<&dyn PasswordAuthenticatedUserInterface> {
        Some(self)
    }
}

impl PasswordAuthenticatedUserInterface for CustomUser {
    fn get_password(&self) -> Option<String> {
        self.password.clone()
    }
}
