//! Port of ValidationTest.php.
//!
//! Upstream: symfony/validator Tests/ValidationTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::ConstraintViolationList;
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::blank::Blank;
use php2rs_rustfony_validator::constraints::not_blank::{NotBlank, NotBlankOptions};
use php2rs_rustfony_validator::exception::Class;
use php2rs_rustfony_validator::validation::{self, ConstraintOrValidator};

use crate::common::{TestResult, shared};

fn not_blank() -> ConstraintOrValidator {
    ConstraintOrValidator::Constraint(shared(NotBlank::new(NotBlankOptions::default())))
}

fn blank() -> ConstraintOrValidator {
    ConstraintOrValidator::Constraint(shared(Blank::new(None, Common::default())))
}

#[test]
fn testCreateCallableValid() -> TestResult {
    let validator = validation::create_callable(not_blank(), Vec::new());
    assert_eq!(
        validator(&Value::string("test@example.com"))?,
        Value::string("test@example.com")
    );
    Ok(())
}

#[test]
fn testCreateCallableInvalid() {
    let validator = validation::create_callable(blank(), Vec::new());
    match validator(&Value::string("test")) {
        Ok(_) => panic!("No ValidationFailedException thrown"),
        Err(e) => {
            let Class::ValidationFailed(failed) = &e.class else {
                panic!("{e:?}");
            };
            let (value, violations) = &**failed;
            assert_eq!(*value, Value::string("test"));

            assert_eq!(violations.count(), 1);
            assert_eq!(
                violations.get(0).ok().map(|v| v
                    .get_message()
                    .to_php_string()
                    .to_string_lossy()
                    .into_owned()),
                Some("This value should be blank.".to_owned())
            );
        }
    }
}

#[test]
fn testCreateIsValidCallableValid() -> TestResult {
    let validator = validation::create_is_valid_callable(not_blank(), Vec::new());
    assert!(validator(&Value::string("test@example.com"), None)?);
    Ok(())
}

#[test]
fn testCreateIsValidCallableInvalid() -> TestResult {
    let validator = validation::create_is_valid_callable(blank(), Vec::new());
    let mut violations = ConstraintViolationList::new();
    assert!(!validator(&Value::string("test"), Some(&mut violations))?);
    assert_eq!(violations.count(), 1);
    assert_eq!(
        violations.get(0).ok().map(|v| v
            .get_message()
            .to_php_string()
            .to_string_lossy()
            .into_owned()),
        Some("This value should be blank.".to_owned())
    );
    Ok(())
}
