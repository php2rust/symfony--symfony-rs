//! Port of Symfony\Component\Security\Core\Authentication\Token\RememberMeToken.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authentication/Token/RememberMeToken.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::abstract_token::{ABSTRACT_TOKEN, AbstractToken, AbstractTokenSubclass};
use super::macros::token_php_object;
use super::token_interface::{TokenRef, register_token_class};
use super::username_password_token::{firewall_and_parent, serialize_with_firewall};
use crate::exception::{Class, Error};
use crate::user::UserRef;

/// `RememberMeToken::class`.
pub const REMEMBER_ME_TOKEN: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\RememberMeToken";

/// `class RememberMeToken extends AbstractToken`.
#[derive(Debug)]
pub struct RememberMeToken {
    base: AbstractToken,
    firewall_name: String,
}

impl RememberMeToken {
    /// `new RememberMeToken($user, $firewallName)`.
    pub fn new(user: UserRef, firewall_name: &str) -> Result<Self, Error> {
        let base = AbstractToken::new(user.get_roles());

        // `!$firewallName`: '' and '0' are empty
        if firewall_name.is_empty() || firewall_name == "0" {
            return Err(Error::new(
                Class::InvalidArgument,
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
        let (firewall_name, parent) = firewall_and_parent(data, "RememberMeToken")?;
        let base = AbstractToken::default();
        base.unserialize_data(&parent, user)?;
        register_token_class::<Self>();
        Ok(Self {
            base,
            firewall_name,
        })
    }
}

impl AbstractTokenSubclass for RememberMeToken {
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

token_php_object!(RememberMeToken, REMEMBER_ME_TOKEN, [ABSTRACT_TOKEN], true);
