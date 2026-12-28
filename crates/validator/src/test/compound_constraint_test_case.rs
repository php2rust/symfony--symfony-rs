//! Port of Symfony\Component\Validator\Test\CompoundConstraintTestCase.php:
//! the base of the tests of a `Compound` constraint. The compound runs in a
//! real validator (`Validation::createValidator()`); the assertions compare
//! its violations with the ones the expected constraints raise alone.
//!
//! PHPUnit's `ExpectationFailedException` is [`Failure::ExpectationFailed`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Test/CompoundConstraintTestCase.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_translation_contracts::TranslatorTrait;

use crate::constraint::ConstraintRef;
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::constraints::Common;
use crate::constraints::compound::{Compound, CompoundValidator};
use crate::context::execution_context::{ExecutionContext, ValidatorRef};
use crate::exception::Error;
use crate::validator::Constraints;
use crate::violation::constraint_violation_builder::TranslationDomain;

/// The class of the anonymous `Compound` that
/// `assertViolationsRaisedByCompound()` validates with.
const ANONYMOUS_COMPOUND: &str = "Symfony\\Component\\Validator\\Constraints\\Compound@anonymous";

/// Why an assertion of [`CompoundConstraintTestCase`] failed.
#[derive(Debug, Clone, PartialEq)]
pub enum Failure {
    /// PHPUnit's `ExpectationFailedException`, with its message.
    ExpectationFailed(String),
    /// What the validator threw.
    Error(Error),
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self::Error(error)
    }
}

/// `CompoundConstraintTestCase`: the state of one test.
pub struct CompoundConstraintTestCase {
    pub validator: ValidatorRef,
    pub context: ExecutionContext,
    pub root: Value,
    validated_value: Value,
    create_compound: Box<dyn Fn() -> Result<Compound, Error>>,
}

impl CompoundConstraintTestCase {
    /// `setUp()`: `create_compound` is `createCompound()`.
    pub fn new(create_compound: impl Fn() -> Result<Compound, Error> + 'static) -> Self {
        Self::with_validator(Self::create_validator(), create_compound)
    }

    /// `setUp()` with the validator an overridden `createValidator()`
    /// returns.
    pub fn with_validator(
        validator: ValidatorRef,
        create_compound: impl Fn() -> Result<Compound, Error> + 'static,
    ) -> Self {
        let root = Value::from("root");
        let context = context_for(Arc::clone(&validator), root.clone());
        Self {
            validator,
            context,
            root,
            validated_value: Value::Null,
            create_compound: Box::new(create_compound),
        }
    }

    /// `createValidator()`: `Validation::createValidator()`.
    pub fn create_validator() -> ValidatorRef {
        crate::validation::create_validator()
    }

    /// `createContext($validator)`.
    pub fn create_context(&self, validator: Option<ValidatorRef>) -> ExecutionContext {
        context_for(
            validator.unwrap_or_else(Self::create_validator),
            self.root.clone(),
        )
    }

    /// `validateValue($value)`.
    ///
    /// # Errors
    ///
    /// What `createCompound()` or the validator throws.
    pub fn validate_value(&mut self, value: Value) -> Result<(), Error> {
        self.validated_value = value;
        let compound: ConstraintRef = Arc::new((self.create_compound)()?);
        let validator = Arc::clone(&self.validator);
        let mut contextual = validator.in_context(&mut self.context);
        contextual.validate(
            &self.validated_value,
            Some(Constraints::One(compound)),
            None,
        )
    }

    /// `assertViolationsRaisedByCompound($constraints)`.
    ///
    /// # Errors
    ///
    /// [`Failure::ExpectationFailed`] when the constraints raise no
    /// violation, or when a violation of the compound is not the one they
    /// raise at the same position; what the validator throws.
    pub fn assert_violations_raised_by_compound(
        &self,
        constraints: &[ConstraintRef],
    ) -> Result<(), Failure> {
        let classes = |constraints: &mut dyn Iterator<Item = &ConstraintRef>| {
            constraints
                .map(|constraint| constraint.class().to_owned())
                .collect::<Vec<_>>()
                .join(", ")
        };

        let validator = CompoundValidator;
        let mut context = self.create_context(None);
        let compound = Compound::new(ANONYMOUS_COMPOUND, constraints.to_vec(), Common::default())?;
        let compound_ref: ConstraintRef = Arc::new(compound.clone());
        context.set_constraint(compound_ref);
        validator.validate(&self.validated_value, &compound, &mut context)?;

        let expected_violations: Vec<_> = context.get_violations().iter().cloned().collect();

        if expected_violations.is_empty() {
            return Err(Failure::ExpectationFailed(format!(
                "Expected at least one violation for constraint(s) \"{}\", got none raised.",
                classes(&mut constraints.iter())
            )));
        }

        let mut expected = expected_violations.iter();
        let failed_to_assert_violations: Vec<_> = self
            .context
            .get_violations()
            .iter()
            .filter(|violation| expected.next().is_none_or(|e| ***violation != **e))
            .collect();

        if !failed_to_assert_violations.is_empty() {
            let constraints: Vec<ConstraintRef> = failed_to_assert_violations
                .iter()
                .filter_map(|violation| violation.get_constraint().cloned())
                .collect();
            return Err(Failure::ExpectationFailed(format!(
                "Expected violation(s) for constraint(s) {} to be raised by compound.\nFailed asserting that two arrays are identical.",
                classes(&mut constraints.iter())
            )));
        }
        Ok(())
    }

    /// `assertViolationsCount($count)`.
    ///
    /// # Panics
    ///
    /// When the context has another number of violations.
    pub fn assert_violations_count(&self, count: usize) {
        assert_eq!(self.context.get_violations().count(), count);
    }

    /// `assertNoViolation()`.
    ///
    /// # Panics
    ///
    /// When the context has a violation.
    pub fn assert_no_violation(&self) {
        let violations_count = self.context.get_violations().count();
        assert_eq!(
            violations_count, 0,
            "No violation expected. Got {violations_count}."
        );
    }
}

/// `new ExecutionContext($validator, $root, new IdentityTranslator())`.
fn context_for(validator: ValidatorRef, root: Value) -> ExecutionContext {
    ExecutionContext::new(
        validator,
        root,
        Arc::new(TranslatorTrait::new()),
        TranslationDomain::Default,
    )
}
