//! `RecursiveValidatorTest`: constraints passed to violations, `Valid`
//! groups, getter constraints, constraint hashes and the property
//! existence check.
//!
//! Upstream: symfony/validator Tests/Validator/RecursiveValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::engine;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_validator::constraint::{Constraint, ConstraintBase};
use php2rs_rustfony_validator::constraint_validator::ConstraintValidatorInterface;
use php2rs_rustfony_validator::constraint_validator_factory::ConstraintValidatorFactory;
use php2rs_rustfony_validator::constraints::all::All;
use php2rs_rustfony_validator::constraints::collection::{Collection, CollectionOptions, Field};
use php2rs_rustfony_validator::constraints::existence::{Optional, Required};
use php2rs_rustfony_validator::constraints::group_sequence::GroupSequence;
use php2rs_rustfony_validator::constraints::is_false::IsFalse;
use php2rs_rustfony_validator::constraints::is_null::IsNull;
use php2rs_rustfony_validator::constraints::is_true::IsTrue;
use php2rs_rustfony_validator::constraints::length::{Length, LengthOptions};
use php2rs_rustfony_validator::constraints::not_blank::{NotBlank, NotBlankOptions};
use php2rs_rustfony_validator::constraints::not_null::NotNull;
use php2rs_rustfony_validator::constraints::valid::Valid;
use php2rs_rustfony_validator::constraints::{Common, composite};
use php2rs_rustfony_validator::context::execution_context::ExecutionContext;
use php2rs_rustfony_validator::context::execution_context_factory::ExecutionContextFactory;
use php2rs_rustfony_validator::exception::Class;
use php2rs_rustfony_validator::groups::Groups;
use php2rs_rustfony_validator::mapping::class_metadata::{ClassMetadata, SharedClassMetadata};
use php2rs_rustfony_validator::validator::recursive_validator::RecursiveValidator;
use php2rs_rustfony_validator::validator::{Constraints, ValidatorInterface};
use php2rs_rustfony_validator::violation::constraint_violation_builder::TranslationDomain;
use php2rs_rustfony_validator::{ConstraintRef, Error};
use symfony_translation_contracts::translator_trait::TranslatorTrait;

use super::{call, entity_class, new_entity, new_reference, set, set_up};
use crate::class_def::{entity_parent, entity_with_grouped_constraint_on_methods, fixture};
use crate::common::{TestResult, shared};
use crate::fixtures::FailingConstraint;

/// `Common` with these groups.
fn in_groups(groups: &[&str]) -> Common {
    Common {
        groups: Some(groups.iter().map(|g| (*g).to_owned()).collect()),
        ..Common::default()
    }
}

/// `new NotBlank(groups: $groups)`, or `new NotBlank()` for none.
fn not_blank(groups: &[&str]) -> ConstraintRef {
    let common = if groups.is_empty() {
        Common::default()
    } else {
        in_groups(groups)
    };
    shared(NotBlank::new(NotBlankOptions {
        common,
        ..NotBlankOptions::default()
    }))
}

/// `new NotNull(groups: $groups)`, or `new NotNull()` for none.
fn not_null(groups: &[&str]) -> ConstraintRef {
    let common = if groups.is_empty() {
        Common::default()
    } else {
        in_groups(groups)
    };
    shared(NotNull::new(None, common))
}

/// The class of the constraint of violation `index`.
fn constraint_class(
    violations: &php2rs_rustfony_validator::constraint_violation_list::ConstraintViolationList,
    index: i64,
) -> Result<String, Error> {
    Ok(violations
        .get(index)?
        .get_constraint()
        .map_or_else(String::new, |constraint| constraint.class().to_owned()))
}

#[test]
fn testPassConstraintToViolation() -> TestResult {
    let test = set_up();
    let constraint: ConstraintRef = shared(FailingConstraint::default());

    let violations = test.validate(
        &Value::string("Foobar"),
        Some(Constraints::One(constraint.clone())),
        None,
    )?;

    assert_eq!(violations.count(), 1);
    assert!(
        violations
            .get(0)?
            .get_constraint()
            .is_some_and(|c| Arc::ptr_eq(c, &constraint))
    );
    Ok(())
}

/// The entity of the `Valid` group tests: `firstName` and
/// `childA->value` set to `$value`.
fn entity_with_child(value: &Value) -> Value {
    let entity = new_entity();
    set(&entity, "firstName", value.clone());
    let reference = new_reference();
    set(&reference, "value", value.clone());
    set(&entity, "childA", reference);
    entity
}

