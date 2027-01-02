//! Port of CardSchemeValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/CardSchemeValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::constraints::card_scheme::{CardScheme, CardSchemeValidator};
use php2rs_rustfony_validator::constraints::{Common, Names};
use php2rs_rustfony_validator::exception::Error;
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(CardSchemeValidator))
}

fn card_scheme(schemes: Names, message: Option<&str>) -> CardScheme {
    match CardScheme::new(Some(schemes), message, Common::default()) {
        Ok(constraint) => constraint,
        Err(error) => panic!("{error:?}"),
    }
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &card_scheme(Names::from([]), None))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(""), &card_scheme(Names::from([]), None))?;
    test.assert_no_violation();
    Ok(())
}

/// `getValidNumbers()`.
fn valid_numbers() -> Vec<(Names, &'static str)> {
    let one = |scheme: &str, number| (Names::from(scheme), number);
    vec![
        one("AMEX", "378282246310005"),
        one("AMEX", "371449635398431"),
        one("AMEX", "378734493671000"),
        one("AMEX", "347298508610146"),
        one("CHINA_UNIONPAY", "6228888888888888"),
        one("CHINA_UNIONPAY", "62288888888888888"),
        one("CHINA_UNIONPAY", "622888888888888888"),
        one("CHINA_UNIONPAY", "6228888888888888888"),
        one("DINERS", "30569309025904"),
        one("DINERS", "36088894118515"),
        one("DINERS", "38520000023237"),
        one("DISCOVER", "6011111111111117"),
        one("DISCOVER", "6011000990139424"),
        one("DISCOVER", "6221260000000000"),
        one("DISCOVER", "6229000000000002"),
        one("DISCOVER", "6229090000000003"),
        one("DISCOVER", "6229250000000003"),
        one("INSTAPAYMENT", "6372476031350068"),
        one("INSTAPAYMENT", "6385537775789749"),
        one("INSTAPAYMENT", "6393440808445746"),
        one("JCB", "3530111333300000"),
        one("JCB", "3566002020360505"),
        one("JCB", "213112345678901"),
        one("JCB", "180012345678901"),
        one("LASER", "6304678107004080"),
        one("LASER", "6706440607428128629"),
        one("LASER", "6771656738314582216"),
        one("MAESTRO", "6759744069209"),
        one("MAESTRO", "5020507657408074712"),
        one("MAESTRO", "5612559223580173965"),
        one("MAESTRO", "6759744069209"),
        one("MAESTRO", "6594371785970435599"),
        one("MASTERCARD", "5555555555554444"),
        one("MASTERCARD", "5105105105105100"),
        one("MASTERCARD", "2221005555554444"),
        one("MASTERCARD", "2230000000000000"),
        one("MASTERCARD", "2300000000000000"),
        one("MASTERCARD", "2699999999999999"),
        one("MASTERCARD", "2709999999999999"),
        one("MASTERCARD", "2720995105105100"),
        one("MIR", "2200381427330082"),
        one("MIR", "22003814273300821"),
        one("MIR", "220038142733008212"),
        one("MIR", "2200381427330082123"),
        one("UATP", "110165309696173"),
        one("VISA", "4111111111111111"),
        one("VISA", "4012888888881881"),
        one("VISA", "4222222222222"),
        one("VISA", "4917610000000000003"),
        (Names::from(["AMEX", "VISA"]), "4111111111111111"),
        (Names::from(["AMEX", "VISA"]), "378282246310005"),
        (Names::from(["JCB", "MASTERCARD"]), "5105105105105100"),
        (Names::from(["VISA", "MASTERCARD"]), "5105105105105100"),
    ]
}

#[test]
fn testValidNumbers() -> Result<(), Error> {
    for (scheme, number) in valid_numbers() {
        let mut test = test_case();
        test.validate(&Value::from(number), &card_scheme(scheme, None))?;
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testValidNumbersWithNewLine() -> Result<(), Error> {
    for (scheme, number) in valid_numbers() {
        let mut test = test_case();
        test.validate(
            &Value::from(format!("{number}\n").as_str()),
            &card_scheme(scheme, Some("myMessage")),
        )?;
        test.build_violation("myMessage")
            .set_parameter("{{ value }}", format!("\"{number}\n\"").as_str())
            .set_code(CardScheme::INVALID_FORMAT_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testValidNumberWithOrderedArguments() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &Value::from("5555555555554444"),
        &card_scheme(
            Names::from([CardScheme::MASTERCARD, CardScheme::VISA]),
            None,
        ),
    )?;
    test.assert_no_violation();
    Ok(())
}

/// `getInvalidNumbers()`.
fn invalid_numbers() -> Vec<(&'static str, Value, &'static str)> {
    let format = CardScheme::INVALID_FORMAT_ERROR;
    vec![
        ("VISA", Value::from("42424242424242424242"), format),
        ("AMEX", Value::from("357298508610146"), format),
        ("DINERS", Value::from("31569309025904"), format),
        ("DINERS", Value::from("37088894118515"), format),
        ("INSTAPAYMENT", Value::from("6313440808445746"), format),
        ("CHINA_UNIONPAY", Value::from("622888888888888"), format),
        (
            "CHINA_UNIONPAY",
            Value::from("62288888888888888888"),
            format,
        ),
        // DINERS number
        ("AMEX", Value::from("30569309025904"), format),
        // A string
        (
            "AMEX",
            Value::from("invalid"),
            CardScheme::NOT_NUMERIC_ERROR,
        ),
        // a lone number
        ("AMEX", Value::Int(0), format),
        // a lone number
        ("AMEX", Value::from("0"), format),
        // a lone number
        ("AMEX", Value::from("000000000000"), format),
        // only first part of the number
        ("DINERS", Value::from("3056930"), format),
        // only last 4 digits
        ("DISCOVER", Value::from("1117"), format),
        ("DISCOVER", Value::from("6221250000000001"), format),
        ("DISCOVER", Value::from("6229260000000002"), format),
        // Not assigned yet
        ("MASTERCARD", Value::from("2721001234567890"), format),
        // Not assigned yet
        ("MASTERCARD", Value::from("2220991234567890"), format),
        // invalid length
        ("UATP", Value::from("11016530969617"), format),
        // invalid length
        ("MIR", Value::from("220038142733008"), format),
        // invalid length
        ("MIR", Value::from("22003814273300821234"), format),
    ]
}

#[test]
fn testInvalidNumbers() -> Result<(), Error> {
    for (scheme, number, code) in invalid_numbers() {
        let mut test = test_case();
        test.validate(
            &number,
            &card_scheme(Names::from(scheme), Some("myMessage")),
        )?;
        let parameter = match &number {
            Value::String(string) => format!("\"{string}\""),
            Value::Int(int) => int.to_string(),
            _ => unreachable!("the provider has strings and ints"),
        };
        test.build_violation("myMessage")
            .set_parameter("{{ value }}", parameter.as_str())
            .set_code(code)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testInvalidNumberNamedArguments() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &Value::from("2721001234567890"),
        &card_scheme(
            Names::from([CardScheme::MASTERCARD, CardScheme::VISA]),
            Some("myMessage"),
        ),
    )?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", "\"2721001234567890\"")
        .set_code(CardScheme::INVALID_FORMAT_ERROR)
        .assert_raised();
    Ok(())
}
