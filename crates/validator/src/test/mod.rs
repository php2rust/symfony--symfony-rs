//! Port of Symfony\Component\Validator\Test: the base of constraint
//! validator tests. A test builds a [`ConstraintValidatorTestCase`] with
//! the validator under test, runs it, and checks the violations with
//! [`ConstraintValidatorTestCase::build_violation`].
//!
//! The nested validator is a stub, as upstream's: `validate()` answers the
//! violations recorded with `expect_violations_at()`, and `inContext()`
//! answers an [`AssertingContextualValidator`] that checks the calls a
//! validator makes against `expect_validate_*()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Test/ConstraintValidatorTestCase.php

pub mod compound_constraint_test_case;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpString, Thrown, Value};
use symfony_translation_contracts::TranslatorInterface;

use crate::constraint::{Constraint, ConstraintRef};
use crate::constraint_validator_factory::ConstraintValidatorRef;
use crate::constraint_violation::{ConstraintViolation, Message};
use crate::constraint_violation_list::ConstraintViolationList;
use crate::constraints::Common;
use crate::constraints::not_null::NotNull;
use crate::constraints::valid::Valid;
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;
use crate::groups::Groups;
use crate::mapping::MetadataRef;
use crate::mapping::factory::MetadataFactoryInterface;
use crate::validator::{Constraints, ContextualValidatorInterface, ValidatorInterface};
use crate::violation::constraint_violation_builder::TranslationDomain;

/// A check of the constraints a nested `validate()` call received.
pub type ConstraintsCheck = Box<dyn Fn(Option<&Constraints>) + Send>;

/// One expected `validate()` call: its value, its groups, a check of its
/// constraints, and the violation it adds.
struct ExpectedValidate {
    value: Value,
    group: Option<Groups>,
    constraints: ConstraintsCheck,
    violation: Option<ConstraintViolation>,
}

/// The expectations an [`AssertingContextualValidator`] checks.
#[derive(Default)]
struct Expectations {
    expect_no_validate: bool,
    at_path_calls: i64,
    expected_at_path: BTreeMap<i64, String>,
    validate_calls: i64,
    expected_validate: BTreeMap<i64, ExpectedValidate>,
}

impl Expectations {
    fn new() -> Self {
        Self {
            at_path_calls: -1,
            validate_calls: -1,
            ..Self::default()
        }
    }
}

type Shared<T> = Arc<Mutex<T>>;

fn lock<T>(shared: &Shared<T>) -> std::sync::MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The translator stub: `trans()` returns its first argument.
#[derive(Debug, Clone, Copy, Default)]
pub struct EchoTranslator;

impl TranslatorInterface for EchoTranslator {
    fn trans(
        &self,
        id: Option<&[u8]>,
        _parameters: &PhpArray,
        _domain: Option<&str>,
        _locale: Option<&str>,
    ) -> Result<PhpString, Thrown> {
        Ok(PhpString::from(id.unwrap_or_default().to_vec()))
    }

    fn get_locale(&self) -> String {
        "en".to_owned()
    }
}

/// The validator stub of `createContext()`.
struct StubValidator {
    expected_violations: Shared<Vec<ConstraintViolationList>>,
    call: Shared<usize>,
    expectations: Shared<Expectations>,
}

impl MetadataFactoryInterface for StubValidator {
    fn get_metadata_for(&self, value: &Value) -> Result<MetadataRef, Error> {
        Err(Error::new(
            crate::exception::Class::NoSuchMetadata,
            format!(
                "The stub validator has no metadata for \"{}\".",
                value.debug_type()
            ),
        ))
    }

    fn has_metadata_for(&self, _value: &Value) -> bool {
        false
    }
}

impl ValidatorInterface for StubValidator {
    fn validate(
        &self,
        _value: &Value,
        _constraints: Option<Constraints>,
        _groups: Option<Groups>,
    ) -> Result<ConstraintViolationList, Error> {
        let mut call = lock(&self.call);
        let violations = lock(&self.expected_violations)
            .get(*call)
            .cloned()
            .unwrap_or_default();
        *call += 1;
        Ok(violations)
    }

    fn validate_property(
        &self,
        _object: &Object,
        _property_name: &str,
        _groups: Option<Groups>,
    ) -> Result<ConstraintViolationList, Error> {
        Ok(ConstraintViolationList::new())
    }

