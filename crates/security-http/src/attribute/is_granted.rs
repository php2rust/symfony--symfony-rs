//! Port of Symfony\Component\Security\Http\Attribute\IsGranted.php: checks
//! if the user has access to a controller (`#[IsGranted]` on the class or
//! the method).
//!
//! The attribute is a PHP object ([`IsGranted`] as a [`PhpObject`]), as
//! the kernel's controllers carry attributes as objects. Expressions and
//! closures (`Expression`, `\Closure`) as the attribute or the subject are
//! not ported: the attribute is a string and the subject a string, an
//! array of strings or `null`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Attribute/IsGranted.php

use std::sync::Arc;

use php_value::{PhpArray, PhpObject, Value};

/// `IsGranted::class`.
pub const IS_GRANTED: &str = "Symfony\\Component\\Security\\Http\\Attribute\\IsGranted";

/// `#[IsGranted($attribute, $subject, $message, $statusCode,
/// $exceptionCode, $methods)]`.
#[derive(Debug, Clone, PartialEq)]
pub struct IsGranted {
    /// The object's class: `IsGranted` or a subclass of it.
    pub class: String,
    /// The attribute to pass to the authorization checker.
    pub attribute: Value,
    /// The subject: the name of a controller argument, an array of them
    /// (keyed by the names the voter sees), or `null`.
    pub subject: Value,
    /// The message of the exception when access is denied.
    pub message: Option<String>,
    /// The HTTP status code when access is denied (an `HttpException`
    /// instead of an `AccessDeniedException`).
    pub status_code: Option<i64>,
    /// The code of the exception when access is denied.
    pub exception_code: Option<i64>,
    /// The HTTP methods the check applies to, upper case, with `HEAD`
    /// when `GET` is one; empty for all methods.
    pub methods: Vec<String>,
}

impl IsGranted {
    /// `new IsGranted($attribute)`.
    pub fn new(attribute: impl Into<Value>) -> Self {
        Self {
            class: IS_GRANTED.to_owned(),
            attribute: attribute.into(),
            subject: Value::Null,
            message: None,
            status_code: None,
            exception_code: None,
            methods: Vec::new(),
        }
    }

    /// With `$subject`.
    #[must_use]
    pub fn with_subject(mut self, subject: impl Into<Value>) -> Self {
        self.subject = subject.into();
        self
    }

    /// With `$message`.
    #[must_use]
    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// With `$statusCode`.
    #[must_use]
    pub const fn with_status_code(mut self, status_code: i64) -> Self {
        self.status_code = Some(status_code);
        self
    }

    /// With `$exceptionCode`.
    #[must_use]
    pub const fn with_exception_code(mut self, exception_code: i64) -> Self {
        self.exception_code = Some(exception_code);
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

    /// As a subclass of `IsGranted` (`new class(...) extends IsGranted`).
    #[must_use]
    pub fn with_class(mut self, class: impl Into<String>) -> Self {
        self.class = class.into();
        self
    }

    /// As an attribute object.
    pub fn object(self) -> Value {
        Value::Object(Arc::new(self))
    }

    /// The `IsGranted` an attribute object is, if it is one.
    pub fn of(value: &Value) -> Option<&Self> {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
    }
}

impl PhpObject for IsGranted {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        let optional_int = |value: Option<i64>| value.map_or(Value::Null, Value::Int);
        let mut properties = PhpArray::new();
        properties.insert("attribute", self.attribute.clone());
        properties.insert("subject", self.subject.clone());
        properties.insert(
            "message",
            self.message.as_deref().map_or(Value::Null, Value::from),
        );
        properties.insert("statusCode", optional_int(self.status_code));
        properties.insert("exceptionCode", optional_int(self.exception_code));
        properties.insert(
            "methods",
            Value::Array(PhpArray::list(
                self.methods.iter().map(|m| Value::from(m.as_str())),
            )),
        );
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        class == IS_GRANTED || class == self.class
    }
}
