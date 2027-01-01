//! A user that is a PHP object (an entity, or another object of an
//! application) as a security user ([`UserInterface`]): `getRoles()`,
//! `getUserIdentifier()`, `getPassword()`, `getSalt()` and `isEqualTo()` are
//! the object's methods.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpString, Thrown, Value};

use super::in_memory_user::InMemoryUser;
use super::user_interface::{
    EQUATABLE_INTERFACE, EquatableInterface, LEGACY_PASSWORD_AUTHENTICATED_USER_INTERFACE,
    LegacyPasswordAuthenticatedUserInterface, PASSWORD_AUTHENTICATED_USER_INTERFACE,
    PasswordAuthenticatedUserInterface, USER_INTERFACE, UserInterface, UserRef,
    register_user_wrapper,
};

/// A user object.
pub struct ObjectUser(Object);

impl fmt::Debug for ObjectUser {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ObjectUser").field(&self.0.class()).finish()
    }
}

impl ObjectUser {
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

    /// Lets the token of a session have its user again: `user_of()` gives
    /// an `ObjectUser` for an object of a class that implements
    /// `UserInterface`. The class itself must be allowed for
    /// `unserialize()` (`allow_unserialize()` of the ORM).
    pub fn register() {
        register_user_wrapper(|object| {
            object
                .instance_of(USER_INTERFACE)
                .then(|| Self::user(object))
        });
    }

    fn call(&self, method: &str) -> Value {
        self.0
            .call_method(method, &[])
            .and_then(Result::ok)
            .unwrap_or(Value::Null)
    }

    /// `(bool) $this->isEqualTo($user)`: an error is not equal, so that the
    /// user must log in again.
    fn equals(&self, user: Object) -> bool {
        self.0
            .call_method("isEqualTo", &[Value::Object(user)])
            .and_then(Result::ok)
            .is_some_and(|equal| equal.is_truthy())
    }
}

fn string(value: &Value) -> Option<String> {
    value
        .to_php_string()
        .map(|s| s.to_string_lossy().into_owned())
}

impl php2rs_compatibility_tools::value::PhpObject for ObjectUser {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        self.0.properties()
    }

    fn magic_serialize(&self) -> Option<PhpArray> {
        self.0.magic_serialize()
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

impl UserInterface for ObjectUser {
    fn object(&self) -> Option<Object> {
        Some(Object::clone(&self.0))
    }

    fn get_roles(&self) -> Vec<String> {
        match self.call("getRoles") {
            Value::Array(roles) => roles.iter().filter_map(|(_, role)| string(role)).collect(),
            _ => Vec::new(),
        }
    }

    fn get_user_identifier(&self) -> String {
        string(&self.call("getUserIdentifier")).unwrap_or_default()
    }

    fn as_equatable(&self) -> Option<&dyn EquatableInterface> {
        self.0
            .instance_of(EQUATABLE_INTERFACE)
            .then_some(self as &dyn EquatableInterface)
    }

    fn as_password_authenticated(&self) -> Option<&dyn PasswordAuthenticatedUserInterface> {
        self.0
            .instance_of(PASSWORD_AUTHENTICATED_USER_INTERFACE)
            .then_some(self as &dyn PasswordAuthenticatedUserInterface)
    }
}

impl EquatableInterface for ObjectUser {
    /// Only another `ObjectUser` gives its object from a reference: any
    /// other user is not equal here. [`Self::is_equal_to_ref`] takes all.
    fn is_equal_to(&self, user: &dyn UserInterface) -> bool {
        (user as &dyn std::any::Any)
            .downcast_ref::<Self>()
            .is_some_and(|user| self.equals(Object::clone(&user.0)))
    }

    fn is_equal_to_ref(&self, user: &UserRef) -> bool {
        self.equals(Self::object(user))
    }
}

impl PasswordAuthenticatedUserInterface for ObjectUser {
    fn get_password(&self) -> Option<String> {
        string(&self.call("getPassword"))
    }

    fn as_legacy(&self) -> Option<&dyn LegacyPasswordAuthenticatedUserInterface> {
        self.0
            .instance_of(LEGACY_PASSWORD_AUTHENTICATED_USER_INTERFACE)
            .then_some(self as &dyn LegacyPasswordAuthenticatedUserInterface)
    }
}

impl LegacyPasswordAuthenticatedUserInterface for ObjectUser {
    fn get_salt(&self) -> Option<String> {
        string(&self.call("getSalt"))
    }
}