    fn validate_property_value(
        &self,
        _object_or_class: &Value,
        _property_name: &str,
        _value: &Value,
        _groups: Option<Groups>,
    ) -> Result<ConstraintViolationList, Error> {
        Ok(ConstraintViolationList::new())
    }

    fn start_context(&self, _root: Value) -> Box<dyn ContextualValidatorInterface> {
        Box::new(NoContext)
    }

    fn in_context<'a>(
        &self,
        context: &'a mut ExecutionContext,
    ) -> Box<dyn ContextualValidatorInterface + 'a> {
        Box::new(AssertingContextualValidator {
            context,
            expectations: self.expectations.clone(),
        })
    }
}

/// The stub's `startContext()`, which upstream's tests never call.
struct NoContext;

impl ContextualValidatorInterface for NoContext {
    fn at_path(&mut self, _path: &str) -> Result<(), Error> {
        Ok(())
    }

    fn validate(
        &mut self,
        _value: &Value,
        _constraints: Option<Constraints>,
        _groups: Option<Groups>,
    ) -> Result<(), Error> {
        Ok(())
    }

    fn validate_property(
        &mut self,
        _object: &Object,
        _property_name: &str,
        _groups: Option<Groups>,
    ) -> Result<(), Error> {
        Ok(())
    }

    fn validate_property_value(
        &mut self,
        _object_or_class: &Value,
        _property_name: &str,
        _value: &Value,
        _groups: Option<Groups>,
    ) -> Result<(), Error> {
        Ok(())
    }

    fn get_violations(&self) -> ConstraintViolationList {
        ConstraintViolationList::new()
    }
}

/// `AssertingContextualValidator`: checks each nested call against the
/// expectations, in order.
pub struct AssertingContextualValidator<'a> {
    context: &'a mut ExecutionContext,
    expectations: Shared<Expectations>,
}

impl ContextualValidatorInterface for AssertingContextualValidator<'_> {
    fn at_path(&mut self, path: &str) -> Result<(), Error> {
        let mut expectations = lock(&self.expectations);
        assert!(
            !expectations.expect_no_validate,
            "No validation calls have been expected."
        );
        expectations.at_path_calls += 1;
        let call = expectations.at_path_calls;
        let Some(expected) = expectations.expected_at_path.remove(&call) else {
            panic!("Validation for property path \"{path}\" was not expected.");
        };
        assert_eq!(expected, path);
        Ok(())
    }

    fn validate(
        &mut self,
        value: &Value,
        constraints: Option<Constraints>,
        groups: Option<Groups>,
    ) -> Result<(), Error> {
        let expected = {
            let mut expectations = lock(&self.expectations);
            assert!(
                !expectations.expect_no_validate,
                "No validation calls have been expected."
            );
            expectations.validate_calls += 1;
            let call = expectations.validate_calls;
            expectations.expected_validate.remove(&call)
        };
        let Some(expected) = expected else {
            return Ok(());
        };
        assert_eq!(&expected.value, value);
        (expected.constraints)(constraints.as_ref());
        assert_eq!(expected.group, groups);
        if let Some(violation) = expected.violation {
            self.context.add_violation(
                violation.get_message().clone(),
                violation.get_parameters().clone(),
            )?;
        }
        Ok(())
    }

    fn validate_property(
        &mut self,
        _object: &Object,
        _property_name: &str,
        _groups: Option<Groups>,
    ) -> Result<(), Error> {
        Ok(())
    }

    fn validate_property_value(
        &mut self,
        _object_or_class: &Value,
        _property_name: &str,
        _value: &Value,
        _groups: Option<Groups>,
    ) -> Result<(), Error> {
        Ok(())
    }

    fn get_violations(&self) -> ConstraintViolationList {
        self.context.get_violations().clone()
    }
}

/// `ConstraintValidatorTestCase`: the state of one test.
pub struct ConstraintValidatorTestCase {
    pub context: ExecutionContext,
    pub validator: ConstraintValidatorRef,
    pub group: String,
    pub metadata: Option<MetadataRef>,
    pub object: Option<Object>,
    pub value: Value,
    pub root: Value,
    pub property_path: String,
    pub constraint: ConstraintRef,
    create_validator: fn() -> ConstraintValidatorRef,
    expected_violations: Shared<Vec<ConstraintViolationList>>,
    call: Shared<usize>,
    expectations: Shared<Expectations>,
    /// The default locale before `setUp()` set `en`.
    default_locale: String,
}

