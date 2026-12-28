//! Port of SequentiallyValidatorTest.php. `Validation::createValidator()`
//! is a `RecursiveValidator` with a metadata factory without a loader and
//! the default validator factory, as `ValidatorBuilder` builds it.
//!
//! Upstream: symfony/validator Tests/Constraints/SequentiallyValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::ArrayIterator;
use php2rs_compatibility_tools::value::reflection::engine;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraint::{Constraint, ConstraintBase};
use php2rs_rustfony_validator::constraint_validator::ConstraintValidatorInterface;
use php2rs_rustfony_validator::constraint_validator_factory::{
    ConstraintValidatorFactory, ConstraintValidatorRef,
};
use php2rs_rustfony_validator::constraint_violation::ConstraintViolation;
use php2rs_rustfony_validator::constraint_violation_list::ConstraintViolationList;
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::abstract_comparison::ComparisonOptions;
use php2rs_rustfony_validator::constraints::arguments::{self, Signature};
use php2rs_rustfony_validator::constraints::comparisons::{GreaterThan, NotEqualTo};
use php2rs_rustfony_validator::constraints::composite::list;
use php2rs_rustfony_validator::constraints::compound::Compound;
use php2rs_rustfony_validator::constraints::group_sequence::GroupSequence;
use php2rs_rustfony_validator::constraints::not_blank::NotBlank;
use php2rs_rustfony_validator::constraints::range::{Range, RangeOptions};
use php2rs_rustfony_validator::constraints::regex::{Regex, RegexOptions};
use php2rs_rustfony_validator::constraints::sequentially::{Sequentially, SequentiallyValidator};
use php2rs_rustfony_validator::constraints::type_constraint::Type;
use php2rs_rustfony_validator::constraints::valid::Valid;
use php2rs_rustfony_validator::context::execution_context::ExecutionContext;
use php2rs_rustfony_validator::context::execution_context_factory::ExecutionContextFactory;
use php2rs_rustfony_validator::exception::Class;
use php2rs_rustfony_validator::groups::{Group, Groups};
use php2rs_rustfony_validator::mapping::factory::lazy_loading_metadata_factory::LazyLoadingMetadataFactory;
use php2rs_rustfony_validator::mapping::serialization::{
    serialize_constraint, unserialize_constraint,
};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;
use php2rs_rustfony_validator::validation::create_validator_builder;
use php2rs_rustfony_validator::validator::recursive_validator::RecursiveValidator;
use php2rs_rustfony_validator::validator::{Constraints, ValidatorInterface};
use php2rs_rustfony_validator::violation::constraint_violation_builder::TranslationDomain;
use php2rs_rustfony_validator::{ConstraintRef, Error};
use symfony_translation_contracts::translator_trait::TranslatorTrait;

use crate::class_def::{ClassDef, declare_fixtures};
use crate::common::CONSTRAINTS_TESTS;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(SequentiallyValidator))
}

fn sequentially(constraints: &[ConstraintRef], common: Common) -> Sequentially {
    match Sequentially::new(list(constraints.iter().cloned()), common) {
        Ok(constraint) => constraint,
        Err(error) => panic!("{error:?}"),
    }
}

fn ok<T>(result: Result<T, Error>) -> T {
    match result {
        Ok(value) => value,
        Err(error) => panic!("{error:?}"),
    }
}

fn groups(names: &[&str]) -> Common {
    Common {
        groups: Some(names.iter().map(|name| (*name).to_owned()).collect()),
        ..Common::default()
    }
}

#[test]
fn testWalkThroughConstraints() -> Result<(), Error> {
    let constraints: [ConstraintRef; 2] = [
        Arc::new(ok(Type::new(
            Some("number".into()),
            None,
            Common::default(),
        ))),
        Arc::new(ok(Range::new(RangeOptions {
            min: Value::Int(4),
            ..RangeOptions::default()
        }))),
    ];

    let value = Value::Int(6);

    let mut test = test_case();
    test.expect_validate_value(0, value.clone(), vec![constraints[0].clone()], None);
    test.expect_validate_value(1, value.clone(), vec![constraints[1].clone()], None);

    test.validate(&value, &sequentially(&constraints, Common::default()))?;

    test.assert_no_violation();
    Ok(())
}

