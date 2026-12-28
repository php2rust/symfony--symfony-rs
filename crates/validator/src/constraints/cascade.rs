//! Port of Symfony\Component\Validator\Constraints\Cascade.php: puts
//! `Valid` on every property of the class whose type can cascade.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Cascade.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::constraint::{ConstraintBase, Target, Targets};
use crate::constraints::ClassName;

/// `Cascade`.
#[derive(Debug, Clone, PartialEq)]
pub struct Cascade {
    pub base: ConstraintBase,
    /// `$exclude`: the excluded property names (upstream keeps them as
    /// keys, `array_flip()`ped).
    pub exclude: Vec<String>,
}

impl Cascade {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Cascade";

    /// `new Cascade($exclude)`.
    pub fn new(exclude: Vec<String>) -> Self {
        Self {
            base: ConstraintBase::new(None, Value::Null),
            exclude,
        }
    }

    /// `isset($constraint->exclude[$property])`.
    pub fn excludes(&self, property: &str) -> bool {
        self.exclude.iter().any(|p| p == property)
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        let mut exclude = PhpArray::new();
        for (i, property) in (0_i64..).zip(&self.exclude) {
            exclude.insert(property.as_str(), Value::Int(i));
        }
        properties.insert("exclude", Value::Array(exclude));
        properties
    }
}

impl ClassName for Cascade {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Cascade {
    fn get_targets(&self) -> Targets {
        Targets::One(Target::Class)
    }
});
