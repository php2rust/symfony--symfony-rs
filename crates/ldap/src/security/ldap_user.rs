//! Port of Symfony\Component\Ldap\Security\LdapUser.php: the user of an
//! LDAP entry. Its password is not serialized.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ldap Security/LdapUser.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};
use symfony_security_core::Error;
use symfony_security_core::user::user_interface::{
    EQUATABLE_INTERFACE, EquatableInterface, PASSWORD_AUTHENTICATED_USER_INTERFACE,
    PasswordAuthenticatedUserInterface, USER_INTERFACE, UserInterface, UserRef,
    register_user_class,
};

use crate::entry::Entry;

/// `LdapUser::class`.
pub const CLASS: &str = "Symfony\\Component\\Ldap\\Security\\LdapUser";

/// `class LdapUser implements UserInterface,
/// PasswordAuthenticatedUserInterface, EquatableInterface`.
#[derive(Debug)]
pub struct LdapUser {
    entry: Mutex<Entry>,
    identifier: String,
    password: Mutex<Option<String>>,
    roles: Vec<String>,
    extra_fields: PhpArray,
}

impl LdapUser {
    /// `new LdapUser($entry, $identifier, $password, $roles,
    /// $extraFields)`.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for an empty identifier.
    pub fn new(
        entry: Entry,
        identifier: &str,
        password: Option<&str>,
        roles: Vec<String>,
        extra_fields: PhpArray,
    ) -> Result<Self, Error> {
        if identifier.is_empty() || identifier == "0" {
            return Err(Error::php(
                "InvalidArgumentException",
                "The username cannot be empty.",
            ));
        }
        register_user_class::<Self>();
        Ok(Self {
            entry: Mutex::new(entry),
            identifier: identifier.to_owned(),
            password: Mutex::new(password.map(str::to_owned)),
            roles,
            extra_fields,
        })
    }

    /// The user, shared.
    pub fn into_ref(self) -> UserRef {
        Arc::new(self)
    }

    /// The user of a shared user, when it is an `LdapUser`.
    pub fn of(user: &UserRef) -> Option<&Self> {
        (&**user as &dyn PhpObject).downcast_ref::<Self>()
    }

    fn entry_lock(&self) -> MutexGuard<'_, Entry> {
        self.entry.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `getEntry()`: a copy of the entry.
    pub fn get_entry(&self) -> Entry {
        self.entry_lock().clone()
    }

    /// Changes the entry in place (`$user->getEntry()->setAttribute()`).
    pub fn update_entry<T>(&self, f: impl FnOnce(&mut Entry) -> T) -> T {
        f(&mut self.entry_lock())
    }

    /// `getPassword()`.
    pub fn password(&self) -> Option<String> {
        self.password
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// `getSalt()`.
    #[expect(
        clippy::unused_self,
        reason = "upstream's getSalt() is an instance method"
    )]
    pub const fn get_salt(&self) -> Option<String> {
        None
    }

    /// `getExtraFields()`.
    pub fn get_extra_fields(&self) -> &PhpArray {
        &self.extra_fields
    }

    /// `setPassword($password)`.
    pub fn set_password(&self, password: Option<&str>) {
        *self.password.lock().unwrap_or_else(PoisonError::into_inner) = password.map(str::to_owned);
    }

    /// The user from its `__serialize()` array (`unserialize()`).
    ///
    /// # Errors
    ///
    /// What the constructor throws for the data.
    pub fn unserialize(data: &PhpArray) -> Result<Self, Error> {
        let property = |name: &str| {
            data.get(&Key::from(private(name).as_str()))
                .cloned()
                .unwrap_or_default()
        };
        let entry = match property("entry") {
            Value::Object(object) => (&*object as &dyn PhpObject)
                .downcast_ref::<Entry>()
                .cloned(),
            _ => None,
        }
        .unwrap_or_else(|| Entry::with_dn(""));
        let text = |value: Value| {
            value
                .to_php_string()
                .map(|s| s.to_string_lossy().into_owned())
        };
        let roles = match property("roles") {
            Value::Array(roles) => roles.values().filter_map(|r| text(r.clone())).collect(),
            _ => Vec::new(),
        };
        let extra_fields = match property("extraFields") {
            Value::Array(fields) => fields,
            _ => PhpArray::new(),
        };
        // The password is not serialized: an unserialized user has none.
        let password = match property("password") {
            Value::Null => None,
            other => text(other),
        };
        Self::new(
            entry,
            &text(property("identifier")).unwrap_or_default(),
            password.as_deref(),
            roles,
            extra_fields,
        )
    }

    fn roles_value(&self) -> Value {
        Value::Array(PhpArray::list(
            self.roles.iter().map(|r| Value::from(r.as_str())),
        ))
    }
}

