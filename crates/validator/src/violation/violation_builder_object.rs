//! What `$context->buildViolation()` gives to PHP-style code, which calls
//! the methods of the builder by name.
//!
//! Upstream: symfony/validator Violation/ConstraintViolationBuilder.php Violation/ConstraintViolationBuilderInterface.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value, ops};

use crate::constraint_violation::Message;
use crate::context::context_object::{SharedContext, lock, text};
use crate::exception::Error;
use crate::violation::constraint_violation_builder::ConstraintViolationBuilder;

/// The PHP class of the builder.
pub const CLASS: &str = "Symfony\\Component\\Validator\\Violation\\ConstraintViolationBuilder";

/// The methods, as PHP spells them.
const METHODS: [&str; 10] = [
    "atPath",
    "setParameter",
    "setParameters",
    "setTranslationDomain",
    "disableTranslation",
    "setInvalidValue",
    "setPlural",
    "setCode",
    "setCause",
    "addViolation",
];

/// A call that changes the builder: the method and its arguments.
type Change = (&'static str, Vec<Value>);

/// A builder as a PHP object. It keeps the calls and makes them on the
/// builder of the context when `addViolation()` is called.
#[derive(Clone)]
pub struct ViolationBuilderObject {
    context: SharedContext,
    message: Message,
    parameters: PhpArray,
    /// Every object of one builder (`return $this`) shares them.
    changes: Arc<Mutex<Vec<Change>>>,
}

impl ViolationBuilderObject {
    /// `$context->buildViolation($message, $parameters)`.
    pub(crate) fn value(context: SharedContext, message: Message, parameters: PhpArray) -> Value {
        Value::new_object(Self {
            context,
            message,
            parameters,
            changes: Arc::default(),
        })
    }

    fn add_violation(&self) -> Result<(), Error> {
        let changes = self.changes.lock().unwrap_or_else(PoisonError::into_inner);
        let mut context = lock(&self.context)?;
        let builder =
            context.build_violation_with(self.message.clone(), self.parameters.clone())?;
        let builder = changes
            .iter()
            .fold(builder, |builder, (method, arguments)| {
                change(builder, method, arguments)
            });
        builder.add_violation()
    }
}

/// Makes one recorded call.
fn change<'a>(
    builder: ConstraintViolationBuilder<'a>,
    method: &str,
    arguments: &[Value],
) -> ConstraintViolationBuilder<'a> {
    let first = arguments.first().cloned().unwrap_or_default();
    match method {
        "atPath" => builder.at_path(&text(&first)),
        "setParameter" => {
            builder.set_parameter(&text(&first), arguments.get(1).cloned().unwrap_or_default())
        }
        "setParameters" => builder.set_parameters(first.as_array().cloned().unwrap_or_default()),
        "setTranslationDomain" => builder.set_translation_domain(&text(&first)),
        "disableTranslation" => builder.disable_translation(),
        "setInvalidValue" => builder.set_invalid_value(first),
        "setPlural" => builder.set_plural(ops::to_int(&first)),
        "setCause" => builder.set_cause(first),
        _ if first.is_null() => builder,
        _ => builder.set_code(&text(&first)),
    }
}

impl fmt::Debug for ViolationBuilderObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ViolationBuilderObject")
            .field("message", &self.message)
            .finish_non_exhaustive()
    }
}

impl PhpObject for ViolationBuilderObject {
    fn class(&self) -> &str {
        CLASS
    }

    /// Its properties are private.
    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.trim_start_matches('\\').eq_ignore_ascii_case(
            "Symfony\\Component\\Validator\\Violation\\ConstraintViolationBuilderInterface",
        )
    }

    fn methods(&self) -> Vec<String> {
        METHODS.map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let method = METHODS
            .into_iter()
            .find(|method| method.eq_ignore_ascii_case(name))?;
        if method == "addViolation" {
            let added = self.add_violation().map(|()| Value::Null);
            return Some(added.map_err(|error| error.to_thrown()));
        }
        self.changes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((method, arguments.to_vec()));
        Some(Ok(Value::new_object(self.clone())))
    }
}
