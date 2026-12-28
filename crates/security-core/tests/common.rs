//! Helpers shared by the tests.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};
use php2rs_rustfony_security_core::authentication::token::abstract_token::{
    ABSTRACT_TOKEN, AbstractToken, AbstractTokenSubclass, call_token_method, token_methods,
};
use php2rs_rustfony_security_core::authentication::token::token_interface::TOKEN_INTERFACE;
use php2rs_rustfony_security_core::authentication::token::{
    TokenInterface, TokenRef, UsernamePasswordToken,
};
use php2rs_rustfony_security_core::user::{InMemoryUser, UserRef};

/// `new InMemoryUser($username, $password, $roles)`.
pub fn user(username: &str, password: Option<&str>, roles: &[&str]) -> UserRef {
    InMemoryUser::new(
        Some(username),
        password,
        roles.iter().map(|r| (*r).to_owned()).collect(),
        true,
    )
    .unwrap()
    .into_ref()
}

/// `new UsernamePasswordToken(new InMemoryUser($username, null, $roles),
/// 'main', $roles)`.
pub fn user_token(username: &str, token_roles: &[&str]) -> TokenRef {
    UsernamePasswordToken::new(
        user(username, None, token_roles),
        "main",
        roles(token_roles),
    )
    .unwrap()
    .into_ref()
}

/// `$token->setAuthenticationProofs($proofs)`.
pub fn proofs(token: &TokenRef, proofs: &[(&str, i64)]) {
    let mut array = PhpArray::new();
    for (method, time) in proofs {
        array.insert(*method, Value::Int(*time));
    }
    token.set_authentication_proofs(array).unwrap().unwrap();
}

/// A list of roles.
pub fn roles(roles: &[&str]) -> Vec<String> {
    roles.iter().map(|r| (*r).to_owned()).collect()
}

/// `$a === $b` for two shared objects.
pub fn same<A: ?Sized, B: ?Sized>(a: &Arc<A>, b: &Arc<B>) -> bool {
    std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b))
}

/// A test class that `extends AbstractToken` (a `ConcreteToken`).
#[derive(Debug)]
pub struct ConcreteToken {
    pub class: &'static str,
    pub parents: Vec<&'static str>,
    pub base: AbstractToken,
}

impl ConcreteToken {
    /// `new ConcreteToken($roles)`.
    pub fn new(roles: Vec<String>) -> Self {
        Self {
            class: "Symfony\\Component\\Security\\Core\\Tests\\Authentication\\Token\\ConcreteToken",
            parents: vec![ABSTRACT_TOKEN],
            base: AbstractToken::new(roles),
        }
    }

    /// The token, shared.
    pub fn into_ref(self) -> TokenRef {
        Arc::new(self)
    }
}

impl AbstractTokenSubclass for ConcreteToken {
    fn abstract_token(&self) -> &AbstractToken {
        &self.base
    }

    /// `[$this->credentials, parent::__serialize()]`.
    fn serialize_data(&self) -> PhpArray {
        PhpArray::list([
            Value::from("credentials_value"),
            Value::Array(self.base.serialize_data()),
        ])
    }
}

impl PhpObject for ConcreteToken {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        TokenInterface::serialize_data(self)
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(TokenInterface::to_string(self).into())
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.parents.iter().any(|p| p.eq_ignore_ascii_case(class))
            || TOKEN_INTERFACE.eq_ignore_ascii_case(class)
    }

    fn methods(&self) -> Vec<String> {
        token_methods(false)
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        call_token_method(self, name, arguments)
    }
}
