//! Port of Symfony\Component\ObjectMapper\Condition\TargetClass.php: maps only when the target is an instance of one of the given classes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Condition/TargetClass.php

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};

use crate::condition::class_rule_condition_callable_interface::INTERFACE;
use crate::{condition, condition_callable_interface, php};

/// `final class TargetClass implements ClassRuleConditionCallableInterface`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetClass {
    targets: Vec<String>,
}

impl TargetClass {
    /// `new TargetClass($className)`: one class name or a list.
    pub fn new(class_name: &Value) -> Self {
        Self {
            targets: condition::class_names(class_name),
        }
    }

    /// `__invoke($value, $source, $target)`.
    pub fn invoke(&self, target: Option<&Object>) -> bool {
        target.is_some_and(|t| self.targets.iter().any(|c| php::instance_of(t, c)))
    }
}

/// `Symfony\Component\ObjectMapper\Condition\TargetClass`.
pub const CLASS: &str = "Symfony\\Component\\ObjectMapper\\Condition\\TargetClass";

impl PhpObject for TargetClass {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [INTERFACE, condition_callable_interface::INTERFACE]
            .iter()
            .any(|i| i.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn methods(&self) -> Vec<String> {
        vec!["__invoke".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("__invoke").then(|| {
            let (_, _, target) = condition::arguments(CLASS, arguments)?;
            Ok(Value::Bool(self.invoke(target)))
        })
    }
}
