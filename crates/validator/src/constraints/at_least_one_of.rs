//! Port of Symfony\Component\Validator\Constraints\AtLeastOneOf.php and
//! AtLeastOneOfValidator.php: the value passes if one of the nested
//! constraints raises no violation; otherwise one violation that lists the
//! failed constraints' messages.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/AtLeastOneOf.php Constraints/AtLeastOneOfValidator.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use crate::ConstraintRef;
use crate::constraint::{Constraint, ConstraintBase, constraints_eq};
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::constraints::all::All;
use crate::constraints::collection::Collection;
use crate::constraints::composite::{self, Nested};
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};
use crate::groups::Groups;
use crate::validator::Constraints;

/// The named arguments of `new AtLeastOneOf(...)` other than
/// `constraints`.
#[derive(Debug, Clone, Default)]
pub struct AtLeastOneOfOptions {
    pub common: Common,
    pub message: Option<String>,
    pub message_collection: Option<String>,
    pub include_internal_messages: Option<bool>,
}

/// `AtLeastOneOf`.
#[derive(Debug, Clone)]
pub struct AtLeastOneOf {
    pub base: ConstraintBase,
    pub constraints: Vec<ConstraintRef>,
    pub message: String,
    pub message_collection: String,
    pub include_internal_messages: bool,
}

impl PartialEq for AtLeastOneOf {
    fn eq(&self, other: &Self) -> bool {
        self.base == other.base
            && constraints_eq(&self.constraints, &other.constraints)
            && self.message == other.message
            && self.message_collection == other.message_collection
            && self.include_internal_messages == other.include_internal_messages
    }
}

impl AtLeastOneOf {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\AtLeastOneOf";

    pub const AT_LEAST_ONE_OF_ERROR: &'static str = "f27e6d6c-261a-4056-b391-6673a623531c";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] =
        &[(Self::AT_LEAST_ONE_OF_ERROR, "AT_LEAST_ONE_OF_ERROR")];

    /// `new AtLeastOneOf($constraints, ...)`.
    pub fn new(constraints: Vec<Nested>, options: AtLeastOneOfOptions) -> Result<Self, Error> {
        if constraints.is_empty() {
            return Err(Error::new(
                Class::MissingOptions(vec!["constraints".to_owned()]),
                format!(
                    "The options \"constraints\" must be set for constraint \"{}\".",
                    Self::CLASS
                ),
            ));
        }
        let base = ConstraintBase::new(options.common.groups, options.common.payload);
        let mut nested = composite::init(&base, Self::CLASS, vec![constraints])?;
        Ok(Self {
            base,
            constraints: nested.pop().unwrap_or_default(),
            message: options.message.unwrap_or_else(|| {
                "This value should satisfy at least one of the following constraints:".to_owned()
            }),
            message_collection: options.message_collection.unwrap_or_else(|| {
                "Each element of this collection should satisfy its own set of constraints."
                    .to_owned()
            }),
            include_internal_messages: options.include_internal_messages.unwrap_or(true),
        })
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("constraints", composite::to_value(&self.constraints));
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert(
            "messageCollection",
            Value::from(self.message_collection.as_str()),
        );
        properties.insert(
            "includeInternalMessages",
            Value::Bool(self.include_internal_messages),
        );
        properties
    }
}

impl ClassName for AtLeastOneOf {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(AtLeastOneOf, extends [composite::CLASS] {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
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
});

/// `AtLeastOneOfValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct AtLeastOneOfValidator;

impl ConstraintValidatorInterface for AtLeastOneOfValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<AtLeastOneOf>(constraint)?;

        let validator = context.get_validator();

        // Build a first violation to have the base message of the constraint translated
        let mut base_message_context = context.clone();
        base_message_context
            .build_violation(constraint.message.as_str())?
            .add_violation()?;
        let base_violations = base_message_context.get_violations();
        let last = i64::try_from(base_violations.count()).unwrap_or(i64::MAX) - 1;
        let mut messages: Vec<u8> = base_violations
            .get(last)?
            .get_message()
            .to_php_string()
            .as_bytes()
            .to_vec();

        let group = context.get_group().map(str::to_owned);
        for (key, item) in constraint.constraints.iter().enumerate() {
            if !group
                .as_ref()
                .is_some_and(|group| item.groups().contains(group))
            {
                continue;
            }

            let mut execution_context = context.clone();
            execution_context.set_node(
                value.clone(),
                context.get_object().cloned(),
                context.get_metadata().cloned(),
                &context.get_property_path(""),
            );
            {
                let mut nested = validator.in_context(&mut execution_context);
                nested.validate(
                    value,
                    Some(Constraints::One(item.clone())),
                    group.as_deref().map(Groups::from),
                )?;
            }
            let violations = execution_context.get_violations();

            if context.get_violations().count() == violations.count() {
                return Ok(());
            }

            if constraint.include_internal_messages {
                messages.extend_from_slice(format!(" [{}] ", key + 1).as_bytes());

                if item.instance_of(All::CLASS) || item.instance_of(Collection::CLASS) {
                    messages.extend_from_slice(constraint.message_collection.as_bytes());
                } else {
                    let last = i64::try_from(violations.count()).unwrap_or(i64::MAX) - 1;
                    messages.extend_from_slice(
                        violations
                            .get(last)?
                            .get_message()
                            .to_php_string()
                            .as_bytes(),
                    );
                }
            }
        }

        context
            .build_violation(PhpString::from(messages))?
            .set_code(AtLeastOneOf::AT_LEAST_ONE_OF_ERROR)
            .add_violation()
    }
}
