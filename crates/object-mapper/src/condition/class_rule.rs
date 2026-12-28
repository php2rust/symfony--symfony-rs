//! Port of Symfony\Component\ObjectMapper\Condition\ClassRule.php: maps only when the source is an instance of one of the given source classes and the target of one of the target classes (an empty list matches any).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Condition/ClassRule.php

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};

use crate::condition::class_rule_condition_callable_interface::INTERFACE;
use crate::exception::{Class, Error, Result};
use crate::{condition, condition_callable_interface, php};

/// `final class ClassRule implements ClassRuleConditionCallableInterface`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassRule {
    sources: Vec<String>,
    targets: Vec<String>,
}

/// `Symfony\Component\ObjectMapper\Condition\ClassRule`.
pub const CLASS: &str = "Symfony\\Component\\ObjectMapper\\Condition\\ClassRule";

impl ClassRule {
    /// `new ClassRule($sources, $targets)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when both lists are empty.
    pub fn new(sources: Vec<String>, targets: Vec<String>) -> Result<Self> {
        if sources.is_empty() && targets.is_empty() {
            return Err(Error::new(
                Class::InvalidArgument,
                "A ClassRule needs a sources list and/or a targets list.",
            ));
        }
        Ok(Self { sources, targets })
    }

    /// `__invoke($value, $source, $target)`.
    pub fn invoke(&self, source: &Object, target: Option<&Object>) -> bool {
        let source_match =
            self.sources.is_empty() || self.sources.iter().any(|c| php::instance_of(source, c));
        let target_match = self.targets.is_empty()
            || target.is_some_and(|t| self.targets.iter().any(|c| php::instance_of(t, c)));
        source_match && target_match
    }
}

impl PhpObject for ClassRule {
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
            let (_, source, target) = condition::arguments(CLASS, arguments)?;
            Ok(Value::Bool(self.invoke(source, target)))
        })
    }
}
