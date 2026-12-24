//! A user that is a PHP object (an entity, or the object a repository
//! returns) as a security user ([`UserInterface`]): `getRoles()`,
//! `getUserIdentifier()`, `getPassword()` and `getSalt()` are the object's
//! methods.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php_value::{Object, PhpArray, PhpString, Thrown, Value};
use symfony_security_core::user::in_memory_user::InMemoryUser;
use symfony_security_core::user::user_interface::{
    LEGACY_PASSWORD_AUTHENTICATED_USER_INTERFACE, LegacyPasswordAuthenticatedUserInterface,
    PASSWORD_AUTHENTICATED_USER_INTERFACE, PasswordAuthenticatedUserInterface, UserInterface,
    UserRef,
};

/// A user object.
pub struct EntityUser(Object);

impl fmt::Debug for EntityUser {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("EntityUser").field(&self.0.class()).finish()
    }
}

impl EntityUser {
    /// The object as a user: the security user it holds (an
    /// `InMemoryUser`), or the object.
    #[must_use]
    pub fn user(object: Object) -> UserRef {
        let any: Arc<dyn std::any::Any + Send + Sync> = Object::clone(&object);
        if let Ok(user) = any.downcast::<InMemoryUser>() {
            return user;
        }
        Arc::new(Self(object))
    }

    /// The PHP object of a user.
    #[must_use]
    pub fn object(user: &UserRef) -> Object {
        if let Some(user) = (user.as_ref() as &dyn std::any::Any).downcast_ref::<Self>() {
            return Object::clone(&user.0);
        }
        Arc::clone(user) as Object
    }

    fn call(&self, method: &str) -> Value {
        self.0
            .call_method(method, &[])
            .and_then(Result::ok)
            .unwrap_or(Value::Null)
    }
}

fn string(value: &Value) -> Option<String> {
    value
        .to_php_string()
        .map(|s| s.to_string_lossy().into_owned())
}

impl php_value::PhpObject for EntityUser {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        self.0.properties()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        self.0.to_php_string()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.0.instance_of(class)
    }

    fn methods(&self) -> Vec<String> {
        self.0.methods()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.0.call_method(name, arguments)
    }

    fn property(&self, name: &[u8]) -> Option<Value> {
        self.0.property(name)
    }

    fn try_property(&self, name: &[u8]) -> Result<Option<Value>, Thrown> {
        self.0.try_property(name)
    }
}

impl UserInterface for EntityUser {
    fn get_roles(&self) -> Vec<String> {
        match self.call("getRoles") {
            Value::Array(roles) => roles.iter().filter_map(|(_, role)| string(role)).collect(),
            _ => Vec::new(),
        }
    }

    fn get_user_identifier(&self) -> String {
        string(&self.call("getUserIdentifier")).unwrap_or_default()
    }

    fn as_password_authenticated(&self) -> Option<&dyn PasswordAuthenticatedUserInterface> {
        self.0
            .instance_of(PASSWORD_AUTHENTICATED_USER_INTERFACE)
            .then_some(self as &dyn PasswordAuthenticatedUserInterface)
    }
}

impl PasswordAuthenticatedUserInterface for EntityUser {
    fn get_password(&self) -> Option<String> {
        string(&self.call("getPassword"))
    }

    fn as_legacy(&self) -> Option<&dyn LegacyPasswordAuthenticatedUserInterface> {
        self.0
            .instance_of(LEGACY_PASSWORD_AUTHENTICATED_USER_INTERFACE)
            .then_some(self as &dyn LegacyPasswordAuthenticatedUserInterface)
    }
}

impl LegacyPasswordAuthenticatedUserInterface for EntityUser {
    fn get_salt(&self) -> Option<String> {
        string(&self.call("getSalt"))
    }
}
