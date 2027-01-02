//! Port of BicValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/BicValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
use php2rs_rustfony_validator::constraints::bic::{Bic, BicOptions, BicValidator};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;
use rstest::rstest;

use crate::class_def::{ClassDef, first, getter};

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(BicValidator))
}

fn bic(options: BicOptions) -> Bic {
    match Bic::new(options) {
        Ok(bic) => bic,
        Err(error) => panic!("{error:?}"),
    }
}

fn path(path: &str) -> BicOptions {
    BicOptions {
        iban_property_path: Some(path.to_owned()),
        ..BicOptions::default()
    }
}

fn iban(iban: &str) -> BicOptions {
    BicOptions {
        iban: Some(iban.to_owned()),
        ..BicOptions::default()
    }
}

/// `new BicComparisonTestClass($value)`.
fn comparison_object(value: Value) -> Object {
    let class =
        ClassDef::of("Symfony\\Component\\Validator\\Tests\\Constraints\\BicComparisonTestClass")
            .body("__construct", |this, args| {
                this.set("value", first(args));
                Ok(Value::Null)
            })
            .body("__toString", |this, _| {
                Ok(Value::String(
                    this.get("value")?.to_php_string().unwrap_or_default(),
                ))
            })
            .body("getValue", getter("value"));
    match class.new_object(&[value]) {
        Ok(object) => object,
        Err(error) => panic!("{error:?}"),
    }
}

/// `new BicTypedDummy()`: its `?string $iban` is not initialized.
fn bic_typed_dummy() -> Object {
    let class =
        ClassDef::of("Symfony\\Component\\Validator\\Tests\\Constraints\\Fixtures\\BicTypedDummy");
    match class.new_object(&[]) {
        Ok(object) => object,
        Err(error) => panic!("{error:?}"),
    }
}

const FR_IBAN: &str = "FR14 2004 1010 0505 0001 3M02 606";