#[test]
fn testStopsAtFirstConstraintWithViolations() -> Result<(), Error> {
    let constraints: [ConstraintRef; 3] = [
        Arc::new(ok(Type::new(
            Some("string".into()),
            None,
            Common::default(),
        ))),
        Arc::new(ok(Regex::new(RegexOptions {
            pattern: Some("[a-z]".to_owned()),
            ..RegexOptions::default()
        }))),
        Arc::new(ok(NotEqualTo::new(ComparisonOptions {
            value: Value::from("Foo"),
            ..ComparisonOptions::default()
        }))),
    ];

    let value = Value::from("Foo");

    let mut test = test_case();
    test.expect_validate_value(0, value.clone(), vec![constraints[0].clone()], None);
    test.expect_failing_value_validation(
        1,
        value.clone(),
        vec![constraints[1].clone()],
        None,
        ConstraintViolation::new(
            "regex error",
            None,
            PhpArray::new(),
            Value::Null,
            Some(String::new()),
            Value::Null,
        )
        .with_code(Some("regex".to_owned())),
    );

    test.validate(&value, &sequentially(&constraints, Common::default()))?;

    assert_eq!(test.context.get_violations().count(), 1);
    Ok(())
}

#[test]
fn testNestedConstraintsAreNotExecutedWhenGroupDoesNotMatch() -> Result<(), Error> {
    let validator = RecursiveValidator::new(
        Arc::new(ExecutionContextFactory::new(
            Arc::new(TranslatorTrait::default()),
            TranslationDomain::Default,
        )),
        Arc::new(LazyLoadingMetadataFactory::new(None)),
        Arc::new(ConstraintValidatorFactory::new([])),
        Vec::new(),
        None,
        false,
    );

    let constraints: [ConstraintRef; 2] = [
        Arc::new(ok(GreaterThan::new(ComparisonOptions {
            value: Value::Int(55),
            common: groups(&["senior"]),
            ..ComparisonOptions::default()
        }))),
        Arc::new(ok(Range::new(RangeOptions {
            min: Value::Int(18),
            max: Value::Int(55),
            common: groups(&["adult"]),
            ..RangeOptions::default()
        }))),
    ];

    let violations = validator.validate(
        &Value::Int(50),
        Some(php2rs_rustfony_validator::validator::Constraints::One(
            Arc::new(sequentially(&constraints, groups(&["adult", "senior"]))),
        )),
        Some(Groups::from("adult")),
    )?;

    assert_eq!(violations.count(), 0);
    Ok(())
}

/// The name of a class of the test file.
fn class(short: &str) -> String {
    format!("{CONSTRAINTS_TESTS}{short}")
}

/// `CompoundWithSequentiallyValid`: its constraints.
fn traversable_without_traversal() -> Result<Vec<ConstraintRef>, Error> {
    Ok(vec![Arc::new(sequentially(
        &[
            Arc::new(Type::new(
                Some("Traversable".into()),
                None,
                Common::default(),
            )?),
            Arc::new(Valid::new(Common::default(), Some(false))),
        ],
        Common::default(),
    ))])
}

/// `ContextualValid`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ContextualValid {
    pub base: ConstraintBase,
}

impl ContextualValid {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Validator\\Tests\\Constraints\\ContextualValid";

    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties
    }
}

php2rs_rustfony_validator::constraint!(ContextualValid {});

/// `ContextualValidValidator`.
struct ContextualValidValidator;

impl ConstraintValidatorInterface for ContextualValidValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        assert!(constraint.downcast_ref::<ContextualValid>().is_some());

        // `clone $value`: the fixture has no property set
        let copy = || match value {
            Value::Object(object) => ClassDef::of(object.class()).value(&[]).map_err(Error::php),
            other => Ok(other.clone()),
        };
        let valid = || -> ConstraintRef { Arc::new(Valid::default()) };
        let group = context.get_group().unwrap_or_default().to_owned();
        let mixed = vec![
            valid(),
            Arc::new(sequentially(&[valid()], groups(&[&group]))),
        ];
        for (path, value, constraints) in [
            ("implicit", value.clone(), None),
            ("explicit", copy()?, Some(Constraints::One(valid()))),
            ("mixed", copy()?, Some(Constraints::List(mixed))),
        ] {
            let validator = context.get_validator();
            let mut validator = validator.in_context(context);
            validator.at_path(path)?;
            validator.validate(&value, constraints, None)?;
        }
        Ok(())
    }
}

