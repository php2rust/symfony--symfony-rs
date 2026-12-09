//! Upstream's test fixtures as Rust constraints and objects.
//!
//! Upstream: symfony/validator Tests/Fixtures/ConstraintA.php Tests/Fixtures/ClassConstraint.php

use php_value::{PhpArray, Value};
use symfony_validator::constraint::{ConstraintBase, Target, Targets};

/// `ConstraintA`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConstraintA {
    pub base: ConstraintBase,
    pub property1: Value,
    pub property2: Value,
}

impl ConstraintA {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Tests\\Fixtures\\ConstraintA";

    pub fn new(property1: Value, property2: Value, groups: Option<Vec<String>>) -> Self {
        Self {
            base: ConstraintBase::new(groups, Value::Null),
            property1,
            property2,
        }
    }

    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("property1", self.property1.clone());
        properties.insert("property2", self.property2.clone());
        properties
    }
}

symfony_validator::constraint!(ConstraintA {
    fn get_targets(&self) -> Targets {
        Targets::List(vec![Target::Property, Target::Class])
    }
});

/// `ClassConstraint`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ClassConstraint {
    pub base: ConstraintBase,
}

impl ClassConstraint {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Validator\\Tests\\Fixtures\\ClassConstraint";

    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties
    }
}

symfony_validator::constraint!(ClassConstraint {
    fn get_targets(&self) -> Targets {
        Targets::One(Target::Class)
    }
});
