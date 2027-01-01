//! The hashers as the code of an application uses them: the methods take
//! and give PHP values, and the user is an object of the application.
//!
//! A class name that `getPasswordHasher()` gets does not count as its
//! parent classes, because the classes of an application are not known
//! here.
//!
//! Upstream: symfony/password-hasher Hasher/UserPasswordHasher.php Hasher/PasswordHasherFactory.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value, ops};

use crate::hasher::password_hasher_aware_interface::PasswordHasherAwareInterface;
use crate::hasher::password_hasher_factory_interface::{
    HasherSubject, PasswordHasherFactoryInterface,
};
use crate::hasher::user_password_hasher::UserPasswordHasher;
use crate::hasher::user_password_hasher_interface::UserPasswordHasherInterface;
use crate::password_hasher_interface::PasswordHasherInterface;
use crate::user::{
    LegacyPasswordAuthenticatedUserInterface, PasswordAuthenticatedUserInterface, PhpClass,
    UserObject,
};

/// `PasswordAuthenticatedUserInterface::class`.
pub const PASSWORD_AUTHENTICATED_USER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\User\\PasswordAuthenticatedUserInterface";

const LEGACY_PASSWORD_AUTHENTICATED_USER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\User\\LegacyPasswordAuthenticatedUserInterface";

const PASSWORD_HASHER_AWARE_INTERFACE: &str =
    "Symfony\\Component\\PasswordHasher\\Hasher\\PasswordHasherAwareInterface";

/// The class names [`PhpClass`] borrows, kept for the program's life
/// (a program names a bounded set of classes).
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

/// A PHP object that a hasher is looked up for: its class, parents and
/// interfaces come from its class information, and its methods are called
/// on the object.
pub struct PasswordUser {
    object: Object,
    class: &'static str,
    parents: Vec<&'static str>,
}

impl fmt::Debug for PasswordUser {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PasswordUser")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl PasswordUser {
    /// The user `value` holds: an object that is a
    /// `PasswordAuthenticatedUserInterface`.
    pub fn of(value: &Value) -> Option<Self> {
        let object = value.as_object()?;
        object
            .instance_of(PASSWORD_AUTHENTICATED_USER_INTERFACE)
            .then(|| Self::new(object))
    }

    fn new(object: &Object) -> Self {
        let interfaces = [
            PASSWORD_AUTHENTICATED_USER_INTERFACE,
            LEGACY_PASSWORD_AUTHENTICATED_USER_INTERFACE,
            PASSWORD_HASHER_AWARE_INTERFACE,
        ];
        let mut parents = interfaces.to_vec();
        parents.retain(|interface| object.instance_of(interface));
        if let Some(info) = object.class_info() {
            parents.extend(info.parents.iter().map(|p| class_name(p)));
            parents.extend(info.interfaces.iter().map(|i| class_name(i)));
        }
        Self {
            class: class_name(object.class()),
            object: Arc::clone(object),
            parents,
        }
    }

    fn call_string(&self, method: &str) -> Option<String> {
        match self.object.call_method(method, &[]) {
            Some(Ok(Value::String(s))) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        }
    }
}

impl UserObject for PasswordUser {
    fn php_class(&self) -> PhpClass<'_> {
        PhpClass::new(self.class, &self.parents)
    }

    /// The object knows more than its class information, which an entity
    /// does not have.
    fn instance_of(&self, class: &str) -> bool {
        self.object.instance_of(class.trim_start_matches('\\'))
            || self.php_class().instance_of(class)
    }

    fn as_password_hasher_aware(&self) -> Option<&dyn PasswordHasherAwareInterface> {
        self.object
            .instance_of(PASSWORD_HASHER_AWARE_INTERFACE)
            .then_some(self as &dyn PasswordHasherAwareInterface)
    }
}

impl PasswordHasherAwareInterface for PasswordUser {
    fn get_password_hasher_name(&self) -> Option<String> {
        self.call_string("getPasswordHasherName")
    }
}

impl PasswordAuthenticatedUserInterface for PasswordUser {
    fn get_password(&self) -> Option<String> {
        self.call_string("getPassword")
    }

    fn as_legacy(&self) -> Option<&dyn LegacyPasswordAuthenticatedUserInterface> {
        self.object
            .instance_of(LEGACY_PASSWORD_AUTHENTICATED_USER_INTERFACE)
            .then_some(self as &dyn LegacyPasswordAuthenticatedUserInterface)
    }
}

