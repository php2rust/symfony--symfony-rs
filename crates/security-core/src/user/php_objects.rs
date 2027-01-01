//! A user provider and a user checker of an application that are PHP
//! objects: classes that implement `UserProviderInterface` and
//! `UserCheckerInterface`, whose methods the Security component calls by
//! name.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, Thrown, Value};

use super::password_upgrader_interface::PasswordUpgraderInterface;
use super::user_checker_interface::UserCheckerInterface;
use super::user_interface::{USER_INTERFACE, UserRef, user_of, user_value};
use super::user_provider_interface::{AttributesBasedUserProviderInterface, UserProviderInterface};
use crate::authentication::token::TokenRef;
use crate::authentication::token::token_interface::token_value;
use crate::exception::Error;

/// `UserProviderInterface::class`.
pub const USER_PROVIDER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\User\\UserProviderInterface";
/// `AttributesBasedUserProviderInterface::class`.
pub const ATTRIBUTES_BASED_USER_PROVIDER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\User\\AttributesBasedUserProviderInterface";
/// `PasswordUpgraderInterface::class`.
pub const PASSWORD_UPGRADER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\User\\PasswordUpgraderInterface";
/// `UserCheckerInterface::class`.
pub const USER_CHECKER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\User\\UserCheckerInterface";

/// `$object->$method(...$arguments)`.
fn call(object: &Object, method: &str, arguments: &[Value]) -> Result<Value, Error> {
    let result = object.call_method(method, arguments).unwrap_or_else(|| {
        let message = format!("Call to undefined method {}::{method}()", object.class());
        Err(Thrown::new("Error", message, 0))
    });
    result.map_err(Error::thrown)
}

/// An object that implements `UserProviderInterface`, as a user provider.
#[derive(Debug)]
pub struct UserProviderObject(Object);

impl UserProviderObject {
    /// The provider that `value` holds, when its class implements
    /// `UserProviderInterface`.
    #[must_use]
    pub fn of(value: &Value) -> Option<Self> {
        let object = value.as_object()?;
        let is_provider = [
            USER_PROVIDER_INTERFACE,
            ATTRIBUTES_BASED_USER_PROVIDER_INTERFACE,
        ]
        .iter()
        .any(|interface| object.instance_of(interface));
        is_provider.then(|| Self(Arc::clone(object)))
    }

    /// A method that returns `UserInterface`.
    fn user(&self, method: &str, arguments: &[Value]) -> Result<UserRef, Error> {
        let user = call(&self.0, method, arguments)?;
        user_of(&user).ok_or_else(|| {
            let message = format!(
                "{}::{method}(): Return value must be of type {USER_INTERFACE}, {} returned",
                self.0.class(),
                user.debug_type()
            );
            Error::php("TypeError", message)
        })
    }
}

impl UserProviderInterface for UserProviderObject {
    fn refresh_user(&self, user: &UserRef) -> Result<UserRef, Error> {
        self.user("refreshUser", &[user_value(user)])
    }

    /// An error gives `false`: the trait has no place for it.
    fn supports_class(&self, class: &str) -> bool {
        call(&self.0, "supportsClass", &[class.into()]).is_ok_and(|supports| supports.is_truthy())
    }

    fn load_user_by_identifier(&self, identifier: &str) -> Result<UserRef, Error> {
        self.user("loadUserByIdentifier", &[identifier.into()])
    }

    fn class(&self) -> &str {
        self.0.class()
    }

    fn as_password_upgrader(&self) -> Option<&dyn PasswordUpgraderInterface> {
        self.0
            .instance_of(PASSWORD_UPGRADER_INTERFACE)
            .then_some(self as &dyn PasswordUpgraderInterface)
    }

    fn as_attributes_based(&self) -> Option<&dyn AttributesBasedUserProviderInterface> {
        self.0
            .instance_of(ATTRIBUTES_BASED_USER_PROVIDER_INTERFACE)
            .then_some(self as &dyn AttributesBasedUserProviderInterface)
    }
}

impl AttributesBasedUserProviderInterface for UserProviderObject {
    fn load_user_by_identifier_with_attributes(
        &self,
        identifier: &str,
        attributes: &PhpArray,
    ) -> Result<UserRef, Error> {
        let arguments = [identifier.into(), attributes.clone().into()];
        self.user("loadUserByIdentifier", &arguments)
    }
}

impl PasswordUpgraderInterface for UserProviderObject {
    fn upgrade_password(&self, user: &UserRef, new_hashed_password: &str) -> Result<(), Error> {
        let arguments = [user_value(user), new_hashed_password.into()];
        call(&self.0, "upgradePassword", &arguments).map(drop)
    }
}

/// An object that implements `UserCheckerInterface`, as a user checker.
#[derive(Debug)]
pub struct UserCheckerObject(Object);

impl UserCheckerObject {
    /// The checker that `value` holds, when its class implements
    /// `UserCheckerInterface`.
    #[must_use]
    pub fn of(value: &Value) -> Option<Self> {
        let object = value.as_object()?;
        object
            .instance_of(USER_CHECKER_INTERFACE)
            .then(|| Self(Arc::clone(object)))
    }
}

impl UserCheckerInterface for UserCheckerObject {
    fn check_pre_auth(&self, user: &UserRef) -> Result<(), Error> {
        call(&self.0, "checkPreAuth", &[user_value(user)]).map(drop)
    }

    fn check_post_auth(&self, user: &UserRef, token: Option<&TokenRef>) -> Result<(), Error> {
        let token = token.map_or(Value::Null, token_value);
        call(&self.0, "checkPostAuth", &[user_value(user), token]).map(drop)
    }
}
