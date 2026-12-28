//! Port of AtLeastOneOfValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/AtLeastOneOfValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use php2rs_rustfony_validator::constraint_violation::ConstraintViolation;
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::abstract_comparison::{
    ComparisonOptions, ZeroComparisonOptions,
};
use php2rs_rustfony_validator::constraints::at_least_one_of::{
    AtLeastOneOf, AtLeastOneOfOptions, AtLeastOneOfValidator,
};
use php2rs_rustfony_validator::constraints::choice::{Choice, ChoiceOptions};
use php2rs_rustfony_validator::constraints::collection::{Collection, CollectionOptions, Field};
use php2rs_rustfony_validator::constraints::comparisons::{
    EqualTo, GreaterThan, GreaterThanOrEqual, IdenticalTo, LessThan, Negative,
};
use php2rs_rustfony_validator::constraints::composite::list;
use php2rs_rustfony_validator::constraints::count::{Count, CountOptions};
use php2rs_rustfony_validator::constraints::country::{Country, CountryOptions};
use php2rs_rustfony_validator::constraints::divisible_by::DivisibleBy;
use php2rs_rustfony_validator::constraints::expression::{
    Expression, ExpressionOptions, ExpressionSource,
};
use php2rs_rustfony_validator::constraints::is_null::IsNull;
use php2rs_rustfony_validator::constraints::language::{Language, LanguageOptions};
use php2rs_rustfony_validator::constraints::length::{Length, LengthOptions};
use php2rs_rustfony_validator::constraints::not_null::NotNull;
use php2rs_rustfony_validator::constraints::range::{Range, RangeOptions};
use php2rs_rustfony_validator::constraints::regex::{Regex, RegexOptions};
use php2rs_rustfony_validator::constraints::type_constraint::Type;
use php2rs_rustfony_validator::constraints::unique::{Unique, UniqueOptions};
use php2rs_rustfony_validator::constraints::valid::Valid;
use php2rs_rustfony_validator::groups::{Group, Groups};
use php2rs_rustfony_validator::mapping::class_metadata::{ClassMetadata, SharedClassMetadata};
use php2rs_rustfony_validator::mapping::factory::MetadataFactoryInterface;
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;
use php2rs_rustfony_validator::validator::recursive_validator::RecursiveValidator;
use php2rs_rustfony_validator::validator::{Constraints, ValidatorInterface};
use php2rs_rustfony_validator::{ConstraintRef, Error, validation};
use symfony_translation_contracts::TranslatorInterface;
use symfony_translation_contracts::translator_trait::TranslatorTrait;

use crate::class_def::{ClassDef, declare_fixtures};
use crate::validator::recursive_validator_test::FakeMetadataFactory;

/// `createValidator()`.
#[expect(
    dead_code,
    reason = "upstream's createValidator(); no test here calls it"
)]
fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(AtLeastOneOfValidator))
}

/// `Validation::createValidatorBuilder()->setMetadataFactory($factory)
/// ->getValidator()`.
fn validator_with_factory(
    metadata_factory: Arc<dyn MetadataFactoryInterface>,
) -> Result<Arc<RecursiveValidator>, Error> {
    Ok(validation::create_validator_builder()
        .set_metadata_factory(metadata_factory)?
        .get_validator())
}

/// `Validation::createValidator()`.
fn create_validator() -> Arc<RecursiveValidator> {
    validation::create_validator()
}

fn ok<T>(result: Result<T, Error>) -> T {
    match result {
        Ok(value) => value,
        Err(error) => panic!("{error:?}"),
    }
}

fn shared<T: php2rs_rustfony_validator::constraint::Constraint + 'static>(
    constraint: T,
) -> ConstraintRef {
    Arc::new(constraint)
}

fn comparison(value: Value) -> ComparisonOptions {
    ComparisonOptions {
        value,
        ..ComparisonOptions::default()
    }
}

fn groups(names: &[&str]) -> Common {
    Common {
        groups: Some(names.iter().map(|name| (*name).to_owned()).collect()),
        ..Common::default()
    }
}

fn at_least_one_of(constraints: &[ConstraintRef], options: AtLeastOneOfOptions) -> AtLeastOneOf {
    ok(AtLeastOneOf::new(
        list(constraints.iter().cloned()),
        options,
    ))
}

fn strings(values: &[&str]) -> PhpArray {
    (0_i64..)
        .zip(values.iter().map(|&v| Value::from(v)))
        .collect()
}

fn ints(values: &[i64]) -> Value {
    Value::Array(
        (0_i64..)
            .zip(values.iter().map(|&v| Value::Int(v)))
            .collect(),
    )
}

fn length_min(min: i64) -> ConstraintRef {
    shared(ok(Length::new(LengthOptions {
        min: Some(min),
        ..LengthOptions::default()
    })))
}