/// Registers the constraint classes of the test file, which its attributes
/// name.
pub fn register_constraints() {
    arguments::register(
        Signature {
            class: "Symfony\\Component\\Validator\\Tests\\Constraints\\CompoundWithSequentiallyValid",
            parameters: &["options", "groups", "payload"],
            required: 0,
        },
        |bound| {
            bound.take("options");
            let common = Common {
                groups: bound.groups()?,
                payload: bound.take("payload"),
            };
            Ok(Arc::new(Compound::new(
                class("CompoundWithSequentiallyValid"),
                traversable_without_traversal()?,
                common,
            )?))
        },
    );
    arguments::register(
        Signature {
            class: "Symfony\\Component\\Validator\\Tests\\Constraints\\CompoundWithValidSequence",
            parameters: &["options", "groups", "payload"],
            required: 0,
        },
        |bound| {
            bound.take("options");
            let common = Common {
                groups: bound.groups()?,
                payload: bound.take("payload"),
            };
            Ok(Arc::new(Compound::new(
                class("CompoundWithValidSequence"),
                vec![Arc::new(sequentially(
                    &[Arc::new(Valid::default())],
                    Common::default(),
                ))],
                common,
            )?))
        },
    );
    arguments::register(
        Signature {
            class: ContextualValid::CLASS,
            parameters: &["options", "groups", "payload"],
            required: 0,
        },
        |bound| {
            bound.take("options");
            Ok(Arc::new(ContextualValid {
                base: ConstraintBase::new(bound.groups()?, bound.take("payload")),
            }))
        },
    );
}

/// `Validation::createValidatorBuilder()->enableAttributeMapping()->getValidator()`.
fn attribute_validator() -> Result<Arc<RecursiveValidator>, Error> {
    declare_fixtures();
    Ok(create_validator_builder()
        .enable_attribute_mapping()?
        .set_constraint_validator_factory(Arc::new(ConstraintValidatorFactory::new([(
            format!("{}Validator", ContextualValid::CLASS),
            Arc::new(ContextualValidValidator) as ConstraintValidatorRef,
        )])))
        .get_validator())
}

/// `new $short()`: a group sequence provider returns `['first', $short]`.
fn new(short: &str) -> Value {
    declare_fixtures();
    let name = short.to_owned();
    let result = ClassDef::of(&class(short))
        .body("getGroupSequence", move |_, _| {
            Ok(Value::Array(PhpArray::list([
                Value::from("first"),
                Value::from(name.as_str()),
            ])))
        })
        .value(&[]);
    match result {
        Ok(value) => value,
        Err(error) => panic!("{error:?}"),
    }
}

/// `$object->$name = $value`.
fn set(object: &Value, name: &str, value: Value) {
    let Value::Object(object) = object else {
        panic!("an object");
    };
    if let Err(error) = engine::write_property(object, name, value) {
        panic!("{error:?}");
    }
}

/// `new $short()` with one property set.
fn with(short: &str, name: &str, value: Value) -> Value {
    let object = new(short);
    set(&object, name, value);
    object
}

/// `new SequentiallyValidChild($name)`.
fn valid_child(name: Value) -> Value {
    with("SequentiallyValidChild", "name", name)
}

fn assoc(entries: &[(&str, Value)]) -> Value {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(*key, value.clone());
    }
    Value::Array(array)
}

fn array_iterator(value: Value) -> Value {
    Value::new_object(ArrayIterator::new(PhpArray::list([value])))
}

/// The path and the code of each violation.
fn paths_and_codes(violations: &ConstraintViolationList) -> Vec<(String, String)> {
    violations
        .iter()
        .map(|violation| {
            (
                violation.get_property_path().to_owned(),
                violation.get_code().unwrap_or_default().to_owned(),
            )
        })
        .collect()
}

