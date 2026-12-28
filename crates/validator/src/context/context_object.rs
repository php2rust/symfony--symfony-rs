//! Port of Symfony\Component\Validator\Context\ExecutionContext.php as a
//! PHP value: the `context` variable of the `Expression` and `When`
//! constraints, with the getters an expression can call.
//!
//! An expression runs on a copy of the context, shared by the
//! [`ContextObject`] while the expression runs; what the expression adds
//! to it (violations of `is_valid()`) is copied back afterwards
//! ([`with_context_object`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Context/ExecutionContext.php Context/ExecutionContextInterface.php

use std::sync::{Arc, Mutex, MutexGuard};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;

/// The PHP class of the context.
pub const CLASS: &str = "Symfony\\Component\\Validator\\Context\\ExecutionContext";

/// The methods an expression can call, as PHP spells them.
const METHODS: [&str; 7] = [
    "getRoot",
    "getValue",
    "getObject",
    "getGroup",
    "getClassName",
    "getPropertyName",
    "getPropertyPath",
];

/// The context as a PHP object.
#[derive(Debug)]
pub struct ContextObject {
    context: Arc<Mutex<ExecutionContext>>,
}

impl ContextObject {
    /// The shared context, locked.
    ///
    /// # Errors
    ///
    /// A `\RuntimeException` when a panic poisoned the lock.
    pub fn lock(&self) -> Result<MutexGuard<'_, ExecutionContext>, Error> {
        lock(&self.context)
    }
}

fn lock(context: &Mutex<ExecutionContext>) -> Result<MutexGuard<'_, ExecutionContext>, Error> {
    context.lock().map_err(|_| {
        Error::new(
            crate::exception::Class::Runtime,
            "The execution context is not usable after a panic.",
        )
    })
}

fn optional(text: Option<&str>) -> Value {
    text.map_or(Value::Null, Value::from)
}

impl PhpObject for ContextObject {
    fn class(&self) -> &str {
        CLASS
    }

    /// `(array) $context`: its properties are private.
    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(CLASS)
            || class.eq_ignore_ascii_case(
                "Symfony\\Component\\Validator\\Context\\ExecutionContextInterface",
            )
    }

    fn methods(&self) -> Vec<String> {
        METHODS.iter().map(|method| (*method).to_owned()).collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let method = METHODS
            .iter()
            .find(|method| method.eq_ignore_ascii_case(name))?;
        let context = match self.lock() {
            Ok(context) => context,
            Err(error) => return Some(Err(error.to_thrown())),
        };
        let value = match *method {
            "getRoot" => Ok(context.get_root().clone()),
            "getValue" => context.get_value(),
            "getObject" => Ok(context
                .get_object()
                .map_or(Value::Null, |object| Value::Object(object.clone()))),
            "getGroup" => Ok(optional(context.get_group())),
            "getClassName" => Ok(optional(context.get_class_name())),
            "getPropertyName" => Ok(optional(context.get_property_name())),
            _ => {
                let sub_path = match arguments.first() {
                    Some(Value::String(path)) => {
                        String::from_utf8_lossy(path.as_bytes()).into_owned()
                    }
                    _ => String::new(),
                };
                Ok(Value::from(context.get_property_path(&sub_path).as_str()))
            }
        };
        Some(value.map_err(|error| error.to_thrown()))
    }
}

/// Runs `run` with `context` as a [`ContextObject`] value, then makes
/// `context` what the expression left in the shared copy.
///
/// # Errors
///
/// What `run` returns, or a poisoned lock.
pub fn with_context_object<T>(
    context: &mut ExecutionContext,
    run: impl FnOnce(Value) -> Result<T, Error>,
) -> Result<T, Error> {
    let shared = Arc::new(Mutex::new(context.clone()));
    let result = run(Value::new_object(ContextObject {
        context: shared.clone(),
    }));
    *context = lock(&shared)?.clone();
    result
}
