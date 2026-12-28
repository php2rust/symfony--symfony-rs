//! Port of Symfony\Component\Security\Core\Authentication\Token\PreAuthenticatedToken.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authentication/Token/PreAuthenticatedToken.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::abstract_token::{ABSTRACT_TOKEN, AbstractToken, AbstractTokenSubclass};
use super::macros::token_php_object;
use super::token_interface::{TokenRef, register_token_class};
use super::username_password_token::{firewall_and_parent, serialize_with_firewall};
use crate::exception::Error;
use crate::user::UserRef;

/// `PreAuthenticatedToken::class`.
pub const PRE_AUTHENTICATED_TOKEN: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\PreAuthenticatedToken";

/// `class PreAuthenticatedToken extends AbstractToken`.
#[derive(Debug)]
pub struct PreAuthenticatedToken {
    base: AbstractToken,
    firewall_name: String,
}

impl PreAuthenticatedToken {
    /// `new PreAuthenticatedToken($user, $firewallName, $roles)`.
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

    /// `__unserialize($data)`.
    pub fn unserialize(data: &PhpArray, user: Option<UserRef>) -> Result<Self, Error> {
        let (firewall_name, parent) = firewall_and_parent(data, "PreAuthenticatedToken")?;
        let base = AbstractToken::default();
        base.unserialize_data(&parent, user)?;
        register_token_class::<Self>();
        Ok(Self {
            base,
            firewall_name,
        })
    }
}

impl AbstractTokenSubclass for PreAuthenticatedToken {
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
    PreAuthenticatedToken,
    PRE_AUTHENTICATED_TOKEN,
    [ABSTRACT_TOKEN],
    true
);