fn range(min: i64, max: i64, common: Common) -> ConstraintRef {
    shared(ok(Range::new(RangeOptions {
        min: Value::Int(min),
        max: Value::Int(max),
        common,
        ..RangeOptions::default()
    })))
}

fn choice(choices: &[&str]) -> ConstraintRef {
    shared(Choice::new(ChoiceOptions {
        choices: Some(strings(choices)),
        ..ChoiceOptions::default()
    }))
}

fn regex(pattern: &str) -> ConstraintRef {
    shared(ok(Regex::new(RegexOptions {
        pattern: Some(pattern.to_owned()),
        ..RegexOptions::default()
    })))
}

fn count_min(min: i64) -> ConstraintRef {
    shared(ok(Count::new(CountOptions {
        min: Some(min),
        ..CountOptions::default()
    })))
}

fn type_of(name: &str) -> ConstraintRef {
    shared(ok(Type::new(Some(name.into()), None, Common::default())))
}

/// `getValidCombinations()`.
fn valid_combinations() -> Vec<(Value, Vec<ConstraintRef>)> {
    vec![
        (
            Value::from("symfony"),
            vec![
                length_min(10),
                shared(ok(EqualTo::new(comparison(Value::from("symfony"))))),
            ],
        ),
        (
            Value::Int(150),
            vec![
                range(10, 20, Common::default()),
                shared(ok(GreaterThanOrEqual::new(comparison(Value::Int(100))))),
            ],
        ),
        (
            Value::Int(7),
            vec![
                shared(ok(LessThan::new(comparison(Value::Int(5))))),
                shared(ok(IdenticalTo::new(comparison(Value::Int(7))))),
            ],
        ),
        (
            Value::Int(-3),
            vec![
                shared(ok(DivisibleBy::new(comparison(Value::Int(4))))),
                shared(Negative::new(ZeroComparisonOptions::default())),
            ],
        ),
        (
            Value::from("FOO"),
            vec![choice(&["bar", "BAR"]), regex("/foo/i")],
        ),
        (
            Value::from("fr"),
            vec![
                shared(Country::new(CountryOptions::default())),
                shared(Language::new(LanguageOptions::default())),
            ],
        ),
        (
            ints(&[1, 3, 5]),
            vec![count_min(5), shared(Unique::new(UniqueOptions::default()))],
        ),
    ]
}

/// `getInvalidCombinations()`.
fn invalid_combinations() -> Vec<(Value, Vec<ConstraintRef>)> {
    vec![
        (
            Value::from("symphony"),
            vec![
                length_min(10),
                shared(ok(EqualTo::new(comparison(Value::from("symfony"))))),
            ],
        ),
        (
            Value::Int(70),
            vec![
                range(10, 20, Common::default()),
                shared(ok(GreaterThanOrEqual::new(comparison(Value::Int(100))))),
            ],
        ),
        (
            Value::Int(8),
            vec![
                shared(ok(LessThan::new(comparison(Value::Int(5))))),
                shared(ok(IdenticalTo::new(comparison(Value::Int(7))))),
            ],
        ),
        (
            Value::Int(3),
            vec![
                shared(ok(DivisibleBy::new(comparison(Value::Int(4))))),
                shared(Negative::new(ZeroComparisonOptions::default())),
            ],
        ),
        (
            Value::from("F_O_O"),
            vec![choice(&["bar", "BAR"]), regex("/foo/i")],
        ),
        (
            Value::from("f_r"),
            vec![
                shared(Country::new(CountryOptions::default())),
                shared(Language::new(LanguageOptions::default())),
            ],
        ),
        (
            ints(&[1, 3, 3]),
            vec![count_min(5), shared(Unique::new(UniqueOptions::default()))],
        ),
    ]
}

#[test]
fn testValidCombinations() -> Result<(), Error> {
    for (value, constraints) in valid_combinations() {
        let constraint = at_least_one_of(&constraints, AtLeastOneOfOptions::default());
        let violations = create_validator().validate(
            &value,
            Some(Constraints::One(shared(constraint))),
            None,
        )?;
        assert_eq!(violations.count(), 0);
    }
    Ok(())
}

/// `new ConstraintViolation($message, $message, [], $value, '', $value,
/// null, AtLeastOneOf::AT_LEAST_ONE_OF_ERROR, $atLeastOneOf)`.
fn expected_violation(
    message: &[u8],
    value: &Value,
    constraint: &ConstraintRef,
) -> ConstraintViolation {
    ConstraintViolation::new(
        PhpString::from(message.to_vec()),
        Some(PhpString::from(message.to_vec())),
        PhpArray::new(),
        value.clone(),
        Some(String::new()),
        value.clone(),
    )
    .with_code(Some(AtLeastOneOf::AT_LEAST_ONE_OF_ERROR.to_owned()))
    .with_constraint(Some(constraint.clone()))
}

