//! Port of `CommandIsSuccessfulTest`.
//!
//! Upstream: symfony/console Tests/Tester/Constraint/CommandIsSuccessfulTest.php

use php2rs_rustfony_console::command::command::{FAILURE, INVALID, SUCCESS};
use php2rs_rustfony_console::tester::constraint::{CommandIsSuccessful, Constraint};
use rstest::rstest;

use crate::tester_constraint::{R, assert_fails};

#[test]
fn testConstraint() -> R {
    let constraint = CommandIsSuccessful;

    assert!(constraint.evaluate(&SUCCESS, "", true)?);
    assert!(!constraint.evaluate(&FAILURE, "", true)?);
    assert!(!constraint.evaluate(&INVALID, "", true)?);
    Ok(())
}

/// `providesUnsuccessful()`.
#[rstest]
#[case::failed("Command failed.", FAILURE)]
#[case::invalid("Command was invalid.", INVALID)]
#[case::exit_code_3("Command returned exit status 3.", 3)]
fn testUnsuccessfulCommand(#[case] expected_exception: &str, #[case] exit_code: i64) {
    assert_fails(
        &CommandIsSuccessful,
        "the command is successful",
        expected_exception,
        exit_code,
    );
}