impl ConstraintValidatorTestCase {
    /// `setUp()` with the validator `createValidator()` returns.
    pub fn new(create_validator: fn() -> ConstraintValidatorRef) -> Self {
        let constraint: ConstraintRef = Arc::new(NotNull::new(None, Common::default()));
        let expected_violations = Arc::new(Mutex::new(Vec::new()));
        let call = Arc::new(Mutex::new(0));
        let expectations = Arc::new(Mutex::new(Expectations::new()));
        let default_locale = php2rs_compatibility_tools::intl::Locale::get_default();
        php2rs_compatibility_tools::intl::Locale::set_default("en");
        let mut test = Self {
            context: placeholder_context(),
            validator: create_validator(),
            group: "MyGroup".to_owned(),
            metadata: None,
            object: None,
            value: Value::from("InvalidValue"),
            root: Value::from("root"),
            property_path: "property.path".to_owned(),
            constraint,
            create_validator,
            expected_violations,
            call,
            expectations,
            default_locale,
        };
        test.context = test.create_context();
        test
    }

    /// `createContext()`.
    pub fn create_context(&self) -> ExecutionContext {
        let validator = Arc::new(StubValidator {
            expected_violations: self.expected_violations.clone(),
            call: self.call.clone(),
            expectations: self.expectations.clone(),
        });
        let mut context = ExecutionContext::new(
            validator,
            self.root.clone(),
            Arc::new(EchoTranslator),
            TranslationDomain::Default,
        );
        context.set_group(Some(&self.group));
        context.set_node(
            self.value.clone(),
            self.object.clone(),
            self.metadata.clone(),
            &self.property_path,
        );
        context.set_constraint(self.constraint.clone());
        context
    }

    /// `validate($value, $constraint)`.
    pub fn validate(&mut self, value: &Value, constraint: &dyn Constraint) -> Result<(), Error> {
        self.validator
            .validate(value, constraint, &mut self.context)
    }

    /// `validate($value, $constraint)` for a constraint struct.
    pub fn validate_with(
        &mut self,
        value: impl Into<Value>,
        constraint: &dyn Constraint,
    ) -> Result<(), Error> {
        self.validate(&value.into(), constraint)
    }

    /// `setGroup($group)`.
    pub fn set_group(&mut self, group: Option<&str>) {
        if let Some(group) = group {
            group.clone_into(&mut self.group);
        }
        self.context.set_group(group);
    }

    /// `setObject($object)` with the object's metadata.
    pub fn set_object(&mut self, object: Option<Object>, metadata: Option<MetadataRef>) {
        self.object = object;
        self.metadata = metadata;
        self.reset_node();
    }

    /// `setValue($value)`.
    pub fn set_value(&mut self, value: Value) {
        self.value = value;
        self.reset_node();
    }

    /// `setRoot($root)`.
    pub fn set_root(&mut self, root: Value) {
        self.root = root;
        self.context = self.create_context();
    }

    /// `setPropertyPath($propertyPath)`.
    pub fn set_property_path(&mut self, property_path: &str) {
        property_path.clone_into(&mut self.property_path);
        self.reset_node();
    }

    fn reset_node(&mut self) {
        self.context.set_node(
            self.value.clone(),
            self.object.clone(),
            self.metadata.clone(),
            &self.property_path,
        );
    }

    /// `expectNoValidate()`.
    pub fn expect_no_validate(&self) {
        lock(&self.expectations).expect_no_validate = true;
    }

    fn expect_validation(
        &self,
        call: i64,
        property_path: Option<&str>,
        value: Value,
        group: Option<Groups>,
        constraints: ConstraintsCheck,
        violation: Option<ConstraintViolation>,
    ) {
        let mut expectations = lock(&self.expectations);
        if let Some(path) = property_path {
            expectations.expected_at_path.insert(call, path.to_owned());
        }
        expectations.expected_validate.insert(
            call,
            ExpectedValidate {
                value,
                group,
                constraints,
                violation,
            },
        );
    }

    /// `expectValidateAt($i, $propertyPath, $value, $group)`: the
    /// constraints are none, `[]` or a `Valid`.
    ///
    /// # Panics
    ///
    /// When the call does not match (a failed test).
    pub fn expect_validate_at(
        &self,
        i: i64,
        property_path: &str,
        value: Value,
        group: Option<Groups>,
    ) {
        self.expect_validation(
            i,
            Some(property_path),
            value,
            group,
            Box::new(|passed| {
                let ok = match passed {
                    None => true,
                    Some(Constraints::List(list)) => list.is_empty(),
                    Some(Constraints::One(one)) => one.downcast_ref::<Valid>().is_some(),
                };
                assert!(ok, "the constraints are null, [] or a Valid instance");
            }),
            None,
        );
    }