/// The path and the message of each violation.
fn paths_and_messages(violations: &ConstraintViolationList) -> Vec<(String, String)> {
    violations
        .iter()
        .map(|violation| {
            (
                violation.get_property_path().to_owned(),
                violation
                    .get_message()
                    .to_php_string()
                    .to_string_lossy()
                    .into_owned(),
            )
        })
        .collect()
}

fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    expected
        .iter()
        .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
        .collect()
}

/// Validates `SequentiallyValidContainer` with `$name = $value` and gives
/// the violations.
fn validate_container(name: &str, value: Value) -> Result<ConstraintViolationList, Error> {
    attribute_validator()?.validate(&with("SequentiallyValidContainer", name, value), None, None)
}

/// The path and code of the violations of [`validate_container`].
fn assert_container(name: &str, value: Value, expected: &[(&str, &str)]) -> Result<(), Error> {
    let violations = validate_container(name, value)?;
    assert_eq!(paths_and_codes(&violations), pairs(expected));
    Ok(())
}

#[test]
fn testValidCascadesAfterPreviousConstraintsPass() -> Result<(), Error> {
    let container = with(
        "SequentiallyValidContainer",
        "child",
        valid_child(Value::Null),
    );

    let violations = attribute_validator()?.validate(&container, None, None)?;

    assert_eq!(
        paths_and_codes(&violations),
        pairs(&[("child.name", NotBlank::IS_BLANK_ERROR)])
    );
    assert!(violations.get(0)?.get_root().identical(&container));
    Ok(())
}

#[test]
fn testValidDoesNotCascadeWhenTypeConstraintFails() -> Result<(), Error> {
    let violations = validate_container("child", Value::from("not an object"))?;

    assert_eq!(
        paths_and_codes(&violations),
        pairs(&[("child", Type::INVALID_TYPE_ERROR)])
    );
    assert_eq!(
        violations.get(0)?.get_invalid_value(),
        &Value::from("not an object")
    );
    Ok(())
}

#[test]
fn testValidDoesNotCascadeObjectOfWrongType() -> Result<(), Error> {
    assert_container(
        "child",
        new("SequentiallyInvalidChild"),
        &[("child", Type::INVALID_TYPE_ERROR)],
    )
}

#[test]
fn testValidIgnoresNullAfterTypeConstraintPasses() -> Result<(), Error> {
    let violations =
        attribute_validator()?.validate(&new("SequentiallyValidContainer"), None, None)?;

    assert_eq!(violations.count(), 0);
    Ok(())
}

#[test]
fn testValidCascadesCurrentSequentiallyGroup() -> Result<(), Error> {
    let container = with(
        "SequentiallyValidContainer",
        "groupedChild",
        valid_child(Value::Null),
    );
    let validator = attribute_validator()?;

    assert_eq!(validator.validate(&container, None, None)?.count(), 0);

    let violations = validator.validate(
        &container,
        None,
        Some(Groups::List(vec![Group::from("custom")])),
    )?;

    assert_eq!(
        paths_and_codes(&violations),
        pairs(&[("groupedChild.name", NotBlank::IS_BLANK_ERROR)])
    );
    Ok(())
}

#[test]
fn testValidCascadesCurrentGroupFromGroupSequence() -> Result<(), Error> {
    let container = with(
        "SequentiallyValidContainer",
        "groupSequenceChild",
        valid_child(Value::from("value")),
    );

    let violations = attribute_validator()?.validate(
        &container,
        None,
        Some(Groups::One(Group::from(GroupSequence::new([
            "first", "second",
        ])))),
    )?;

    assert_eq!(
        paths_and_codes(&violations),
        pairs(&[("groupSequenceChild.secondName", NotBlank::IS_BLANK_ERROR)])
    );
    Ok(())
}

