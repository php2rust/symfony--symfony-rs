//! Port of Extension/Validator/ValidatorTypeGuesserTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Validator/ValidatorTypeGuesserTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo, Visibility};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::extension::validator::validator_type_guesser::ValidatorTypeGuesser;
use php2rs_rustfony_form::form_type_guesser_interface::FormTypeGuesserInterface;
use php2rs_rustfony_form::guess::{
    Guess, HIGH_CONFIDENCE, LOW_CONFIDENCE, MEDIUM_CONFIDENCE, TypeGuess, ValueGuess,
};
use symfony_type_info::class_table;
use symfony_validator::constraint::ConstraintRef;
use symfony_validator::constraints::email::{Email, EmailOptions};
use symfony_validator::constraints::file::{File, FileOptions};
use symfony_validator::constraints::is_true::IsTrue;
use symfony_validator::constraints::length::{CountUnit, Length, LengthOptions};
use symfony_validator::constraints::not_blank::{NotBlank, NotBlankOptions};
use symfony_validator::constraints::not_null::NotNull;
use symfony_validator::constraints::range::{Range, RangeOptions};
use symfony_validator::constraints::type_constraint::Type;
use symfony_validator::constraints::{Common, Names};
use symfony_validator::mapping::class_metadata::{ClassMetadata, SharedClassMetadata};

use crate::fixtures::fake_metadata_factory::FakeMetadataFactory;

type Result<T = (), E = Box<dyn std::error::Error>> = std::result::Result<T, E>;

const TEST_CLASS: &str =
    "Symfony\\Component\\Form\\Tests\\Extension\\Validator\\ValidatorTypeGuesserTest_TestClass";
const TEST_PROPERTY: &str = "property";

/// A core type's class name.
fn core_type(name: &str) -> String {
    format!("Symfony\\Component\\Form\\Extension\\Core\\Type\\{name}")
}

/// The state of one test (`setUp()`).
struct Test {
    guesser: ValidatorTypeGuesser,
    metadata: Arc<SharedClassMetadata>,
}

fn set_up() -> Test {
    // `class ValidatorTypeGuesserTest_TestClass { private $property; }`
    if class_table::get(TEST_CLASS).is_none() {
        class_table::declare_class(
            ClassInfo::new(TEST_CLASS)
                .property(PropertyInfo::new(TEST_PROPERTY).visibility(Visibility::Private)),
        );
    }
    let metadata = SharedClassMetadata::new(ClassMetadata::new(TEST_CLASS));
    let metadata_factory = FakeMetadataFactory::default();
    metadata_factory.add_metadata(&metadata);
    let guesser = ValidatorTypeGuesser::new(Arc::new(metadata_factory));
    Test { guesser, metadata }
}

impl Test {
    /// `$this->metadata->addPropertyConstraint(self::TEST_PROPERTY, $constraint)`.
    fn add(&self, constraint: ConstraintRef) -> Result {
        self.metadata
            .write()
            .add_property_constraint(TEST_PROPERTY, constraint)?;
        Ok(())
    }
}

/// `new Type($type)`.
fn type_constraint(type_: &str) -> Type {
    Type::new(Some(Names::One(type_.to_owned())), None, Common::default())
        .unwrap_or_else(|e| panic!("{e}"))
}

/// `new TypeGuess($type, $options, $confidence)`.
fn type_guess(type_: &str, options: PhpArray, confidence: i64) -> TypeGuess {
    TypeGuess::new(&core_type(type_), options, confidence).unwrap_or_else(|e| panic!("{e}"))
}

