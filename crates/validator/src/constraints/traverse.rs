//! Port of Symfony\Component\Validator\Constraints\Traverse.php: whether
//! the validator traverses a `\Traversable` class's items.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Traverse.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::constraint::{ConstraintBase, Target, Targets};
use crate::constraints::ClassName;

/// `Traverse`.
#[derive(Debug, Clone, PartialEq)]
pub struct Traverse {
    pub base: ConstraintBase,
    pub traverse: bool,
}

impl Traverse {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Traverse";

    /// `new Traverse($traverse, $payload)`. Upstream passes the payload as
    /// the parent's `$groups` argument, which is `null` then; the payload
    /// stays `null`.
    pub fn new(traverse: Option<bool>) -> Self {
        Self {
            base: ConstraintBase::new(None, Value::Null),
            traverse: traverse.unwrap_or(true),
        }
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("traverse", Value::Bool(self.traverse));
        properties
    }
}

impl ClassName for Traverse {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Traverse {
    fn get_targets(&self) -> Targets {
        Targets::One(Target::Class)
    }
});