#[test]
fn testValidPreservesClassGroupSequenceCascading() -> Result<(), Error> {
    let default: &[&str] = &["default violation"];
    let current: &[&str] = &["default violation", "current group violation"];
    // provideClassGroupSequenceContainers()
    for (nested, direct, expected) in [
        (
            "SequentiallyStaticGroupSequenceContainer",
            "DirectStaticGroupSequenceContainer",
            default,
        ),
        (
            "SequentiallyCascadingStaticGroupSequenceContainer",
            "DirectCascadingStaticGroupSequenceContainer",
            current,
        ),
        (
            "SequentiallyGroupSequenceProviderContainer",
            "DirectGroupSequenceProviderContainer",
            default,
        ),
        (
            "SequentiallyCascadingGroupSequenceProviderContainer",
            "DirectCascadingGroupSequenceProviderContainer",
            current,
        ),
    ] {
        let validator = attribute_validator()?;
        let validate = |container: &str| {
            let child = new("SequentiallyGroupSequenceChild");
            validator
                .validate(&with(container, "child", child), None, None)
                .map(|violations| paths_and_messages(&violations))
        };

        let nested_violations = validate(nested)?;
        let direct_violations = validate(direct)?;

        let messages: Vec<&str> = nested_violations
            .iter()
            .map(|(_, message)| message.as_str())
            .collect();
        assert_eq!(messages, expected, "{nested}");
        assert_eq!(nested_violations, direct_violations, "{nested}");
    }
    Ok(())
}

/// `createComposedContainer($container)`.
fn composed_container(short: &str) -> Value {
    let container = new(short);
    let child = || new("SequentiallyGroupSequenceChild");
    set(
        &container,
        "allChildren",
        Value::Array(PhpArray::list([child()])),
    );
    set(&container, "nestedChild", child());
    set(&container, "compoundChild", child());
    set(
        &container,
        "collectionChildren",
        assoc(&[("child", child())]),
    );
    set(&container, "whenChild", child());
    set(&container, "atLeastOneOfChild", valid_child(Value::Null));
    set(
        &container,
        "atLeastOneOfCurrentGroupChild",
        new("SequentiallyCurrentGroupOnlyChild"),
    );
    container
}

#[test]
fn testValidPreservesClassGroupSequenceCascadingThroughComposites() -> Result<(), Error> {
    const DEFAULT: &str = "default violation";
    const CURRENT: &str = "current group violation";
    const ONE_OF: &str = "This value should satisfy at least one of the following constraints:";
    let default_violations: &[(&str, &str)] = &[
        ("allChildren[0].defaultName", DEFAULT),
        ("nestedChild.defaultName", DEFAULT),
        ("compoundChild.defaultName", DEFAULT),
        ("collectionChildren[child].defaultName", DEFAULT),
        ("whenChild.defaultName", DEFAULT),
        ("atLeastOneOfChild", ONE_OF),
    ];
    let cascading_violations: &[(&str, &str)] = &[
        ("allChildren[0].defaultName", DEFAULT),
        ("allChildren[0].currentGroupName", CURRENT),
        ("nestedChild.defaultName", DEFAULT),
        ("nestedChild.currentGroupName", CURRENT),
        ("compoundChild.defaultName", DEFAULT),
        ("compoundChild.currentGroupName", CURRENT),
        ("collectionChildren[child].defaultName", DEFAULT),
        ("collectionChildren[child].currentGroupName", CURRENT),
        ("whenChild.defaultName", DEFAULT),
        ("whenChild.currentGroupName", CURRENT),
        ("atLeastOneOfChild", ONE_OF),
        ("atLeastOneOfCurrentGroupChild", ONE_OF),
    ];

    // provideComposedClassGroupSequenceContainers()
    for (container, expected) in [
        ("ComposedStaticGroupSequenceContainer", default_violations),
        (
            "ComposedCascadingStaticGroupSequenceContainer",
            cascading_violations,
        ),
        ("ComposedGroupSequenceProviderContainer", default_violations),
        (
            "ComposedCascadingGroupSequenceProviderContainer",
            cascading_violations,
        ),
    ] {
        let violations =
            attribute_validator()?.validate(&composed_container(container), None, None)?;
        assert_eq!(
            paths_and_messages(&violations),
            pairs(expected),
            "{container}"
        );
    }
    Ok(())
}

#[test]
fn testAllRunsValidSequenceForEachElement() -> Result<(), Error> {
    assert_container(
        "children",
        assoc(&[
            ("scalar", Value::from("not an object")),
            ("object", valid_child(Value::Null)),
            ("valid", valid_child(Value::from("value"))),
        ]),
        &[
            ("children[scalar]", Type::INVALID_TYPE_ERROR),
            ("children[object].name", NotBlank::IS_BLANK_ERROR),
        ],
    )
}