#[test]
fn testNestedObjectIsNotValidatedIfGroupInValidConstraintIsNotValidated() -> TestResult {
    let test = set_up();
    let entity = entity_with_child(&Value::string(""));

    test.metadata()
        .add_property_constraint("firstName", not_blank(&["group1"]))?;
    test.metadata()
        .add_property_constraint("childA", shared(Valid::new(in_groups(&["group1"]), None)))?;
    test.reference_metadata()
        .add_property_constraint("value", not_blank(&[]))?;

    let violations = test
        .validator
        .validate(&entity, None, Some(Groups::List(Vec::new())))?;

    assert_eq!(violations.count(), 0);
    Ok(())
}

#[test]
fn testNestedObjectIsValidatedIfGroupInValidConstraintIsValidated() -> TestResult {
    let test = set_up();
    let entity = entity_with_child(&Value::string(""));

    test.metadata()
        .add_property_constraint("firstName", not_blank(&["group1"]))?;
    test.metadata()
        .add_property_constraint("childA", shared(Valid::new(in_groups(&["group1"]), None)))?;
    test.reference_metadata()
        .add_property_constraint("value", not_blank(&["group1"]))?;

    let violations =
        test.validator
            .validate(&entity, None, Some(Groups::from(["Default", "group1"])))?;

    assert_eq!(violations.count(), 2);
    Ok(())
}

#[test]
fn testNestedObjectIsValidatedInMultipleGroupsIfGroupInValidConstraintIsValidated() -> TestResult {
    let test = set_up();
    let entity = entity_with_child(&Value::Null);

    test.metadata()
        .add_property_constraint("firstName", not_blank(&[]))?;
    test.metadata().add_property_constraint(
        "childA",
        shared(Valid::new(in_groups(&["group1", "group2"]), None)),
    )?;
    test.reference_metadata()
        .add_property_constraint("value", not_blank(&["group1"]))?;
    test.reference_metadata()
        .add_property_constraint("value", not_null(&["group2"]))?;

    let violations = test.validator.validate(
        &entity,
        None,
        Some(Groups::from(["Default", "group1", "group2"])),
    )?;

    assert_eq!(violations.count(), 3);
    Ok(())
}

#[test]
fn testGroupedMethodConstraintValidateInSequence() -> TestResult {
    let test = set_up();
    let mut metadata = ClassMetadata::new(&fixture("EntityWithGroupedConstraintOnMethods"));
    metadata.add_property_constraint("bar", not_null(&["Foo"]))?;
    metadata.add_getter_method_constraint(
        "validInFoo",
        "isValidInFoo",
        shared(IsTrue::new(None, in_groups(&["Foo"]))),
    )?;
    metadata.add_getter_method_constraint("bar", "getBar", not_null(&["Bar"]))?;

    test.metadata_factory
        .add_metadata(&SharedClassMetadata::new(metadata));

    let entity = entity_with_grouped_constraint_on_methods().value(&[])?;
    let groups = GroupSequence::new(["EntityWithGroupedConstraintOnMethods", "Foo", "Bar"]);

    let violations = test
        .validator
        .validate(&entity, None, Some(Groups::from(groups)))?;

    assert_eq!(violations.count(), 2);
    assert_eq!(constraint_class(&violations, 0)?, NotNull::CLASS);
    assert_eq!(constraint_class(&violations, 1)?, IsTrue::CLASS);
    Ok(())
}

#[test]
fn testValidConstraintOnGetterReturningNull() -> TestResult {
    let test = set_up();
    let mut metadata = ClassMetadata::new(&fixture("NestedAttribute\\EntityParent"));
    metadata.add_getter_constraint("child", shared(Valid::default()))?;

    test.metadata_factory
        .add_metadata(&SharedClassMetadata::new(metadata));

    let violations = test
        .validator
        .validate(&entity_parent().value(&[])?, None, None)?;

    assert_eq!(violations.count(), 0);
    Ok(())
}

#[test]
fn testNotNullConstraintOnGetterReturningNull() -> TestResult {
    let test = set_up();
    let mut metadata = ClassMetadata::new(&fixture("NestedAttribute\\EntityParent"));
    metadata.add_getter_constraint("child", not_null(&[]))?;

    test.metadata_factory
        .add_metadata(&SharedClassMetadata::new(metadata));

    let violations = test
        .validator
        .validate(&entity_parent().value(&[])?, None, None)?;

    assert_eq!(violations.count(), 1);
    assert_eq!(constraint_class(&violations, 0)?, NotNull::CLASS);
    Ok(())
}

/// `TestConstraintHashesDoNotCollide` (declared in the test file).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TestConstraintHashesDoNotCollide {
    pub base: ConstraintBase,
}

impl TestConstraintHashesDoNotCollide {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Validator\\Tests\\Validator\\TestConstraintHashesDoNotCollide";

    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties
    }
}