    /// `expectValidateValue($i, $value, $constraints, $group)`.
    pub fn expect_validate_value(
        &self,
        i: i64,
        value: Value,
        constraints: Vec<ConstraintRef>,
        group: Option<Groups>,
    ) {
        self.expect_validation(i, None, value, group, list_check(constraints), None);
    }

    /// `expectFailingValueValidation($i, $value, $constraints, $group,
    /// $violation)`.
    pub fn expect_failing_value_validation(
        &self,
        i: i64,
        value: Value,
        constraints: Vec<ConstraintRef>,
        group: Option<Groups>,
        violation: ConstraintViolation,
    ) {
        self.expect_validation(
            i,
            None,
            value,
            group,
            list_check(constraints),
            Some(violation),
        );
    }

    /// `expectValidateValueAt($i, $propertyPath, $value, $constraints,
    /// $group)`.
    ///
    /// # Panics
    ///
    /// When the call does not match (a failed test).
    pub fn expect_validate_value_at(
        &self,
        i: i64,
        property_path: &str,
        value: Value,
        constraints: Constraints,
        group: Option<Groups>,
    ) {
        self.expect_validation(
            i,
            Some(property_path),
            value,
            group,
            Box::new(move |passed| {
                assert!(
                    passed == Some(&constraints),
                    "expected the constraints {constraints:?}, got {passed:?}"
                );
            }),
            None,
        );
    }

    /// `expectViolationsAt($i, $value, $constraint)`: runs the
    /// constraint's own validator on `value` in a new context and makes
    /// the stub's next `validate()` answer its violations.
    pub fn expect_violations_at(
        &self,
        _i: i64,
        value: &Value,
        constraint: &dyn Constraint,
    ) -> Result<ConstraintViolationList, Error> {
        let mut context = self.create_context();
        let validator = crate::constraints::new_validator(&constraint.validated_by())
            .unwrap_or_else(|| (self.create_validator)());
        validator.validate(value, constraint, &mut context)?;
        let violations = context.get_violations().clone();
        lock(&self.expected_violations).push(violations.clone());
        Ok(violations)
    }

    /// `assertNoViolation()`.
    ///
    /// # Panics
    ///
    /// When there is a violation (a failed test).
    pub fn assert_no_violation(&self) {
        let count = self.context.get_violations().count();
        assert_eq!(count, 0, "0 violation expected. Got {count}.");
    }

    /// `buildViolation($message)`.
    pub fn build_violation(&self, message: impl Into<Message>) -> ConstraintViolationAssertion<'_> {
        ConstraintViolationAssertion::new(
            &self.context,
            message.into(),
            Some(self.constraint.clone()),
            Vec::new(),
        )
    }
}

/// `assertEquals($constraints, $passedConstraints)` after
/// `(array) $passedConstraints`.
fn list_check(constraints: Vec<ConstraintRef>) -> ConstraintsCheck {
    Box::new(move |passed| {
        let passed = passed.map_or_else(Vec::new, Constraints::to_list);
        assert!(
            crate::constraint::constraints_eq(&constraints, &passed),
            "expected the constraints {constraints:?}, got {passed:?}"
        );
    })
}

impl ConstraintValidatorTestCase {
    /// `AssertingContextualValidator::__destruct()`: every expected nested
    /// call was made, else the message of its `ExpectationFailedException`.
    ///
    /// # Errors
    ///
    /// The message when an expected call was not made.
    pub fn verify_expectations(&self) -> Result<(), String> {
        let expectations = lock(&self.expectations);
        if !expectations.expected_at_path.is_empty() {
            return Err("Some expected validation calls for paths were not done.".to_owned());
        }
        if !expectations.expected_validate.is_empty() {
            return Err("Some expected validation calls for values were not done.".to_owned());
        }
        Ok(())
    }
}

/// `tearDown()` and `__destruct()`: every expected nested call was made.
impl Drop for ConstraintValidatorTestCase {
    fn drop(&mut self) {
        php2rs_compatibility_tools::intl::Locale::set_default(&self.default_locale);
        if std::thread::panicking() {
            return;
        }
        assert_eq!(self.verify_expectations(), Ok(()));
    }
}