#[test]
fn testInvalidCombinationsWithDefaultMessage() -> Result<(), Error> {
    for (value, constraints) in invalid_combinations() {
        let at_least_one_of = shared(at_least_one_of(
            &constraints,
            AtLeastOneOfOptions::default(),
        ));
        let validator = create_validator();

        let mut message =
            b"This value should satisfy at least one of the following constraints:".to_vec();

        for (i, constraint) in constraints.iter().enumerate() {
            let violations =
                validator.validate(&value, Some(Constraints::One(constraint.clone())), None)?;
            message.extend_from_slice(format!(" [{}] ", i + 1).as_bytes());
            message.extend_from_slice(violations.get(0)?.get_message().to_php_string().as_bytes());
        }

        let violations = validator.validate(
            &value,
            Some(Constraints::One(at_least_one_of.clone())),
            None,
        )?;

        assert_eq!(
            violations.count(),
            1,
            "1 violation expected. Got {}.",
            violations.count()
        );
        assert_eq!(
            **violations.get(0)?,
            expected_violation(&message, &value, &at_least_one_of)
        );
    }
    Ok(())
}

#[test]
fn testInvalidCombinationsWithCustomMessage() -> Result<(), Error> {
    for (value, constraints) in invalid_combinations() {
        let at_least_one_of = shared(at_least_one_of(
            &constraints,
            AtLeastOneOfOptions {
                message: Some("foo".to_owned()),
                include_internal_messages: Some(false),
                ..AtLeastOneOfOptions::default()
            },
        ));

        let violations = create_validator().validate(
            &value,
            Some(Constraints::One(at_least_one_of.clone())),
            None,
        )?;

        assert_eq!(
            violations.count(),
            1,
            "1 violation expected. Got {}.",
            violations.count()
        );
        assert_eq!(
            **violations.get(0)?,
            expected_violation(b"foo", &value, &at_least_one_of)
        );
    }
    Ok(())
}

#[test]
fn testGroupsArePropagatedToNestedConstraints() -> Result<(), Error> {
    let validator = create_validator();

    let violations = validator.validate(
        &Value::Int(50),
        Some(Constraints::One(shared(at_least_one_of(
            &[
                range(10, 20, groups(&["non_default_group"])),
                range(30, 40, groups(&["non_default_group"])),
            ],
            AtLeastOneOfOptions {
                common: groups(&["non_default_group"]),
                ..AtLeastOneOfOptions::default()
            },
        )))),
        Some(Groups::from(vec![Group::from("non_default_group")])),
    )?;

    assert_eq!(violations.count(), 1);
    Ok(())
}

#[test]
fn testContextIsPropagatedToNestedConstraints() -> Result<(), Error> {
    declare_fixtures();
    let class = "Symfony\\Component\\Validator\\Tests\\Constraints\\ExpressionConstraintNested";
    let mut metadata = ClassMetadata::new(class);
    metadata.add_property_constraint(
        "foo",
        shared(at_least_one_of(
            &[
                shared(NotNull::new(None, Common::default())),
                shared(Expression::new(ExpressionOptions {
                    expression: Some(ExpressionSource::String(PhpString::from(
                        "this.getFoobar() in [\"bar\", \"baz\"]",
                    ))),
                    ..ExpressionOptions::default()
                })?),
            ],
            AtLeastOneOfOptions::default(),
        )),
    )?;
    let factory = FakeMetadataFactory::default();
    factory.add_metadata(&SharedClassMetadata::new(metadata));
    let validator = validator_with_factory(Arc::new(factory))?;

    let object = match ClassDef::of(class)
        .body("getFoobar", |_, _| Ok(Value::from("bar")))
        .new_object(&[])
    {
        Ok(object) => object,
        Err(error) => panic!("{error:?}"),
    };
    let violations = validator.validate(
        &Value::Object(object),
        Some(Constraints::One(shared(Valid::default()))),
        None,
    )?;

    assert_eq!(violations.count(), 0);
    Ok(())
}