php2rs_rustfony_validator::constraint!(TestConstraintHashesDoNotCollide {});

/// `TestConstraintHashesDoNotCollideValidator` (declared in the test
/// file).
pub struct TestConstraintHashesDoNotCollideValidator;

impl ConstraintValidatorInterface for TestConstraintHashesDoNotCollideValidator {
    fn validate(
        &self,
        value: &Value,
        _constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        if value
            .as_object()
            .is_none_or(|object| object.class() != entity_class())
        {
            return Err(Error::new(
                Class::Php(Box::new(php2rs_compatibility_tools::value::Thrown::new(
                    "LogicException",
                    "",
                    0,
                ))),
                "",
            ));
        }

        let validator = context.get_validator();
        {
            let mut contextual = validator.in_context(context);
            contextual.at_path("data")?;
            contextual.validate(value, Some(Constraints::One(not_null(&[]))), None)?;
            contextual.validate(value, Some(Constraints::One(not_null(&[]))), None)?;
            contextual.validate(
                value,
                Some(Constraints::One(shared(IsFalse::default_constraint()))),
                None,
            )?;
        }

        let mut contextual = validator.in_context(context);
        contextual.validate(
            value,
            None,
            Some(Groups::from(GroupSequence::new(["should_pass"]))),
        )?;
        contextual.validate(
            value,
            None,
            Some(Groups::from(GroupSequence::new(["should_fail"]))),
        )
    }
}

#[test]
fn testValidatedConstraintsHashesDoNotCollide() -> TestResult {
    let test = set_up();
    let mut metadata = ClassMetadata::new(&entity_class());
    metadata.add_property_constraint("initialized", not_null(&["should_pass"]))?;
    metadata.add_property_constraint(
        "initialized",
        shared(IsNull::new(None, in_groups(&["should_fail"]))),
    )?;

    test.metadata_factory
        .add_metadata(&SharedClassMetadata::new(metadata));

    let entity = new_entity();
    set(
        &entity,
        "data",
        php2rs_compatibility_tools::value::object::StdClass::object(PhpArray::new()),
    );

    let violations = test.validator.validate(
        &entity,
        Some(Constraints::One(shared(
            TestConstraintHashesDoNotCollide::default(),
        ))),
        None,
    )?;

    assert_eq!(violations.count(), 2);
    Ok(())
}

#[test]
fn testValidatedConstraintsHashesDoNotCollideWithSameConstraintValidatingDifferentProperties()
-> TestResult {
    let test = set_up();
    let value = php2rs_compatibility_tools::value::object::StdClass::object(PhpArray::new());

    let entity = new_entity();
    set(&entity, "firstName", value.clone());
    call(&entity, "setLastName", &[value]);

    let mut validator = test.validator.start_context(entity.clone());

    let constraint: ConstraintRef = shared(IsNull::default_constraint());
    let Value::Object(object) = &entity else {
        panic!("an object");
    };
    validator.at_path("firstName")?;
    validator.validate(
        &engine::read_property(object, "firstName")?,
        Some(Constraints::One(constraint.clone())),
        None,
    )?;
    validator.at_path("lastName")?;
    validator.validate(
        &call(&entity, "getLastName", &[]),
        Some(Constraints::One(constraint)),
        None,
    )?;

    assert_eq!(validator.get_violations().count(), 2);
    Ok(())
}

/// `new RecursiveValidator(..., [], null, true)`: with the property
/// existence check.
fn validator_with_existence_check(test: &super::Test) -> Arc<RecursiveValidator> {
    let translator = Arc::new(TranslatorTrait::default());
    let context_factory = Arc::new(ExecutionContextFactory::new(
        translator,
        TranslationDomain::Default,
    ));
    RecursiveValidator::new(
        context_factory,
        test.metadata_factory.clone(),
        Arc::new(ConstraintValidatorFactory::default()),
        Vec::new(),
        None,
        true,
    )
}

#[test]
fn testValidatePropertyWithExistenceCheckThrowsOnNonExistentProperty() {
    let test = set_up();
    let validator = validator_with_existence_check(&test);

    let entity = new_entity();
    let Value::Object(object) = &entity else {
        panic!("an object");
    };
    let Err(error) = validator.validate_property(object, "nonExistent", None) else {
        panic!("expected ValidatorException");
    };

    assert!(matches!(error.class, Class::Validator));
    assert_eq!(
        error.message,
        format!(
            "The property \"nonExistent\" does not exist in class \"{}\".",
            entity_class()
        )
    );
}