/// `new ValueGuess($value, $confidence)`.
fn value_guess(value: Value, confidence: i64) -> ValueGuess {
    ValueGuess::new(value, confidence).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn testGuessType() -> Result {
    let guess_type_provider = [
        (
            "array",
            type_guess("CollectionType", PhpArray::new(), MEDIUM_CONFIDENCE),
        ),
        (
            "bool",
            type_guess("CheckboxType", PhpArray::new(), MEDIUM_CONFIDENCE),
        ),
        (
            "boolean",
            type_guess("CheckboxType", PhpArray::new(), MEDIUM_CONFIDENCE),
        ),
        (
            "double",
            type_guess("NumberType", PhpArray::new(), MEDIUM_CONFIDENCE),
        ),
        (
            "float",
            type_guess("NumberType", PhpArray::new(), MEDIUM_CONFIDENCE),
        ),
        (
            "numeric",
            type_guess("NumberType", PhpArray::new(), MEDIUM_CONFIDENCE),
        ),
        (
            "real",
            type_guess("NumberType", PhpArray::new(), MEDIUM_CONFIDENCE),
        ),
        (
            "int",
            type_guess("IntegerType", PhpArray::new(), MEDIUM_CONFIDENCE),
        ),
        (
            "integer",
            type_guess("IntegerType", PhpArray::new(), MEDIUM_CONFIDENCE),
        ),
        (
            "long",
            type_guess("IntegerType", PhpArray::new(), MEDIUM_CONFIDENCE),
        ),
        (
            "string",
            type_guess("TextType", PhpArray::new(), LOW_CONFIDENCE),
        ),
        (
            "DateTime",
            type_guess("DateType", PhpArray::new(), MEDIUM_CONFIDENCE),
        ),
        (
            "DateTimeImmutable",
            type_guess(
                "DateType",
                arr! { "input" => "datetime_immutable" },
                MEDIUM_CONFIDENCE,
            ),
        ),
        (
            "\\DateTime",
            type_guess("DateType", PhpArray::new(), MEDIUM_CONFIDENCE),
        ),
    ];
    for (type_, guess) in guess_type_provider {
        let t = set_up();
        t.add(Arc::new(type_constraint(type_)))?;

        let actual = t.guesser.guess_type(TEST_CLASS, TEST_PROPERTY)?;
        assert_eq!(Some(&guess), actual.as_deref(), "Type({type_})");
    }
    Ok(())
}

#[test]
fn testGuessRequired() -> Result {
    let length: ConstraintRef = Arc::new(Length::new(LengthOptions {
        min: Some(10),
        max: Some(10),
        ..LengthOptions::default()
    })?);
    let range: ConstraintRef = Arc::new(Range::new(RangeOptions {
        min: Value::Int(1),
        max: Value::Int(20),
        ..RangeOptions::default()
    })?);
    let guess_required_provider: [(ConstraintRef, ValueGuess); 5] = [
        (
            Arc::new(NotNull::new(None, Common::default())),
            value_guess(Value::Bool(true), HIGH_CONFIDENCE),
        ),
        (
            Arc::new(NotBlank::new(NotBlankOptions::default())),
            value_guess(Value::Bool(true), HIGH_CONFIDENCE),
        ),
        (
            Arc::new(IsTrue::new(None, Common::default())),
            value_guess(Value::Bool(true), HIGH_CONFIDENCE),
        ),
        (length, value_guess(Value::Bool(false), LOW_CONFIDENCE)),
        (range, value_guess(Value::Bool(false), LOW_CONFIDENCE)),
    ];
    for (constraint, guess) in guess_required_provider {
        let t = set_up();
        // add distracting constraint
        t.add(Arc::new(Email::new(EmailOptions::default())?))?;

        // add constraint under test
        t.add(constraint)?;

        let actual = t.guesser.guess_required(TEST_CLASS, TEST_PROPERTY)?;
        assert_eq!(Some(&guess), actual.as_deref());
    }
    Ok(())
}

#[test]
fn testGuessRequiredReturnsFalseForUnmappedProperties() -> Result {
    let t = set_up();

    let actual = t.guesser.guess_required(TEST_CLASS, TEST_PROPERTY)?;
    assert_eq!(
        Some(&value_guess(Value::Bool(false), LOW_CONFIDENCE)),
        actual.as_deref()
    );
    Ok(())
}

#[test]
fn testGuessMaxLengthForConstraintWithMaxValue() -> Result {
    let t = set_up();
    let constraint = Length::new(LengthOptions {
        max: Some(2),
        ..LengthOptions::default()
    })?;

    let result = t.guesser.guess_max_length_for_constraint(&constraint)?;
    let result = result.ok_or("no ValueGuess")?;
    assert!(php2rs_compatibility_tools::value::compare::loose_equals(
        &Value::Int(2),
        result.get_value()
    ));
    assert_eq!(HIGH_CONFIDENCE, result.get_confidence());
    Ok(())
}

#[test]
fn testGuessMaxLengthForConstraintWithMinValue() -> Result {
    let t = set_up();
    let constraint = Length::new(LengthOptions {
        min: Some(2),
        ..LengthOptions::default()
    })?;

    let result = t.guesser.guess_max_length_for_constraint(&constraint)?;
    assert!(result.is_none());
    Ok(())
}

#[test]
fn testGuessMaxLengthForConstraintWithType() -> Result {
    let max_length_type_provider = ["double", "float", "numeric", "real"];
    for type_ in max_length_type_provider {
        let t = set_up();
        let constraint = type_constraint(type_);

        let result = t.guesser.guess_max_length_for_constraint(&constraint)?;
        let result = result.ok_or("no ValueGuess")?;
        assert!(result.get_value().is_null());
        assert_eq!(MEDIUM_CONFIDENCE, result.get_confidence());
    }
    Ok(())
}

/// `new File(mimeTypes: $mimeTypes)`.
fn file(mime_types: Option<Value>) -> Result<File> {
    Ok(File::new(FileOptions {
        mime_types,
        ..FileOptions::default()
    })?)
}

/// `$typeGuess->getOptions()['attr']['accept']`, when it is set.
fn accept(type_guess: &TypeGuess) -> Option<Value> {
    match type_guess.get_options().get(&"attr".into()) {
        Some(Value::Array(attr)) => attr.get(&"accept".into()).cloned(),
        _ => None,
    }
}

#[test]
fn testGuessMaxLengthForConstraintCountingGraphemes() -> Result {
    let constraint = Length::new(LengthOptions {
        max: Some(2),
        count_unit: Some(CountUnit::Graphemes),
        ..LengthOptions::default()
    })?;

    let result = set_up()
        .guesser
        .guess_max_length_for_constraint(&constraint)?;
    assert!(result.is_none());
    Ok(())
}

#[rstest::rstest]
#[case(None)]
#[case(Some(CountUnit::Graphemes))]
fn testGuessPatternForConstraintWithMinValue(#[case] count_unit: Option<CountUnit>) -> Result {
    let constraint = Length::new(LengthOptions {
        min: Some(3),
        count_unit,
        ..LengthOptions::default()
    })?;

    assert_eq!(
        Some(value_guess(Value::from(".{3,}"), LOW_CONFIDENCE)),
        set_up().guesser.guess_pattern_for_constraint(&constraint)?
    );
    Ok(())
}

#[rstest::rstest]
#[case(Some(CountUnit::Bytes), None)]
#[case(None, Some("ISO-8859-1"))]
fn testGuessPatternForConstraintWithMinValueNotCountedInCodePoints(
    #[case] count_unit: Option<CountUnit>,
    #[case] charset: Option<&str>,
) -> Result {
    let constraint = Length::new(LengthOptions {
        min: Some(3),
        count_unit,
        charset: charset.map(str::to_owned),
        ..LengthOptions::default()
    })?;

    let result = set_up().guesser.guess_pattern_for_constraint(&constraint)?;
    assert!(result.is_none());
    Ok(())
}

#[test]
fn testGuessMimeTypesForConstraintWithMimeTypesValue() -> Result {
    let t = set_up();
    let mime_types = ["image/png", "image/jpeg"];
    let constraint = file(Some(Value::Array(PhpArray::list(
        mime_types.iter().map(|m| Value::from(*m)),
    ))))?;
    let type_guess = t
        .guesser
        .guess_type_for_constraint(&constraint)?
        .ok_or("no type guess")?;
    assert!(type_guess.get_options().contains_key(&"attr".into()));
    assert_eq!(Some(Value::from(mime_types.join(","))), accept(&type_guess));
    Ok(())
}

#[test]
fn testGuessMimeTypesForConstraintWithoutMimeTypesValue() -> Result {
    let t = set_up();
    let constraint = file(None)?;
    let type_guess = t
        .guesser
        .guess_type_for_constraint(&constraint)?
        .ok_or("no type guess")?;
    assert!(!type_guess.get_options().contains_key(&"attr".into()));
    Ok(())
}

#[test]
fn testGuessMimeTypesForConstraintWithMimeTypesStringValue() -> Result {
    let t = set_up();
    let constraint = file(Some(Value::from("image/*")))?;
    let type_guess = t
        .guesser
        .guess_type_for_constraint(&constraint)?
        .ok_or("no type guess")?;
    assert!(type_guess.get_options().contains_key(&"attr".into()));
    assert_eq!(Some(Value::from("image/*")), accept(&type_guess));
    Ok(())
}

#[test]
fn testGuessMimeTypesForConstraintWithMimeTypesEmptyStringValue() -> Result {
    let t = set_up();
    let constraint = file(Some(Value::from("")))?;
    let type_guess = t
        .guesser
        .guess_type_for_constraint(&constraint)?
        .ok_or("no type guess")?;
    assert!(!type_guess.get_options().contains_key(&"attr".into()));
    Ok(())
}

#[test]
fn testMaxLengthAndPatternAreNotGuessedFromRange() -> Result {
    let constraint = Range::new(RangeOptions {
        min: Value::Int(-90),
        max: Value::Int(90),
        ..RangeOptions::default()
    })?;

    let guesser = set_up().guesser;
    assert!(
        guesser
            .guess_max_length_for_constraint(&constraint)?
            .is_none()
    );
    assert!(guesser.guess_pattern_for_constraint(&constraint)?.is_none());
    Ok(())
}