impl LegacyPasswordAuthenticatedUserInterface for PasswordUser {
    fn get_salt(&self) -> Option<String> {
        self.call_string("getSalt")
    }
}

/// The first argument of `$method` of `UserPasswordHasher`.
fn user(arguments: &[Value], method: &str) -> Result<PasswordUser, Thrown> {
    let value = arguments.first().cloned().unwrap_or_default();
    PasswordUser::of(&value).ok_or_else(|| {
        let message = format!(
            "Symfony\\Component\\PasswordHasher\\Hasher\\UserPasswordHasher::{method}(): \
             Argument #1 ($user) must be of type {PASSWORD_AUTHENTICATED_USER_INTERFACE}, \
             {} given",
            value.debug_type()
        );
        Thrown::new("TypeError", message, 0)
    })
}

fn text(arguments: &[Value], index: usize) -> Result<String, Thrown> {
    let value = arguments.get(index).cloned().unwrap_or_default();
    Ok(ops::to_string(&value)?.to_string_lossy().into_owned())
}

/// The text, or `None` for `null`.
fn optional_text(arguments: &[Value], index: usize) -> Result<Option<String>, Thrown> {
    match arguments.get(index) {
        None | Some(Value::Null) => Ok(None),
        Some(_) => text(arguments, index).map(Some),
    }
}

/// `$hasher->hashPassword($user, $plainPassword)`.
pub fn hash_password(hasher: &UserPasswordHasher, arguments: &[Value]) -> Result<Value, Thrown> {
    let user = user(arguments, "hashPassword")?;
    let hash = hasher.hash_password(&user, &text(arguments, 1)?);
    hash.map(Value::from).map_err(|error| error.to_thrown())
}

/// `$hasher->isPasswordValid($user, $plainPassword)`.
pub fn is_password_valid(
    hasher: &UserPasswordHasher,
    arguments: &[Value],
) -> Result<Value, Thrown> {
    let user = user(arguments, "isPasswordValid")?;
    let is_valid = hasher.is_password_valid(&user, &text(arguments, 1)?);
    is_valid.map(Value::from).map_err(|error| error.to_thrown())
}

/// `$hasher->needsRehash($user)`.
pub fn needs_rehash(hasher: &UserPasswordHasher, arguments: &[Value]) -> Result<Value, Thrown> {
    let needs_rehash = hasher.needs_rehash(&user(arguments, "needsRehash")?);
    needs_rehash
        .map(Value::from)
        .map_err(|error| error.to_thrown())
}

/// `$factory->getPasswordHasher($user)`.
pub fn get_password_hasher(
    factory: &dyn PasswordHasherFactoryInterface,
    arguments: &[Value],
) -> Result<Value, Thrown> {
    let hasher = match arguments.first().and_then(Value::as_object) {
        Some(object) => {
            factory.get_password_hasher(HasherSubject::Object(&PasswordUser::new(object)))
        }
        None => factory.get_password_hasher(HasherSubject::name(&text(arguments, 0)?)),
    };
    hasher
        .map(|hasher| Value::new_object(HasherObject(hasher)))
        .map_err(|error| error.to_thrown())
}

/// A hasher as a PHP object.
struct HasherObject(Arc<dyn PasswordHasherInterface>);

impl fmt::Debug for HasherObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0.class_name())
    }
}

impl PhpObject for HasherObject {
    fn class(&self) -> &str {
        self.0.class_name()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        let name = class.strip_prefix("Symfony\\Component\\PasswordHasher\\");
        class.eq_ignore_ascii_case(self.0.class_name())
            || name == Some("PasswordHasherInterface")
            || (self.0.is_legacy() && name == Some("LegacyPasswordHasherInterface"))
    }

    fn methods(&self) -> Vec<String> {
        ["hash", "verify", "needsRehash"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let hasher = &self.0;
        match name.to_ascii_lowercase().as_str() {
            "hash" => Some((|| {
                let salt = optional_text(arguments, 1)?;
                let hash = hasher.hash(&text(arguments, 0)?, salt.as_deref());
                hash.map(Value::from).map_err(|error| error.to_thrown())
            })()),
            "verify" => Some((|| {
                let (hash, plain) = (text(arguments, 0)?, text(arguments, 1)?);
                let salt = optional_text(arguments, 2)?;
                let is_valid = hasher.verify(&hash, &plain, salt.as_deref());
                is_valid.map(Value::from).map_err(|error| error.to_thrown())
            })()),
            "needsrehash" => Some(text(arguments, 0).map(|hash| hasher.needs_rehash(&hash).into())),
            _ => None,
        }
    }
}