#[test]
fn testValidatePropertyValueWithExistenceCheckThrowsOnNonExistentProperty() {
    let test = set_up();
    let validator = validator_with_existence_check(&test);

    let Err(error) = validator.validate_property_value(
        &new_entity(),
        "nonExistent",
        &Value::string("foo"),
        None,
    ) else {
        panic!("expected ValidatorException");
    };

    assert!(matches!(error.class, Class::Validator));
    assert!(
        error
            .message
            .contains("The property \"nonExistent\" does not exist")
    );
}

#[test]
fn testValidatePropertyWithoutExistenceCheckDoesNotThrowOnNonExistentProperty() -> TestResult {
    let test = set_up();
    let entity = new_entity();

    let violations = test.validate_property(&entity, "nonExistent", None)?;

    assert_eq!(violations.count(), 0);
    Ok(())
}

#[test]
fn testCollectionConstraintViolationHasCorrectContext() -> TestResult {
    let test = set_up();
    let mut data = PhpArray::new();
    data.insert("foo", Value::from("fooValue"));

    // Missing field must not be the first in the collection validation
    let constraint: ConstraintRef = shared(Collection::new(
        Some(vec![
            (Key::from("foo"), Field::from(not_null(&[]))),
            (Key::from("bar"), Field::from(not_null(&[]))),
        ]),
        CollectionOptions::default(),
    )?);

    let violations = test.validate(
        &Value::Array(data),
        Some(Constraints::One(constraint.clone())),
        None,
    )?;

    assert_eq!(violations.count(), 1);
    assert!(
        violations
            .get(0)?
            .get_constraint()
            .is_some_and(|c| Arc::ptr_eq(c, &constraint))
    );
    Ok(())
}

/// `new Length(min: 2, groups: ['two'])`.
fn length_2_in_two() -> Result<ConstraintRef, Error> {
    Ok(shared(Length::new(LengthOptions {
        min: Some(2),
        common: in_groups(&["two"]),
        ..LengthOptions::default()
    })?))
}

/// `$entity->data = ['one' => 't', 'two' => '']`.
fn entity_with_data() -> Value {
    let entity = new_entity();
    let mut data = PhpArray::new();
    data.insert("one", Value::from("t"));
    data.insert("two", Value::from(""));
    set(&entity, "data", Value::Array(data));
    entity
}

#[test]
fn testCollectionConstraintValidateAllGroupsForNestedConstraints() -> TestResult {
    let test = set_up();
    test.metadata().add_property_constraint(
        "data",
        shared(Collection::new(
            Some(vec![
                (
                    Key::from("one"),
                    Field::from(vec![not_blank(&["one"]), length_2_in_two()?]),
                ),
                (Key::from("two"), Field::from(vec![not_blank(&["two"])])),
            ]),
            CollectionOptions::default(),
        )?),
    )?;

    let entity = entity_with_data();

    let violations = test
        .validator
        .validate(&entity, None, Some(Groups::from(["one", "two"])))?;

    assert_eq!(violations.count(), 2);
    assert_eq!(constraint_class(&violations, 0)?, Length::CLASS);
    assert_eq!(constraint_class(&violations, 1)?, NotBlank::CLASS);
    Ok(())
}

#[test]
fn testAllConstraintValidateAllGroupsForNestedConstraints() -> TestResult {
    let test = set_up();
    test.metadata().add_property_constraint(
        "data",
        shared(All::new(
            composite::list([not_blank(&["one"]), length_2_in_two()?]),
            Common::default(),
        )?),
    )?;

    let entity = entity_with_data();

    let violations = test
        .validator
        .validate(&entity, None, Some(Groups::from(["one", "two"])))?;

    assert_eq!(violations.count(), 3);
    assert_eq!(constraint_class(&violations, 0)?, NotBlank::CLASS);
    assert_eq!(constraint_class(&violations, 1)?, Length::CLASS);
    assert_eq!(constraint_class(&violations, 2)?, Length::CLASS);
    Ok(())
}

#[test]
fn testRequiredConstraintIsIgnored() -> TestResult {
    let test = set_up();

    let violations = test.validator.validate(
        &Value::Array(PhpArray::new()),
        Some(Constraints::One(shared(Required::new(
            Vec::new(),
            Common::default(),
        )?))),
        None,
    )?;

    assert_eq!(violations.count(), 0);
    Ok(())
}

#[test]
fn testOptionalConstraintIsIgnored() -> TestResult {
    let test = set_up();

    let violations = test.validator.validate(
        &Value::Array(PhpArray::new()),
        Some(Constraints::One(shared(Optional::new(
            Vec::new(),
            Common::default(),
        )?))),
        None,
    )?;

    assert_eq!(violations.count(), 0);
    Ok(())
}
