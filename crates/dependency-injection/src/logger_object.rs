//! A PSR-3 logger as a PHP value: what a container holds for a `logger`
//! service, and [`logger_of`], which gives the logger back to the
//! classes that take a `LoggerInterface`.
//!
//! The object has the PSR-3 methods (`log()` and one per level), and
//! the methods a logger class adds (`clear()`, for example) through
//! [`LoggerObject::with_methods`].
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_log::{Context, ContextValue, LogLevel, LoggerInterface};

/// `Psr\Log\LoggerInterface`.
pub const LOGGER_INTERFACE: &str = "Psr\\Log\\LoggerInterface";
/// `Psr\Log\InvalidArgumentException`.
pub const INVALID_ARGUMENT_EXCEPTION: &str = "Psr\\Log\\InvalidArgumentException";

/// A logger class's own methods: `None` for a method it does not have.
pub type Methods = dyn Fn(&str, &[Value]) -> Option<Result<Value, Thrown>> + Send + Sync;

/// A PSR-3 logger as a PHP object.
#[derive(Clone)]
pub struct LoggerObject {
    class: String,
    interfaces: Vec<String>,
    logger: Arc<dyn LoggerInterface>,
    methods: Vec<String>,
    call: Option<Arc<Methods>>,
    source: Option<Arc<dyn std::any::Any + Send + Sync>>,
}

impl fmt::Debug for LoggerObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("LoggerObject").field(&self.class).finish()
    }
}

impl LoggerObject {
    /// `logger` as an object of `class`, which implements
    /// `LoggerInterface`.
    pub fn new(class: &str, logger: Arc<dyn LoggerInterface>) -> Self {
        Self {
            class: class.to_owned(),
            interfaces: Vec::new(),
            logger,
            methods: Vec::new(),
            call: None,
            source: None,
        }
    }

    /// The other interfaces the class implements.
    #[must_use]
    pub fn with_interfaces(mut self, interfaces: &[&str]) -> Self {
        self.interfaces = interfaces.iter().map(|i| (*i).to_owned()).collect();
        self
    }

    /// The class's own methods, by name, and what calls them.
    #[must_use]
    pub fn with_methods(
        mut self,
        methods: &[&str],
        call: impl Fn(&str, &[Value]) -> Option<Result<Value, Thrown>> + Send + Sync + 'static,
    ) -> Self {
        self.methods = methods.iter().map(|m| (*m).to_owned()).collect();
        self.call = Some(Arc::new(call));
        self
    }

    /// The Rust logger the object was made from, for the classes that
    /// take the logger's own type ([`logger_source_of`]).
    #[must_use]
    pub fn with_source(mut self, source: Arc<dyn std::any::Any + Send + Sync>) -> Self {
        self.source = Some(source);
        self
    }

    /// The object as a PHP value.
    pub fn into_value(self) -> Value {
        Value::new_object(self)
    }
}

/// `array $context`.
fn context_of(value: Option<&Value>) -> Context {
    let Some(Value::Array(context)) = value else {
        return Context::new();
    };
    context
        .iter()
        .map(|(key, value)| {
            let key = match key {
                Key::Int(i) => i.to_string(),
                Key::Str(s) => s.to_string_lossy().into_owned(),
            };
            (key, ContextValue::Value(value.clone()))
        })
        .collect()
}

/// `string|\Stringable $message`.
fn string_of(value: Option<&Value>) -> String {
    value
        .and_then(Value::to_php_string_or_stringable)
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// The level named `name`.
pub fn level_of(name: &str) -> Option<LogLevel> {
    LogLevel::ALL
        .into_iter()
        .find(|level| level.as_str() == name)
}

impl PhpObject for LoggerObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.class.eq_ignore_ascii_case(class)
            || LOGGER_INTERFACE.eq_ignore_ascii_case(class)
            || self
                .interfaces
                .iter()
                .any(|i| i.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        let mut methods: Vec<String> = LogLevel::ALL
            .iter()
            .map(|level| level.as_str().to_owned())
            .collect();
        methods.push("log".to_owned());
        methods.extend(self.methods.iter().cloned());
        methods
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let lower = name.to_ascii_lowercase();
        if let Some(level) = level_of(&lower) {
            self.logger.log(
                level,
                &string_of(arguments.first()),
                context_of(arguments.get(1)),
            );
            return Some(Ok(Value::Null));
        }
        if lower == "log" {
            let level = string_of(arguments.first());
            let Some(level) = level_of(&level) else {
                return Some(Err(Thrown::new(
                    INVALID_ARGUMENT_EXCEPTION,
                    format!("The log level \"{level}\" does not exist."),
                    0,
                )));
            };
            self.logger.log(
                level,
                &string_of(arguments.get(1)),
                context_of(arguments.get(2)),
            );
            return Some(Ok(Value::Null));
        }
        let call = self.call.as_ref()?;
        self.methods
            .iter()
            .find(|m| m.eq_ignore_ascii_case(name))
            .and_then(|m| call(m, arguments))
    }
}

/// The logger a PHP value holds, if it is one.
pub fn logger_of(value: &Value) -> Option<Arc<dyn LoggerInterface>> {
    let object = value.as_object()?.downcast_ref::<LoggerObject>()?;
    Some(Arc::clone(&object.logger))
}

/// The Rust logger a logger object was made from
/// ([`LoggerObject::with_source`]).
pub fn logger_source_of(value: &Value) -> Option<Arc<dyn std::any::Any + Send + Sync>> {
    let object = value.as_object()?.downcast_ref::<LoggerObject>()?;
    object.source.clone()
}

/// `Psr\Log\NullLogger`.
pub const NULL_LOGGER: &str = "Psr\\Log\\NullLogger";

/// Declares to `registry` psr/log's `NullLogger` with its constructor
/// (a logger object), and `LoggerInterface`.
pub fn register_classes(registry: &mut crate::class_metadata::ClassRegistry) {
    use crate::class_metadata::ClassMetadata;

    if registry.class(LOGGER_INTERFACE).is_none() {
        registry.add_class(ClassMetadata::interface(LOGGER_INTERFACE));
    }
    registry.add_implementation(
        ClassMetadata::class(NULL_LOGGER)
            .with_interfaces(&[LOGGER_INTERFACE])
            .with_constructor(|_| {
                Ok(LoggerObject::new(NULL_LOGGER, Arc::new(psr_log::NullLogger)).into_value())
            }),
    );
}
