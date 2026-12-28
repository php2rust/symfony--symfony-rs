//! Port of Symfony\Component\Validator\Constraints\Compound.php and
//! CompoundValidator.php: a constraint made of other constraints, which
//! all run on the value.
//!
//! PHP's `Compound` is abstract: a subclass returns its constraints from
//! `getConstraints()`. Here a [`Compound`] is built with the subclass's
//! name and the constraints that method returns.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Compound.php Constraints/CompoundValidator.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::ConstraintRef;
use crate::constraint::{Constraint, ConstraintBase, DEFAULT_GROUP, constraints_eq};
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::constraints::composite::{self, Nested};
use crate::constraints::sequentially::Sequentially;
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;
use crate::validator::Constraints;

/// A subclass of `Compound`.
#[derive(Debug, Clone)]
pub struct Compound {
    /// The subclass's fully qualified name.
    class: String,
    pub base: ConstraintBase,
    pub constraints: Vec<ConstraintRef>,
}

impl PartialEq for Compound {
    fn eq(&self, other: &Self) -> bool {
        self.class == other.class
            && self.base == other.base
            && constraints_eq(&self.constraints, &other.constraints)
    }
}

impl Compound {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Compound";

    /// `new $class(groups: ..., payload: ...)` of a subclass named `class`
    /// whose `getConstraints([])` returns `constraints`.
    pub fn new(
        class: impl Into<String>,
        constraints: Vec<ConstraintRef>,
        common: Common,
    ) -> Result<Self, Error> {
        let class = class.into();
        if common.groups.is_some() {
            // reset nested groups so that Composite::__construct() does not run its subset check
            reset_nested_constraints_groups(&constraints);
        }

        let base = ConstraintBase::new(common.groups.clone(), common.payload);
        let mut options = composite::init(
            &base,
            &class,
            vec![constraints.into_iter().map(Nested::Constraint).collect()],
        )?;
        let constraints = options.pop().unwrap_or_default();

        if common.groups.is_some() {
            propagate_groups_to_nested_constraints(&constraints, &base.groups(), false);
        }

        Ok(Self {
            class,
            base,
            constraints,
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

/// `Compound::resetNestedConstraintsGroups()`.
fn reset_nested_constraints_groups(constraints: &[ConstraintRef]) {
    for constraint in constraints {
        if constraint.is_composite() {
            // skip Composites with explicit groups: their subset check is the user's contract
            if constraint.groups() != [DEFAULT_GROUP] {
                continue;
            }
            reset_nested_constraints_groups(&constraint.nested_constraints());
        }
        constraint.base().unset_groups();
    }
}

/// `Compound::propagateGroupsToNestedConstraints()`.
fn propagate_groups_to_nested_constraints(
    constraints: &[ConstraintRef],
    groups: &[String],
    preserve_ungrouped_valid: bool,
) {
    for constraint in constraints {
        if preserve_ungrouped_valid && composite::is_implicitly_grouped_valid(constraint) {
            continue;
        }
        if constraint.is_composite() && constraint.groups() != groups {
            continue;
        }
        constraint.base().set_groups(groups.to_vec());
        if constraint.is_composite() {
            propagate_groups_to_nested_constraints(
                &constraint.nested_constraints(),
                groups,
                constraint.downcast_ref::<Sequentially>().is_some(),
            );
        }
    }
}

impl ClassName for Compound {
    const NAME: &'static str = Self::CLASS;
}

impl php2rs_compatibility_tools::value::PhpObject for Compound {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        self.php_properties()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        crate::constraint::is_constraint_class(class)
            || [self.class.as_str(), Self::CLASS, composite::CLASS]
                .iter()
                .any(|parent| parent.eq_ignore_ascii_case(class))
    }
}

impl Constraint for Compound {
    fn base(&self) -> &ConstraintBase {
        &self.base
    }

    fn validated_by(&self) -> String {
        "Symfony\\Component\\Validator\\Constraints\\CompoundValidator".to_owned()
    }

    fn add_implicit_group_name(&self, group: &str) {
        composite::add_implicit_group_name(&self.base, &self.constraints, group);
    }

    fn nested_constraints(&self) -> Vec<ConstraintRef> {
        self.constraints.clone()
    }

    fn is_composite(&self) -> bool {
        true
    }

    fn constraint_eq(&self, other: &dyn Constraint) -> bool {
        other
            .downcast_ref::<Self>()
            .is_some_and(|other| self == other)
    }

    fn clone_constraint(&self) -> ConstraintRef {
        std::sync::Arc::new(self.clone())
    }
}

/// `CompoundValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CompoundValidator;

impl ConstraintValidatorInterface for CompoundValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Compound>(constraint)?;

        let validator = context.get_validator();
        let mut validator = validator.in_context(context);

        validator.validate(
            value,
            Some(Constraints::List(constraint.constraints.clone())),
            None,
        )
    }
}