#[test]
fn testEmbeddedMessageTakenFromFailingConstraint() -> Result<(), Error> {
    declare_fixtures();
    let class = "Symfony\\Component\\Validator\\Tests\\Constraints\\Data";
    let mut metadata = ClassMetadata::new(class);
    metadata.add_property_constraint(
        "foo",
        shared(NotNull::new(Some("custom message foo"), Common::default())),
    )?;
    metadata.add_property_constraint(
        "bar",
        shared(at_least_one_of(
            &[shared(NotNull::new(
                Some("custom message bar"),
                Common::default(),
            ))],
            AtLeastOneOfOptions::default(),
        )),
    )?;
    let factory = FakeMetadataFactory::default();
    factory.add_metadata(&SharedClassMetadata::new(metadata));
    let validator = validator_with_factory(Arc::new(factory))?;

    let data = match ClassDef::of(class).new_object(&[]) {
        Ok(object) => object,
        Err(error) => panic!("{error:?}"),
    };
    let violations = validator.validate(
        &Value::Object(data),
        Some(Constraints::One(shared(Valid::default()))),
        None,
    )?;

    assert_eq!(violations.count(), 2);
    assert_eq!(
        violations.get(0)?.get_message().to_php_string().as_bytes(),
        b"custom message foo"
    );
    assert_eq!(
        violations.get(1)?.get_message().to_php_string().as_bytes(),
        b"This value should satisfy at least one of the following constraints: [1] custom message bar"
    );
    Ok(())
}

#[test]
fn testNestedConstraintsAreNotExecutedWhenGroupDoesNotMatch() -> Result<(), Error> {
    let validator = create_validator();

    let violations = validator.validate(
        &Value::Int(50),
        Some(Constraints::One(shared(at_least_one_of(
            &[
                range(18, 55, groups(&["adult"])),
                shared(ok(GreaterThan::new(ComparisonOptions {
                    value: Value::Int(55),
                    common: groups(&["senior"]),
                    ..ComparisonOptions::default()
                }))),
            ],
            AtLeastOneOfOptions {
                common: groups(&["adult", "senior"]),
                ..AtLeastOneOfOptions::default()
            },
        )))),
        Some(Groups::from("senior")),
    )?;

    assert_eq!(violations.count(), 1);
    Ok(())
}

/// The test's anonymous translator: `TranslatorTrait` with two messages
/// replaced.
#[derive(Default)]
struct DummyTranslator {
    inner: TranslatorTrait,
}

impl TranslatorInterface for DummyTranslator {
    fn trans(
        &self,
        id: Option<&[u8]>,
        parameters: &PhpArray,
        domain: Option<&str>,
        locale: Option<&str>,
    ) -> Result<PhpString, Thrown> {
        let _ = (parameters, domain, locale, &self.inner);
        Ok(match id {
            Some(b"This value should satisfy at least one of the following constraints:") => {
                PhpString::from("Dummy translation:")
            }
            Some(b"This value should be null.") => PhpString::from("Dummy violation."),
            Some(id) => PhpString::from(id.to_vec()),
            None => PhpString::from(""),
        })
    }

    fn get_locale(&self) -> String {
        self.inner.get_locale()
    }
}

#[test]
fn testTranslatorIsCalledOnConstraintBaseMessageAndViolations() -> Result<(), Error> {
    let validator = validation::create_validator_builder()
        .set_translator(Arc::new(DummyTranslator::default()))
        .get_validator();

    let violations = validator.validate(
        &Value::from("Test"),
        Some(Constraints::List(vec![shared(at_least_one_of(
            &[shared(IsNull::new(None, Common::default()))],
            AtLeastOneOfOptions::default(),
        ))])),
        None,
    )?;

    assert_eq!(violations.count(), 1);
    assert_eq!(
        violations.get(0)?.get_message().to_php_string().as_bytes(),
        b"Dummy translation: [1] Dummy violation."
    );
    Ok(())
}

fn collection(fields: Vec<(&str, ConstraintRef)>) -> ConstraintRef {
    shared(ok(Collection::new(
        Some(
            fields
                .into_iter()
                .map(|(key, constraint)| (Key::from(key), Field::from(constraint)))
                .collect(),
        ),
        CollectionOptions::default(),
    )))
}

#[test]
fn testValidateNestedAtLeaseOneOfConstraints() -> Result<(), Error> {
    let mut foo = PhpArray::new();
    foo.insert("bar", Value::from("foo.bar"));
    foo.insert("baz", Value::from("foo.baz"));
    let mut data = PhpArray::new();
    data.insert("foo", Value::Array(foo));

    let constraints = collection(vec![(
        "foo",
        shared(at_least_one_of(
            &[
                collection(vec![(
                    "bar",
                    shared(at_least_one_of(
                        &[type_of("int"), choice(&["test1", "test2"])],
                        AtLeastOneOfOptions::default(),
                    )),
                )]),
                collection(vec![("baz", type_of("int"))]),
            ],
            AtLeastOneOfOptions::default(),
        )),
    )]);

    let validator = create_validator();
    let violations = validator.validate(
        &Value::Array(data),
        Some(Constraints::One(constraints)),
        None,
    )?;

    assert_eq!(violations.count(), 1);
    Ok(())
}
