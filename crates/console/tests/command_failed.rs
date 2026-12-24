//! Port of `CommandFailedTest`.
//!
//! Upstream: symfony/console Tests/Tester/Constraint/CommandFailedTest.php

use php2rs_rustfony_console::command::command::{FAILURE, INVALID, SUCCESS};
use php2rs_rustfony_console::tester::constraint::{CommandFailed, Constraint};
use rstest::rstest;

use crate::tester_constraint::{R, assert_fails};

#[test]
fn testConstraint() -> R {
    let constraint = CommandFailed;

    assert!(!constraint.evaluate(&SUCCESS, "", true)?);
    assert!(constraint.evaluate(&FAILURE, "", true)?);
    assert!(!constraint.evaluate(&INVALID, "", true)?);
    Ok(())
}

/// `providesUnsuccessful()`.
#[rstest]
#[case::successful("Command was successful.", SUCCESS)]
#[case::invalid("Command was invalid.", INVALID)]
#[case::exit_code_3("Command returned exit status 3.", 3)]
fn testUnsuccessfulCommand(#[case] expected_exception: &str, #[case] exit_code: i64) {
    assert_fails(
        &CommandFailed,
        "the command failed",
        expected_exception,
        exit_code,
    );
}
