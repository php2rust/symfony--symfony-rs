//! Port of Symfony\Component\Validator\Constraints\Valid.php and
//! ValidValidator.php: validates the value against its own metadata
//! (cascading).
//!
//! Upstream's `Valid` answers `null` for groups that were never set,
//! instead of `['Default']`; [`Valid::groups`] does the same.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Valid.php Constraints/ValidValidator.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::ConstraintRef;
use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;
use crate::groups::{Group, Groups};
use crate::validator::Constraints;

/// `Valid`.
#[derive(Debug, Clone, PartialEq)]
#[expect(clippy::struct_excessive_bools, reason = "upstream's two options")]
pub struct Valid {
    pub base: ConstraintBase,
    pub traverse: bool,
    /// Whether the groups also restrict the groups the nested object is
    /// validated against. When `false` they only decide when to cascade.
    pub restrict_groups: bool,
}

impl Valid {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Valid";

    /// `new Valid(groups: ..., payload: ..., traverse: ...)`.
    pub fn new(common: Common, traverse: Option<bool>) -> Self {
        Self {
            base: ConstraintBase::new(common.groups, common.payload),
            traverse: traverse.unwrap_or(true),
            restrict_groups: true,
        }
    }

    /// The `restrictGroups:` argument of the constructor.
    #[must_use]
    pub const fn with_restrict_groups(mut self, restrict_groups: bool) -> Self {
        self.restrict_groups = restrict_groups;
        self
    }

    /// `$valid->groups`: `null` when never set.
    pub fn groups(&self) -> Option<Vec<String>> {
        self.base.explicit_groups()
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("traverse", Value::Bool(self.traverse));
        properties.insert("restrictGroups", Value::Bool(self.restrict_groups));
        properties
    }
}

impl Default for Valid {
    fn default() -> Self {
        Self::new(Common::default(), None)
    }
}

impl ClassName for Valid {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Valid {
    fn add_implicit_group_name(&self, group: &str) {
        if self.base.explicit_groups().is_some() {
            self.base.add_implicit_group_name(group);
        }
    }
});

/// `ValidValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ValidValidator;

impl ConstraintValidatorInterface for ValidValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Valid>(constraint)?;
        if value.is_null() {
            return Ok(());
        }
        let group = context.get_group().map(|g| Groups::One(Group::from(g)));
        let constraints = (!constraint.traverse).then(|| {
            let valid: ConstraintRef = Arc::new(Valid::new(Common::default(), Some(false)));
            Constraints::List(vec![valid])
        });
        let validator = context.get_validator();
        validator
            .in_context(context)
            .validate(value, constraints, group)
    }
}
