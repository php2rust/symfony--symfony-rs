//! Port of Symfony\Component\Security\Core\Authentication\Token\NullToken.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authentication/Token/NullToken.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};

use super::abstract_token::{call_token_method, token_methods};
use super::token_interface::{TOKEN_INTERFACE, TokenInterface, TokenRef, register_token_class};
use crate::exception::Error;
use crate::user::UserRef;

/// `NullToken::class`.
pub const NULL_TOKEN: &str = "Symfony\\Component\\Security\\Core\\Authentication\\Token\\NullToken";

/// `class NullToken`.
#[derive(Debug, Default, Clone, Copy)]
pub struct NullToken;

impl NullToken {
    /// `new NullToken()`, shared.
    pub fn new_ref() -> TokenRef {
        register_token_class::<Self>();
        Arc::new(Self)
    }
}

impl TokenInterface for NullToken {
    fn to_string(&self) -> String {
        String::new()
    }

    fn get_user_identifier(&self) -> String {
        String::new()
    }

    fn get_role_names(&self) -> Vec<String> {
        Vec::new()
    }

    fn get_user(&self) -> Option<UserRef> {
        None
    }

    fn set_user(&self, _user: UserRef) -> Result<(), Error> {
        Err(Error::php(
            "BadMethodCallException",
            "Cannot set user on a NullToken.",
        ))
    }

    fn get_attributes(&self) -> PhpArray {
        PhpArray::new()
    }

    fn set_attributes(&self, _attributes: PhpArray) -> Result<(), Error> {
        Err(Error::php(
            "BadMethodCallException",
            "Cannot set attributes of NullToken.",
        ))
    }

    fn has_attribute(&self, _name: &str) -> bool {
        false
    }

    fn get_attribute(&self, _name: &str) -> Result<Value, Error> {
        Ok(Value::Null)
    }

    fn set_attribute(&self, _name: &str, _value: Value) -> Result<(), Error> {
        Err(Error::php(
            "BadMethodCallException",
            "Cannot add attribute to NullToken.",
        ))
    }

    fn get_authentication_proofs(&self) -> Option<PhpArray> {
        Some(PhpArray::new())
    }

    fn set_authentication_proofs(&self, _proofs: PhpArray) -> Option<Result<(), Error>> {
        Some(Err(Error::php(
            "BadMethodCallException",
            "Cannot record authentication proofs on a NullToken.",
        )))
    }

    fn serialize_data(&self) -> PhpArray {
        PhpArray::new()
    }
}

impl PhpObject for NullToken {
    fn class(&self) -> &'static str {
        NULL_TOKEN
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(""))
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        TOKEN_INTERFACE.eq_ignore_ascii_case(class) || "Stringable".eq_ignore_ascii_case(class)
    }

    fn methods(&self) -> Vec<String> {
        token_methods(false)
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        call_token_method(self, name, arguments)
    }
}
