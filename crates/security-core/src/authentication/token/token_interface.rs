//! Port of Symfony\Component\Security\Core\Authentication\Token\TokenInterface.php
//! and `OfflineTokenInterface`.
//!
//! A token is a PHP object ([`PhpObject`]). [`token_of`] gives back the
//! token of an object that one of this crate's token classes, or a class
//! given to [`register_token_class`], made, and an [`ObjectToken`] for an
//! object of an application's own token class.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authentication/Token/TokenInterface.php Authentication/Token/OfflineTokenInterface.php

use std::any::Any;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Value};

use super::object_token::ObjectToken;
use crate::exception::Error;
use crate::user::UserRef;

/// `TokenInterface::class`.
pub const TOKEN_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\TokenInterface";
/// `OfflineTokenInterface::class`.
pub const OFFLINE_TOKEN_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\OfflineTokenInterface";

/// A token, shared as PHP shares objects.
pub type TokenRef = Arc<dyn TokenInterface>;

/// `interface TokenInterface`.
pub trait TokenInterface: PhpObject {
    /// The PHP object that this token stands for, when it is not the token
    /// itself: `$tokenStorage->getToken()` gives the object that the
    /// application has, and not a copy.
    fn object(&self) -> Option<Object> {
        None
    }

    /// `__toString()`.
    fn to_string(&self) -> String;

    /// `getUserIdentifier()`.
    fn get_user_identifier(&self) -> String;

    /// `getRoleNames()`.
    fn get_role_names(&self) -> Vec<String>;

    /// `getUser()`.
    fn get_user(&self) -> Option<UserRef>;

    /// `setUser($user)`.
    fn set_user(&self, user: UserRef) -> Result<(), Error>;

    /// `getAttributes()`.
    fn get_attributes(&self) -> PhpArray;

    /// `setAttributes($attributes)`.
    fn set_attributes(&self, attributes: PhpArray) -> Result<(), Error>;

    /// `hasAttribute($name)`.
    fn has_attribute(&self, name: &str) -> bool;

    /// `getAttribute($name)`.
    fn get_attribute(&self, name: &str) -> Result<Value, Error>;

    /// `setAttribute($name, $value)`.
    fn set_attribute(&self, name: &str, value: Value) -> Result<(), Error>;

    /// `getAuthenticationProofs()`: the authentication methods the user
    /// proved, as
    /// [`authentication_method`](crate::authentication::authentication_method)
    /// values mapped to the Unix timestamp of the last proof of each.
    /// `None` is a token whose class does not have the method; that is
    /// deprecated since Symfony 8.2.
    fn get_authentication_proofs(&self) -> Option<PhpArray> {
        None
    }

    /// `setAuthenticationProofs($proofs)`. `None` is a token whose class
    /// does not have the method.
    fn set_authentication_proofs(&self, proofs: PhpArray) -> Option<Result<(), Error>> {
        let _ = proofs;
        None
    }

    /// `__serialize()`.
    fn serialize_data(&self) -> PhpArray;

    /// `getFirewallName()` of a token class that has one.
    fn firewall_name(&self) -> Option<String> {
        None
    }
}

/// `$token instanceof $class`, for the token's class, its parents and
/// interfaces.
pub fn is_instance_of(token: &dyn TokenInterface, class: &str) -> bool {
    let class = class.trim_start_matches('\\');
    token.class().eq_ignore_ascii_case(class) || token.instance_of(class)
}

/// The token as a PHP value.
pub fn token_value(token: &TokenRef) -> Value {
    Value::Object(
        token
            .object()
            .unwrap_or_else(|| Arc::clone(token) as Object),
    )
}

/// Gives back the token an object holds, when its class is registered.
type TokenCast = fn(Object) -> Option<TokenRef>;

static TOKEN_CLASSES: LazyLock<RwLock<Vec<TokenCast>>> = LazyLock::new(|| RwLock::new(Vec::new()));

/// Lets [`token_of`] find tokens of the class `T`.
pub fn register_token_class<T: TokenInterface>() {
    fn cast<T: TokenInterface>(object: Object) -> Option<TokenRef> {
        let any: Arc<dyn Any + Send + Sync> = object;
        any.downcast::<T>().ok().map(|token| token as TokenRef)
    }
    let mut classes = TOKEN_CLASSES
        .write()
        .unwrap_or_else(PoisonError::into_inner);
    let cast: TokenCast = cast::<T>;
    if !classes.iter().any(|c| std::ptr::fn_addr_eq(*c, cast)) {
        classes.push(cast);
    }
}

/// The token a PHP value holds: an object of a registered token class, or
/// of an application's class that implements `TokenInterface`.
pub fn token_of(value: &Value) -> Option<TokenRef> {
    let Value::Object(object) = value else {
        return None;
    };
    let known = TOKEN_CLASSES
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find_map(|cast| cast(Arc::clone(object)));
    known.or_else(|| ObjectToken::of(object).map(|token| token as TokenRef))
}