fn assert_definition_error(result: Result<impl Sized, Error>, message: &str) {
    let Err(error) = result else {
        panic!("expected a ConstraintDefinitionException");
    };
    assert!(
        matches!(error.class, Class::ConstraintDefinition),
        "{error:?}"
    );
    assert!(
        error.message.contains(message),
        "{:?} does not contain {message:?}",
        error.message
    );
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &bic(BicOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(""), &bic(BicOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testValidComparisonToPropertyPath() -> Result<(), Error> {
    let constraint = bic(path("value"));
    let mut test = test_case();
    test.set_object(Some(comparison_object(Value::from(FR_IBAN))), None);
    test.validate(&Value::from("SOGEFRPP"), &constraint)?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testInvalidComparisonToPropertyPath() -> Result<(), Error> {
    let mut constraint = bic(path("value"));
    constraint.iban_message = "Constraint Message".to_owned();
    let mut test = test_case();
    test.set_object(Some(comparison_object(Value::from(FR_IBAN))), None);
    test.validate(&Value::from("UNCRIT2B912"), &constraint)?;
    test.build_violation("Constraint Message")
        .set_parameter("{{ value }}", "\"UNCRIT2B912\"")
        .set_parameter("{{ iban }}", FR_IBAN)
        .set_code(Bic::INVALID_IBAN_COUNTRY_CODE_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testPropertyPathReferencingUninitializedProperty() -> Result<(), Error> {
    let mut test = test_case();
    test.set_object(Some(bic_typed_dummy()), None);
    test.validate(&Value::from("UNCRIT2B912"), &bic(path("iban")))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testValidComparisonToValue() -> Result<(), Error> {
    let mut constraint = bic(iban(FR_IBAN));
    constraint.iban_message = "Constraint Message".to_owned();
    let mut test = test_case();
    test.validate(&Value::from("SOGEFRPP"), &constraint)?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testInvalidComparisonToValue() -> Result<(), Error> {
    let mut constraint = bic(iban(FR_IBAN));
    constraint.iban_message = "Constraint Message".to_owned();
    let mut test = test_case();
    test.validate(&Value::from("UNCRIT2B912"), &constraint)?;
    test.build_violation("Constraint Message")
        .set_parameter("{{ value }}", "\"UNCRIT2B912\"")
        .set_parameter("{{ iban }}", FR_IBAN)
        .set_code(Bic::INVALID_IBAN_COUNTRY_CODE_ERROR)
        .assert_raised();
    Ok(())
}

/// Over `getIbanSpellings()`.
#[rstest]
#[case::lowercase("fr1420041010050500013m02606")]
#[case::mixed_case_with_spaces("Fr14 2004 1010 0505 0001 3m02 606")]
#[case::leading_space(" FR1420041010050500013M02606")]
#[case::leading_non_breaking_space("\u{a0}FR14 2004 1010 0505 0001 3M02 606")]
#[case::leading_narrow_non_breaking_space("\u{202f}FR14 2004 1010 0505 0001 3M02 606")]
fn testValidComparisonToValueWithOtherIbanSpellings(#[case] spelling: &str) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from("SOGEFRPP"), &bic(iban(spelling)))?;
    test.assert_no_violation();
    Ok(())
}

/// Over `getIbanSpellings()`.
#[rstest]
#[case::lowercase("fr1420041010050500013m02606")]
#[case::mixed_case_with_spaces("Fr14 2004 1010 0505 0001 3m02 606")]
#[case::leading_space(" FR1420041010050500013M02606")]
#[case::leading_non_breaking_space("\u{a0}FR14 2004 1010 0505 0001 3M02 606")]
#[case::leading_narrow_non_breaking_space("\u{202f}FR14 2004 1010 0505 0001 3M02 606")]
fn testInvalidComparisonToValueWithOtherIbanSpellings(#[case] spelling: &str) -> Result<(), Error> {
    let mut constraint = bic(iban(spelling));
    constraint.iban_message = "Constraint Message".to_owned();
    let mut test = test_case();
    test.validate(&Value::from("UNCRIT2B912"), &constraint)?;
    test.build_violation("Constraint Message")
        .set_parameter("{{ value }}", "\"UNCRIT2B912\"")
        .set_parameter("{{ iban }}", spelling)
        .set_code(Bic::INVALID_IBAN_COUNTRY_CODE_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testNoViolationOnNullObjectWithPropertyPath() -> Result<(), Error> {
    let constraint = bic(path("propertyPath"));
    let mut test = test_case();
    test.set_object(None, None);
    test.validate(&Value::from("UNCRIT2B912"), &constraint)?;
    test.assert_no_violation();
    Ok(())
}

fn both_value_and_property_path() {
    assert_definition_error(
        Bic::new(BicOptions {
            iban: Some("value".to_owned()),
            iban_property_path: Some("propertyPath".to_owned()),
            ..BicOptions::default()
        }),
        "The \"iban\" and \"ibanPropertyPath\" options of the Bic constraint cannot be used at the same time",
    );
}

#[test]
fn testThrowsConstraintExceptionIfBothValueAndPropertyPath() {
    both_value_and_property_path();
}

#[test]
fn testThrowsConstraintExceptionIfBothValueAndPropertyPathNamed() {
    both_value_and_property_path();
}

#[test]
fn testInvalidValuePath() {
    let constraint = bic(path("foo"));
    let mut test = test_case();
    test.set_object(Some(comparison_object(Value::Int(5))), None);
    assert_definition_error(
        test.validate(&Value::from("UNCRIT2B912"), &constraint),
        &format!(
            "Invalid property path \"foo\" provided to \"{}\" constraint",
            Bic::CLASS
        ),
    );
}

#[test]
fn testExpectsStringCompatibleType() {
    let mut test = test_case();
    let result = test.validate(
        &Value::new_object(StdClass::from_array(PhpArray::new())),
        &bic(BicOptions::default()),
    );
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedValue(_))
    ));
}

/// `getValidBics()`.
const VALID_BICS: &[&str] = &[
    "ASPKAT2LXXX",
    "ASPKAT2L",
    "DSBACNBXSHA",
    "UNCRIT2B912",
    "DABADKKK",
    "RZOOAT2L303",
    "1SBACNBXSHA",
];

#[test]
fn testValidBics() -> Result<(), Error> {
    for value in VALID_BICS {
        let mut test = test_case();
        test.validate(&Value::from(*value), &bic(BicOptions::default()))?;
        test.assert_no_violation();
    }
    Ok(())
}

/// `getInvalidBics()`.
const INVALID_BICS: &[(&str, &str)] = &[
    ("DEUTD", Bic::INVALID_LENGTH_ERROR),
    ("ASPKAT2LXX", Bic::INVALID_LENGTH_ERROR),
    ("ASPKAT2LX", Bic::INVALID_LENGTH_ERROR),
    ("ASPKAT2LXXX1", Bic::INVALID_LENGTH_ERROR),
    ("DABADKK", Bic::INVALID_LENGTH_ERROR),
    ("DEUT12HH", Bic::INVALID_COUNTRY_CODE_ERROR),
    ("DSBAC6BXSHA", Bic::INVALID_COUNTRY_CODE_ERROR),
    ("DSBA5NBXSHA", Bic::INVALID_COUNTRY_CODE_ERROR),
    ("DSBAAABXSHA", Bic::INVALID_COUNTRY_CODE_ERROR),
    // branch code error
    ("THISSVAL1D]", Bic::INVALID_CHARACTERS_ERROR),
    // location code error
    ("DEUTDEF]", Bic::INVALID_CHARACTERS_ERROR),
    // lower case values are invalid
    ("DeutAT2LXXX", Bic::INVALID_CASE_ERROR),
    ("DEUTAT2lxxx", Bic::INVALID_CASE_ERROR),
];

fn invalid_bics() -> Result<(), Error> {
    for (value, code) in INVALID_BICS {
        let constraint = bic(BicOptions {
            message: Some("myMessage".to_owned()),
            ..BicOptions::default()
        });
        let mut test = test_case();
        test.validate(&Value::from(*value), &constraint)?;
        test.build_violation("myMessage")
            .set_parameter("{{ value }}", format!("\"{value}\"").as_str())
            .set_code(code)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testInvalidBics() -> Result<(), Error> {
    invalid_bics()
}

#[test]
fn testInvalidBicsNamed() -> Result<(), Error> {
    invalid_bics()
}

/// `getValidBicSpecialCases()`.
const VALID_BIC_SPECIAL_CASES: &[(&str, &str)] = &[
    // FR related special cases
    ("BNPAGFGX", FR_IBAN),
    ("BNPAPFGX", FR_IBAN),
    ("BNPATFGX", FR_IBAN),
    ("BNPAGPGX", FR_IBAN),
    ("BNPAMQGX", FR_IBAN),
    ("BNPAYTGX", FR_IBAN),
    ("BNPANCGX", FR_IBAN),
    ("BNPAREGX", FR_IBAN),
    ("BNPABLGX", FR_IBAN),
    ("BNPAMFGX", FR_IBAN),
    ("BNPAPMGX", FR_IBAN),
    ("BNPAWFGX", FR_IBAN),
    // GB related special cases
    ("BARCJESA", "GB12 CPBK 0892 9965 0449 911"),
    ("BARCIMSA", "GB12 CPBK 0892 9965 0449 911"),
    ("BARCGGSA", "GB12 CPBK 0892 9965 0449 911"),
    ("BARCVGSA", "GB12 CPBK 0892 9965 0449 911"),
    // FI related special cases
    ("NDEAAXHH", "FI14 1009 3000 1234 58"),
    // ES related special cases
    ("CAIXICBBXXX", "ES79 2100 0813 6101 2345 6789"),
    ("CAIXEABBXXX", "ES79 2100 0813 6101 2345 6789"),
];

#[test]
fn testValidBicSpecialCases() -> Result<(), Error> {
    for (value, iban_value) in VALID_BIC_SPECIAL_CASES {
        let mut test = test_case();
        test.validate(&Value::from(*value), &bic(iban(iban_value)))?;
        test.assert_no_violation();
    }
    Ok(())
}

/// `getValidBicsWithNormalizerToUpper()`.
const VALID_BICS_WITH_NORMALIZER_TO_UPPER: &[&str] = &[
    "ASPKAT2LXXX",
    "ASPKat2LXXX",
    "ASPKaT2LXXX",
    "ASPKAt2LXXX",
    "aspkat2lxxx",
];

#[test]
fn testValidBicsWithNormalizerToUpper() -> Result<(), Error> {
    for value in VALID_BICS_WITH_NORMALIZER_TO_UPPER {
        let constraint = bic(BicOptions {
            mode: Some(Bic::VALIDATION_MODE_CASE_INSENSITIVE.to_owned()),
            ..BicOptions::default()
        });
        let mut test = test_case();
        test.validate(&Value::from(*value), &constraint)?;
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testFailOnInvalidMode() {
    // The first `new Bic(mode: 'invalid')` throws, so the test ends there.
    let result = Bic::new(BicOptions {
        mode: Some("invalid".to_owned()),
        ..BicOptions::default()
    });
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::InvalidArgument)
    ));
}

#[test]
fn testInvalidComparisonToPropertyPathFromAttribute() -> Result<(), Error> {
    let class_metadata = crate::common::load_attributes("BicDummy");

    let constraint: Bic = crate::common::property_constraint(&class_metadata, "bic1");

    let mut test = test_case();
    test.set_object(
        Some(
            ClassDef::of(&format!("{}BicDummy", crate::common::CONSTRAINTS_TESTS))
                .new_object(&[])?,
        ),
        None,
    );

    test.validate(&Value::from("UNCRIT2B912"), &constraint)?;

    test.build_violation("Constraint Message")
        .set_parameter("{{ value }}", "\"UNCRIT2B912\"")
        .set_parameter("{{ iban }}", FR_IBAN)
        .set_code(Bic::INVALID_IBAN_COUNTRY_CODE_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testInvalidComparisonToValueFromAttribute() -> Result<(), Error> {
    let class_metadata = crate::common::load_attributes("BicDummy");

    let constraint: Bic = crate::common::property_constraint(&class_metadata, "bic1");

    let mut test = test_case();
    test.validate(&Value::from("UNCRIT2B912"), &constraint)?;

    test.build_violation("Constraint Message")
        .set_parameter("{{ value }}", "\"UNCRIT2B912\"")
        .set_parameter("{{ iban }}", FR_IBAN)
        .set_code(Bic::INVALID_IBAN_COUNTRY_CODE_ERROR)
        .assert_raised();
    Ok(())
}
