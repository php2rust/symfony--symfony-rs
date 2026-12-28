//! Port of Symfony\Component\Validator\Constraints\Sequentially.php and
//! SequentiallyValidator.php: the nested constraints, one after the
//! other, until one raises a violation.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Sequentially.php Constraints/SequentiallyValidator.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::ConstraintRef;
use crate::constraint::{Constraint, ConstraintBase, Target, Targets, constraints_eq};
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::constraints::composite::{self, Nested};
use crate::constraints::valid::Valid;
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};
use crate::groups::{Group, Groups};
use crate::validator::Constraints;

/// `Sequentially`.
#[derive(Debug, Clone)]
pub struct Sequentially {
    pub base: ConstraintBase,
    pub constraints: Vec<ConstraintRef>,
}

impl PartialEq for Sequentially {
    fn eq(&self, other: &Self) -> bool {
        self.base == other.base && constraints_eq(&self.constraints, &other.constraints)
    }
}

impl Sequentially {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Sequentially";

    /// `new Sequentially(constraints: ..., groups: ..., payload: ...)`.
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

impl ClassName for Sequentially {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Sequentially, extends [composite::CLASS] {
    fn add_implicit_group_name(&self, group: &str) {
        composite::add_implicit_group_name(&self.base, &self.constraints, group);
    }

    fn nested_constraints(&self) -> Vec<ConstraintRef> {
        self.constraints.clone()
    }

    fn is_composite(&self) -> bool {
        true
    }

    fn get_targets(&self) -> Targets {
        Targets::List(vec![Target::Class, Target::Property])
    }
});

/// `SequentiallyValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct SequentiallyValidator;

impl ConstraintValidatorInterface for SequentiallyValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Sequentially>(constraint)?;

        let cascaded_groups = context.get_cascaded_groups().map(<[Group]>::to_vec);
        let validator = context.get_validator();
        let mut validator = validator.in_context(context);

        let original_count = validator.get_violations().count();

        for c in &constraint.constraints {
            let groups = if c.downcast_ref::<Valid>().is_some() {
                cascaded_groups.clone().map(Groups::List)
            } else {
                None
            };
            validator.validate(value, Some(Constraints::One(c.clone())), groups)?;
            if original_count != validator.get_violations().count() {
                break;
            }
        }
        Ok(())
    }
}