#[test]
fn testValidCascadesObjectsInArrayAfterArrayTypePasses() -> Result<(), Error> {
    assert_container(
        "arrayChildren",
        assoc(&[
            ("scalar", Value::from("ignored by cascading")),
            ("object", valid_child(Value::Null)),
        ]),
        &[("arrayChildren[object].name", NotBlank::IS_BLANK_ERROR)],
    )
}

#[test]
fn testValidHonorsDisabledTraversalFromSequentially() -> Result<(), Error> {
    assert_container(
        "nonTraversedChildren",
        array_iterator(valid_child(Value::Null)),
        &[],
    )
}

#[test]
fn testValidTraversesTraversableFromSequentially() -> Result<(), Error> {
    assert_container(
        "traversedChildren",
        array_iterator(valid_child(Value::Null)),
        &[("traversedChildren[0].name", NotBlank::IS_BLANK_ERROR)],
    )
}

#[test]
fn testValidNestedInCompoundHonorsDisabledTraversal() -> Result<(), Error> {
    let validator = attribute_validator()?;
    let constraint: ConstraintRef = Arc::new(Compound::new(
        class("CompoundWithSequentiallyValid"),
        traversable_without_traversal()?,
        groups(&["custom"]),
    )?);

    let violations = validator.validate(
        &array_iterator(valid_child(Value::Null)),
        Some(Constraints::One(constraint.clone())),
        Some(Groups::List(vec![Group::from("custom")])),
    )?;

    assert_eq!(violations.count(), 0);
    let valid = constraint.nested_constraints()[0].nested_constraints()[1].clone();
    assert_eq!(valid.downcast_ref::<Valid>().map(Valid::groups), Some(None));
    Ok(())
}

#[test]
fn testValidViolationStopsLaterConstraints() -> Result<(), Error> {
    assert_container(
        "childValidatedBeforeLaterConstraint",
        valid_child(Value::Null),
        &[(
            "childValidatedBeforeLaterConstraint.name",
            NotBlank::IS_BLANK_ERROR,
        )],
    )
}

#[test]
fn testValidWithoutGuardKeepsScalarFailureBehavior() {
    let result = validate_container("unguardedChild", Value::from("not an object"));

    assert!(
        matches!(
            result,
            Err(ref error) if error.class == Class::NoSuchMetadata
                && error.message == "Cannot create metadata for non-objects. Got: \"string\"."
        ),
        "{result:?}"
    );
}

#[test]
fn testSerializedSequentiallyValidConstraintCascadesAtRuntime() -> Result<(), Error> {
    let validator = attribute_validator()?;
    let constraint: ConstraintRef = Arc::new(sequentially(
        &[
            Arc::new(Type::new(
                Some(class("SequentiallyValidChild").as_str().into()),
                None,
                Common::default(),
            )?),
            Arc::new(Valid::default()),
        ],
        Common::default(),
    ));
    let constraint = unserialize_constraint(serialize_constraint(&constraint)?.as_bytes())?;

    let violations = validator.validate(
        &valid_child(Value::Null),
        Some(Constraints::One(constraint)),
        None,
    )?;

    assert_eq!(
        paths_and_codes(&violations),
        pairs(&[("name", NotBlank::IS_BLANK_ERROR)])
    );
    Ok(())
}

#[test]
fn testContextualValidOutsideSequentiallyKeepsCurrentGroup() -> Result<(), Error> {
    let container = with(
        "ContextualValidGroupSequenceContainer",
        "child",
        new("ContextualValidGroupSequenceChild"),
    );

    let violations = attribute_validator()?.validate(&container, None, None)?;

    assert_eq!(
        paths_and_messages(&violations),
        pairs(&[
            ("child.implicit.currentGroupName", "current group violation"),
            ("child.explicit.currentGroupName", "current group violation"),
            ("child.mixed.defaultName", "default violation"),
            ("child.mixed.currentGroupName", "current group violation"),
        ])
    );
    Ok(())
}
