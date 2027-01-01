//! Port of Symfony\Component\Validator\Context\ExecutionContext.php as a
//! PHP value: the `context` variable of the `Expression` and `When`
//! constraints, with the methods an expression or the PHP-style validator of an application can
//! call.
//!
//! Such code runs on a copy of the context, shared by the
//! [`ContextObject`] while the code runs; what it adds to the context (violations of `is_valid()`) is copied back afterwards
//! ([`with_context_object`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Context/ExecutionContext.php Context/ExecutionContextInterface.php

use std::sync::{Arc, Mutex, MutexGuard};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

use crate::constraint_violation::Message;
use crate::constraint_violation_list::ListObject;
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;
use crate::validator::validator_object::SharedValidatorObject;
use crate::violation::violation_builder_object::ViolationBuilderObject;

/// The PHP class of the context.
pub const CLASS: &str = "Symfony\\Component\\Validator\\Context\\ExecutionContext";

/// The methods that can be called, as PHP spells them.
const METHODS: [&str; 11] = [
    "addViolation",
    "buildViolation",
    "getViolations",
    "getValidator",
    "getRoot",
    "getValue",
    "getObject",
    "getGroup",
    "getClassName",
    "getPropertyName",
    "getPropertyPath",
];

/// A context that PHP objects share.
pub(crate) type SharedContext = Arc<Mutex<ExecutionContext>>;

/// The context as a PHP object.
#[derive(Debug)]
pub struct ContextObject(pub(crate) SharedContext);

impl ContextObject {
    /// The shared context, locked.
    ///
    /// # Errors
    ///
    /// A `\RuntimeException` when a panic poisoned the lock.
    pub fn lock(&self) -> Result<MutexGuard<'_, ExecutionContext>, Error> {
        lock(&self.0)
    }

    /// The context that a value holds.
    pub(crate) fn of(value: &Value) -> Option<SharedContext> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(Arc::clone(&object.0))
    }

    fn call(&self, method: &str, arguments: &[Value]) -> Result<Value, Error> {
        let first = arguments.first().cloned().unwrap_or_default();
        let parameters = || {
            let given = arguments.get(1).and_then(Value::as_array);
            given.cloned().unwrap_or_default()
        };
        if method == "buildViolation" {
            let message = Message::from_value(first)?;
            return Ok(ViolationBuilderObject::value(
                Arc::clone(&self.0),
                message,
                parameters(),
            ));
        }
        let mut context = self.lock()?;
        Ok(match method {
            "addViolation" => {
                context.add_violation(Message::from_value(first)?, parameters())?;
                Value::Null
            }
            "getViolations" => ListObject::value(context.get_violations().clone()),
            "getValidator" => SharedValidatorObject::value(context.get_validator()),
            "getRoot" => context.get_root().clone(),
            "getValue" => context.get_value()?,
            "getObject" => context
                .get_object()
                .cloned()
                .map_or(Value::Null, Value::Object),
            "getGroup" => optional(context.get_group()),
            "getClassName" => optional(context.get_class_name()),
            "getPropertyName" => optional(context.get_property_name()),
            _ => context.get_property_path(&text(&first)).into(),
        })
    }
}

/// The text of a `string` argument; empty for `null`.
pub(crate) fn text(value: &Value) -> String {
    let text = value.to_php_string().unwrap_or_default();
    text.to_string_lossy().into_owned()
}

pub(crate) fn lock(
    context: &Mutex<ExecutionContext>,
) -> Result<MutexGuard<'_, ExecutionContext>, Error> {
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
        let result = self.call(method, arguments);
        Some(result.map_err(|error| error.to_thrown()))
    }
}

/// Runs `run` with `context` as a [`ContextObject`] value, then makes
/// `context` what the code left in the shared copy.
///
/// # Errors
///
/// What `run` returns, or a poisoned lock.
pub fn with_context_object<T>(
    context: &mut ExecutionContext,
    run: impl FnOnce(Value) -> Result<T, Error>,
) -> Result<T, Error> {
    let shared = Arc::new(Mutex::new(context.clone()));
    let result = run(Value::new_object(ContextObject(Arc::clone(&shared))));
    *context = lock(&shared)?.clone();
    result
}
