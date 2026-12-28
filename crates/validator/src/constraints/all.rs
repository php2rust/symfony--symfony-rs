//! Port of Symfony\Component\Validator\Constraints\All.php and
//! AllValidator.php: validates each element of an iterable against the
//! nested constraints.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/All.php Constraints/AllValidator.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::ConstraintRef;
use crate::constraint::{Constraint, ConstraintBase, constraints_eq};
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::constraints::composite::{self, Nested};
use crate::constraints::{ClassName, Common, expect_constraint, iterate};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};
use crate::validator::Constraints;

/// `All`.
#[derive(Debug, Clone)]
pub struct All {
    pub base: ConstraintBase,
    pub constraints: Vec<ConstraintRef>,
}

impl PartialEq for All {
    fn eq(&self, other: &Self) -> bool {
        self.base == other.base && constraints_eq(&self.constraints, &other.constraints)
    }
}

impl All {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\All";

    /// `new All(constraints: ..., groups: ..., payload: ...)`.
    pub fn new(constraints: Vec<Nested>, common: Common) -> Result<Self, Error> {
        if constraints.is_empty() {
            return Err(Error::new(
                Class::MissingOptions(vec!["constraints".to_owned()]),
                format!(
                    "The options \"constraints\" must be set for constraint \"{}\".",
                    Self::CLASS
                ),
            ));
        }
        let base = ConstraintBase::new(common.groups, common.payload);
        let mut options = composite::init(&base, Self::CLASS, vec![constraints])?;
        Ok(Self {
            base,
            constraints: options.pop().unwrap_or_default(),
        })
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("constraints", composite::to_value(&self.constraints));
        properties
    }
}

impl ClassName for All {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(All, extends [composite::CLASS] {
    fn add_implicit_group_name(&self, group: &str) {
        composite::add_implicit_group_name(&self.base, &self.constraints, group);
    }

    fn nested_constraints(&self) -> Vec<ConstraintRef> {
        self.constraints.clone()
    }

    fn is_composite(&self) -> bool {
        true
    }
});

/// `AllValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct AllValidator;

impl ConstraintValidatorInterface for AllValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<All>(constraint)?;

        if value.is_null() {
            return Ok(());
        }

        let Some(elements) = iterate(value)? else {
            return Err(Error::unexpected_value(value, "iterable"));
        };

        let validator = context.get_validator();
        let mut validator = validator.in_context(context);
        for (key, element) in elements {
            validator.at_path(&format!("[{}]", composite::key_string(&key)))?;
            validator.validate(
                &element,
                Some(Constraints::List(constraint.constraints.clone())),
                None,
            )?;
        }
        Ok(())
    }
}
