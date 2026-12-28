//! Port of Symfony\Component\ObjectMapper\Condition\ClassRuleList.php: maps when any of its rules matches.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Condition/ClassRuleList.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

use crate::condition::class_rule_condition_callable_interface::INTERFACE;
use crate::exception::{Class, Error, Result};
use crate::{condition, condition_callable_interface, php};

/// `final class ClassRuleList implements ClassRuleConditionCallableInterface`.
#[derive(Debug, Clone, PartialEq)]
pub struct ClassRuleList {
    rules: Vec<Value>,
}

/// `Symfony\Component\ObjectMapper\Condition\ClassRuleList`.
pub const CLASS: &str = "Symfony\\Component\\ObjectMapper\\Condition\\ClassRuleList";

impl ClassRuleList {
    /// `new ClassRuleList($rules)`: callables (usually [`super::ClassRule`]
    /// objects).
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an empty list.
    pub fn new(rules: Vec<Value>) -> Result<Self> {
        if rules.is_empty() {
            return Err(Error::new(
                Class::InvalidArgument,
                "A ClassRuleList needs at least one rule.",
            ));
        }
        Ok(Self { rules })
    }

    /// `__invoke($value, $source, $target)`.
    ///
    /// # Errors
    ///
    /// What a rule throws.
    pub fn invoke(&self, arguments: &[Value]) -> std::result::Result<bool, Thrown> {
        for rule in &self.rules {
            if php::call(rule, arguments)?.is_truthy() {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

impl PhpObject for ClassRuleList {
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

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("__invoke").then(|| {
            let (value, source, target) = condition::arguments(CLASS, arguments)?;
            let arguments = [
                value,
                Value::Object(source.clone()),
                target.map_or(Value::Null, |t| Value::Object(t.clone())),
            ];
            Ok(Value::Bool(self.invoke(&arguments)?))
        })
    }
}
