//! Port of CronValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/CronValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::constraints::cron::{Cron, CronOptions, CronValidator};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

use crate::common::std_class;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(CronValidator))
}

fn cron(options: CronOptions) -> Cron {
    match Cron::new(options) {
        Ok(cron) => cron,
        Err(error) => panic!("{error:?}"),
    }
}

/// Validates `expression` in `mode` and asserts no violation.
fn assert_valid(expression: &str, mode: &str) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &Value::from(expression),
        &cron(CronOptions {
            mode: Some(mode.to_owned()),
            ..CronOptions::default()
        }),
    )?;
    test.assert_no_violation();
    Ok(())
}

/// Validates `expression` in `mode` and asserts the violation.
fn assert_invalid(expression: &str, mode: Option<&str>) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &Value::from(expression),
        &cron(CronOptions {
            message: Some("testMessage".to_owned()),
            mode: mode.map(str::to_owned),
            ..CronOptions::default()
        }),
    )?;
    test.build_violation("testMessage")
        .set_parameter("{{ value }}", format!("\"{expression}\""))
        .set_code(Cron::INVALID_FORMAT_ERROR)
        .assert_raised();
    Ok(())
}

/// `getValidStandardCronExpressions()`.
const STANDARD: [&str; 15] = [
    "* * * * *",
    "*/5 * * * *",
    "0 0 * * *",
    "0 9-17 * * 1-5",
    "0 0 1 1 *",
    "30 6 * * 0",
    "0,15,30,45 * * * *",
    "0 0 1 JAN,JUL *",
    "0 9 * * MON-FRI",
    "15-45/15 * * * *",
    "0 0 * * 7",
    "  * * * * *  ",
    "*\t*\t*\t*\t*",
    "0 0 * * 1#2",
    "0 0 * * MON#1",
];

/// `getValidAliasExpressions()`.
const ALIASES: [&str; 7] = [
    "@yearly",
    "@annually",
    "@monthly",
    "@weekly",
    "@daily",
    "@midnight",
    "@hourly",
];

/// `getValidHashedExpressions()`.
const HASHED: [&str; 11] = [
    "#hourly",
    "#daily",
    "#weekly",
    "#monthly",
    "#yearly",
    "#annually",
    "#midnight",
    "# # * * *",
    "# #(0-2) * * #",
    "#  #(0-2)\t* * *",
    "# # * * 1#2",
];

/// `getInvalidCronExpressions()`.
const INVALID: [&str; 14] = [
    "not a cron",
    "* * *",
    "* * * * * *",
    "60 * * * *",
    "* 24 * * *",
    "* * 32 * *",
    "* * * 13 *",
    "* * * * 8",
    "*/0 * * * *",
    "*/ * * * *",
    "/5 * * * *",
    "1,,2 * * * *",
    "* * * FOO *",
    "@invalid",
];

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &cron(CronOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(""), &cron(CronOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testExpectsStringCompatibleType() {
    let mut test = test_case();
    let result = test.validate(&std_class(), &cron(CronOptions::default()));
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedValue(_))
    ));
}

/// Standard expressions must be accepted in every mode (mode hierarchy:
/// STANDARD in ALIASES in HASHED).
#[test]
fn testStandardExpressionsAreAcceptedInEveryMode() -> Result<(), Error> {
    for expression in STANDARD {
        assert_valid(expression, Cron::MODE_STANDARD)?;
        assert_valid(expression, Cron::MODE_ALIASES)?;
        assert_valid(expression, Cron::MODE_HASHED)?;
    }
    Ok(())
}

/// @-prefixed aliases must be accepted in the aliases and hashed modes.
#[test]
fn testAliasExpressionsAreAcceptedInAliasesAndHashedModes() -> Result<(), Error> {
    for expression in ALIASES {
        assert_valid(expression, Cron::MODE_ALIASES)?;
        assert_valid(expression, Cron::MODE_HASHED)?;
    }
    Ok(())
}

/// @-prefixed aliases must be rejected in the strict standard mode.
#[test]
fn testAliasExpressionsAreRejectedInStandardMode() -> Result<(), Error> {
    for expression in ALIASES {
        assert_invalid(expression, Some(Cron::MODE_STANDARD))?;
    }
    Ok(())
}

/// #-prefixed hashed expressions must be accepted only in the hashed mode.
#[test]
fn testHashedExpressionsAreAcceptedInHashedMode() -> Result<(), Error> {
    for expression in HASHED {
        assert_valid(expression, Cron::MODE_HASHED)?;
    }
    Ok(())
}

/// #-prefixed hashed expressions must be rejected in the standard and
/// aliases modes.
#[test]
fn testHashedExpressionsAreRejectedInStandardAndAliasesModes() -> Result<(), Error> {
    for expression in HASHED {
        assert_invalid(expression, Some(Cron::MODE_STANDARD))?;
        assert_invalid(expression, Some(Cron::MODE_ALIASES))?;
    }
    Ok(())
}

#[test]
fn testInvalidCronExpressions() -> Result<(), Error> {
    for expression in INVALID {
        assert_invalid(expression, None)?;
    }
    Ok(())
}
