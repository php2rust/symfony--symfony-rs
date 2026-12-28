//! Port of Symfony\Component\HttpKernel\Attribute\Lock.php: the controller
//! attribute that rejects concurrent requests, or has them wait.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Attribute/Lock.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};

use crate::attribute::http_methods;
use crate::exception::{PhpClass, PhpException, Throwable};

/// `#[Lock($key, $factory, $ttl, $blocking, $methods, $read)]`.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the upstream PHP class's bool properties"
)]
pub struct Lock {
    /// The attribute's class: [`Lock::CLASS`] or a subclass.
    pub class: &'static str,
    /// `string|Expression|\Closure`: the requests with the same key
    /// contend for the lock.
    pub key: Value,
    /// The name of the lock factory.
    pub factory: String,
    /// The TTL in seconds; `None` takes the one of the store.
    pub ttl: Option<f64>,
    /// Whether to wait for the lock instead of a 409.
    pub blocking: bool,
    /// The upper-cased methods to lock (empty: all), with `HEAD` after
    /// them when `GET` is one.
    pub methods: Vec<String>,
    /// Whether to acquire a read lock.
    pub read: bool,
}

impl Lock {
    /// `Symfony\Component\HttpKernel\Attribute\Lock`.
    pub const CLASS: &'static str = "Symfony\\Component\\HttpKernel\\Attribute\\Lock";

    /// `new Lock($key)`: the factory `default`, a TTL of 30 seconds.
    pub fn new(key: impl Into<Value>) -> Self {
        Self {
            class: Self::CLASS,
            key: key.into(),
            factory: "default".to_owned(),
            ttl: Some(30.0),
            blocking: false,
            methods: Vec::new(),
            read: false,
        }
    }

    /// The same attribute as an instance of a subclass.
    #[must_use]
    pub fn of_class(mut self, class: &'static str) -> Self {
        self.class = class;
        self
    }

    /// With `$factory`.
    #[must_use]
    pub fn with_factory(mut self, factory: &str) -> Self {
        factory.clone_into(&mut self.factory);
        self
    }

    /// With `$ttl`.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for a TTL that is not positive.
    pub fn with_ttl(mut self, ttl: Option<f64>) -> Result<Self, Throwable> {
        if let Some(ttl) = ttl
            && ttl <= 0.0
        {
            let ttl = Value::Float(ttl).to_php_string().unwrap_or_default();
            return Err(PhpException::new(
                PhpClass::InvalidArgumentException,
                format!(
                    "The \"$ttl\" argument of \"{}\" must be greater than 0 or null, \"{}\" given.",
                    self.class,
                    ttl.to_string_lossy()
                ),
            )
            .throwable());
        }
        self.ttl = ttl;
        Ok(self)
    }

    /// With `$blocking`.
    #[must_use]
    pub fn blocking(mut self, blocking: bool) -> Self {
        self.blocking = blocking;
        self
    }

    /// With `$methods`.
    #[must_use]
    pub fn with_methods(mut self, methods: &[&str]) -> Self {
        self.methods = http_methods(methods);
        self
    }

    /// With `$read`.
    #[must_use]
    pub fn read(mut self, read: bool) -> Self {
        self.read = read;
        self
    }

    /// As an attribute object.
    pub fn object(self) -> Value {
        Value::new_object(self)
    }

    /// The attribute in `value`, if it holds one.
    pub fn of(value: &Value) -> Option<&Self> {
        value.as_object()?.downcast_ref::<Self>()
    }
}

impl PhpObject for Lock {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        let methods = self.methods.iter().map(|m| Value::string(m.as_str()));
        properties.insert("methods", Value::Array(PhpArray::list(methods)));
        properties.insert("key", self.key.clone());
        properties.insert("factory", Value::string(self.factory.as_str()));
        properties.insert("ttl", self.ttl.map_or(Value::Null, Value::Float));
        properties.insert("blocking", Value::Bool(self.blocking));
        properties.insert("read", Value::Bool(self.read));
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(self.class) || class.eq_ignore_ascii_case(Self::CLASS)
    }
}