/// `"\0LdapUser\0$name"`.
fn private(name: &str) -> String {
    format!("\0{CLASS}\0{name}")
}

impl UserInterface for LdapUser {
    fn get_roles(&self) -> Vec<String> {
        self.roles.clone()
    }

    fn get_user_identifier(&self) -> String {
        self.identifier.clone()
    }

    fn as_equatable(&self) -> Option<&dyn EquatableInterface> {
        Some(self)
    }

    fn as_password_authenticated(&self) -> Option<&dyn PasswordAuthenticatedUserInterface> {
        Some(self)
    }
}

impl PasswordAuthenticatedUserInterface for LdapUser {
    fn get_password(&self) -> Option<String> {
        self.password()
    }
}

impl EquatableInterface for LdapUser {
    fn is_equal_to(&self, user: &dyn UserInterface) -> bool {
        let Some(user) = (user as &dyn PhpObject).downcast_ref::<Self>() else {
            return false;
        };
        if self.password().or_else(|| user.password()) != user.password() {
            return false;
        }
        if self.get_salt() != user.get_salt() {
            return false;
        }
        self.get_user_identifier() == user.get_user_identifier()
    }
}

impl PhpObject for LdapUser {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            private("entry").as_str(),
            Value::Object(Arc::new(self.get_entry())),
        );
        properties.insert(
            private("identifier").as_str(),
            Value::from(self.identifier.as_str()),
        );
        properties.insert(
            private("password").as_str(),
            self.password().map_or(Value::Null, Value::from),
        );
        properties.insert(private("roles").as_str(), self.roles_value());
        properties.insert(
            private("extraFields").as_str(),
            Value::Array(self.extra_fields.clone()),
        );
        properties
    }

    fn magic_serialize(&self) -> Option<PhpArray> {
        let mut data = self.properties();
        data.remove(&Key::from(private("password").as_str()));
        Some(data)
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            USER_INTERFACE,
            PASSWORD_AUTHENTICATED_USER_INTERFACE,
            EQUATABLE_INTERFACE,
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn methods(&self) -> Vec<String> {
        [
            "__construct",
            "getEntry",
            "getRoles",
            "getPassword",
            "getSalt",
            "getUserIdentifier",
            "getExtraFields",
            "setPassword",
            "isEqualTo",
            "__serialize",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getentry" => Value::Object(Arc::new(self.get_entry())),
            "getroles" => self.roles_value(),
            "getpassword" => self.password().map_or(Value::Null, Value::from),
            "getsalt" => Value::Null,
            "getuseridentifier" => Value::from(self.identifier.as_str()),
            "getextrafields" => Value::Array(self.extra_fields.clone()),
            "setpassword" => {
                let password = arguments
                    .first()
                    .and_then(Value::to_php_string)
                    .map(|s| s.to_string_lossy().into_owned());
                self.set_password(password.as_deref());
                Value::Null
            }
            "isequalto" => {
                let user = arguments
                    .first()
                    .and_then(symfony_security_core::user::user_interface::user_of);
                Value::Bool(user.is_some_and(|user| self.is_equal_to(&*user)))
            }
            _ => return None,
        }))
    }
}
