//! Port of Symfony\Component\ObjectMapper\Condition\IsNotNull.php: maps only a value that is not null.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Condition/IsNotNull.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

use crate::{condition, condition_callable_interface};

/// `final class IsNotNull implements ConditionCallableInterface`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct IsNotNull;

/// `Symfony\Component\ObjectMapper\Condition\IsNotNull`.
pub const CLASS: &str = "Symfony\\Component\\ObjectMapper\\Condition\\IsNotNull";

impl IsNotNull {
    /// `__invoke($value, $source, $target)`.
    pub const fn invoke(value: &Value) -> bool {
        !matches!(value, Value::Null)
    }
}

impl PhpObject for IsNotNull {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        condition_callable_interface::INTERFACE.eq_ignore_ascii_case(class.trim_start_matches('\\'))
    }

    fn methods(&self) -> Vec<String> {
        vec!["__invoke".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("__invoke").then(|| {
            let (value, _, _) = condition::arguments(CLASS, arguments)?;
            Ok(Value::Bool(Self::invoke(&value)))
        })
    }
}
