//! Port of Symfony\Component\Security\Core\Authentication\Token\SwitchUserToken.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authentication/Token/SwitchUserToken.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::abstract_token::{ABSTRACT_TOKEN, AbstractToken, AbstractTokenSubclass};
use super::macros::token_php_object;
use super::token_interface::{TokenRef, register_token_class, token_of, token_value};
use super::username_password_token::{
    USERNAME_PASSWORD_TOKEN, firewall_and_parent, serialize_with_firewall,
};
use crate::exception::Error;
use crate::user::UserRef;

/// `SwitchUserToken::class`.
pub const SWITCH_USER_TOKEN: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\SwitchUserToken";

/// `class SwitchUserToken extends UsernamePasswordToken`.
#[derive(Debug)]
pub struct SwitchUserToken {
    base: AbstractToken,
    firewall_name: String,
    original_token: TokenRef,
    originated_from_uri: Option<String>,
}

impl SwitchUserToken {
    /// `new SwitchUserToken($user, $firewallName, $roles, $originalToken,
    /// $originatedFromUri)`.
    pub fn new(
        user: UserRef,
        firewall_name: &str,
        roles: Vec<String>,
        original_token: TokenRef,
        originated_from_uri: Option<&str>,
    ) -> Result<Self, Error> {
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
            original_token,
            originated_from_uri: originated_from_uri.map(str::to_owned),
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

    /// `getOriginalToken()`.
    pub fn get_original_token(&self) -> &TokenRef {
        &self.original_token
    }

    /// `__unserialize($data)`: `[$originalToken, $originatedFromUri,
    /// $parentData]` (or `[$originalToken, $parentData]` from version 5.1
    /// or lower).
    pub fn unserialize(data: &PhpArray) -> Result<Self, Error> {
        let item = |index: i64| data.get(&index.into()).cloned().unwrap_or_default();
        if let Value::Object(object) = item(1)
            && object.is_stringable()
        {
            return Err(Error::php(
                "BadMethodCallException",
                format!("Cannot unserialize {SWITCH_USER_TOKEN}"),
            ));
        }

        let (original, uri, parent) = if data.len() < 3 {
            (item(0), Value::Null, item(1))
        } else {
            (item(0), item(1), item(2))
        };
        let original_token = token_of(&original).ok_or_else(|| {
            Error::php(
                "TypeError",
                format!(
                    "Cannot assign {} to property {SWITCH_USER_TOKEN}::$originalToken of type Symfony\\Component\\Security\\Core\\Authentication\\Token\\TokenInterface",
                    original.debug_type()
                ),
            )
        })?;
        let parent = match parent {
            Value::Array(parent) => parent,
            _ => PhpArray::new(),
        };
        let (firewall_name, grand_parent) = firewall_and_parent(&parent, "UsernamePasswordToken")?;
        let base = AbstractToken::default();
        base.unserialize_data(&grand_parent, crate::php::parent_user(&grand_parent))?;
        register_token_class::<Self>();
        Ok(Self {
            base,
            firewall_name,
            original_token,
            originated_from_uri: match uri {
                Value::String(uri) => Some(uri.to_string_lossy().into_owned()),
                _ => None,
            },
        })
    }

    /// `getOriginatedFromUri()`.
    pub fn get_originated_from_uri(&self) -> Option<&str> {
        self.originated_from_uri.as_deref()
    }
}

impl AbstractTokenSubclass for SwitchUserToken {
    fn abstract_token(&self) -> &AbstractToken {
        &self.base
    }

    /// `[$originalToken, $originatedFromUri, parent::__serialize()]`.
    fn serialize_data(&self) -> PhpArray {
        PhpArray::list([
            token_value(&self.original_token),
            self.originated_from_uri
                .as_deref()
                .map_or(Value::Null, Value::from),
            Value::Array(serialize_with_firewall(
                Value::Null,
                &self.firewall_name,
                &self.base,
            )),
        ])
    }

    fn firewall_name(&self) -> Option<String> {
        Some(self.firewall_name.clone())
    }
}

token_php_object!(
    SwitchUserToken,
    SWITCH_USER_TOKEN,
    [USERNAME_PASSWORD_TOKEN, ABSTRACT_TOKEN],
    true
);
