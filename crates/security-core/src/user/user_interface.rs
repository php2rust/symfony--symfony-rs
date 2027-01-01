//! Port of Symfony\Component\Security\Core\User\UserInterface.php: the
//! user of a token, with the other interfaces a user class may implement
//! (`EquatableInterface`, `PasswordAuthenticatedUserInterface`,
//! `LegacyPasswordAuthenticatedUserInterface`).
//!
//! A user is a PHP object ([`PhpObject`]): templates and controllers call
//! its methods. [`user_of`] gives back the user of an object that a
//! registered class ([`register_user_class`]) made, or that a registered
//! wrapper ([`register_user_wrapper`]) takes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core User/UserInterface.php User/EquatableInterface.php User/PasswordAuthenticatedUserInterface.php User/LegacyPasswordAuthenticatedUserInterface.php

use std::any::Any;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use php2rs_compatibility_tools::value::{Object, PhpObject, Value};

/// `UserInterface::class`.
pub const USER_INTERFACE: &str = "Symfony\\Component\\Security\\Core\\User\\UserInterface";
/// `EquatableInterface::class`.
pub const EQUATABLE_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\User\\EquatableInterface";
/// `PasswordAuthenticatedUserInterface::class`.
pub const PASSWORD_AUTHENTICATED_USER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\User\\PasswordAuthenticatedUserInterface";
/// `LegacyPasswordAuthenticatedUserInterface::class`.
pub const LEGACY_PASSWORD_AUTHENTICATED_USER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\User\\LegacyPasswordAuthenticatedUserInterface";

/// A user, shared as PHP shares objects.
pub type UserRef = Arc<dyn UserInterface>;

/// `interface UserInterface`.
pub trait UserInterface: PhpObject {
    /// `getRoles()`.
    fn get_roles(&self) -> Vec<String>;

    /// `getUserIdentifier()`.
    fn get_user_identifier(&self) -> String;

    /// The PHP object that this user stands for, when it is not the user
    /// itself: `$token->getUser()` gives the object that the application
    /// has, and not a copy.
    fn object(&self) -> Option<Object> {
        None
    }

    /// The user as an `EquatableInterface`, when its class implements it.
    fn as_equatable(&self) -> Option<&dyn EquatableInterface> {
        None
    }

    /// The user as a `PasswordAuthenticatedUserInterface`, when its class
    /// implements it.
    fn as_password_authenticated(&self) -> Option<&dyn PasswordAuthenticatedUserInterface> {
        None
    }
}

/// `interface PasswordAuthenticatedUserInterface`.
pub trait PasswordAuthenticatedUserInterface {
    /// `getPassword()`.
    fn get_password(&self) -> Option<String>;

    /// The user as a `LegacyPasswordAuthenticatedUserInterface`, when its
    /// class implements it.
    fn as_legacy(&self) -> Option<&dyn LegacyPasswordAuthenticatedUserInterface> {
        None
    }
}

/// `interface LegacyPasswordAuthenticatedUserInterface`: a user whose
/// password hash has a salt of its own.
pub trait LegacyPasswordAuthenticatedUserInterface: PasswordAuthenticatedUserInterface {
    /// `getSalt()`.
    fn get_salt(&self) -> Option<String>;
}

/// `interface EquatableInterface`.
pub trait EquatableInterface {
    /// `isEqualTo($user)`.
    fn is_equal_to(&self, user: &dyn UserInterface) -> bool;

    /// `isEqualTo($user)` with the shared user: for a user that gives
    /// `$user` as an object to a PHP method. The security listeners call
    /// this one.
    fn is_equal_to_ref(&self, user: &UserRef) -> bool {
        self.is_equal_to(&**user)
    }
}

/// The user as a PHP value.
pub fn user_value(user: &UserRef) -> Value {
    Value::Object(user.object().unwrap_or_else(|| Arc::clone(user) as Object))
}

/// Gives back the user an object holds, when its class is registered.
type UserCast = fn(Object) -> Option<UserRef>;

static USER_CLASSES: LazyLock<RwLock<Vec<UserCast>>> = LazyLock::new(|| RwLock::new(Vec::new()));

/// Lets [`user_of`] find users of the class `T`.
pub fn register_user_class<T: UserInterface>() {
    fn cast<T: UserInterface>(object: Object) -> Option<UserRef> {
        let any: Arc<dyn Any + Send + Sync> = object;
        any.downcast::<T>().ok().map(|user| user as UserRef)
    }
    let mut classes = USER_CLASSES.write().unwrap_or_else(PoisonError::into_inner);
    let cast: UserCast = cast::<T>;
    if !classes.iter().any(|c| std::ptr::fn_addr_eq(*c, cast)) {
        classes.push(cast);
    }
}

static USER_WRAPPERS: LazyLock<RwLock<Vec<UserCast>>> = LazyLock::new(|| RwLock::new(Vec::new()));

/// Lets [`user_of`] make a user of an object that no registered class made,
/// such as an entity from the session: `wrap` gives `None` for an object
/// that is not its own.
pub fn register_user_wrapper(wrap: fn(Object) -> Option<UserRef>) {
    let mut wrappers = USER_WRAPPERS
        .write()
        .unwrap_or_else(PoisonError::into_inner);
    if !wrappers.iter().any(|w| std::ptr::fn_addr_eq(*w, wrap)) {
        wrappers.push(wrap);
    }
}

/// The user a PHP value holds: an object of a registered user class, or
/// one that a registered wrapper takes.
pub fn user_of(value: &Value) -> Option<UserRef> {
    let Value::Object(object) = value else {
        return None;
    };
    [&USER_CLASSES, &USER_WRAPPERS]
        .into_iter()
        .find_map(|casts| {
            casts
                .read()
                .unwrap_or_else(PoisonError::into_inner)
                .iter()
                .find_map(|cast| cast(Arc::clone(object)))
        })
}
