//! CSRF tokens and token managers as PHP values: form options and
//! templates keep these objects (the `csrf_token_manager` option, the
//! cause of a CSRF form error).
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php_value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};

use crate::csrf_token::CsrfToken;
use crate::csrf_token_manager_interface::{CsrfTokenManagerInterface, CsrfTokenManagerRef};
use crate::exception::Error;

/// `CsrfToken::class`.
pub const CSRF_TOKEN: &str = "Symfony\\Component\\Security\\Csrf\\CsrfToken";

/// `CsrfTokenManagerInterface::class`.
pub const CSRF_TOKEN_MANAGER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Csrf\\CsrfTokenManagerInterface";

/// The name PHP gives the private property `name` of `CsrfToken` in an
/// array cast.
fn private_property(name: &str) -> Vec<u8> {
    [b"\0", CSRF_TOKEN.as_bytes(), b"\0", name.as_bytes()].concat()
}

/// `$error` as a PHP exception.
fn thrown(error: &Error) -> Thrown {
    Thrown::new(error.class_name(), error.message(), 0)
}

/// The string argument `n` of a method.
fn string_argument(arguments: &[Value], n: usize) -> Result<String, Thrown> {
    match arguments.get(n) {
        Some(Value::String(value)) => Ok(value.to_string_lossy().into_owned()),
        _ => Err(Thrown::new(
            "TypeError",
            format!("Argument #{} ($tokenId) must be of type string", n + 1),
            0,
        )),
    }
}

impl PhpObject for CsrfToken {
    fn class(&self) -> &str {
        CSRF_TOKEN
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            Key::from(PhpString::from(private_property("id"))),
            Value::from(self.get_id()),
        );
        properties.insert(
            Key::from(PhpString::from(private_property("value"))),
            Value::from(self.get_value()),
        );
        properties
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.get_value()))
    }

    fn is_stringable(&self) -> bool {
        true
    }

    fn methods(&self) -> Vec<String> {
        ["getId", "getValue", "__toString"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let _ = arguments;
        let value = match name.to_ascii_lowercase().as_str() {
            "getid" => self.get_id(),
            "getvalue" | "__tostring" => self.get_value(),
            _ => return None,
        };
        Some(Ok(Value::from(value)))
    }
}

/// `$token` as a PHP value.
pub fn token_value(token: CsrfToken) -> Value {
    Value::new_object(token)
}

/// The token a PHP value holds ([`token_value`]).
pub fn token_of(value: &Value) -> Option<CsrfToken> {
    value.as_object()?.downcast_ref::<CsrfToken>().cloned()
}

/// A CSRF token manager as a PHP object.
pub struct CsrfTokenManagerObject(CsrfTokenManagerRef);

impl fmt::Debug for CsrfTokenManagerObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("CsrfTokenManagerObject")
            .field(&self.0)
            .finish()
    }
}

/// `$manager` as a PHP value. Two values made from one call are the same
/// object (`===`); two calls make two objects.
pub fn token_manager_value(manager: CsrfTokenManagerRef) -> Value {
    Value::new_object(CsrfTokenManagerObject(manager))
}

/// The token manager a PHP value holds ([`token_manager_value`]).
pub fn token_manager_of(value: &Value) -> Option<CsrfTokenManagerRef> {
    let object = value
        .as_object()?
        .downcast_ref::<CsrfTokenManagerObject>()?;
    Some(Arc::clone(&object.0))
}

impl PhpObject for CsrfTokenManagerObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(CSRF_TOKEN_MANAGER_INTERFACE)
            || class.eq_ignore_ascii_case(self.class())
    }

    fn methods(&self) -> Vec<String> {
        ["getToken", "refreshToken", "removeToken", "isTokenValid"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let manager: &dyn CsrfTokenManagerInterface = &*self.0;
        let result = match name.to_ascii_lowercase().as_str() {
            "gettoken" => string_argument(arguments, 0).and_then(|id| {
                manager
                    .get_token(&id)
                    .map(token_value)
                    .map_err(|e| thrown(&e))
            }),
            "refreshtoken" => string_argument(arguments, 0).and_then(|id| {
                manager
                    .refresh_token(&id)
                    .map(token_value)
                    .map_err(|e| thrown(&e))
            }),
            "removetoken" => string_argument(arguments, 0).and_then(|id| {
                manager
                    .remove_token(&id)
                    .map(|value| value.map_or(Value::Null, Value::from))
                    .map_err(|e| thrown(&e))
            }),
            "istokenvalid" => match arguments.first().and_then(token_of) {
                Some(token) => manager
                    .is_token_valid(&token)
                    .map(Value::Bool)
                    .map_err(|e| thrown(&e)),
                None => Err(Thrown::new(
                    "TypeError",
                    format!(
                        "{}::isTokenValid(): Argument #1 ($token) must be of type {CSRF_TOKEN}",
                        self.class()
                    ),
                    0,
                )),
            },
            _ => return None,
        };
        Some(result)
    }
}
