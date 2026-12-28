//! Port of Symfony\Component\Security\Core\Authentication\Token\UsernamePasswordToken.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authentication/Token/UsernamePasswordToken.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::abstract_token::{ABSTRACT_TOKEN, AbstractToken, AbstractTokenSubclass};
use super::macros::token_php_object;
use super::token_interface::{TokenRef, register_token_class};
use crate::exception::Error;
use crate::user::UserRef;

/// `UsernamePasswordToken::class`.
pub const USERNAME_PASSWORD_TOKEN: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\UsernamePasswordToken";

/// `class UsernamePasswordToken extends AbstractToken`.
#[derive(Debug)]
pub struct UsernamePasswordToken {
    base: AbstractToken,
    firewall_name: String,
}

impl UsernamePasswordToken {
    /// `new UsernamePasswordToken($user, $firewallName, $roles)`.
    pub fn new(user: UserRef, firewall_name: &str, roles: Vec<String>) -> Result<Self, Error> {
        let base = AbstractToken::new(roles);

        if firewall_name.is_empty() {
            return Err(Error::php(
                "InvalidArgumentException",
                "$firewallName must not be empty.",
            ));
        }

        base.set_user(user);
        register_token_class::<Self>();
        Ok(Self {
            base,
            firewall_name: firewall_name.to_owned(),
        })
    }

    /// The token, shared.
    pub fn into_ref(self) -> TokenRef {
        Arc::new(self)
    }

    /// `getFirewallName()`.
    pub fn get_firewall_name(&self) -> &str {
        &self.firewall_name
    }

    /// `__unserialize($data)`: `[null, $firewallName, $parentData]`, the
    /// user unserialized by the caller.
    pub fn unserialize(data: &PhpArray, user: Option<UserRef>) -> Result<Self, Error> {
        let (firewall_name, parent) = firewall_and_parent(data, "UsernamePasswordToken")?;
        let base = AbstractToken::default();
        base.unserialize_data(&parent, user)?;
        register_token_class::<Self>();
        Ok(Self {
            base,
            firewall_name,
        })
    }
}

/// `[, $this->firewallName, $parentData] = $data` with the
/// `\Stringable` check of the `__unserialize()` methods.
pub(crate) fn firewall_and_parent(
    data: &PhpArray,
    class: &str,
) -> Result<(String, PhpArray), Error> {
    let firewall = data.get(&1.into()).cloned().unwrap_or_default();
    if let Value::Object(object) = &firewall
        && object.is_stringable()
    {
        return Err(Error::php(
            "BadMethodCallException",
            format!(
                "Cannot unserialize Symfony\\Component\\Security\\Core\\Authentication\\Token\\{class}"
            ),
        ));
    }
    let parent = match data.get(&2.into()) {
        Some(Value::Array(parent)) => parent.clone(),
        _ => PhpArray::new(),
    };
    let firewall = match firewall {
        Value::String(name) => name.to_string_lossy().into_owned(),
        _ => String::new(),
    };
    Ok((firewall, parent))
}

/// `[null, $firewallName, parent::__serialize()]`.
pub(crate) fn serialize_with_firewall(
    first: Value,
    firewall: &str,
    base: &AbstractToken,
) -> PhpArray {
    PhpArray::list([
        first,
        Value::from(firewall),
        Value::Array(base.serialize_data()),
    ])
}

impl AbstractTokenSubclass for UsernamePasswordToken {
    fn abstract_token(&self) -> &AbstractToken {
        &self.base
    }

    fn serialize_data(&self) -> PhpArray {
        serialize_with_firewall(Value::Null, &self.firewall_name, &self.base)
    }

    fn firewall_name(&self) -> Option<String> {
        Some(self.firewall_name.clone())
    }
}

token_php_object!(
    UsernamePasswordToken,
    USERNAME_PASSWORD_TOKEN,
    [ABSTRACT_TOKEN],
    true
);
