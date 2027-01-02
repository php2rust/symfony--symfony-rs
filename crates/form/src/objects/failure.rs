//! `new TransformationFailedException(...)` of an application's own
//! transformer.
//!
//! Upstream: symfony/form Exception/TransformationFailedException.php

use std::sync::{Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value, php_array};

use super::{Arguments, Called, is_one_of};

/// `TransformationFailedException::class`.
pub const FAILED: &str = "Symfony\\Component\\Form\\Exception\\TransformationFailedException";
const PARENTS: [&str; 7] = [
    FAILED,
    "Symfony\\Component\\Form\\Exception\\RuntimeException",
    "Symfony\\Component\\Form\\Exception\\ExceptionInterface",
    "RuntimeException",
    "Exception",
    "Throwable",
    "Stringable",
];

/// `$invalidMessage` and `$invalidMessageParameters`.
#[derive(Debug)]
struct Invalid {
    message: Value,
    parameters: PhpArray,
}

/// A `TransformationFailedException` as a PHP object.
#[derive(Debug)]
struct Failure {
    message: String,
    code: i64,
    previous: Value,
    invalid: Mutex<Invalid>,
}

impl Failure {
    fn invalid(&self) -> MutexGuard<'_, Invalid> {
        self.invalid.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl PhpObject for Failure {
    fn class(&self) -> &'static str {
        FAILED
    }

    fn properties(&self) -> PhpArray {
        let invalid = self.invalid();
        php_array![
            "message" => self.message.as_str(),
            "code" => self.code,
            "previous" => self.previous.clone(),
            "invalidMessage" => invalid.message.clone(),
            "invalidMessageParameters" => invalid.parameters.clone(),
        ]
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &PARENTS)
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Called {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getmessage" => self.message.as_str().into(),
            "getcode" => self.code.into(),
            "getprevious" => self.previous.clone(),
            "getinvalidmessage" => self.invalid().message.clone(),
            "getinvalidmessageparameters" => self.invalid().parameters.clone().into(),
            "setinvalidmessage" => {
                *self.invalid() = Invalid {
                    message: Arguments(arguments).get(0),
                    parameters: Arguments(arguments).array(1),
                };
                Value::Null
            }
            _ => return None,
        }))
    }
}

/// `new TransformationFailedException(...$arguments)`.
#[must_use]
pub fn failure_value(arguments: &[Value]) -> Value {
    let arguments = Arguments(arguments);
    Value::new_object(Failure {
        message: arguments.text(0),
        code: arguments.integer(1).unwrap_or_default(),
        previous: arguments.get(2),
        invalid: Mutex::new(Invalid {
            message: arguments.get(3),
            parameters: arguments.array(4),
        }),
    })
}
