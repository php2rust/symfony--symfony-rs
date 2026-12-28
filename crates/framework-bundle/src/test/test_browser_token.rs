//! Port of Symfony\Bundle\FrameworkBundle\Test\TestBrowserToken.php: the
//! token `KernelBrowser::loginUser()` stores, a very limited token for
//! tests.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Test/TestBrowserToken.php

use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::serialize::Classes;
use php2rs_compatibility_tools::value::{
    Key, Object, PhpArray, PhpObject, PhpString, Thrown, Value,
};
use symfony_security_core::Error;
use symfony_security_core::authentication::token::abstract_token::{
    ABSTRACT_TOKEN, AbstractToken, AbstractTokenSubclass, call_token_method, token_methods,
};
use symfony_security_core::authentication::token::token_interface::{
    TOKEN_INTERFACE, TokenInterface, TokenRef, register_token_class,
};
use symfony_security_core::user::UserRef;

/// `TestBrowserToken::class`.
pub const TEST_BROWSER_TOKEN: &str = "Symfony\\Bundle\\FrameworkBundle\\Test\\TestBrowserToken";

/// `class TestBrowserToken extends AbstractToken`.
#[derive(Debug)]
pub struct TestBrowserToken {
    base: AbstractToken,
    firewall_name: String,
}

impl TestBrowserToken {
    /// `new TestBrowserToken($roles, $user, $firewallName)`.
    pub fn new(roles: Vec<String>, user: Option<UserRef>, firewall_name: &str) -> Self {
        let base = AbstractToken::new(roles);

        if let Some(user) = user {
            base.set_user(user);
        }

        register();
        Self {
            base,
            firewall_name: firewall_name.to_owned(),
        }
    }

    /// The token, shared.
    pub fn into_ref(self) -> TokenRef {
        Arc::new(self)
    }

    /// `getFirewallName()`.
    pub fn get_firewall_name(&self) -> &str {
        &self.firewall_name
    }

    /// `getCredentials()`.
    #[expect(clippy::unused_self, reason = "an upstream instance method")]
    pub fn get_credentials(&self) -> Value {
        Value::Null
    }

    /// `__unserialize($data)`: `[$firewallName, $parentData]`, the user
    /// unserialized by the caller.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException` when `$data[0]` is a `\Stringable`.
    pub fn unserialize(data: &PhpArray, user: Option<UserRef>) -> Result<Self, Error> {
        let firewall = data.get(&Key::Int(0)).cloned().unwrap_or_default();
        if let Value::Object(object) = &firewall
            && object.is_stringable()
        {
            return Err(Error::php(
                "BadMethodCallException",
                format!("Cannot unserialize {TEST_BROWSER_TOKEN}"),
            ));
        }
        let firewall_name = php2rs_compatibility_tools::value::ops::to_string(&firewall)
            .map_or_else(|_| String::new(), |f| f.to_string_lossy().into_owned());
        let parent = match data.get(&Key::Int(1)) {
            Some(Value::Array(parent)) => parent.clone(),
            _ => PhpArray::new(),
        };
        let base = AbstractToken::default();
        base.unserialize_data(&parent, user)?;
        register();
        Ok(Self {
            base,
            firewall_name,
        })
    }
}

impl AbstractTokenSubclass for TestBrowserToken {
    fn abstract_token(&self) -> &AbstractToken {
        &self.base
    }

    fn serialize_data(&self) -> PhpArray {
        PhpArray::list([
            Value::from(self.firewall_name.as_str()),
            Value::Array(self.base.serialize_data()),
        ])
    }

    fn firewall_name(&self) -> Option<String> {
        Some(self.firewall_name.clone())
    }
}

impl PhpObject for TestBrowserToken {
    fn class(&self) -> &str {
        TEST_BROWSER_TOKEN
    }

    fn properties(&self) -> PhpArray {
        TokenInterface::serialize_data(self)
    }

    fn magic_serialize(&self) -> Option<PhpArray> {
        Some(TokenInterface::serialize_data(self))
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(TokenInterface::to_string(self).into())
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [ABSTRACT_TOKEN, TOKEN_INTERFACE, "Stringable"]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        let mut methods = token_methods(true);
        methods.push("getCredentials".to_owned());
        methods
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("getCredentials") {
            return Some(Ok(self.get_credentials()));
        }
        call_token_method(self, name, arguments)
    }
}

/// Lets `token_of()` find these tokens, the security-core `unserialize()`
/// create them, and `SecurityTokenValueResolver` take the class.
fn register() {
    static ONCE: Once = Once::new();
    register_token_class::<TestBrowserToken>();
    ONCE.call_once(|| {
        symfony_security_http::controller::security_token_value_resolver::register_token_type(
            TEST_BROWSER_TOKEN,
        );
        symfony_security_core::php::register_classes(allow_class);
    });
}

/// Adds `TestBrowserToken` to an `unserialize()` class table.
fn allow_class(classes: &mut Classes) {
    classes.allow_with_try(
        TEST_BROWSER_TOKEN,
        Arc::new(|data: PhpArray| {
            let parent = match data.get(&Key::Int(1)) {
                Some(Value::Array(parent)) => parent.clone(),
                _ => PhpArray::new(),
            };
            let user = symfony_security_core::php::parent_user(&parent);
            TestBrowserToken::unserialize(&data, user)
                .map(|token| token.into_ref() as Object)
                .map_err(|e| e.to_thrown())
        }),
    );
}
