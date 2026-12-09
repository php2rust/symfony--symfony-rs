//! Helpers shared by the tests.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::object::StdClass;
use php_value::{PhpArray, Value};
use symfony_validator::ConstraintRef;
use symfony_validator::constraint::Constraint;

/// A constraint as a shared reference.
pub fn shared(constraint: impl Constraint) -> ConstraintRef {
    Arc::new(constraint)
}

/// `new \stdClass()`.
pub fn std_class() -> Value {
    StdClass::object(PhpArray::new())
}

/// `new \DateTimeImmutable()`.
pub fn now() -> Value {
    php_value::datetime::DateTimeImmutable::now(php_value::datetime::date_default_timezone_get())
        .object()
}

/// `[]`.
pub fn empty_array() -> Value {
    Value::Array(PhpArray::new())
}

/// What a test returns: an error fails it.
pub type TestResult = Result<(), Box<dyn std::error::Error>>;