/// A context for the moment before `createContext()` runs.
fn placeholder_context() -> ExecutionContext {
    ExecutionContext::new(
        Arc::new(StubValidator {
            expected_violations: Arc::new(Mutex::new(Vec::new())),
            call: Arc::new(Mutex::new(0)),
            expectations: Arc::new(Mutex::new(Expectations::new())),
        }),
        Value::Null,
        Arc::new(EchoTranslator),
        TranslationDomain::Default,
    )
}

/// `ConstraintViolationAssertion`: an expected violation, then
/// `assertRaised()`.
pub struct ConstraintViolationAssertion<'a> {
    context: &'a ExecutionContext,
    message: Message,
    constraint: Option<ConstraintRef>,
    assertions: Vec<ConstraintViolation>,
    parameters: PhpArray,
    invalid_value: Value,
    property_path: String,
    plural: Option<i64>,
    code: Option<String>,
    cause: Value,
}

impl<'a> ConstraintViolationAssertion<'a> {
    fn new(
        context: &'a ExecutionContext,
        message: Message,
        constraint: Option<ConstraintRef>,
        assertions: Vec<ConstraintViolation>,
    ) -> Self {
        Self {
            context,
            message,
            constraint,
            assertions,
            parameters: PhpArray::new(),
            invalid_value: Value::from("InvalidValue"),
            property_path: "property.path".to_owned(),
            plural: None,
            code: None,
            cause: Value::Null,
        }
    }

    /// `atPath($path)`.
    #[must_use]
    pub fn at_path(mut self, path: &str) -> Self {
        path.clone_into(&mut self.property_path);
        self
    }

    /// `setParameter($key, $value)`.
    #[must_use]
    pub fn set_parameter(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.parameters.insert(key, value.into());
        self
    }

    /// `setParameters($parameters)`.
    #[must_use]
    pub fn set_parameters(mut self, parameters: PhpArray) -> Self {
        self.parameters = parameters;
        self
    }

    /// `setTranslationDomain($translationDomain)`: ignored, as upstream.
    #[must_use]
    pub const fn set_translation_domain(self, _translation_domain: Option<&str>) -> Self {
        self
    }

    /// `setInvalidValue($invalidValue)`.
    #[must_use]
    pub fn set_invalid_value(mut self, invalid_value: impl Into<Value>) -> Self {
        self.invalid_value = invalid_value.into();
        self
    }

    /// `setPlural($number)`.
    #[must_use]
    pub const fn set_plural(mut self, number: i64) -> Self {
        self.plural = Some(number);
        self
    }

    /// `setCode($code)`.
    #[must_use]
    pub fn set_code(mut self, code: &str) -> Self {
        self.code = Some(code.to_owned());
        self
    }

    /// `setCause($cause)`.
    #[must_use]
    pub fn set_cause(mut self, cause: Value) -> Self {
        self.cause = cause;
        self
    }

    /// `buildNextViolation($message)`.
    #[must_use]
    pub fn build_next_violation(self, message: impl Into<Message>) -> Self {
        let mut assertions = self.assertions.clone();
        assertions.push(self.get_violation());
        Self::new(self.context, message.into(), self.constraint, assertions)
    }

    /// `assertRaised()`.
    ///
    /// # Panics
    ///
    /// When the violations differ (a failed test).
    pub fn assert_raised(self) {
        let mut expected = self.assertions.clone();
        expected.push(self.get_violation());
        let violations: Vec<&ConstraintViolation> =
            self.context.get_violations().iter().map(|v| &**v).collect();
        assert_eq!(
            expected.len(),
            violations.len(),
            "{} violation(s) expected. Got {}.",
            expected.len(),
            violations.len()
        );
        for (expected, actual) in expected.iter().zip(violations) {
            assert_eq!(expected, actual);
        }
    }

    fn get_violation(&self) -> ConstraintViolation {
        ConstraintViolation::new(
            self.message.clone(),
            Some(self.message.to_php_string()),
            self.parameters.clone(),
            self.context.get_root().clone(),
            Some(self.property_path.clone()),
            self.invalid_value.clone(),
        )
        .with_plural(self.plural)
        .with_code(self.code.clone())
        .with_constraint(self.constraint.clone())
        .with_cause(self.cause.clone())
    }
}
