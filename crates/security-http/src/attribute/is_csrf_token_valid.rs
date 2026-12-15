//! Port of Symfony\Component\Security\Http\Attribute\IsCsrfTokenValid.php:
//! checks the CSRF token of the request before a controller runs.
//!
//! The attribute is a PHP object ([`IsCsrfTokenValid`] as a
//! [`PhpObject`]), as the kernel's controllers carry attributes as
//! objects. Its id is a string, an `Expression` object or a `\Closure`
//! object.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Attribute/IsCsrfTokenValid.php

use std::sync::Arc;

use php_value::{PhpArray, PhpObject, Value};

/// `IsCsrfTokenValid::class`.
pub const IS_CSRF_TOKEN_VALID: &str =
    "Symfony\\Component\\Security\\Http\\Attribute\\IsCsrfTokenValid";

/// `#[IsCsrfTokenValid($id, $tokenKey, $methods, $tokenSource)]`.
#[derive(Debug, Clone)]
pub struct IsCsrfTokenValid {
    /// The id, or an `Expression` or a `\Closure` evaluated to the id,
    /// used when generating the token.
    pub id: Value,
    /// The key of the request that contains the actual token value that
    /// should be validated.
    pub token_key: String,
    /// The HTTP methods that can be used to validate the token, upper
    /// case, with `HEAD` when `GET` is one; empty for all methods.
    pub methods: Vec<String>,
    /// The sources to read the token key from (`SOURCE_*` bits).
    pub token_source: i64,
}

impl IsCsrfTokenValid {
    /// `IsCsrfTokenValid::SOURCE_PAYLOAD`.
    pub const SOURCE_PAYLOAD: i64 = 0b0001;
    /// `IsCsrfTokenValid::SOURCE_QUERY`.
    pub const SOURCE_QUERY: i64 = 0b0010;
    /// `IsCsrfTokenValid::SOURCE_HEADER`.
    pub const SOURCE_HEADER: i64 = 0b0100;

    /// `new IsCsrfTokenValid($id)`.
    pub fn new(id: impl Into<Value>) -> Self {
        Self {
            id: id.into(),
            token_key: "_token".to_owned(),
            methods: Vec::new(),
            token_source: Self::SOURCE_PAYLOAD,
        }
    }

    /// With `$tokenKey`.
    #[must_use]
    pub fn with_token_key(mut self, token_key: impl Into<String>) -> Self {
        self.token_key = token_key.into();
        self
    }

    /// With `$methods`: upper-cased, and `HEAD` added when `GET` is one.
    #[must_use]
    pub fn with_methods<S: AsRef<str>>(mut self, methods: impl IntoIterator<Item = S>) -> Self {
        let mut methods: Vec<String> = methods
            .into_iter()
            .map(|method| method.as_ref().to_ascii_uppercase())
            .collect();
        if methods.iter().any(|method| method == "GET") {
            methods.push("HEAD".to_owned());
        }
        self.methods = methods;
        self
    }

    /// With `$tokenSource`.
    #[must_use]
    pub const fn with_token_source(mut self, token_source: i64) -> Self {
        self.token_source = token_source;
        self
    }

    /// As an attribute object.
    pub fn object(self) -> Value {
        Value::Object(Arc::new(self))
    }

    /// The `IsCsrfTokenValid` an attribute object is, if it is one.
    pub fn of(value: &Value) -> Option<&Self> {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
    }
}

impl PhpObject for IsCsrfTokenValid {
    fn class(&self) -> &str {
        IS_CSRF_TOKEN_VALID
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("id", self.id.clone());
        properties.insert("tokenKey", Value::from(self.token_key.as_str()));
        properties.insert(
            "methods",
            Value::Array(PhpArray::list(
                self.methods.iter().map(|m| Value::from(m.as_str())),
            )),
        );
        properties.insert("tokenSource", Value::Int(self.token_source));
        properties
    }
}
